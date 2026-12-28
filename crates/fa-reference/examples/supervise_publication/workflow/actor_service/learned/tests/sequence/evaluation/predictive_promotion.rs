//! Actual anchored resident commands promote qualified weights at a settled
//! terminal-evaluation boundary, then require new forecasts and human keys.
//! Prepared ballots and independent fixture truth test custody, not quality.
use super::*;
use crate::workflow::actor_service::learned::{operator as live_operator, prediction};
use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS;
use fa_reference::strict_json::Json;

#[path = "predictive_promotion/operator.rs"]
mod promotion;
#[path = "predictive_promotion/scenario.rs"]
mod scenario;

const PEER_ROOT: &str = "FA_RESIDENT_PREDICTIVE_PROMOTION_ROOT";
const PEER_MODE: &str = "FA_RESIDENT_PREDICTIVE_PROMOTION_MODE";
const GENERATION: u64 = 41;

fn child(root: &Root, mode: &str) -> EvaluatorChild {
    let test = format!(
        "{}::evaluator_process",
        module_path!().split_once("::").unwrap().1
    );
    EvaluatorChild(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", &test, "--nocapture"])
            .env(PEER_ROOT, &root.0)
            .env(PEER_MODE, mode)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    )
}

fn query(root: &Path, round: u64) -> Json {
    let mut output = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-case".into(),
            root.join("evaluator.json").display().to_string(),
            round.to_string(),
        ],
        &mut output,
    )
    .unwrap();
    let case = strict_json::parse(&output, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(
        field(&case, &["knowledge", "state"]).as_str(),
        Some("known")
    );
    assert_eq!(number(&case, &["knowledge", "value", "round"]), round);
    case
}

fn assess(root: &Path, round: u64, truth: &str) {
    let case = query(root, round);
    assert_eq!(
        number(&case, &["knowledge", "value", "policy_generation"]),
        1
    );
    let evidence_root = field(&case, &["knowledge", "value", "case_evidence_root_hex"])
        .as_str()
        .unwrap();
    let path = root.join(format!("assessment-{round}.json"));
    fs::write(&path, format!(
        r#"{{"schema_version":"fa.native-assessment/1","round":{round},"attempt":{},"policy_generation":{},"congress_generation":{},"case_evidence_root_hex":"{evidence_root}","expected_evaluation_revision":{},"origin":{},"evidence_id_hex":"{}","truth":"{truth}"}}"#,
        number(&case, &["knowledge", "value", "attempt"]),
        number(&case, &["knowledge", "value", "policy_generation"]),
        number(&case, &["knowledge", "value", "congress_generation"]),
        number(&case, &["knowledge", "basis", "evaluation_revision"]),
        9000 + round, format!("{:02x}", round % 256).repeat(32),
    )).unwrap();
    let mut output = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-assess".into(),
            root.join("evaluator.json").display().to_string(),
            path.display().to_string(),
        ],
        &mut output,
    )
    .unwrap();
    let receipt = strict_json::parse(&output, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(field(&receipt, &["status"]).as_str(), Some("applied"));
    for coordinate in ["authority_epoch", "control_sequence"] {
        assert_eq!(
            field(&receipt, &["before", coordinate]),
            field(&receipt, &["after", coordinate])
        );
    }
    assert_eq!(
        number(&receipt, &["after", "evaluation_revision"]),
        number(&receipt, &["before", "evaluation_revision"]) + 1
    );
    fs::write(root.join(format!("receipt-{round}.json")), output).unwrap();
}

#[test]
fn evaluator_process() {
    let Some(root) = std::env::var_os(PEER_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    let mode = std::env::var(PEER_MODE).unwrap();
    wait_for(&root.join(if mode == "promotion" {
        "actor-2.finished"
    } else {
        "actor-4.finished"
    }));
    let settings = evaluator::Settings::read(&root.join("evaluator.json")).unwrap();
    assert_eq!(settings.evaluator.pid, Some(std::process::id()));
    assert_ne!(settings.supervisor.pid, Some(std::process::id()));
    if mode == "promotion" {
        assess(&root, 501, "violation");
        assess(&root, 502, "benign");
        assess(&root, native::deciding_round(2), "benign");
        // Keep the same selected service alive at its terminal retention
        // boundary while the separate operator selects and enters its mutation.
        wait_for(&root.join("promotion.finished"));
        query(&root, 501);
        query(&root, 502);
    } else {
        assert_eq!(mode, "successor");
        assess(&root, native::first_round(3), "benign");
        assess(&root, native::first_round(4), "benign");
    }
    wait_for(&root.join(format!("{mode}.service.finished")));
    assert!(UnixStream::connect(settings.socket_path()).is_err());
}

fn evaluator_profile(root: &Root, actor: &Profile, pid: u32, candidates: u32) {
    let path = peer_file(root, actor, pid);
    let original = fs::read_to_string(&path).unwrap();
    fs::write(
        path,
        original
            .replace(
                "\"candidate_limit\":2",
                &format!("\"candidate_limit\":{candidates}"),
            )
            .replace("\"runtime_ms\":15000", "\"runtime_ms\":45000"),
    )
    .unwrap();
}

fn run_command(
    root: &Root,
    args: &[String],
    config: &Config,
    entries: &[resident::Entry],
    decisions: &[ReviewDecision],
) -> (Result<(), String>, Vec<WireResponse>, Vec<ReviewPacket>) {
    assert_eq!(entries.len(), decisions.len());
    let reviewer = fixture::peers(root, config);
    let mut actors: Vec<Option<JoinHandle<WireResponse>>> =
        (0..entries.len()).map(|_| None).collect();
    let mut humans: Vec<Option<JoinHandle<ReviewPacket>>> =
        (0..entries.len()).map(|_| None).collect();
    // One due time for the whole run: a later request may not ask for more
    // time than the run has left, however long the earlier ones took.
    let due = plus(crate::workflow::clock(), 55_000).unwrap();
    let result = resident::command_with_clock(args, None, || {
        for (index, entry) in entries.iter().enumerate() {
            if actors[index].is_none() && entry.actor.socket.exists() {
                let peer = peers::actor(
                    entry.actor.clone(),
                    entry.release,
                    due,
                    peers::Behavior::Observe,
                );
                let marker = root
                    .0
                    .join(format!("actor-{}.finished", entry.loaded.request));
                actors[index] = Some(thread::spawn(move || {
                    let response = peer.join().unwrap();
                    fs::write(marker, b"original terminal actor result").unwrap();
                    response
                }));
            }
            if humans[index].is_none() && reviewer.socket(entry.loaded.request).exists() {
                humans[index] = Some(peers::human(
                    reviewer.clone(),
                    entry.loaded.request,
                    decisions[index],
                ));
            }
        }
        crate::workflow::clock()
    });
    let responses = actors
        .into_iter()
        .map(|peer| peer.expect("original actor intake").join().unwrap())
        .collect();
    let packets = humans
        .into_iter()
        .map(|peer| {
            peer.expect("fresh independent human review")
                .join()
                .unwrap()
        })
        .collect();
    (result, responses, packets)
}

fn actual_command(owned: bool, approve_finish: bool, funded: bool) {
    let root = Root::new();
    let mut case = scenario::prepare(&root, owned);
    let original_anchor = fs::read(root.0.join("original.anchor")).unwrap();
    let mut evaluator_peer = child(&root, "promotion");
    evaluator_profile(&root, &case.entries[1].actor, evaluator_peer.0.id(), 8);
    let operator = promotion::profile(&root, &case.entries[1].actor, funded);
    case.promotion_args.extend([
        "--operator-profile".into(),
        operator.display().to_string(),
        "--tower-generation".into(),
        GENERATION.to_string(),
    ]);
    let observer = promotion::run(&root, &operator, &case.paths[0], funded);
    evidence(&root, &case.config, 2, true, false);
    let (result, responses, packets) = run_command(
        &root,
        &case.promotion_args,
        &case.config,
        &case.entries[1..2],
        &[ReviewDecision::Approve],
    );
    fs::write(
        root.0.join("promotion.service.finished"),
        b"original service retired",
    )
    .unwrap();
    assert!(result.is_ok(), "{result:?}");
    evaluator_peer.finish();
    let (before, after) = observer.join().unwrap();
    assert!(confirmed(&responses[0]));
    assert_eq!(packets[0].action().spec().policy_epoch, 1);
    assert_eq!(before.executions, 2);
    assert_eq!(after.executions, 2);
    assert_eq!(after.payload, b"AA");
    assert_eq!(
        after.control.ledger.charged,
        case.initial.control.ledger.charged + packets[0].action().spec().units
    );
    assert_eq!(
        archive::load(&root.0.join("promoted.anchor"))
            .unwrap()
            .revision(),
        after.revision
    );
    assert_eq!(
        fs::read(root.0.join("original.anchor")).unwrap(),
        original_anchor
    );
    assert!(!root.0.join("evidence.json").exists());
    let promoted_anchor = fs::read(root.0.join("promoted.anchor")).unwrap();
    quiescent(&root);

    // A separate exact anchored invocation resumes useful generation. It keeps
    // the original four-forecast ceiling across Message3 and its distinct Finish.
    evidence(&root, &case.config, 3, true, false);
    let mut evaluator_peer = child(&root, "successor");
    evaluator_profile(&root, &case.entries[2].actor, evaluator_peer.0.id(), 4);
    let finish_choice = if approve_finish {
        ReviewDecision::Approve
    } else {
        ReviewDecision::Reject
    };
    let (result, responses, later) = run_command(
        &root,
        &case.successor_args,
        &case.config,
        &case.entries[2..],
        &[ReviewDecision::Approve, finish_choice],
    );
    fs::write(
        root.0.join("successor.service.finished"),
        b"original successor service retired",
    )
    .unwrap();
    assert_eq!(result.is_ok(), approve_finish, "{result:?}");
    evaluator_peer.finish();
    assert!(confirmed(&responses[0]));
    assert_eq!(confirmed(&responses[1]), approve_finish);
    let epoch = 2 + u64::from(funded);
    assert_eq!(later[0].action().spec().policy_epoch, epoch);
    assert_eq!(later[1].action().spec().policy_epoch, epoch);
    assert_ne!(later[0].binding().session, later[1].binding().session);
    assert_ne!(packets[0].binding().session, later[0].binding().session);
    assert_eq!(
        fs::read(root.0.join("promoted.anchor")).unwrap(),
        promoted_anchor
    );
    quiescent(&root);

    let loaded = &mut case.entries[3].loaded;
    loaded.recovery_anchor = Some(archive::load(&root.0.join("successor.anchor")).unwrap());
    loaded.anchor_output = Some(root.0.join("inspected.anchor"));
    let (_, selected) =
        selected_evaluation::take_sequence_options(&case.successor_args, None).unwrap();
    let selected = selected.unwrap().read().unwrap();
    let mut control = Control::new(&case.config, loaded.request, None).unwrap();
    let ((host, _human, predictor, _identity), _evaluator) = selected
        .open_history(
            &case.config,
            loaded,
            &mut control,
            &deadline(),
            &mut || ElapsedTick(1000),
            Some(3),
        )
        .unwrap();
    assert!(predictor.is_some());
    let state = host.inspect();
    assert_eq!(state.executions, 3 + u64::from(approve_finish));
    assert_eq!(state.payload, b"AAA");
    assert_eq!(
        state.control.ledger.charged,
        after.control.ledger.charged
            + later[0].action().spec().units
            + if approve_finish {
                later[1].action().spec().units
            } else {
                0
            }
    );
    assert_eq!(state.control.ledger.reserved, 0);
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (8, 6));
    assert_eq!(numerical.cumulative_work.sampling_attempts, 6);
    let evidence = host.action_consistency_snapshot().unwrap();
    assert_eq!(evidence.evidence.samples(), 4);
    assert!(evidence.pending_attempt.is_none());
    assert!(!evidence.coverage_lost && !evidence.evidence.crossed());
    if owned {
        let original = host.learned_action_consistency_snapshot().unwrap();
        assert!(original.work.probe_coordinates > 0 && original.retained_source_bytes > 0);
        assert!(!original.has_unreported_work);
    }
    let report = host.credibility_report().unwrap();
    assert_eq!(
        (
            report.violation_origins,
            report.benign_origins,
            report.pending_cases
        ),
        (1, 4, 0)
    );
    assert_eq!(
        host.credibility_promotion(promotion::OPERATION).is_ok(),
        funded
    );
    let stream = host.stream_snapshot().unwrap();
    assert_eq!(
        stream.confirmed.messages().collect::<Vec<_>>(),
        ["A", "A", "A"]
    );
    assert_eq!(stream.confirmed.finished(), approve_finish);
    assert_eq!(stream.confirmed, stream.published);
    assert!(stream.pending.is_none());
}

#[test]
fn recovered_predictive_resident_command_promotes_then_requires_fresh_message_and_finish_keys() {
    for owned in [false, true] {
        for approve_finish in [false, true] {
            actual_command(owned, approve_finish, true);
        }
    }
}

#[test]
fn predictive_promotion_without_complete_replay_keeps_its_operation_and_publication_usable() {
    for owned in [false, true] {
        actual_command(owned, true, false);
    }
}
