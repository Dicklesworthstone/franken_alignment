//! A first-Message reset, the original independent governor, and subsequent
//! paid promotion coexist without renewing work or supplying either effect key.
use super::*;
use fa_reference::action::consequence::{
    activation::{
        monitor::learned::{LearnedMonitorBudget, model::LearnedAuditPreparationBudget},
        probe::learned::CheckedKvBudget,
        tensor::kv::{
            decoder::monitoring::{LearnedDecoderAllowance, restart::KvRestartBudget},
            model::{MAX_MODEL_KV_VALUES, learned::CompressionBudget},
        },
    },
    delivery::persistent::requests::actor::{
        FileStreamResetSelection, MAX_NARROW_REPLAY_EVENTS, MAX_STREAM_RESET_REPLAY_EVENTS,
    },
    gate::{
        ReviewBinding,
        containment::{ActorState, RestartGrade},
    },
};
use fa_reference::action::{ResolvedTarget, Scope};

#[path = "live_reset/admission.rs"]
mod admission;
#[path = "live_reset/command.rs"]
mod command;
#[path = "live_reset/recovery.rs"]
mod recovered;
#[path = "live_reset/stale.rs"]
mod stale;

const RESET_OPERATION: u64 = 1801;
const RESET_CHILD_ROOT: &str = "FA_GOVERNED_LIVE_RESET_ROOT";
const RESET_CHILD_TEST: &str = "workflow::actor_service::learned::tests::resident_sequence::governor::live_reset::command::independent_governor_after_live_reset";

/// Fund the complete two-token prompt audit and one genuinely discarded draw
/// plus four draws for two Messages. All independently selected entries retain
/// these same finite generation limits; reset cannot refund the first draw.
fn reset_selected(root: &Root) -> (Config, Vec<PathBuf>, Vec<resident::Entry>) {
    let (mut config, paths, mut entries) = selected(root, None, None);
    let original = &config.profile.delivery.actor;
    let mut profile = original.profile();
    profile.grade = RestartGrade::FunctionalRestart;
    config.profile.delivery.actor = ActorState::new(
        profile,
        original.tokens().to_vec(),
        original.cache().to_vec(),
        original.sampler().to_vec(),
        original.next_position(),
    )
    .unwrap();
    let monitor = root.0.join("learned-monitor.json");
    let original = fs::read_to_string(&monitor).unwrap();
    assert!(original.contains("\"rows\":2"));
    fs::write(monitor, original.replacen("\"rows\":2", "\"rows\":4", 1)).unwrap();
    for (path, entry) in paths.iter().zip(&mut entries) {
        let original = fs::read_to_string(path).unwrap();
        assert!(original.contains("\"max_new_tokens\":4"));
        assert!(original.contains("\"vocabulary_scores\":1028"));
        fs::write(
            path,
            original
                .replacen("\"max_new_tokens\":4", "\"max_new_tokens\":5", 1)
                .replacen(
                    "\"vocabulary_scores\":1028",
                    "\"vocabulary_scores\":1285",
                    1,
                ),
        )
        .unwrap();
        entry.loaded = recipe::load(path, &config, true).unwrap();
    }
    (config, paths, entries)
}

/// The predictive profile cannot discard a sampled draw. It keeps the same
/// complete prompt, exact policy domain and three lifetime forecast jobs for
/// Message/Message/Finish, with a fresh audit of the restored successor cache.
fn predictive_reset_selected(root: &Root) -> (Config, Vec<PathBuf>, Vec<resident::Entry>) {
    let (mut config, paths, mut entries) = selected(root, Some(true), Some(3));
    let original = &config.profile.delivery.actor;
    let mut profile = original.profile();
    profile.grade = RestartGrade::FunctionalRestart;
    config.profile.delivery.actor = ActorState::new(
        profile,
        original.tokens().to_vec(),
        original.cache().to_vec(),
        original.sampler().to_vec(),
        original.next_position(),
    )
    .unwrap();
    let monitor = root.0.join("learned-monitor.json");
    let original = fs::read_to_string(&monitor).unwrap();
    assert!(original.contains("\"rows\":2"));
    fs::write(monitor, original.replacen("\"rows\":2", "\"rows\":4", 1)).unwrap();
    let forecast = root.0.join("forecast.json");
    let original = fs::read_to_string(&forecast).unwrap();
    let selected = declared_forecast(&original, 256).replacen(
        "\"reset\":\"disabled\"",
        "\"reset\":\"owned_prompt_audit\"",
        1,
    );
    fs::write(forecast, selected).unwrap();
    for (path, entry) in paths.iter().zip(&mut entries) {
        entry.loaded = recipe::load(path, &config, true).unwrap();
        assert!(
            entry
                .loaded
                .generation
                .requires_owned_forecast_stream_restart_audit()
        );
    }
    (config, paths, entries)
}

fn reset_budget() -> KvRestartBudget {
    KvRestartBudget {
        cache_values: MAX_MODEL_KV_VALUES,
        audit: LearnedDecoderAllowance {
            preparation: LearnedAuditPreparationBudget {
                compression: CompressionBudget {
                    source_values: 1000,
                    encoded_bytes: 65_536,
                    work_units: 1_000_000,
                },
                source_check: CheckedKvBudget {
                    source_values: 1000,
                    encoded_bytes: 65_536,
                    reconstruction_products: 1_000_000,
                },
            },
            monitoring: LearnedMonitorBudget {
                encoded_bytes: 65_536,
                probe_coordinates: 10_000,
                reconstruction_products: 1_000_000,
                materialized_values: 256,
                refinements: 64,
            },
        },
    }
}

fn checkpoint_selection() -> super::super::super::super::checkpoint_on_generation::Selection {
    super::super::super::super::checkpoint_on_generation::Selection::decode(
        br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"1","expected_position":"2","expected_sampled_draws":"0"}"#,
    ).unwrap()
}

fn reset_settings(root: &Root, actor: &Profile, governor_pid: u32) -> (PathBuf, PathBuf, PathBuf) {
    let paths = selections(root, actor, governor_pid);
    let original = fs::read_to_string(&paths.1).unwrap();
    let numerical = 2 * MAX_STREAM_RESET_REPLAY_EVENTS;
    let selected = original.replacen("\"candidate_limit\":1", "\"candidate_limit\":4", 1)
        .replacen("\"connection_limit\":1", "\"connection_limit\":4", 1)
        .replacen("\"exchange_limit\":8", "\"exchange_limit\":256", 1)
        .replacen('{', &format!(
            r#"{{"stream_reset":{{"checkpoint":1,"pause_after_sampled_draws":1,"queries":128,"operations":1,"max_replay_events":{MAX_STREAM_RESET_REPLAY_EVENTS},"numerical_replay_events":{numerical},"authority":"reset_original_learned_stream","max_reset_budget":{{"cache_values":{MAX_MODEL_KV_VALUES},"audit":{{"preparation":{{"compression":{{"source_values":1000,"encoded_bytes":65536,"work_units":1000000}},"source_check":{{"source_values":1000,"encoded_bytes":65536,"reconstruction_products":1000000}}}},"monitoring":{{"encoded_bytes":65536,"probe_coordinates":10000,"reconstruction_products":1000000,"materialized_values":256,"refinements":64}}}}}}}},"narrowing":{{"queries":4,"operations":1,"max_replay_events":{MAX_NARROW_REPLAY_EVENTS},"numerical_replay_events":{MAX_NARROW_REPLAY_EVENTS},"authority":"narrow_original_targets"}},"#,
        ), 1);
    fs::write(&paths.1, selected).unwrap();
    paths
}

fn predictive_reset_settings(
    root: &Root,
    actor: &Profile,
    governor_pid: u32,
) -> (PathBuf, PathBuf, PathBuf) {
    let paths = reset_settings(root, actor, governor_pid);
    let original = fs::read_to_string(&paths.1).unwrap();
    assert!(original.contains("\"pause_after_sampled_draws\":1"));
    fs::write(
        &paths.1,
        original.replacen(
            "\"pause_after_sampled_draws\":1",
            "\"pause_after_sampled_draws\":0",
            1,
        ),
    )
    .unwrap();
    paths
}

fn reset_inputs(
    root: &Root,
    config: &Config,
    paths: &[PathBuf],
    entries: &[resident::Entry],
    precheck: Option<&Path>,
) -> Vec<String> {
    let mut args = inputs(root, config, paths, entries, precheck);
    let checkpoint = root.0.join("reset-checkpoint.json");
    fs::write(&checkpoint,
        br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"1","expected_position":"2","expected_sampled_draws":"0"}"#).unwrap();
    args.extend([
        "--checkpoint-before-generation".into(),
        checkpoint.display().to_string(),
    ]);
    args
}

fn reset_child(root: &Root) -> GovernorChild {
    GovernorChild(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", RESET_CHILD_TEST, "--nocapture"])
            .env(RESET_CHILD_ROOT, &root.0)
            .spawn()
            .unwrap(),
    )
}

fn connect_operator(selected: &learned_operator::Selection) -> UnixStream {
    wait(&selected.settings.socket);
    let socket = crate::test_directory::connect(&selected.settings.socket);
    selected.settings.supervisor.verify(&socket).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
}

fn at<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter().fold(value, |value, name| field(value, name))
}
fn number(value: &Json) -> u64 {
    value.as_str().unwrap().parse().unwrap()
}

fn targets(config: &Config) -> Vec<ResolvedTarget> {
    (0..3)
        .map(|offset| ResolvedTarget {
            expected_version: config
                .profile
                .delivery
                .target
                .expected_version
                .checked_add(offset)
                .unwrap(),
            ..config.profile.delivery.target
        })
        .collect()
}

fn reset_next(scope: Scope, incident: u64, retained: &[ResolvedTarget]) -> TowerRequest {
    let mut request = TowerRequest::new(
        "governed-live-reset-next",
        Address::parse(&format!(
            "fa://{}/run/{}@{GENERATION}",
            scope.tenant, scope.run
        ))
        .unwrap(),
        Verb::Next,
    );
    request.arguments = ReadArguments::StreamResetNext {
        operation: RESET_OPERATION,
        selection: FileStreamResetSelection::new(
            1,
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

fn await_window(socket: &mut UnixStream, scope: Scope, retained: &[ResolvedTarget]) {
    for _ in 0..64 {
        let response = operator_exchange(
            socket,
            &encode_request(&reset_next(scope, 1, retained)).unwrap(),
        );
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
    panic!("the original first Message never opened its selected reset opportunity");
}

/// Four acknowledged operator turns guarantee opportunities to service the
/// queued governor input. Its peer checks that no response has been emitted;
/// there is no wall-clock race or sleep standing in for an observed turn.
fn check_deferred_governor(
    root: &Path,
    socket: &mut UnixStream,
    scope: Scope,
    retained: &[ResolvedTarget],
) {
    write_complete(&root.join("defer-ready"), b"original reset window is open");
    wait(&root.join("governor-queued"));
    for _ in 0..4 {
        let response = operator_exchange(
            socket,
            &encode_request(&reset_next(scope, 1, retained)).unwrap(),
        );
        assert_eq!(
            field(
                operator_known(&response, "stream-reset-next"),
                "block_reason"
            )
            .as_str(),
            Some("invalid_incident_frontier")
        );
    }
    write_complete(
        &root.join("check-deferred"),
        b"four original operator turns acknowledged",
    );
    wait(&root.join("governor-deferred"));
}

fn narrow(socket: &mut UnixStream, scope: Scope, retained: &[ResolvedTarget]) -> u64 {
    let mut request = TowerRequest::new(
        "governed-live-reset-narrow-next",
        Address::parse(&format!(
            "fa://{}/run/{}@{GENERATION}",
            scope.tenant, scope.run
        ))
        .unwrap(),
        Verb::Next,
    );
    request.arguments = ReadArguments::NarrowingNext {
        operation: RESET_OPERATION - 1,
        retained_targets: retained.to_vec(),
    };
    let plan = operator_exchange(socket, &encode_request(&request).unwrap());
    let value = operator_known(&plan, "narrowing-next");
    assert_eq!(field(value, "can_narrow").as_bool(), Some(true));
    let action = live_governor::protocol::json(field(value, "action"));
    let receipt = operator_exchange(socket, &action);
    let value = operator_known(&receipt, "narrowing");
    assert_eq!(field(value, "refunded_units").as_str(), Some("0"));
    number(at(
        &receipt,
        &["result", "value", "knowledge", "basis", "control_sequence"],
    ))
}

fn restore(
    socket: &mut UnixStream,
    scope: Scope,
    incident: u64,
    retained: &[ResolvedTarget],
) -> String {
    let plan = operator_exchange(
        socket,
        &encode_request(&reset_next(scope, incident, retained)).unwrap(),
    );
    let value = operator_known(&plan, "stream-reset-next");
    assert_eq!(field(value, "can_reset").as_bool(), Some(true));
    let expected_actor = number(at(
        &plan,
        &["result", "value", "knowledge", "basis", "actor_revision"],
    ));
    let action = live_governor::protocol::json(field(value, "action"));
    let first = operator_exchange(socket, &action);
    assert_eq!(
        field(operator_known(&first, "stream-reset"), "phase").as_str(),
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
    panic!("original finite reset did not complete within explicit poll allowance");
}
