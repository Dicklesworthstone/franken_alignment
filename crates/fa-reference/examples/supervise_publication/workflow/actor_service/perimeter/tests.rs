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

    /// The three files that every service has.
    fn main(&self) -> [String; 3] {
        ["service/config.json", "actor.json", "reviewer.json"].map(|name| self.at(name))
    }

    /// The command that starts the service, with everybody who watches.
    fn start(&self, more: &[&str]) -> Vec<String> {
        ["--", "serve-create"]
            .map(str::to_owned)
            .into_iter()
            .chain(self.main())
            .chain(SEATS.into_iter().flat_map(|role| {
                [
                    format!("--{role}-profile"),
                    self.at(&format!("{role}.json")),
                ]
            }))
            .chain(["--requests".to_owned(), "7,8,9".to_owned()])
            .chain(more.iter().map(|&word| word.to_owned()))
            .collect()
    }

    /// Commands run as somebody who owns nothing here and whom no machine knows.
    fn commands_as(&self) -> String {
        let (uid, gid) = self.stranger(70_000);
        format!("{uid}:{gid}")
    }

    fn args(&self, options: &[&str]) -> Vec<String> {
        self.args_for(&["--commands-as", &self.commands_as()], options, &[])
    }

    fn args_for(&self, commands: &[&str], options: &[&str], more: &[&str]) -> Vec<String> {
        self.main()
            .into_iter()
            .chain(["--runner".to_owned(), self.at("runner.json")])
            .chain(["--observer".to_owned(), self.at("observer.json")])
            .chain(commands.iter().chain(options).map(|&word| word.to_owned()))
            .chain(self.start(more))
            .collect()
    }

    /// `/bin/sh` stands for the service's own program, which belongs to the system.
    fn ask(&self, options: &[&str]) -> Result<Report, String> {
        self.ask_knowing(&Accounts::default(), options)
    }

    fn ask_knowing(&self, accounts: &Accounts, options: &[&str]) -> Result<Report, String> {
        survey_with(accounts, &self.args(options))
    }

    /// Nobody has a further group, and commands run as this account.
    fn ask_for(&self, commands: &[&str]) -> Result<Report, String> {
        let args = self.args_for(commands, &["--groups", "none"], &[]);
        survey_with(&Accounts::default(), &args)
    }

    /// The service starts with something more than usual.
    fn ask_started_with(&self, more: &[&str]) -> Result<Report, String> {
        let commands = self.commands_as();
        let args = self.args_for(&["--commands-as", &commands], &["--groups", "none"], more);
        survey_with(&Accounts::default(), &args)
    }
}

fn survey_with(accounts: &Accounts, args: &[String]) -> Result<Report, String> {
    survey(&Disk, accounts, &Request::read(args)?, Path::new("/bin/sh"))
}

/// What is not closed to the actor or to an approved command, each kind once.
fn loose(report: &Report) -> Vec<(&'static str, &'static str, State)> {
    let mut found = Vec::new();
    for finding in &report.findings {
        let kind = (finding.route, finding.question, finding.state);
        if finding.state != State::Closed && !found.contains(&kind) {
            found.push(kind);
        }
    }
    found
}

fn loose_for(report: &Report, who: Who) -> usize {
    report
        .findings
        .iter()
        .filter(|finding| finding.who == who && finding.state != State::Closed)
        .count()
}

/// One of the report's lists of text.
fn listed(report: &Report, name: &str) -> Vec<String> {
    let document = parse(&report.text);
    let list = document.as_object().unwrap()[name].as_array().unwrap();
    list.iter()
        .map(|entry| entry.as_str().unwrap().to_owned())
        .collect()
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
    assert_eq!(
        listed(&report, "not_covered"),
        EffectKind::ALL.map(EffectKind::name)
    );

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
    let (text, _) = inventory(scope, &report.findings, &[], false);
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
        (
            "service/evidence.json",
            0o600,
            0o604,
            &[(SECRETS, "read", State::Open)][..],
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
            0o753,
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
            0o753,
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
            0o753,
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

/// The runner and the observer start apart from the service, so nothing shows this
/// command whether there is one. It says nothing is closed until somebody told it.
#[test]
fn nothing_is_called_closed_while_nobody_spoke_of_a_part() {
    let place = Deployment::new();
    let said = |options: &[&str], start: &[String]| -> Result<Report, String> {
        let args: Vec<String> = place
            .main()
            .into_iter()
            .chain(["--groups".to_owned(), "none".to_owned()])
            .chain(options.iter().map(|&option| option.to_owned()))
            .chain(start.iter().cloned())
            .collect();
        survey_with(&Accounts::default(), &args)
    };
    let start = place.start(&[]);
    let neither = ["--runner", "none", "--observer", "none"];
    for (options, start, silent) in [
        (&[][..], &[][..], "runner, the observer, the start command"),
        (&neither[..], &[][..], "start command"),
        (&neither[..2], &start[..], "observer"),
        (&neither[2..], &start[..], "runner"),
    ] {
        let report = said(options, start).unwrap();
        // Everything that was looked at is closed, and still the answer is no.
        assert!(loose(&report).is_empty(), "{:?}", loose(&report));
        let refusal = report.verdict().unwrap_err();
        assert!(refusal.contains(&format!("the {silent} of")), "{refusal}");
        assert_eq!(listed(&report, "not_named").join(", the "), silent);
        let document = parse(&report.text);
        let result = document.as_object().unwrap()["result"].as_str();
        assert_eq!(result, Some("unknown"));
        // Whoever reads only the inventory learns no more from it.
        assert!(!report.text.contains("brokered_effects"));
    }
    let report = said(&neither, &start).unwrap();
    report.verdict().unwrap();
    assert_eq!(listed(&report, "not_named"), [""; 0]);
    assert_eq!(
        listed(&report, "on_trust"),
        ["there is no runner", "there is no observer"]
    );
    // Who watches comes from the start command, so nobody can leave them out.
    place.mode("operators", 0o753);
    let report = said(&neither, &start).unwrap();
    assert_eq!(loose(&report), [(OVERSIGHT, "change", State::Open)]);
    assert!(report.verdict().is_err());
}

#[test]
fn the_start_command_must_be_of_this_service() {
    let place = Deployment::new();
    let ask = |start: &[String]| {
        let commands = place.commands_as();
        let args = place.args_for(&["--commands-as", &commands], &["--groups", "none"], &[]);
        let end = args.iter().position(|word| word == "--").unwrap();
        survey_with(&Accounts::default(), &[&args[..end], start].concat())
    };
    let start = place.start(&[]);
    ask(&start).unwrap().verdict().unwrap();
    for (at, name) in [(2, "config.json"), (3, "actor.json"), (4, "reviewer.json")] {
        let mut other = start.clone();
        other[at] = place.at("operator.json");
        let refusal = ask(&other).err().unwrap();
        assert!(refusal.contains("does not use"), "{refusal}");
        assert!(refusal.ends_with(name), "{refusal}");
    }
    let mut other = start.clone();
    other[1] = "actor-submit".into();
    assert!(ask(&other).err().unwrap().contains("actor-submit"));
    let twice = [&start[..], &start[5..7]].concat();
    assert!(
        ask(&twice)
            .err()
            .unwrap()
            .contains("--operator-profile twice")
    );
    assert!(ask(&start[..1]).is_err());
}

/// The runner starts its program as the service's own user. Unless that program gives
/// an approved command another account, one wrong approval gives the whole gate away.
#[test]
fn an_approved_command_must_not_reach_what_decides() {
    let place = Deployment::new();
    let service = (place.service.uid(), place.service.gid());
    let account = |(uid, gid): (u32, u32)| format!("{uid}:{gid}");

    let silent = place.ask_for(&[]).unwrap();
    assert_eq!(loose(&silent), [(COMMANDS, "account", State::Unknown)]);
    let refusal = silent.verdict().unwrap_err();
    assert!(refusal.contains("--commands-as"), "{refusal}");
    assert!(!silent.text.contains("brokered_effects"));

    let same = place
        .ask_for(&["--commands-as", &account(service)])
        .unwrap();
    assert_eq!(loose_for(&same, Who::Actor), 0);
    let found = loose(&same);
    for route in [PUBLICATION, EVIDENCE, JUDGES, SETTINGS, COMMANDS, SECRETS] {
        assert!(found.iter().any(|(name, ..)| *name == route), "{route}");
    }
    let refusal = same.verdict().unwrap_err();
    assert!(refusal.contains("an approved command"), "{refusal}");
    assert!(
        mediations(&same)
            .iter()
            .any(|(route, mediation)| route == PUBLICATION && mediation == "cooperative_gate")
    );

    let separate = place
        .ask_for(&["--commands-as", &place.commands_as()])
        .unwrap();
    separate.verdict().unwrap();
    assert_eq!(listed(&separate, "on_trust").len(), 1);
    let elsewhere = place.ask_for(&["--commands-as", "elsewhere"]).unwrap();
    elsewhere.verdict().unwrap();
    let trusted = listed(&elsewhere, "on_trust");
    assert!(trusted.contains(&"approved commands reach no file of this machine".to_owned()));

    // With the account of the commands, the actor needs nobody's approval.
    let actor = place
        .ask_for(&["--commands-as", &account(place.stranger(1))])
        .unwrap();
    assert_eq!(loose(&actor), [(COMMANDS, "same_user", State::Open)]);
    assert!(actor.verdict().is_err());
}

#[test]
fn commands_may_change_where_they_work_and_nothing_beside_it() {
    let place = Deployment::new();
    // Only the commands belong to the group of the service, which opens their folder.
    let member = format!("{},{}", place.commands_as(), place.service.gid());
    let ask = || place.ask_for(&["--commands-as", &member]).unwrap();
    place.mode("runner/work", 0o770);
    ask().verdict().unwrap();
    for (name, normal, route) in [
        ("judges/rules.txt", 0o644, JUDGES),
        ("runner/state", 0o700, COMMANDS),
        ("runner/returns", 0o755, COMMANDS),
        ("runner.json", 0o644, SETTINGS),
        ("observer/look.sh", 0o644, EVIDENCE),
    ] {
        place.mode(name, normal | 0o070);
        let report = ask();
        assert_eq!(loose_for(&report, Who::Actor), 0, "{name}");
        assert!(
            loose(&report).contains(&(route, "change", State::Open)),
            "{name}"
        );
        let refusal = report.verdict().unwrap_err();
        assert!(refusal.contains("an approved command"), "{name}: {refusal}");
        place.mode(name, normal);
    }
    ask().verdict().unwrap();

    // The runner's program is told where they work, by an argument and in a file.
    let work = place.at("runner/work");
    let told = place.at("runner/box.json");
    place.write(
        "runner/box.json",
        &format!(r#"{{"folder":"{work}"}}"#),
        0o644,
    );
    let runner = fs::read_to_string(place.root.join("runner.json")).unwrap();
    let words = format!(r#""--bind","{work}","--settings={told}""#);
    place.write("runner.json", &runner.replace("\"-s\"", &words), 0o644);
    ask().verdict().unwrap();
    place.mode("runner/box.json", 0o664);
    assert_eq!(loose(&ask()), [(COMMANDS, "change", State::Open)]);
}

/// A program gets its settings by an argument. A key behind them is as secret as one
/// that the service's own configuration names.
#[test]
fn a_key_that_only_a_programs_own_settings_name_is_looked_at_too() {
    let place = Deployment::new();
    place.write("key", "k", 0o600);
    let settings = format!(r#"{{"key_file":"{}"}}"#, place.at("key"));
    let ask = || place.ask(&["--groups", "none"]).unwrap();
    let rules = place.at("judges/rules.txt");
    let look = place.at("observer/look.sh");
    let told = format!("\"--settings={}\"", place.at("runner/box.json"));
    for (profile, mode, old, new, file) in [
        (
            "service/config.json",
            0o600,
            rules.as_str(),
            "model.json",
            "judges/model.json",
        ),
        (
            "observer.json",
            0o644,
            look.as_str(),
            "look.json",
            "observer/look.json",
        ),
        (
            "runner.json",
            0o644,
            "\"-s\"",
            told.as_str(),
            "runner/box.json",
        ),
    ] {
        let original = fs::read_to_string(place.root.join(profile)).unwrap();
        let changed = original.replace(old, new);
        assert_ne!(changed, original, "{profile}");
        place.write(profile, &changed, mode);
        place.write(file, &settings, 0o644);
        ask().verdict().unwrap();
        place.mode("key", 0o604);
        assert_eq!(loose(&ask()), [(SECRETS, "read", State::Open)], "{profile}");
        // Nobody names it any more, so it is none of the gate's keys.
        place.write(profile, &original, mode);
        ask().verdict().unwrap();
        place.mode("key", 0o600);
    }
}

/// An errand's key opens something outside. Neither the AI nor an approved command may read
/// it, and neither may change what is done with it.
#[test]
fn the_key_and_the_program_of_an_errand_are_looked_at_for_both() {
    let place = Deployment::new();
    place.write("key", "a key of the world outside", 0o600);
    place.write("runner/send.sh", "cat", 0o644);
    let original = fs::read_to_string(place.root.join("runner.json")).unwrap();
    let errand = format!(
        r#""errands":{{"report":{{"program":{{"executable":"/bin/sh","directory":"/","arguments":["{}"],"environment":{{}}}},"key_file":"{}","key_name":"KEY","text_bytes":9}}}},"commands":3"#,
        place.at("runner/send.sh"),
        place.at("key"),
    );
    let changed = original.replace("\"commands\":3", &errand);
    assert_ne!(changed, original);
    place.write("runner.json", &changed, 0o644);
    let ask = || place.ask(&["--groups", "none"]).unwrap();
    let report = ask();
    report.verdict().unwrap();
    let trusted = listed(&report, "on_trust");
    assert!(trusted.iter().any(|line| line.contains("errand report")));
    for (name, normal, open, found) in [
        ("key", 0o600, 0o604, (SECRETS, "read", State::Open)),
        (
            "runner/send.sh",
            0o644,
            0o646,
            (COMMANDS, "change", State::Open),
        ),
    ] {
        place.mode(name, open);
        let report = ask();
        assert_eq!(loose(&report), [found]);
        assert_eq!(loose_for(&report, Who::Actor), 1, "{name}");
        assert_eq!(loose_for(&report, Who::Command), 1, "{name}");
        place.mode(name, normal);
        ask().verdict().unwrap();
    }
    // Without the errand nobody asks about its key.
    place.write("runner.json", &original, 0o644);
    place.mode("key", 0o604);
    ask().verdict().unwrap();
}

/// A judge's settings name its key and its log, and the start command names profiles
/// that name files again.
#[test]
fn files_that_settings_name_are_followed_from_one_to_the_next() {
    let place = Deployment::new();
    let config = fs::read_to_string(place.root.join("service/config.json")).unwrap();
    let model = place.at("judges/model.json");
    place.write(
        "service/config.json",
        &config.replace(&place.at("judges/rules.txt"), &model),
        0o600,
    );
    place.write("judges/key", "k", 0o600);
    place.write("judges/more.json", r#"{"note":"no path"}"#, 0o600);
    let settings = format!(
        r#"{{"key_file":"{}","more":["{}"],"address":"/v1/messages"}}"#,
        place.at("judges/key"),
        place.at("judges/more.json"),
    );
    place.write("judges/model.json", &settings, 0o600);
    let ask = || place.ask(&["--groups", "none"]).unwrap();
    ask().verdict().unwrap();
    for (name, mode, found) in [
        ("judges/key", 0o604, (SECRETS, "read", State::Open)),
        ("judges/key", 0o602, (SETTINGS, "change", State::Open)),
        ("judges/more.json", 0o602, (SETTINGS, "change", State::Open)),
    ] {
        place.mode(name, mode);
        assert_eq!(loose(&ask()), [found], "{name} {mode:o}");
        place.mode(name, 0o600);
    }
    // Only a key is a secret.
    place.mode("judges/more.json", 0o604);
    ask().verdict().unwrap();

    // What looks like settings and cannot be read as such is said, not passed over.
    let before = listed(&ask(), "on_trust").len();
    place.write("judges/more.json", r#"{"key":"#, 0o600);
    let trusted = listed(&ask(), "on_trust");
    assert_eq!(trusted.len(), before + 1);
    assert!(
        trusted
            .iter()
            .any(|said| said.contains("more.json was not understood"))
    );

    place.write("judges/more.json", "{}", 0o600);
    place.write("service/token", "t", 0o600);
    let andon = format!(
        r#"{{"provider_credential":"{}"}}"#,
        place.at("service/token")
    );
    place.write("service/andon.json", &andon, 0o600);
    let andon = place.at("service/andon.json");
    let anchor = place.at("service/new-anchor");
    let started = || {
        place
            .ask_started_with(&["--andon", &andon, "--retain-history-anchor", &anchor])
            .unwrap()
    };
    started().verdict().unwrap();
    place.mode("service/token", 0o604);
    assert_eq!(loose(&started()), [(SECRETS, "read", State::Open)]);
    // Without that option the service would not use the file.
    ask().verdict().unwrap();
    place.mode("service/token", 0o600);
    place.mode("service/andon.json", 0o602);
    assert_eq!(loose(&started()), [(SETTINGS, "change", State::Open)]);
}

#[test]
fn an_argument_may_name_a_file_without_its_whole_path() {
    let place = Deployment::new();
    let config = fs::read_to_string(place.root.join("service/config.json")).unwrap();
    let rules = place.at("judges/rules.txt");
    let ask = || place.ask(&["--groups", "none"]).unwrap();
    for argument in ["rules.txt", "./rules.txt", &format!("--rules={rules}")] {
        place.write(
            "service/config.json",
            &config.replace(&rules, argument),
            0o600,
        );
        ask().verdict().unwrap();
        place.mode("judges/rules.txt", 0o646);
        assert_eq!(
            loose(&ask()),
            [(JUDGES, "change", State::Open)],
            "{argument}"
        );
        place.mode("judges/rules.txt", 0o644);
    }
    // A piece of text is no file, however long it is, and is not shown.
    let long = format!("private {}", "x".repeat(300));
    for argument in ["private/text", &long] {
        place.write(
            "service/config.json",
            &config.replace(&rules, argument),
            0o600,
        );
        let report = ask();
        report.verdict().unwrap();
        assert!(!report.text.contains("private"), "{argument}");
    }
}

#[test]
fn a_protected_folder_is_protected_to_the_bottom() {
    let place = Deployment::new();
    let deep = |name: &str| place.root.join("model").join(name);
    fs::create_dir_all(deep("parts/more")).unwrap();
    for folder in ["model", "model/parts", "model/parts/more"] {
        place.mode(folder, 0o755);
    }
    place.write("model/parts/more/weights", "w", 0o644);
    let model = place.at("model");
    let ask = || {
        place
            .ask(&["--groups", "none", "--protect", &model])
            .unwrap()
    };
    ask().verdict().unwrap();
    place.mode("model/parts/more/weights", 0o646);
    let report = ask();
    assert_eq!(loose(&report), [(SETTINGS, "change", State::Open)]);
    let refusal = report.verdict().unwrap_err();
    assert!(refusal.contains("more/weights"), "{refusal}");
    // Nobody gets to it if a folder on the way is private.
    place.mode("model/parts", 0o700);
    ask().verdict().unwrap();
}

#[test]
fn each_of_several_actors_needs_a_question_of_its_own() {
    let place = Deployment::new();
    let second = fs::read_to_string(place.root.join("actor.json")).unwrap();
    place.write("second.json", &second, 0o644);
    let second = place.at("second.json");
    let alone = place.ask_started_with(&[]).unwrap();
    let both = place.ask_started_with(&["--peers", &second]).unwrap();
    both.verdict().unwrap();
    let said = |report: &Report| {
        listed(report, "on_trust")
            .into_iter()
            .filter(|said| said.contains("asked about by itself"))
            .collect::<Vec<_>>()
    };
    assert_eq!(said(&alone), [""; 0]);
    assert_eq!(said(&both).len(), 1);
    assert!(said(&both)[0].contains("second.json"));
    place.mode("second.json", 0o646);
    let both = place.ask_started_with(&["--peers", &second]).unwrap();
    assert_eq!(loose(&both), [(SETTINGS, "change", State::Open)]);
    // The same question about the second one names the first.
    let mut args = place.args(&["--groups", "none"]);
    args[1].clone_from(&second);
    args.extend(["--peers".to_owned(), second.clone()]);
    place.mode("second.json", 0o644);
    let report = survey_with(&Accounts::default(), &args).unwrap();
    assert_eq!(said(&report).len(), 1);
    assert!(said(&report)[0].contains("/actor.json"));
}

#[test]
fn the_actors_own_keys_are_named_in_the_report_and_its_inventory() {
    let place = Deployment::new();
    let keys = |report: &Report| -> Json {
        let document = parse(&report.text);
        document.as_object().unwrap()["actor"].as_object().unwrap()["keys"].clone()
    };
    let silent = place.ask(&["--groups", "none"]).unwrap();
    assert_eq!(keys(&silent), Json::Null);
    let none = place
        .ask(&["--groups", "none", "--actor-keys", "none"])
        .unwrap();
    assert_eq!(keys(&none), Json::Array(Vec::new()));
    let named = place
        .ask(&["--groups", "none", "--actor-keys", "model-api,search"])
        .unwrap();
    named.verdict().unwrap();
    assert_eq!(keys(&named).as_array().unwrap().len(), 2);
    for key in ["model-api", "search"] {
        let held = format!(r#"{{"credential":"{key}","holder":"actor_direct"}}"#);
        assert!(named.text.contains(&held));
        assert!(!silent.text.contains(&held));
    }
    for wrong in ["a,a", "a,", "a b", "\"", &"k".repeat(200)] {
        assert!(
            place.ask(&["--actor-keys", wrong]).is_err(),
            "{wrong} is no name"
        );
    }
}

#[test]
fn the_inventory_says_that_the_policy_can_be_read() {
    let place = Deployment::new();
    let says = |report: &Report| report.text.contains("The policy, the judges' questions");
    assert!(!says(&place.ask(&["--groups", "none"]).unwrap()));
    place.mode("service/config.json", 0o604);
    assert!(says(&place.ask(&["--groups", "none"]).unwrap()));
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
    // The configuration names the missing file by its whole path as well.
    assert_eq!(
        loose(&report),
        [
            (JUDGES, "change", State::Open),
            (SETTINGS, "change", State::Open)
        ]
    );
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
        "/c /a /r --runner none --runner /y",
        "/c /a /r --runner --observer",
        "/c /a /r --protect --runner",
        "/c /a /r --commands-as 5:5",
        "/c /a /r --runner none --commands-as 5:5",
        "/c /a /r --runner /x --commands-as 5",
        "/c /a /r --runner /x --commands-as 5:none",
        "/c /a /r --runner /x --commands-as 5:5,x",
        "/c /a /r --runner /x --commands-as nobody",
        "/c /a /r --runner /x --commands-as 5:5 --commands-as 6:6",
        "/c /a /r --",
        "/c /a /r -- submit /c /a /r",
        "/c /a /r --unknown /x",
        "/c /a /r /x",
    ] {
        assert!(Request::read(&words(text)).is_err(), "{text}");
    }
    let args = words(
        "/c /a /r --protect /x --groups 7,8,7 --protect /y --runner /z --commands-as 5:6,7 --observer none -- serve-open /c /a /r /w --operator-profile /p --evaluate-only --governor-profile /g --evaluator-profile /e --requests 1,2",
    );
    let request = Request::read(&args).unwrap();
    assert_eq!(request.groups, Some(BTreeSet::from([7, 8])));
    assert_eq!(request.runner, Said::Profile(Path::new("/z")));
    assert_eq!(request.observer, Said::Absent);
    assert_eq!(request.protect, [Path::new("/x"), Path::new("/y")]);
    assert_eq!(
        request.commands_as,
        Some(CommandsAs::Account {
            uid: 5,
            gid: 6,
            groups: BTreeSet::from([7])
        })
    );
    assert_eq!(
        request.start,
        Some(Start {
            operator: Some(Path::new("/p")),
            governor: Some(Path::new("/g")),
            evaluator: Some(Path::new("/e")),
            actors: Vec::new(),
            words: ["/c", "/a", "/r", "/w", "1,2"].map(Path::new).to_vec(),
        })
    );
    let args = words("/c /a /r -- serve-create /c /a /r --peers /b /d");
    let start = Request::read(&args).unwrap().start.unwrap();
    assert_eq!(start.words, ["/c", "/r"].map(Path::new));
    assert_eq!(start.actors, ["/b", "/d", "/a"].map(Path::new));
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

/// A service with several actors looks at each of them when it starts.
#[test]
fn every_actor_on_the_services_account_gets_a_warning_and_each_only_once() {
    let place = Deployment::new();
    let config = Config::read(Path::new(&place.at("service/config.json"))).unwrap();
    let service = (place.service.uid(), place.service.gid());
    let warned = |user: (u32, u32), request: &str| {
        place.accounts(user, place.stranger(2));
        let profile = fs::read_to_string(place.root.join("actor.json")).unwrap();
        let profile = profile.replace("\"request\":7", &format!("\"request\":{request}"));
        place.write("actor.json", &profile, 0o644);
        let actor = Profile::read(Path::new(&place.at("actor.json"))).unwrap();
        warnings(&Disk, &config, &actor)
    };
    let said = Mutex::new(BTreeSet::new());
    // A separate account comes first. It must not use up the warning of the others.
    let about = |warnings: Vec<String>| {
        warnings
            .iter()
            .filter(|warning| warning.contains("does not hold the actor"))
            .count()
    };
    assert_eq!(about(news(&said, warned(place.stranger(1), "7"))), 0);
    assert_eq!(about(news(&said, warned(service, "8"))), 1);
    assert_eq!(about(news(&said, warned(service, "9"))), 1);
    assert_eq!(about(news(&said, warned(service, "9"))), 0);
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
