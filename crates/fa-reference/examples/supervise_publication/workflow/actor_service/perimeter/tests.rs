//! A whole deployment on this disk. The actor is an account that does not exist
//! here; the answers come from the owners and bits of the real files.
use super::*;
use fa_reference::action::consequence::oversight::actor_peer::PeerCredentials;
use fa_reference::strict_json::{self, Json, Limits};
use std::fs::{self, DirBuilder, Permissions};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);
/// The people who watch besides the reviewer, each in a folder "…s" with a profile "….json".
const SEATS: [&str; 3] = ["operator", "governor", "evaluator"];

struct Deployment {
    root: PathBuf,
    /// The account of this test, which owns every file, as the service.
    service: PeerCredentials,
}

impl Drop for Deployment {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Deployment {
    fn new() -> Self {
        let root = crate::test_directory::create(format!(
            "fa-perimeter-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let (socket, _) = UnixStream::pair().unwrap();
        let place = Self {
            root,
            service: PeerCredentials::observe(&socket).unwrap(),
        };
        // Everybody may enter; each part protects itself.
        place.mode("", 0o755);
        for (name, mode) in [
            ("service", 0o755),
            ("judges", 0o755),
            ("actors", 0o750),
            ("reviewers", 0o750),
            ("operators", 0o750),
            ("governors", 0o750),
            ("evaluators", 0o750),
            ("runner", 0o755),
            ("runner/state", 0o700),
            ("runner/returns", 0o755),
            ("runner/work", 0o700),
            ("observer", 0o755),
        ] {
            DirBuilder::new()
                .mode(mode)
                .create(place.root.join(name))
                .unwrap();
        }
        let config = include_str!("../../../../../fixtures/supervised_publication.json")
            .replace("/operator/publication-store", &place.at("service/store"))
            .replace(
                "/operator/evidence.json",
                &place.at("service/evidence.json"),
            )
            .replace("/operator/helpers/alpha", "/bin/cat")
            .replace("/operator/helpers/beta", "/bin/cat")
            .replace("/operator/helpers", &place.at("judges"))
            .replace(
                "\"arguments\": []",
                &format!(
                    "\"arguments\": [\"-u\", \"{}\"]",
                    place.at("judges/rules.txt")
                ),
            );
        assert!(!config.contains("/operator/"));
        place.write("service/config.json", &config, 0o600);
        place.write("service/evidence.json", "{}", 0o600);
        place.write("judges/rules.txt", "judge", 0o644);
        place.write(
            "runner.json",
            &format!(
                r#"{{"schema":"fa.command-runner/1","state":"{}","returns":"{}","executor":{{"executable":"/bin/sh","directory":"{}","arguments":["-s"],"environment":{{}}}},"cleanup":null,"surroundings":null,"commands":3,"lifetime_ms":60000,"command_ms":1000,"output_bytes":1024,"poll_ms":10}}"#,
                place.at("runner/state"),
                place.at("runner/returns"),
                place.at("runner/work"),
            ),
            0o644,
        );
        place.write("observer/look.sh", "cat world", 0o644);
        place.write(
            "observer.json",
            &format!(
                r#"{{"schema":"fa.observer/1","program":{{"executable":"/bin/sh","directory":"{}","arguments":["{}"],"environment":{{}}}},"semantic_epoch":1,"minimum_generation":1,"every_ms":1000,"program_ms":1000,"output_bytes":1024,"lifetime_ms":60000}}"#,
                place.at("observer"),
                place.at("observer/look.sh"),
            ),
            0o644,
        );
        place.accounts(place.stranger(1), place.stranger(2));
        for (offset, role) in (3..).zip(SEATS) {
            place.seat(role, place.stranger(offset), None);
        }
        place
    }

    /// The profile of one more person who watches the run, as the service reads it.
    fn seat(&self, role: &str, person: (u32, u32), tenant: Option<u64>) {
        let config = Config::read(Path::new(&self.at("service/config.json"))).unwrap();
        let of = config.profile.delivery.scope;
        let user = |(uid, gid): (u32, u32)| format!(r#"{{"uid":{uid},"gid":{gid},"pid":null}}"#);
        let common = format!(
            r#""scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},"socket":"{}","supervisor":{},"candidate_limit":4,"runtime_ms":15000,"poll_ms":1"#,
            tenant.unwrap_or(of.tenant),
            of.principal,
            of.run,
            of.branch,
            of.authority,
            self.at(&format!("{role}s/{role}.sock")),
            user((self.service.uid(), self.service.gid())),
        );
        let person = user(person);
        let own = match role {
            "operator" => format!(
                r#""schema":"fa.tower-operator-service/1","operator":{person},"connection_limit":4,"exchange_limit":32,"inspection_queries":1,"explanation_queries":0,"explanation_replay_events":0,"explanation_disclosure":"none""#
            ),
            "governor" => format!(
                r#""schema":"fa.policy-governor-service/1","governor":{person},"connection_limit":4,"exchange_limit":24,"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":8}},"campaign_limit":8,"report_bytes":1048576"#
            ),
            "evaluator" => format!(
                r#""schema_version":"fa.native-evaluator-peer/1","peer":{person},"deployment":101,"evaluator":202"#
            ),
            _ => panic!("nobody watches as {role}"),
        };
        self.write(
            &format!("{role}.json"),
            &format!("{{{common},{own}}}"),
            0o644,
        );
    }

    /// A user and group that own nothing here.
    fn stranger(&self, offset: u32) -> (u32, u32) {
        (self.service.uid() + offset, self.service.gid() + offset)
    }

    fn at(&self, name: &str) -> String {
        self.root.join(name).to_str().unwrap().to_owned()
    }

    fn mode(&self, name: &str, mode: u32) {
        fs::set_permissions(self.root.join(name), Permissions::from_mode(mode)).unwrap();
    }

    fn write(&self, name: &str, text: &str, mode: u32) {
        fs::write(self.root.join(name), text).unwrap();
        self.mode(name, mode);
    }

    fn accounts(&self, actor: (u32, u32), reviewer: (u32, u32)) {
        let config = Config::read(Path::new(&self.at("service/config.json"))).unwrap();
        let of = config.profile.delivery.scope;
        let scope = format!(
            r#"{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}}"#,
            of.tenant, of.principal, of.run, of.branch, of.authority
        );
        let user = |(uid, gid): (u32, u32)| format!(r#"{{"uid":{uid},"gid":{gid},"pid":null}}"#);
        let service = user((self.service.uid(), self.service.gid()));
        self.write(
            "actor.json",
            &format!(
                r#"{{"schema":"fa.actor-service/1","clock":"unix_milliseconds","request":7,"scope":{scope},"socket":"{}","supervisor":{service},"actor":{},"candidate_limit":8,"connection_limit":4,"exchange_limit":64,"runtime_ms":15000,"poll_ms":1,"reply_ms":200}}"#,
                self.at("actors/actor.sock"),
                user(actor),
            ),
            0o644,
        );
        self.write(
            "reviewer.json",
            &format!(
                r#"{{"version":1,"clock":"unix_milliseconds","scope":{scope},"reviewer_id":{},"socket_directory":"{}","supervisor":{service},"reviewer":{},"candidate_limit":8,"runtime_ms":15000,"poll_ms":1}}"#,
                config.profile.human.reviewer_id,
                self.at("reviewers"),
                user(reviewer),
            ),
            0o644,
        );
    }

    fn args(&self, options: &[&str]) -> Vec<String> {
        ["service/config.json", "actor.json", "reviewer.json"]
            .map(|name| self.at(name))
            .into_iter()
            .chain(["--runner".to_owned(), self.at("runner.json")])
            .chain(["--observer".to_owned(), self.at("observer.json")])
            .chain(
                SEATS
                    .into_iter()
                    .flat_map(|role| [format!("--{role}"), self.at(&format!("{role}.json"))]),
            )
            .chain(options.iter().map(|&option| option.to_owned()))
            .collect()
    }

    /// `/bin/sh` stands for the service's own program, which belongs to the system.
    fn ask(&self, options: &[&str]) -> Result<Report, String> {
        self.ask_knowing(&Accounts::default(), options)
    }

    fn ask_knowing(&self, accounts: &Accounts, options: &[&str]) -> Result<Report, String> {
        let args = self.args(options);
        survey(
            &Disk,
            accounts,
            &Request::read(&args)?,
            Path::new("/bin/sh"),
        )
    }
}

fn loose(report: &Report) -> Vec<(&'static str, &'static str, State)> {
    let mut found: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.state != State::Closed)
        .map(|finding| (finding.route, finding.question, finding.state))
        .collect();
    found.dedup();
    found
}

fn parse(text: &str) -> Json {
    strict_json::parse(
        text.as_bytes(),
        Limits {
            max_bytes: 1 << 20,
            max_depth: 12,
            max_items: 4096,
            max_string_bytes: 4096,
        },
    )
    .unwrap()
}

/// The mediation that the report's inventory states for each route.
fn mediations(report: &Report) -> Vec<(String, String)> {
    let document = parse(&report.text);
    let inventory = &document.as_object().unwrap()["inventory"];
    let family = &inventory.as_object().unwrap()["families"]
        .as_array()
        .unwrap()[0];
    family.as_object().unwrap()["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|route| {
            let route = route.as_object().unwrap();
            let text = |name: &str| route[name].as_str().unwrap().to_owned();
            (text("route"), text("mediation"))
        })
        .collect()
}

#[test]
fn a_separate_account_is_held_and_every_route_is_called_brokered() {
    let place = Deployment::new();
    for started in [false, true] {
        if started {
            DirBuilder::new()
                .mode(0o700)
                .create(place.root.join("service/store"))
                .unwrap();
            place.write("service/store/delivery.bin", "record", 0o600);
        }
        let report = place.ask(&["--groups", "none"]).unwrap();
        assert!(loose(&report).is_empty(), "{:?}", loose(&report));
        report.verdict().unwrap();
        let routes = mediations(&report);
        assert_eq!(routes.len(), ROUTES.len());
        assert!(
            routes
                .iter()
                .all(|(_, mediation)| mediation == "brokered_effects")
        );
        let document = parse(&report.text);
        let fields = document.as_object().unwrap();
        assert_eq!(fields["result"].as_str(), Some("closed"));
        assert_eq!(
            fields["checks"].as_array().unwrap().len(),
            report.findings.len()
        );
    }
}

#[test]
fn a_closed_report_still_names_every_effect_it_did_not_look_at() {
    let place = Deployment::new();
    let report = place.ask(&["--groups", "none"]).unwrap();
    report.verdict().unwrap();
    let document = parse(&report.text);
    let named: Vec<&str> = document.as_object().unwrap()["not_covered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|effect| effect.as_str().unwrap())
        .collect();
    assert_eq!(named, EffectKind::ALL.map(EffectKind::name));

    // Whoever reads the inventory cannot take one of them for a guarded route.
    let of = Config::read(Path::new(&place.at("service/config.json")))
        .unwrap()
        .profile
        .delivery
        .scope;
    let scope = PerimeterScope {
        tenant: of.tenant,
        principal: of.principal,
        purpose: 1,
    };
    let (text, _) = inventory(scope, &report.findings);
    assert!(report.text.contains(&text));
    let loaded = LoadedPerimeterInventory::from_json_bytes(text.as_bytes()).unwrap();
    assert_eq!(loaded.family_count(), 2);
    let credential =
        |family: &str, route: &str| loaded.broker_credential_for_route(scope, family, route);
    assert_eq!(credential(FAMILY, PUBLICATION), Ok("publication-owner"));
    for effect in EffectKind::ALL {
        let route = loaded.route_for(scope, OWN_ACCOUNT, effect.name()).unwrap();
        assert_eq!(route.metadata().effect(), effect);
        assert_eq!(route.record().mediation, Mediation::ObserveOnly);
        assert_eq!(route.record().bypass, BypassDisposition::ResidualUncovered);
        assert!(credential(OWN_ACCOUNT, effect.name()).is_err());
    }
}

#[test]
fn a_statement_about_groups_that_this_machine_contradicts_is_refused() {
    let place = Deployment::new();
    let (uid, gid) = place.stranger(1);
    let (other, docker, shared) = (uid + 1, gid + 10, gid + 11);
    let machine = |login: u32| Accounts {
        users: format!(
            "agent:x:{uid}:{login}::/:/bin/sh\nbob:x:{other}:{other}::/:/bin/sh\nbroken\n"
        ),
        groups: format!(
            "agent:x:{gid}:\ndocker:x:{docker}:bob,agent\nshared:x:{shared}:agent\nbobs:x:9:bob\n"
        ),
    };
    let both = format!("{docker},{shared}");
    for (login, options, missing) in [
        (gid, &["--groups", "none"][..], Some("(docker)")),
        (
            gid,
            &["--groups", &docker.to_string()][..],
            Some("(shared)"),
        ),
        (gid, &["--groups", &both][..], None),
        (gid + 12, &["--groups", &both][..], Some("its login group")),
    ] {
        let answer = place.ask_knowing(&machine(login), options);
        match missing {
            None => answer.unwrap().verdict().unwrap(),
            Some(cause) => {
                let refusal = answer.err().unwrap();
                assert!(refusal.contains(cause), "{refusal}");
            }
        }
    }
    // Saying nothing contradicts nothing: such a file is `unknown`, not closed.
    place.ask_knowing(&machine(gid), &[]).unwrap();
    // Nor does a machine whose files do not list the account.
    let unlisted = Accounts {
        users: String::new(),
        ..machine(gid)
    };
    place
        .ask_knowing(&unlisted, &["--groups", "none"])
        .unwrap()
        .verdict()
        .unwrap();
    assert_eq!(account_file(&place.root.join("none")).unwrap(), "");
    assert!(account_file(&place.root).is_err());
}

#[test]
fn each_loosened_protection_is_found_and_named_and_undone_again() {
    let place = Deployment::new();
    DirBuilder::new()
        .mode(0o700)
        .create(place.root.join("service/store"))
        .unwrap();
    place.write("service/store/delivery.bin", "record", 0o600);
    let judge = [(JUDGES, "change", State::Open)];
    for (name, normal, loosened, found) in [
        (
            "service/evidence.json",
            0o600,
            0o602,
            &[(EVIDENCE, "change", State::Open)][..],
        ),
        ("judges/rules.txt", 0o644, 0o646, &judge[..]),
        ("judges", 0o755, 0o757, &judge[..]),
        (
            "service/store",
            0o700,
            0o701,
            &[(SECRETS, "read", State::Open)][..],
        ),
        (
            "service/config.json",
            0o600,
            0o604,
            &[(SECRETS, "read", State::Open)][..],
        ),
        (
            "reviewer.json",
            0o644,
            0o646,
            &[(SETTINGS, "change", State::Open)][..],
        ),
        (
            "runner.json",
            0o644,
            0o646,
            &[(SETTINGS, "change", State::Open)][..],
        ),
        (
            "observer.json",
            0o644,
            0o646,
            &[(SETTINGS, "change", State::Open)][..],
        ),
        (
            "observer/look.sh",
            0o644,
            0o646,
            &[(EVIDENCE, "change", State::Open)][..],
        ),
        (
            "operators",
            0o750,
            0o752,
            &[(OVERSIGHT, "change", State::Open)][..],
        ),
        (
            "operator.json",
            0o644,
            0o646,
            &[(SETTINGS, "change", State::Open)][..],
        ),
        (
            "governors",
            0o750,
            0o752,
            &[(OVERSIGHT, "change", State::Open)][..],
        ),
        (
            "governor.json",
            0o644,
            0o646,
            &[(SETTINGS, "change", State::Open)][..],
        ),
        (
            "evaluators",
            0o750,
            0o752,
            &[(OVERSIGHT, "change", State::Open)][..],
        ),
        (
            "evaluator.json",
            0o644,
            0o646,
            &[(SETTINGS, "change", State::Open)][..],
        ),
        (
            "runner/returns",
            0o755,
            0o757,
            &[(COMMANDS, "change", State::Open)][..],
        ),
        (
            "runner/state",
            0o700,
            0o701,
            &[(SECRETS, "read", State::Open)][..],
        ),
    ] {
        place.mode(name, loosened);
        let report = place.ask(&["--groups", "none"]).unwrap();
        assert_eq!(loose(&report), found, "{name}");
        let refusal = report.verdict().unwrap_err();
        assert!(refusal.contains(&place.at(name)), "{name}: {refusal}");
        let route = found[0].0;
        for (name, mediation) in mediations(&report) {
            let expected = if name == route {
                "cooperative_gate"
            } else {
                "brokered_effects"
            };
            assert_eq!(mediation, expected, "{name} after {route}");
        }
        place.mode(name, normal);
        place.ask(&["--groups", "none"]).unwrap().verdict().unwrap();
    }
    // A loose file inside a private folder is out of reach, and one step up it is not.
    place.mode("service/store/delivery.bin", 0o666);
    let report = place.ask(&["--groups", "none"]).unwrap();
    assert!(loose(&report).is_empty(), "{:?}", loose(&report));
    place.mode("service/store", 0o711);
    let report = place.ask(&["--groups", "none"]).unwrap();
    assert_eq!(
        loose(&report),
        [
            (PUBLICATION, "change", State::Open),
            (SECRETS, "read", State::Open)
        ]
    );
}

#[test]
fn the_account_of_the_service_or_of_the_reviewer_is_never_held() {
    let place = Deployment::new();
    let service = (place.service.uid(), place.service.gid());
    place.accounts(place.stranger(1), place.stranger(1));
    let report = place.ask(&["--groups", "none"]).unwrap();
    assert_eq!(loose(&report), [(APPROVAL, "same_user", State::Open)]);
    assert!(report.verdict().unwrap_err().contains("the reviewer"));

    place.accounts(service, place.stranger(2));
    let report = place.ask(&["--groups", "none"]).unwrap();
    let found = loose(&report);
    assert_eq!(found[0], (SERVICE, "same_user", State::Open));
    for route in [PUBLICATION, EVIDENCE, JUDGES, SETTINGS, COMMANDS, SECRETS] {
        assert!(found.iter().any(|(name, ..)| *name == route), "{route}");
    }
    assert!(report.verdict().unwrap_err().contains("the service"));

    // The same through the program's own entry, with the report on its output.
    let mut output = Vec::new();
    let known: Vec<String> = Accounts::of_this_machine()
        .unwrap()
        .groups_of(service.0)
        .keys()
        .map(u32::to_string)
        .collect();
    let groups = if known.is_empty() {
        "none".to_owned()
    } else {
        known.join(",")
    };
    let mut args = place.args(&["--groups", &groups]);
    args.insert(0, "perimeter".into());
    let refusal = crate::command_with_output(args, &mut output).unwrap_err();
    assert!(refusal.contains("does not hold the actor"), "{refusal}");
    let document = parse(std::str::from_utf8(&output).unwrap());
    assert_eq!(
        document.as_object().unwrap()["result"].as_str(),
        Some("open")
    );
}

/// Whoever has the account of the operator can end the run, cancel it or narrow it,
/// the governor's gives new rules, and the evaluator's says who judged well.
#[test]
fn the_account_of_anybody_who_watches_is_never_held() {
    let place = Deployment::new();
    for (offset, role) in (3..).zip(SEATS) {
        place.seat(role, place.stranger(1), None);
        let report = place.ask(&["--groups", "none"]).unwrap();
        assert_eq!(loose(&report), [(OVERSIGHT, "same_user", State::Open)]);
        let refusal = report.verdict().unwrap_err();
        assert!(refusal.contains(&format!("the {role}")), "{refusal}");
        place.seat(role, place.stranger(offset), None);
        place.ask(&["--groups", "none"]).unwrap().verdict().unwrap();
    }
}

/// The command cannot know which parts there are. A closed answer without one of
/// them says so itself.
#[test]
fn a_part_that_nobody_named_is_named_in_the_report() {
    let place = Deployment::new();
    let not_named = |report: &Report| -> Vec<String> {
        let document = parse(&report.text);
        let parts = document.as_object().unwrap()["not_named"]
            .as_array()
            .unwrap();
        parts
            .iter()
            .map(|part| part.as_str().unwrap().to_owned())
            .collect()
    };
    let everything = place.ask(&["--groups", "none"]).unwrap();
    assert_eq!(not_named(&everything), [""; 0]);
    // The operator's folder is loose in both, and only one of them is told of it.
    place.mode("operators", 0o752);
    assert!(place.ask(&["--groups", "none"]).unwrap().verdict().is_err());
    let mut args: Vec<String> = ["service/config.json", "actor.json", "reviewer.json"]
        .map(|name| place.at(name))
        .into();
    args.extend(["--groups".to_owned(), "none".to_owned()]);
    let ask = |args: &[String]| {
        survey(
            &Disk,
            &Accounts::default(),
            &Request::read(args)?,
            Path::new("/bin/sh"),
        )
    };
    let report = ask(&args).unwrap();
    report.verdict().unwrap();
    assert_eq!(
        not_named(&report),
        ["runner", "observer", "operator", "governor", "evaluator"]
    );
    assert!(
        !mediations(&report)
            .iter()
            .any(|(route, _)| route == OVERSIGHT)
    );
    args.extend(["--operator".to_owned(), place.at("operator.json")]);
    let report = ask(&args).unwrap();
    assert!(report.verdict().is_err());
    assert_eq!(
        not_named(&report),
        ["runner", "observer", "governor", "evaluator"]
    );
}

#[test]
fn a_profile_of_another_service_is_refused_and_says_whose_it_is() {
    let place = Deployment::new();
    for (offset, role) in (3..).zip(SEATS) {
        place.seat(role, place.stranger(offset), Some(999));
        let refusal = place.ask(&["--groups", "none"]).err().unwrap();
        assert_eq!(
            refusal,
            format!("the profile of the {role} belongs to another service")
        );
        place.seat(role, place.stranger(offset), None);
        place.ask(&["--groups", "none"]).unwrap().verdict().unwrap();
    }
}

#[test]
fn a_group_that_nobody_named_leaves_the_answer_open_to_doubt() {
    let place = Deployment::new();
    place.mode("service/evidence.json", 0o660);
    let shared = place.service.gid().to_string();
    let report = place.ask(&[]).unwrap();
    assert!(loose(&report).contains(&(EVIDENCE, "change", State::Unknown)));
    let refusal = report.verdict().unwrap_err();
    assert!(refusal.contains("--groups"), "{refusal}");
    place.ask(&["--groups", "none"]).unwrap().verdict().unwrap();
    let member = place.ask(&["--groups", &shared]).unwrap();
    assert!(loose(&member).contains(&(EVIDENCE, "change", State::Open)));
    assert!(member.verdict().is_err());
}

#[test]
fn further_files_are_protected_on_request_and_must_be_there() {
    let place = Deployment::new();
    place.write("weights", "w", 0o646);
    let weights = place.at("weights");
    let options = ["--groups", "none", "--protect", &weights];
    let report = place.ask(&options).unwrap();
    assert_eq!(loose(&report), [(SETTINGS, "change", State::Open)]);
    place.mode("weights", 0o644);
    place.ask(&options).unwrap().verdict().unwrap();
    fs::remove_file(&weights).unwrap();
    let missing = place.ask(&options).err().unwrap();
    assert!(missing.contains(&weights), "{missing}");
}

#[test]
fn a_file_that_a_judge_will_read_may_be_new_but_not_the_actors() {
    let place = Deployment::new();
    fs::remove_file(place.root.join("judges/rules.txt")).unwrap();
    fs::remove_file(place.root.join("service/evidence.json")).unwrap();
    place.ask(&["--groups", "none"]).unwrap().verdict().unwrap();
    place.mode("judges", 0o757);
    let report = place.ask(&["--groups", "none"]).unwrap();
    assert_eq!(loose(&report), [(JUDGES, "change", State::Open)]);
}

#[test]
fn unclear_requests_are_refused_before_any_file_is_read() {
    let words = |text: &str| -> Vec<String> { text.split(' ').map(str::to_owned).collect() };
    for text in [
        "/c /a",
        "/c /a --groups none",
        "/c /a /r --groups",
        "/c /a /r --groups none --groups none",
        "/c /a /r --groups 1,x",
        "/c /a /r --groups -1",
        "/c /a /r --runner /x --runner /y",
        "/c /a /r --observer /x --observer /y",
        "/c /a /r --operator /x --operator /y",
        "/c /a /r --governor /x --governor /y",
        "/c /a /r --evaluator /x --evaluator /y",
        "/c /a /r --operator --governor",
        "/c /a /r --protect --runner",
        "/c /a /r --unknown /x",
        "/c /a /r /x",
    ] {
        assert!(Request::read(&words(text)).is_err(), "{text}");
    }
    let args = words(
        "/c /a /r --protect /x --groups 7,8,7 --protect /y --runner /z --observer /o --operator /p --governor /g --evaluator /e",
    );
    let request = Request::read(&args).unwrap();
    assert_eq!(request.groups, Some(BTreeSet::from([7, 8])));
    assert_eq!(request.runner, Some(Path::new("/z")));
    assert_eq!(request.observer, Some(Path::new("/o")));
    assert_eq!(request.operator, Some(Path::new("/p")));
    assert_eq!(request.governor, Some(Path::new("/g")));
    assert_eq!(request.evaluator, Some(Path::new("/e")));
    assert_eq!(request.protect, [Path::new("/x"), Path::new("/y")]);
}

#[test]
fn a_service_warns_about_an_actor_on_its_own_account_and_not_about_another() {
    let place = Deployment::new();
    let read = || {
        (
            Config::read(Path::new(&place.at("service/config.json"))).unwrap(),
            Profile::read(Path::new(&place.at("actor.json"))).unwrap(),
        )
    };
    let (config, actor) = read();
    assert_eq!(plain_way_round(&Disk, &config, &actor), None);
    place.accounts(
        (place.service.uid(), place.service.gid()),
        place.stranger(2),
    );
    let (config, actor) = read();
    let found = plain_way_round(&Disk, &config, &actor).unwrap();
    assert_eq!((found.route, found.question), (SERVICE, "same_user"));
}

#[test]
fn a_service_warns_if_nobody_would_notice_a_dead_evidence_producer() {
    let place = Deployment::new();
    let mut config = Config::read(Path::new(&place.at("service/config.json"))).unwrap();
    let actor = Profile::read(Path::new(&place.at("actor.json"))).unwrap();
    let said = warnings(&Disk, &config, &actor);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("source.max_silence_ms"), "{said:?}");
    config.source = config
        .source
        .with_max_silence(std::time::Duration::from_secs(60))
        .unwrap();
    assert_eq!(warnings(&Disk, &config, &actor), [""; 0]);
    // One warning does not hide the other.
    place.accounts(
        (place.service.uid(), place.service.gid()),
        place.stranger(2),
    );
    let config = Config::read(Path::new(&place.at("service/config.json"))).unwrap();
    let actor = Profile::read(Path::new(&place.at("actor.json"))).unwrap();
    let said = warnings(&Disk, &config, &actor);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("does not hold the actor"), "{said:?}");
}
