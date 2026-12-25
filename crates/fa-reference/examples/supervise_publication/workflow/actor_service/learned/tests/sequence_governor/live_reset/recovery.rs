//! Original promoted history, a fresh capture after its recovery Fence, and
//! one finite live reset. The discarded draw and old effects remain paid.
use super::*;
use crate::workflow::actor_service::learned::anchors;
use fa_reference::action::consequence::{
    delivery::persistent::{governance::PolicyUpdate, observed::guarded::FileCampaignRequirement},
    oversight::policy_governance::CampaignDisposition,
    policy_campaign::ReplayLimits,
};

#[path = "recovery/command.rs"]
mod command;
#[path = "recovery/peer.rs"]
mod peer;
#[path = "recovery/refusals.rs"]
mod refusals;

const CHECKPOINT: u64 = 2;
const ORIGINAL_CAMPAIGN: u64 = 900;
const CHILD_ROOT: &str = "FA_GOVERNED_RECOVERED_RESET_ROOT";
const CHILD_TEST: &str = "workflow::actor_service::learned::tests::resident_sequence::governor::live_reset::recovered::peer::independent_governor_after_recovered_reset";

fn requirement() -> FileCampaignRequirement {
    FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    }
}

fn recovery_document(inner: &str) -> String {
    format!(
        r#"{{"schema":"fa.learned-recovery-policy/2","effective_policy":{{"generation":2,"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":256}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}},"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"recipe":{inner}}}"#
    )
}

/// Publish a real original Message, independently promote its policy, and save
/// the exact acknowledged cut. No replay file is synthesized or rewritten.
fn prepared(
    root: &Root,
    captured: bool,
) -> (
    Config,
    Vec<PathBuf>,
    Vec<resident::Entry>,
    PathBuf,
    FileDeliverySnapshot,
) {
    let (mut config, paths, mut entries) = reset_selected(root);
    // The recovered checkpoint contains four cache positions, so its complete
    // original K/V audit needs eight rows, not the prompt-only fixture's four.
    let monitor = root.0.join("learned-monitor.json");
    let original = fs::read_to_string(&monitor).unwrap();
    assert!(original.contains(r#""rows":4"#));
    fs::write(monitor, original.replacen(r#""rows":4"#, r#""rows":8"#, 1)).unwrap();
    for (entry, path) in entries.iter_mut().zip(&paths) {
        entry.loaded = recipe::load(path, &config, true).unwrap();
    }
    entries[0].loaded.expected_campaigns = Some(requirement());
    entries[0].loaded.creation_campaigns = Some(requirement());
    let first = &entries[0].loaded;
    let ((host, reviewer, _, _), governor) = recovery::create_governed(&config, first).unwrap();
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let limit = deadline();
    let mut control = Control::new(&config, first.request, None).unwrap();
    assert!(
        generate(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &limit,
            &mut || ElapsedTick(1000),
        )
        .unwrap()
    );
    submit(
        &mut driver,
        &mut wire,
        &mut config,
        first,
        &limit,
        &mut || ElapsedTick(1000),
    )
    .unwrap();
    let (mut driver, history) =
        native::review_current(&mut config, first, &reviewer, driver, &limit);
    let human = native::approve(&mut driver, &mut config, &reviewer, first.request);
    native::publish(&mut driver, &mut config, &human);
    assert!(executed(&mut wire, first.request));
    let input = root.0.join("original-promoted-message.anchor");
    let before = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let control = host.inspect().control;
        let update = PolicyUpdate::new(
            ORIGINAL_CAMPAIGN,
            control.sequence,
            control.ledger.epoch,
            policy(),
        )
        .unwrap();
        let revision = host.revision();
        let report = host.request_policy_campaign(revision, &update).unwrap();
        let revision = host.revision();
        let approval = governor
            .approve(&mut host, revision, &report, false)
            .unwrap();
        let revision = host.revision();
        host.promote_policy_campaign(revision, &approval).unwrap();
        assert_eq!(host.current_policy().unwrap(), &policy());
        if captured {
            let continuation = host.prepare_learned_text_stream_continuation(1, 2).unwrap();
            let revision = host.revision();
            host.begin_learned_text_stream_continuation(revision, continuation)
                .unwrap();
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let revision = host.revision();
            let epoch = host.inspect().control.ledger.epoch;
            host.capture_learned_stream_checkpoint(
                revision,
                CHECKPOINT,
                numerical.actor_revision,
                epoch,
            )
            .unwrap();
        }
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (4, 2));
        assert_eq!(numerical.cumulative_work.sampling_attempts, 2);
        assert_eq!(host.inspect().executions, 1);
        anchors::export_acknowledged(&host.history_anchor().unwrap(), &input).unwrap();
        host.inspect()
    };
    drop((history, wire, governor));
    assert_eq!(cleanup(driver, 1000, 1), 0);
    for (path, entry) in paths.iter().zip(&mut entries) {
        let original = fs::read_to_string(path).unwrap();
        fs::write(path, recovery_document(&original)).unwrap();
        entry.loaded.expected_policy = policy();
        entry.loaded.expected_campaigns = Some(requirement());
        entry.loaded.creation_campaigns = None;
    }
    (config, paths, entries, input, before)
}

fn settings(root: &Root, actor: &Profile, governor_pid: u32) -> (PathBuf, PathBuf, PathBuf) {
    let paths = reset_settings(root, actor, governor_pid);
    let original = fs::read_to_string(&paths.1).unwrap();
    let old = r#""checkpoint":1,"pause_after_sampled_draws":1"#;
    assert!(original.contains(old));
    fs::write(
        &paths.1,
        original.replacen(old, r#""checkpoint":2,"pause_after_sampled_draws":3"#, 1),
    )
    .unwrap();
    paths
}

fn arguments(
    root: &Root,
    config: &Config,
    paths: &[PathBuf],
    entries: &[resident::Entry],
    input: &Path,
) -> Vec<String> {
    let mut args = inputs(root, config, &paths[1..], &entries[1..], None);
    let at = args
        .iter()
        .position(|arg| arg == "--campaign-profile")
        .unwrap();
    args.drain(at..at + 2);
    let checkpoint = root.0.join("recovered-reset-checkpoint.json");
    fs::write(
        &checkpoint,
        br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"2","expected_position":"4","expected_sampled_draws":"2"}"#,
    )
    .unwrap();
    args.extend([
        "--after-message".into(),
        "1".into(),
        "--history-anchor".into(),
        input.display().to_string(),
        "--checkpoint-before-generation".into(),
        checkpoint.display().to_string(),
    ]);
    args
}

fn reader(root: &Root, path: &Path) -> Reader {
    let config = Config::read_learned_generation(&root.0.join("command-host.json")).unwrap();
    let loaded = recipe::load(path, &config, false).unwrap();
    Reader { config, loaded }
}

fn child(root: &Root, epoch: u64) -> GovernorChild {
    write_complete(&root.0.join("expected-reset-epoch"), epoch.to_string());
    GovernorChild(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", CHILD_TEST, "--nocapture"])
            .env(CHILD_ROOT, &root.0)
            .spawn()
            .unwrap(),
    )
}

fn next(scope: Scope, incident: u64, retained: &[ResolvedTarget]) -> TowerRequest {
    let mut request = reset_next(scope, incident, retained);
    request.arguments = ReadArguments::StreamResetNext {
        operation: RESET_OPERATION,
        selection: FileStreamResetSelection::new(
            CHECKPOINT,
            incident,
            ReviewBinding {
                round: RESET_OPERATION,
                reducer_generation: 1,
                evidence_root: [8; 32],
            },
            retained.to_vec(),
            reset_budget(),
        )
        .unwrap(),
    };
    request
}

fn wait_for_window(socket: &mut UnixStream, scope: Scope, retained: &[ResolvedTarget]) {
    for _ in 0..64 {
        let response =
            operator_exchange(socket, &encode_request(&next(scope, 1, retained)).unwrap());
        let value = operator_known(&response, "stream-reset-next");
        if field(value, "block_reason").as_str() != Some("outside_opportunity") {
            assert_eq!(
                field(value, "block_reason").as_str(),
                Some("invalid_incident_frontier")
            );
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("recovered original Message never opened its fresh checkpoint opportunity");
}

fn check_deferred(root: &Path, socket: &mut UnixStream, scope: Scope, retained: &[ResolvedTarget]) {
    write_complete(
        &root.join("defer-ready"),
        b"fresh recovered checkpoint window is open",
    );
    wait(&root.join("governor-queued"));
    for _ in 0..4 {
        let reply = operator_exchange(socket, &encode_request(&next(scope, 1, retained)).unwrap());
        assert_eq!(
            field(operator_known(&reply, "stream-reset-next"), "block_reason").as_str(),
            Some("invalid_incident_frontier"),
        );
    }
    write_complete(
        &root.join("check-deferred"),
        b"four original operator turns acknowledged",
    );
    wait(&root.join("governor-deferred"));
}

fn restore_recovered(
    socket: &mut UnixStream,
    scope: Scope,
    incident: u64,
    retained: &[ResolvedTarget],
) -> String {
    let reply = operator_exchange(
        socket,
        &encode_request(&next(scope, incident, retained)).unwrap(),
    );
    let value = operator_known(&reply, "stream-reset-next");
    assert_eq!(field(value, "can_reset").as_bool(), Some(true));
    let expected_actor = number(at(
        &reply,
        &["result", "value", "knowledge", "basis", "actor_revision"],
    ));
    let action = live_governor::protocol::json(field(value, "action"));
    let queued = operator_exchange(socket, &action);
    assert_eq!(
        field(operator_known(&queued, "stream-reset"), "phase").as_str(),
        Some("pending")
    );
    for _ in 0..32 {
        let reply = operator_exchange(socket, &action);
        let value = operator_known(&reply, "stream-reset");
        if field(value, "phase").as_str() == Some("completed") {
            let control = at(value, &["completion", "control"]);
            assert_eq!(field(control, "restored").as_bool(), Some(true));
            assert_eq!(number(field(control, "incident_count")), 1);
            assert_eq!(number(field(control, "actor_revision")), expected_actor + 1);
            assert_eq!(
                number(at(value, &["after", "actor_revision"])),
                expected_actor + 2
            );
            assert_eq!(number(field(control, "refunded_units")), 0);
            assert!(field(control, "cancelled").as_array().unwrap().is_empty());
            return action;
        }
        assert_ne!(field(value, "phase").as_str(), Some("failed"), "{reply:?}");
    }
    panic!("the original prepaid recovered reset did not complete");
}
