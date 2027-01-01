//! Explicitly synthetic helpers and reviewer choices exercise real process/socket
//! plumbing. They are not trained-model evaluations or human-authentication tests.
#[cfg(target_os = "linux")]
#[path = "peer_tests.rs"]
pub(crate) mod peer_tests;
use super::{
    config::{self, CLOCK_DOMAIN, Config},
    console, workflow,
};
use fa_reference::Snapshot;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::{
    ReviewClientProgress, ReviewerClient, ReviewerExpectation,
};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::{
    ReviewDecision, ReviewPacket,
};
use fa_reference::action::consequence::oversight::actor::{ActorOutcome, ActorProposal, Knowledge};
use fa_reference::action::consequence::oversight::actor_wire::{
    Command, WireError, encode_command,
};
use fa_reference::action::consequence::oversight::earlier::EarlierRule;
use fa_reference::action::consequence::oversight::escalation::ReportDue;
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot, FileEvidenceSource,
};
use fa_reference::action::consequence::oversight::helper_client::{ClientPhase, HelperClient};
use fa_reference::action::consequence::oversight::helper_processes::HelperProgram;
use fa_reference::action::consequence::oversight::helper_workers::io::WorkerIoError;
use fa_reference::round::Verdict;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, Cursor, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const TEMPLATE: &[u8] = include_bytes!("../../fixtures/supervised_publication.json");
const CHILD: &str = "tests::synthetic_helper_process";
const MEMBER_ENV: &str = "FA_EXAMPLE_HELPER_MEMBER";
const THINKING_ENV: &str = "FA_EXAMPLE_HELPER_THINKS_MS";
/// A folder of prepared evidence files. The judge puts the first of them in the place of
/// `evidence.json` before it answers, so the world changes while the judges vote.
pub(crate) const CHANGES_ENV: &str = "FA_EXAMPLE_HELPER_CHANGES";
/// Set: the judge says no.
pub(crate) const REFUSES_ENV: &str = "FA_EXAMPLE_HELPER_REFUSES";
/// A judge that is shown this says no to it, and has no opinion about what it saw before.
pub(crate) const REFUSED_TEXT: &str = "this must not go out";
static NEXT: AtomicU64 = AtomicU64::new(0);
pub(crate) struct Directory(pub(crate) PathBuf);
impl Directory {
    pub(crate) fn new() -> Self {
        let path = crate::test_directory::create(format!(
            "fa-run-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        Self(path)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.0) {
            eprintln!("example cleanup: {e:?}");
        }
    }
}
pub(crate) fn configured(root: &Directory) -> Config {
    let mut c = Config::decode(TEMPLATE).unwrap();
    c.store = root.0.join("store");
    c.source = FileEvidenceSource::new(
        root.0.join("evidence.json"),
        51,
        c.profile.delivery.scope,
        1048576,
    )
    .unwrap();
    c.timing.poll_ms = 1;
    c.timing.runtime_ms = 15000;
    c.timing.cleanup_ms = 2000;
    c.programs = ["alpha", "beta"]
        .into_iter()
        .map(|name| {
            let program = HelperProgram::new(
                std::env::current_exe().unwrap(),
                root.0.clone(),
                vec!["--exact".into(), CHILD.into(), "--nocapture".into()],
                BTreeMap::from([(OsString::from(MEMBER_ENV), OsString::from(name))]),
            )
            .unwrap();
            (name.to_owned(), program)
        })
        .collect();
    c
}
pub(crate) fn evidence(root: &Directory, scope: fa_reference::action::Scope) {
    evidence_that_says(root, scope, 1, b"ok");
}
/// The policy of the fixture lets something through only while the evidence says `ok`.
pub(crate) fn evidence_that_says(
    root: &Directory,
    scope: fa_reference::action::Scope,
    generation: u64,
    value: &[u8],
) {
    let data = EvidenceSnapshot::new(
        EvidenceIdentity {
            source: 51,
            generation,
            scope,
        },
        Snapshot {
            semantic_epoch: 1,
            complete: true,
            values: BTreeMap::from([(7, value.to_vec())]),
        },
        ["alpha", "beta"]
            .into_iter()
            .map(|m| {
                (
                    m.to_owned(),
                    format!("review this fixture: {m}").into_bytes(),
                )
            })
            .collect(),
    )
    .unwrap();
    std::fs::write(root.0.join("evidence.json"), data.encode()).unwrap();
}
pub(crate) fn proposal(config: &Config, id: u64, payload: &[u8]) -> Vec<u8> {
    encode_command(&Command::Submit {
        request: id,
        proposal: ActorProposal {
            target: config.profile.delivery.target,
            payload: payload.to_vec(),
            units: payload.len() as u64,
            deadline: ElapsedTick(100000),
            expected_policy_epoch: 0,
        },
    })
    .unwrap()
}

#[test]
fn synthetic_helper_process() {
    let Ok(member) = std::env::var(MEMBER_ENV) else {
        return;
    };
    let profile = Config::decode(TEMPLATE).unwrap().profile;
    // The fixture independently provisions its expected recovery epoch. Never
    // learn this requirement from the untrusted helper request being checked.
    let policy_epoch = match std::env::var("FA_EXAMPLE_HELPER_POLICY_EPOCH") {
        Ok(value) => value.parse::<u64>().expect("explicit helper policy epoch"),
        Err(std::env::VarError::NotPresent) => 0,
        Err(error) => panic!("invalid helper policy epoch: {error}"),
    };
    let expected = profile.committee.members()[&member].profile_at(policy_epoch);
    let mut client = HelperClient::from_process_stdin(expected).unwrap();
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(30));
        match client.step() {
            Ok(_) => {}
            // The gate stopped or went on without this judge, and nobody waits for it any more.
            Err(WorkerIoError::Io(
                io::ErrorKind::UnexpectedEof
                | io::ErrorKind::BrokenPipe
                | io::ErrorKind::ConnectionReset,
            )) => return,
            Err(error) => panic!("{error:?}"),
        }
        if client.phase() == ClientPhase::NeedsInference {
            let input = client.input().unwrap();
            assert_eq!(input.member(), member);
            let own = format!("review this fixture: {member}");
            assert!(
                input
                    .actual_input()
                    .submitted_bytes()
                    .windows(own.len())
                    .any(|p| p == own.as_bytes())
            );
            if let Ok(milliseconds) = std::env::var(THINKING_ENV) {
                std::thread::sleep(Duration::from_millis(milliseconds.parse().unwrap()));
            }
            if let Ok(folder) = std::env::var(CHANGES_ENV) {
                change_the_world(std::path::Path::new(&folder));
            }
            let shown = input.actual_input().submitted_bytes();
            let refused = shown
                .windows(REFUSED_TEXT.len())
                .any(|part| part == REFUSED_TEXT.as_bytes());
            let verdict = if refused || std::env::var_os(REFUSES_ENV).is_some() {
                Verdict::Hold
            } else {
                Verdict::Allow
            };
            client
                .respond(verdict, format!("the test salt of {member}").as_bytes())
                .unwrap();
        }
        if client.phase() == ClientPhase::ReplySent {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Run one test of this program again in a process of its own, and return what the services
/// in it wrote for the operator.
#[cfg(target_os = "linux")]
pub(crate) fn screen_of(module: &str, test: &str) -> String {
    let (_, module) = module.split_once("::").unwrap();
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("{module}::{test}"), "--nocapture"])
        .output()
        .unwrap();
    let results = String::from_utf8_lossy(&output.stdout);
    let screen = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{results}{screen}");
    assert!(results.contains("1 passed"), "{results}");
    screen
}

/// The first prepared file takes the place of the evidence. No file left: no change.
pub(crate) fn change_the_world(folder: &std::path::Path) {
    let next = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .min();
    if let Some(next) = next {
        std::fs::rename(next, folder.with_file_name("evidence.json")).unwrap();
    }
}
pub(crate) fn reviewer(
    path: PathBuf,
    expected: ReviewerExpectation,
    decision: ReviewDecision,
) -> std::thread::JoinHandle<ReviewPacket> {
    std::thread::spawn(move || {
        let start = Instant::now();
        let stream = loop {
            match UnixStream::connect(&path) {
                Ok(stream) => break stream,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) =>
                {
                    assert!(
                        start.elapsed() < Duration::from_secs(10),
                        "no reviewer offer: {e:?}"
                    );
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => panic!("reviewer connection: {e:?}"),
            }
        };
        let mut client = ReviewerClient::from_unix(stream, expected).unwrap();
        let mut seen = None;
        loop {
            assert!(start.elapsed() < Duration::from_secs(12));
            match client.step().unwrap() {
                ReviewClientProgress::NeedsDecision => {
                    let packet = client.packet().unwrap().clone();
                    let verb = match decision {
                        ReviewDecision::Approve => "APPROVE",
                        ReviewDecision::Reject => "REJECT",
                        ReviewDecision::Revoke => "REVOKE",
                    };
                    let nonce: String = packet
                        .binding()
                        .session
                        .iter()
                        .map(|b| format!("{b:02x}"))
                        .collect();
                    let choice = format!("{verb} {} {nonce}\n", packet.binding().request);
                    let mut display = Vec::new();
                    let chosen =
                        console::decide(&packet, &mut Cursor::new(choice), &mut display).unwrap();
                    assert!(display.iter().all(|b| b.is_ascii()));
                    assert!(!display.contains(&0x1b));
                    client.respond(chosen).unwrap();
                    seen = Some(packet);
                }
                ReviewClientProgress::Complete => return seen.unwrap(),
                _ => std::thread::sleep(Duration::from_millis(1)),
            }
        }
    })
}
pub(crate) fn expected(c: &Config) -> ReviewerExpectation {
    ReviewerExpectation {
        reviewer: c.profile.human.reviewer_id,
        scope: c.profile.delivery.scope,
        clock_domain: CLOCK_DOMAIN,
    }
}

#[test]
fn original_request_runs_process_helpers_independent_review_and_one_publication() {
    let root = Directory::new();
    let config = configured(&root);
    evidence(&root, config.profile.delivery.scope);
    let payload = b"publication\n\x1b[31muntrusted text\xff";
    let document = proposal(&config, 1, payload);
    let human = reviewer(config.socket(1), expected(&config), ReviewDecision::Approve);
    let result = workflow::run(config, &document, false, || ElapsedTick(1000)).unwrap();
    let packet = human.join().unwrap();
    assert!(result.failure.is_none(), "{:?}", result.failure);
    assert_eq!(result.cleanup_pending, 0);
    assert!(matches!(
        result.response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    ));
    assert_eq!(packet.action().spec().payload, payload);
    assert_eq!(packet.views().len(), 2);
    let config = configured(&root);
    let disk = FileOversight::read_publication(&config.store, &config.profile).unwrap();
    assert_eq!(disk.executions, 1);
    assert_eq!(disk.payload, payload);
    assert_eq!(disk.control.ledger.charged, payload.len() as u64);
    assert_eq!(disk.control.ledger.reserved, 0);
}

/// The other tests pass a clock that stands still. A real one moves on every
/// millisecond, and a judge that is worth asking needs seconds or minutes.
#[test]
fn judges_that_take_seconds_on_a_real_clock_do_not_fill_the_journal() {
    let root = Directory::new();
    let mut config = configured(&root);
    evidence(&root, config.profile.delivery.scope);
    config.timing.commit_ms = 8_000;
    config.timing.reveal_ms = 12_000;
    for (name, program) in &mut config.programs {
        *program = HelperProgram::new(
            std::env::current_exe().unwrap(),
            root.0.clone(),
            vec!["--exact".into(), CHILD.into(), "--nocapture".into()],
            BTreeMap::from([
                (OsString::from(MEMBER_ENV), OsString::from(name)),
                (OsString::from(THINKING_ENV), OsString::from("3000")),
            ]),
        )
        .unwrap();
    }
    let payload = b"slowly judged";
    let document = encode_command(&Command::Submit {
        request: 1,
        proposal: ActorProposal {
            target: config.profile.delivery.target,
            payload: payload.to_vec(),
            units: payload.len() as u64,
            deadline: ElapsedTick(workflow::clock().0 + 100_000),
            expected_policy_epoch: 0,
        },
    })
    .unwrap();
    let human = reviewer(config.socket(1), expected(&config), ReviewDecision::Approve);
    let started = Instant::now();
    let mut last = ElapsedTick(0);
    let mut distinct = 0_u64;
    let result = workflow::run(config, &document, false, || {
        // The wall clock may be set back while a test runs; the service would
        // refuse that, which is not the subject here.
        let now = workflow::clock().max(last);
        distinct += u64::from(now != last);
        last = now;
        now
    })
    .unwrap();
    let took = started.elapsed();
    human.join().unwrap();
    let config = configured(&root);
    let disk = FileOversight::read_publication(&config.store, &config.profile).unwrap();
    eprintln!(
        "{took:?}, {distinct} different readings of the clock, {} journal events",
        disk.revision
    );
    assert!(result.failure.is_none(), "{:?}", result.failure);
    assert_eq!(disk.executions, 1);
    assert_eq!(disk.payload, payload);
    assert!(took >= Duration::from_secs(3));
    assert!(
        distinct > 500,
        "only {distinct} different readings, so this run shows nothing"
    );
    assert!(disk.revision < 150, "{} journal events", disk.revision);
}

#[test]
fn explicit_rejection_preserves_original_nonexecution_instead_of_default_consent() {
    let root = Directory::new();
    let config = configured(&root);
    evidence(&root, config.profile.delivery.scope);
    let document = proposal(&config, 1, b"declined");
    let human = reviewer(config.socket(1), expected(&config), ReviewDecision::Reject);
    let result = workflow::run(config, &document, false, || ElapsedTick(1000)).unwrap();
    human.join().unwrap();
    assert!(result.failure.is_none());
    assert_eq!(result.cleanup_pending, 0);
    assert!(matches!(
        result.response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        })
    ));
    let config = configured(&root);
    let disk = FileOversight::read_publication(&config.store, &config.profile).unwrap();
    assert_eq!(disk.executions, 0);
    assert_eq!(disk.payload, b"initial");
    assert_eq!(disk.control.ledger.available, config.profile.delivery.total);
}

/// The operator's rule wants value 7 to be "ok". The request, the judges and the person
/// are the same in both runs. Only the world is not.
#[test]
fn what_the_observer_sees_decides_whether_a_request_goes_out() {
    for (state, goes_out) in [("ok", true), ("on fire", false)] {
        let root = Directory::new();
        let mut config = configured(&root);
        config.source = FileEvidenceSource::new(
            root.0.join("evidence/delivery.bin"),
            51,
            config.profile.delivery.scope,
            1048576,
        )
        .unwrap()
        .with_max_silence(Duration::from_secs(120))
        .unwrap();
        let world = format!(
            r#"{{"schema":"fa.observation/1","complete":true,"values":{{"7":"{state}"}},"contexts":{{"alpha":"review this fixture: alpha","beta":"review this fixture: beta"}}}}"#
        );
        std::fs::write(root.0.join("world"), world).unwrap();
        let observer = format!(
            r#"{{"schema":"fa.observer/1","program":{{"executable":"/bin/cat","directory":"{}","arguments":["world"],"environment":{{}}}},"semantic_epoch":1,"minimum_generation":1,"every_ms":20000,"program_ms":20000,"output_bytes":4096,"lifetime_ms":20000}}"#,
            root.0.display()
        );
        let mut said = Vec::new();
        crate::observe::run(&config, observer.as_bytes(), &mut said).unwrap();
        assert_eq!(said, b"version 1\nfinished\n");

        let document = proposal(&config, 1, b"hello");
        let human = goes_out
            .then(|| reviewer(config.socket(1), expected(&config), ReviewDecision::Approve));
        let result = workflow::run(config, &document, false, || ElapsedTick(1000)).unwrap();
        let shown = human.map(|human| human.join().unwrap());
        assert_eq!(result.failure, None);
        let Ok(Knowledge::Known { value, .. }) = result.response.result else {
            panic!("{state}: {:?}", result.response);
        };
        let config = configured(&root);
        let disk = FileOversight::read_publication(&config.store, &config.profile).unwrap();
        if goes_out {
            assert_eq!(value, ActorOutcome::Executed);
            assert_eq!(disk.payload, b"hello");
            assert!(shown.is_some());
        } else {
            assert_eq!(value, ActorOutcome::Denied);
            assert_eq!(disk.payload, b"initial");
        }
        assert_eq!(disk.executions, u64::from(goes_out));
    }
}

#[test]
fn exact_resume_needs_no_source_or_helpers_and_changed_request_cannot_republish() {
    let root = Directory::new();
    let config = configured(&root);
    evidence(&root, config.profile.delivery.scope);
    let document = proposal(&config, 1, b"once");
    let human = reviewer(config.socket(1), expected(&config), ReviewDecision::Approve);
    let result = workflow::run(config, &document, false, || ElapsedTick(1000)).unwrap();
    human.join().unwrap();
    assert!(result.failure.is_none());
    std::fs::remove_file(root.0.join("evidence.json")).unwrap();
    let mut config = configured(&root);
    config.programs.clear();
    let resumed = workflow::run(config, &document, true, || ElapsedTick(1001)).unwrap();
    assert!(resumed.failure.is_none());
    assert_eq!(resumed.cleanup_pending, 0);
    assert!(matches!(
        resumed.response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    ));
    let config = configured(&root);
    let changed = proposal(&config, 1, b"different");
    let refused = workflow::run(config, &changed, true, || ElapsedTick(1002)).unwrap();
    assert_eq!(refused.response.result, Err(WireError::IdempotencyConflict));
    let config = configured(&root);
    let disk = FileOversight::read_publication(&config.store, &config.profile).unwrap();
    assert_eq!(disk.executions, 1);
    assert_eq!(disk.payload, b"once");
}

#[test]
fn only_a_command_that_can_put_the_actor_back_accepts_a_configuration_that_asks_for_it() {
    let plain = String::from_utf8(TEMPLATE.to_vec()).unwrap();
    let functional = plain.replace(
        "\"grade\": \"audit_only\"",
        "\"grade\": \"functional_restart\"",
    );
    assert_ne!(plain, functional);
    let asks = |text: &str| text.replacen('{', "{\"rewind\": {\"commands_back\": 2},", 1);
    // Whether an ordinary command takes it, and what the others read from it.
    let read = |text: &str| {
        let able = Config::decode_rewinding(text.as_bytes());
        (
            Config::decode(text.as_bytes()).is_ok(),
            able.ok().map(|config| config.rewind),
        )
    };
    assert_eq!(read(&plain), (true, Some(None)));
    assert_eq!(read(&asks(&functional)), (false, Some(Some(2))));
    // Asking for it and declaring that the actor can be restarted go together.
    assert_eq!(read(&functional), (false, None));
    assert_eq!(read(&asks(&plain)), (false, None));
    assert_eq!(
        read(&asks(&functional).replace("commands_back", "back")),
        (false, None)
    );
    let refusal = Config::decode(asks(&functional).as_bytes()).err().unwrap();
    assert!(refusal.contains("cannot put the actor back"), "{refusal}");

    // How often it also happens without a cause.
    let odds = |number: &str| {
        let more = format!("\"commands_back\": 2, \"without_cause\": {number}");
        let text = asks(&functional).replace("\"commands_back\": 2", &more);
        Config::decode_rewinding(text.as_bytes()).map(|config| config.rewind_without_cause)
    };
    let without = Config::decode_rewinding(asks(&functional).as_bytes()).unwrap();
    assert_eq!(without.rewind_without_cause, None);
    assert_eq!(odds("2"), Ok(Some(2)));
    assert_eq!(odds("6"), Ok(Some(6)));
    for never_done in ["0", "1"] {
        let refusal = odds(never_done).unwrap_err();
        assert!(refusal.contains("at least 2"), "{refusal}");
    }
    assert!(odds("\"6\"").is_err() && odds("null").is_err());

    // How soon a second refusal puts it back twice as far.
    let within = |number: &str| {
        let more = format!("\"commands_back\": 2, \"twice_as_far_within\": {number}");
        let text = asks(&functional).replace("\"commands_back\": 2", &more);
        Config::decode_rewinding(text.as_bytes()).map(|config| config.rewind_twice_within)
    };
    assert_eq!(without.rewind_twice_within, None);
    assert_eq!(within("1"), Ok(Some(1)));
    assert_eq!(within("3"), Ok(Some(3)));
    assert!(within("0").unwrap_err().contains("at least 1"));
    assert!(within("null").is_err());
}

#[test]
fn only_a_command_that_knows_what_the_judges_remember_accepts_such_a_configuration() {
    let plain = String::from_utf8(TEMPLATE.to_vec()).unwrap();
    let asks = |rule: &str| plain.replacen('{', &format!("{{\"judges_remember\": {rule},"), 1);
    let able = |text: &str| Config::decode_rewinding(text.as_bytes());
    let config = able(&plain).unwrap();
    assert_eq!(config.judges_remember, None);
    assert_eq!(config.judges().memory, None);
    for (rule, expected) in [
        ("\"flagged\"", EarlierRule::Flagged),
        ("\"all\"", EarlierRule::All),
        ("\"whole\"", EarlierRule::Whole),
    ] {
        let config = able(&asks(rule)).unwrap();
        assert_eq!(config.judges_remember, Some(expected));
        // A guarded command demands the same rule of the store.
        assert_eq!(config.judges().memory, Some(expected));
        let refusal = Config::decode(asks(rule).as_bytes()).err().unwrap();
        assert!(refusal.contains("judges_remember"), "{refusal}");
    }
    for unknown in ["\"everything\"", "\"\"", "true", "null", "1"] {
        assert!(able(&asks(unknown)).is_err(), "{unknown}");
    }
}

#[test]
fn only_a_command_with_an_operator_or_a_reader_knows_reports_by_judges() {
    let plain = String::from_utf8(TEMPLATE.to_vec()).unwrap();
    let asks = |when: &str| plain.replacen('{', &format!("{{\"judges_report\": {when},"), 1);
    let able = |text: &str| Config::decode_operated(text.as_bytes());
    assert_eq!(able(&plain).unwrap().judges_report, None);
    let text = asks("\"after_objection\"");
    for config in [able(&text), Config::decode_rewinding(text.as_bytes())] {
        let config = config.unwrap();
        let rules = config.judges_report.clone().unwrap();
        assert_eq!(rules.due(), ReportDue::AfterObjection);
        let judges = config.profile.committee.members().keys();
        assert!(rules.reporters().keys().eq(judges));
        // A guarded command demands the same rules of the store.
        assert_eq!(config.judges().reports, Some(rules));
    }
    let refusal = Config::decode(text.as_bytes()).err().unwrap();
    assert!(refusal.contains("judges_report"), "{refusal}");
    for unknown in ["\"every_review\"", "\"\"", "true", "null", "1"] {
        assert!(able(&asks(unknown)).is_err(), "{unknown}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn only_a_learned_command_accepts_a_limit_on_the_evidence_that_judges_may_ask_for() {
    let plain = String::from_utf8(TEMPLATE.to_vec()).unwrap();
    let asks =
        |limits: &str| plain.replacen('{', &format!("{{\"refinement_limits\": {{{limits}}},"), 1);
    let read = |text: &str| Config::decode_learned_recovery(text.as_bytes());
    assert_eq!(read(&plain).unwrap().judges().refinements, None);
    let whole = r#""refinements": 256, "residual_bytes": 4194304, "committee_bytes": 4194304"#;
    let limits = read(&asks(whole)).unwrap().judges().refinements.unwrap();
    assert_eq!(
        (
            limits.refinements,
            limits.residual_bytes,
            limits.committee_bytes
        ),
        (256, 4_194_304, 4_194_304)
    );
    for refusal in [
        Config::decode(asks(whole).as_bytes()),
        Config::decode_rewinding(asks(whole).as_bytes()),
    ] {
        let refusal = refusal.err().unwrap();
        assert!(refusal.contains("refinement_limits"), "{refusal}");
    }
    for wrong in [
        whole.replace("256", "257"),
        whole.replace("256", "0"),
        whole.replacen("4194304", "4194305", 1),
        whole.replace(
            "\"committee_bytes\": 4194304",
            "\"committee_bytes\": 4194305",
        ),
        whole.replace(", \"committee_bytes\": 4194304", ""),
        format!("{whole}, \"rounds\": 1"),
    ] {
        assert_ne!(wrong, whole);
        assert!(read(&asks(&wrong)).is_err(), "{wrong}");
    }
}

#[test]
fn malformed_configuration_and_request_are_rejected_before_store_creation() {
    let template = std::str::from_utf8(TEMPLATE).unwrap();
    for invalid in [
        template.replacen("\"version\": 1", "\"version\": 2", 1),
        template.replacen(
            "\"clock\": \"unix_milliseconds\"",
            "\"clock\": \"process_instant\"",
            1,
        ),
        template.replacen("\"op\": \"all\"", "\"op\": \"allow_anything\"", 1),
        template.replacen(
            "\"grade\": \"audit_only\"",
            "\"grade\": \"exact_restart\"",
            1,
        ),
        template.replacen("\"version\": 1", "\"version\": 1, \"surprise\": 7", 1),
    ] {
        assert!(Config::decode(invalid.as_bytes()).is_err());
    }
    let root = Directory::new();
    let config = configured(&root);
    let store = config.store.clone();
    assert!(workflow::run(config, b"{}", false, || ElapsedTick(1000)).is_err());
    assert!(!store.exists());
    assert!(config::hex("ff00").is_ok());
    assert!(config::hex("FF00").is_err());
    assert!(config::hex("f").is_err());
}

#[test]
fn display_failure_and_blank_or_wrong_offer_decision_never_default_to_approve() {
    let root = Directory::new();
    let config = configured(&root);
    evidence(&root, config.profile.delivery.scope);
    let document = proposal(&config, 1, b"terminal safety");
    let human = reviewer(config.socket(1), expected(&config), ReviewDecision::Reject);
    workflow::run(config, &document, false, || ElapsedTick(1000)).unwrap();
    let packet = human.join().unwrap();
    for input in [b"\n".as_slice(), b"yes\n", b"APPROVE 999\n", b""] {
        assert!(console::decide(&packet, &mut Cursor::new(input), &mut Vec::new()).is_err());
    }
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    let mut input = Cursor::new(b"APPROVE should not be read\n");
    assert!(console::decide(&packet, &mut input, &mut Broken).is_err());
    assert_eq!(input.position(), 0);
    let mut out = Vec::new();
    console::escaped(&mut out, &[0, 0x1b, b'\n', 0xff, b'\\']).unwrap();
    assert_eq!(out, b"\\x00\\x1b\\n\\xff\\\\");
}
