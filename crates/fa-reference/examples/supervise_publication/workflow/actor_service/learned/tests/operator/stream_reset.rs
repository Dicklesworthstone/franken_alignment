//! Real two-frame Next/Reset, independent finite work, fresh continuation and
//! separate human authority on the original authenticated learned command.
use super::*;
use crate::workflow::actor_service::tower::client::operator_command;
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
        FileNarrowBasis, FileStreamResetBasis, FileStreamResetRequest, FileStreamResetSelection,
        MAX_NARROW_REPLAY_EVENTS, MAX_STREAM_RESET_REPLAY_EVENTS,
    },
    gate::{
        ReviewBinding,
        containment::{ActorState, RestartGrade},
    },
};
use fa_reference::action::{ResolvedTarget, Scope};
use fa_reference::tower::ReadArguments;

#[path = "stream_reset/predictive.rs"]
mod predictive;

const RESET_OPERATION: u64 = 1701;

fn configured_reset(root: &Root) -> Config {
    let mut config = configured(root);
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
    config
}

/// Independently fund the complete two-token checkpoint audit and cumulative
/// sampling after a real rewind. The ordinary fixture funds only one token's
/// audit and one uninterrupted two-draw message.
fn restart_fixture(root: &Root) -> PathBuf {
    let path = super::super::continuation::write(root);
    let monitor = root.0.join("learned-monitor.json");
    let original = fs::read_to_string(&monitor).unwrap();
    assert!(original.contains("\"rows\":2"));
    fs::write(monitor, original.replacen("\"rows\":2", "\"rows\":4", 1)).unwrap();
    path
}

fn allowance() -> KvRestartBudget {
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

fn reset_selection(root: &Root, actor: &Profile) -> (PathBuf, live_operator::Selection) {
    let (path, _) = selection(root, actor);
    let original = fs::read_to_string(&path).unwrap();
    let numerical = 2 * MAX_STREAM_RESET_REPLAY_EVENTS;
    let selected = original.replace("\"inspection_queries\":3", "\"inspection_queries\":0")
        .replace("\"exchange_limit\":16", "\"exchange_limit\":256")
        .replacen('{', &format!(
            r#"{{"stream_reset":{{"checkpoint":1,"pause_after_sampled_draws":1,"queries":128,"operations":1,"max_replay_events":{MAX_STREAM_RESET_REPLAY_EVENTS},"numerical_replay_events":{numerical},"authority":"reset_original_learned_stream","max_reset_budget":{{"cache_values":{MAX_MODEL_KV_VALUES},"audit":{{"preparation":{{"compression":{{"source_values":1000,"encoded_bytes":65536,"work_units":1000000}},"source_check":{{"source_values":1000,"encoded_bytes":65536,"reconstruction_products":1000000}}}},"monitoring":{{"encoded_bytes":65536,"probe_coordinates":10000,"reconstruction_products":1000000,"materialized_values":256,"refinements":64}}}}}}}},"narrowing":{{"queries":4,"operations":1,"max_replay_events":{MAX_NARROW_REPLAY_EVENTS},"numerical_replay_events":{MAX_NARROW_REPLAY_EVENTS},"authority":"narrow_original_targets"}},"#,
        ), 1);
    fs::write(&path, selected).unwrap();
    let selected = live_operator::Selection::read(&path, GENERATION).unwrap();
    (path, selected)
}

fn checkpoint() -> super::super::super::checkpoint_on_generation::Selection {
    super::super::super::checkpoint_on_generation::Selection::decode(
        br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"1","expected_position":"2","expected_sampled_draws":"0"}"#,
    ).unwrap()
}

fn selection_data(first_incident: u64, target: ResolvedTarget) -> FileStreamResetSelection {
    FileStreamResetSelection::new(
        1,
        first_incident,
        ReviewBinding {
            round: RESET_OPERATION,
            reducer_generation: 1,
            evidence_root: [7; 32],
        },
        vec![target],
        allowance(),
    )
    .unwrap()
}

fn reset_next(scope: Scope, first_incident: u64, target: ResolvedTarget) -> TowerRequest {
    let mut request = TowerRequest::new(
        "live-stream-reset-plan",
        Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(GENERATION),
        )
        .unwrap(),
        Verb::Next,
    );
    request.arguments = ReadArguments::StreamResetNext {
        operation: RESET_OPERATION,
        selection: selection_data(first_incident, target),
    };
    request
}

fn exchange(socket: &mut UnixStream, request: &TowerRequest) -> Json {
    let mut bytes = encode_request(request).unwrap().into_bytes();
    bytes.push(b'\n');
    socket.write_all(&bytes).unwrap();
    let mut response = Vec::new();
    loop {
        let mut byte = [0; 1];
        socket.read_exact(&mut byte).unwrap();
        response.push(byte[0]);
        assert!(response.len() <= MAX_REQUEST_BYTES * 4);
        if byte[0] == b'\n' {
            break;
        }
    }
    strict_json::parse(&response, KNOWLEDGE_JSON_LIMITS).unwrap()
}

fn number(value: &Json) -> u64 {
    value.as_str().unwrap().parse().unwrap()
}

fn wait_for_opportunity(socket: &mut UnixStream, scope: Scope, target: ResolvedTarget) {
    for _ in 0..64 {
        let plan = exchange(socket, &reset_next(scope, 1, target));
        assert_eq!(
            field(&plan, &["result", "kind"]).as_str(),
            Some("stream-reset-next")
        );
        assert_eq!(
            field(&plan, &["result", "value", "knowledge", "state"]).as_str(),
            Some("known")
        );
        let value = field(&plan, &["result", "value", "knowledge", "value"]);
        if field(value, &["block_reason"]).as_str() != Some("outside_opportunity") {
            assert_eq!(
                field(value, &["block_reason"]).as_str(),
                Some("invalid_incident_frontier")
            );
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("host-selected quiet reset opportunity did not open within explicit query bound");
}

fn narrow(socket: &mut UnixStream, scope: Scope, target: ResolvedTarget) -> u64 {
    let mut next = TowerRequest::new(
        "live-reset-incident-plan",
        Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(GENERATION),
        )
        .unwrap(),
        Verb::Next,
    );
    next.arguments = ReadArguments::NarrowingNext {
        operation: 1700,
        retained_targets: vec![target],
    };
    let plan = exchange(socket, &next);
    let basis = field(&plan, &["result", "value", "knowledge", "basis"]);
    assert_eq!(
        field(
            &plan,
            &["result", "value", "knowledge", "value", "can_narrow"]
        )
        .as_bool(),
        Some(true)
    );
    let mut action = TowerRequest::new("narrow-authority-1700", next.address, Verb::Narrow);
    action.idempotency_key = Some("1700".into());
    action.arguments = ReadArguments::Narrow {
        operation: 1700,
        expected: FileNarrowBasis {
            scope,
            journal_revision: number(field(basis, &["journal_revision"])),
            control_sequence: number(field(basis, &["control_sequence"])),
            authority_epoch: number(field(basis, &["authority_epoch"])),
            recorded_at: match field(basis, &["recorded_at"]) {
                Json::Null => None,
                at => Some(ElapsedTick(number(at))),
            },
        },
        retained_targets: vec![target],
    };
    let receipt = exchange(socket, &action);
    assert_eq!(
        field(&receipt, &["result", "value", "knowledge", "state"]).as_str(),
        Some("known")
    );
    assert_eq!(
        field(
            &receipt,
            &["result", "value", "knowledge", "value", "refunded_units"]
        )
        .as_str(),
        Some("0")
    );
    number(field(
        &receipt,
        &["result", "value", "knowledge", "basis", "control_sequence"],
    ))
}

fn reset_action(
    plan: &Json,
    scope: Scope,
    first_incident: u64,
    target: ResolvedTarget,
) -> TowerRequest {
    let basis = field(plan, &["result", "value", "knowledge", "basis"]);
    assert_eq!(
        field(
            plan,
            &["result", "value", "knowledge", "value", "can_reset"]
        )
        .as_bool(),
        Some(true)
    );
    let mut action = TowerRequest::new(
        format!("reset-stream-{RESET_OPERATION}"),
        Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(GENERATION),
        )
        .unwrap(),
        Verb::Reset,
    );
    action.idempotency_key = Some(RESET_OPERATION.to_string());
    action.arguments = ReadArguments::StreamReset {
        request: FileStreamResetRequest::new(
            RESET_OPERATION,
            FileStreamResetBasis {
                scope,
                journal_revision: number(field(basis, &["journal_revision"])),
                control_sequence: number(field(basis, &["control_sequence"])),
                actor_revision: number(field(basis, &["actor_revision"])),
                authority_epoch: number(field(basis, &["authority_epoch"])),
                recorded_at: match field(basis, &["recorded_at"]) {
                    Json::Null => None,
                    at => Some(ElapsedTick(number(at))),
                },
            },
            selection_data(first_incident, target),
        )
        .unwrap(),
    };
    assert_eq!(
        &strict_json::parse(
            encode_request(&action).unwrap().as_bytes(),
            KNOWLEDGE_JSON_LIMITS
        )
        .unwrap(),
        field(plan, &["result", "value", "knowledge", "value", "action"])
    );
    action
}

#[test]
fn live_command_resets_original_stream_and_still_requires_a_fresh_independent_human_key() {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Root::new();
        let config = configured_reset(&root);
        let path = restart_fixture(&root);
        evidence(&root, &config, 1, true, false);
        let peers = fixture::peers(&root, &config);
        let profile = actor_profile(&root, &config, 1);
        let (operator_path, selected) = reset_selection(&root, &profile);
        let operator_socket = selected.settings.socket.clone();
        let checkpoint_path = root.0.join("live-reset-checkpoint.json");
        fs::write(&checkpoint_path, br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"1","expected_position":"2","expected_sampled_draws":"0"}"#).unwrap();
        let history = root.0.join("live-reset-final.anchor");
        let mut args =
            super::super::mediated_topology::command_inputs(&root, &config, &path, &profile);
        args.extend([
            "--operator-profile".into(),
            operator_path.display().to_string(),
            "--tower-generation".into(),
            GENERATION.to_string(),
            "--checkpoint-before-generation".into(),
            checkpoint_path.display().to_string(),
            "--retain-history-anchor".into(),
            history.display().to_string(),
        ]);
        let released = Arc::new(AtomicBool::new(false));
        let release_actor = Arc::clone(&released);
        let target = config.profile.delivery.target;
        let scope = profile.scope;
        let action_path = root.0.join("explicit-live-reset.json");
        let observer = thread::spawn(move || {
            let mut socket = connect(&selected);
            wait_for_opportunity(&mut socket, scope, target);
            let first_incident = narrow(&mut socket, scope, target);
            let plan = exchange(&mut socket, &reset_next(scope, first_incident, target));
            let action = reset_action(&plan, scope, first_incident, target);
            let expected_actor = number(field(
                &plan,
                &["result", "value", "knowledge", "basis", "actor_revision"],
            ));
            drop(socket);
            fs::write(&action_path, encode_request(&action).unwrap()).unwrap();
            // Every poll is an explicitly supplied document. The authenticated
            // client does not infer, reconnect, resend or drive reset work.
            let mut arguments = vec![
                "tower-operator-exchange".into(),
                operator_path.display().to_string(),
            ];
            arguments.extend((0..16).map(|_| action_path.display().to_string()));
            let mut output = Vec::new();
            operator_command(&arguments, &mut output).unwrap();
            let replies = output
                .split(|byte| *byte == b'\n')
                .filter(|line| !line.is_empty())
                .map(|line| strict_json::parse(line, KNOWLEDGE_JSON_LIMITS).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(replies.len(), 16);
            assert_eq!(
                field(
                    &replies[0],
                    &["result", "value", "knowledge", "value", "phase"]
                )
                .as_str(),
                Some("pending")
            );
            let completed = replies
                .iter()
                .find(|reply| {
                    field(reply, &["result", "value", "knowledge", "value", "phase"]).as_str()
                        == Some("completed")
                })
                .expect("explicit finite polling observed original completion");
            let control = field(
                completed,
                &[
                    "result",
                    "value",
                    "knowledge",
                    "value",
                    "completion",
                    "control",
                ],
            );
            assert_eq!(field(control, &["restored"]).as_bool(), Some(true));
            assert_eq!(
                number(field(control, &["actor_revision"])),
                expected_actor + 1
            );
            assert_eq!(
                number(field(
                    completed,
                    &[
                        "result",
                        "value",
                        "knowledge",
                        "value",
                        "after",
                        "actor_revision"
                    ]
                )),
                expected_actor + 2
            );
            assert_eq!(number(field(control, &["incident_count"])), 1);
            assert_eq!(field(control, &["cancelled"]).as_array().unwrap().len(), 0);
            assert_eq!(number(field(control, &["refunded_units"])), 0);
            release_actor.store(true, Ordering::Release);
        });
        let mut actor_thread = None;
        let mut human_thread = None;
        let outcome = command_with_clock(&args, None, || {
            if actor_thread.is_none() && released.load(Ordering::Acquire) && profile.socket.exists()
            {
                actor_thread = Some(actor(
                    profile.clone(),
                    LearnedTextRelease::Message,
                    ElapsedTick(50_000),
                    Behavior::Observe,
                ));
            }
            if human_thread.is_none()
                && released.load(Ordering::Acquire)
                && peers.socket(1).exists()
            {
                human_thread = Some(human(peers.clone(), 1, decision));
            }
            ElapsedTick(1000)
        });
        observer.join().unwrap();
        let actor = actor_thread.unwrap().join().unwrap();
        let packet = human_thread.unwrap().join().unwrap();
        let approved = matches!(decision, ReviewDecision::Approve);
        assert_eq!(outcome.is_ok(), approved, "{outcome:?}");
        assert_eq!(
            matches!(
                actor.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            ),
            approved
        );
        let loaded = recipe::load(&path, &config, false).unwrap();
        let state = FileOversight::read_publication_with_learned_generation(
            &config.store,
            &config.profile,
            &loaded.generation,
        )
        .unwrap();
        assert_eq!(state.executions, u64::from(approved));
        assert_eq!(
            state.payload,
            if approved { b"A".to_vec() } else { Vec::new() }
        );
        assert_eq!(
            state.control.ledger.charged,
            if approved {
                packet.action().spec().units
            } else {
                0
            }
        );
        assert_eq!(state.control.ledger.reserved, 0);
        assert!(state.stop.is_none());
        assert!(!operator_socket.exists());
        if approved {
            let mut loaded = recipe::load(&path, &config, false).unwrap();
            loaded.recovery_anchor = Some(super::super::super::anchors::load(&history).unwrap());
            let (host, _, _, _) = recovery::open_selected(&config, &loaded).unwrap();
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(numerical.sampled_draws, 2);
            // The abandoned pre-reset draw remains paid; restoration never
            // renews the original four-draw lifetime allowance.
            assert_eq!(numerical.cumulative_work.sampling_attempts, 3);
            let usage = host.learned_recovery_usage().unwrap();
            assert_eq!(usage.restart_attempts, 1);
            assert_eq!(usage.reserved_cache_values, MAX_MODEL_KV_VALUES as u64);
            assert_eq!(usage.reserved_audit.monitor_encoded_bytes, 65_536);
            assert!(usage.completed_audit.monitor_encoded_bytes > 0);
        }
    }
}

#[test]
fn independent_stop_wins_at_the_selected_reset_pause_with_a_partial_operator_frame() {
    let root = Root::new();
    let config = configured_reset(&root);
    let path = restart_fixture(&root);
    evidence(&root, &config, 1, true, false);
    let mut loaded = recipe::load(&path, &config, true).unwrap();
    loaded.checkpoint_on_generation = Some(checkpoint());
    let generation = loaded.generation.clone();
    let store = config.store.clone();
    let host_profile = config.profile.clone();
    let target = config.profile.delivery.target;
    let peers = fixture::peers(&root, &config);
    let profile = actor_profile(&root, &config, 1);
    let (operator_path, selected) = reset_selection(&root, &profile);
    let remote = live_operator::Selection::read(&operator_path, GENERATION).unwrap();
    let stopping = peers.clone();
    let observer = thread::spawn(move || {
        let mut socket = connect(&remote);
        wait_for_opportunity(&mut socket, remote.settings.scope, target);
        socket.write_all(b"{\"operation_id\":").unwrap();
        let mut stop = stopping.connect_stop_client(1).unwrap();
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(25));
            match stop.step().unwrap() {
                StopClientProgress::NeedsDecision => stop.request_stop().unwrap(),
                StopClientProgress::Complete => return stop.receipt().unwrap(),
                _ => thread::sleep(Duration::from_millis(1)),
            }
        }
    });
    let result = run_with_actor_services(
        config,
        loaded,
        &peers,
        false,
        None,
        None,
        None,
        Some(&profile),
        None,
        Some(&selected),
        || ElapsedTick(1000),
    )
    .unwrap();
    observer.join().unwrap();
    assert!(result.failure.is_none(), "{:?}", result.failure);
    assert_eq!(result.cleanup_pending, 0);
    let state =
        FileOversight::read_publication_with_learned_generation(&store, &host_profile, &generation)
            .unwrap();
    assert_eq!(
        (
            state.executions,
            state.control.ledger.charged,
            state.control.ledger.reserved
        ),
        (0, 0, 0)
    );
    assert!(state.control.ledger.stages.is_empty());
    assert!(state.stop.is_some());
    assert!(!selected.settings.socket.exists());
    assert!(!profile.socket.exists());
}

#[test]
fn reset_selection_rejects_missing_capture_predictor_and_nonlearned_owner_before_time() {
    for predictor in [None, Some(false), Some(true)] {
        let root = Root::new();
        let config = configured_reset(&root);
        let path = restart_fixture(&root);
        if let Some(owned) = predictor {
            super::super::forecast::install(&root, &path, owned, 60_000);
        }
        let mut loaded = recipe::load(&path, &config, true).unwrap();
        if predictor.is_some() {
            loaded.checkpoint_on_generation = Some(checkpoint());
        }
        let peers = fixture::peers(&root, &config);
        let profile = actor_profile(&root, &config, 1);
        let (_, selected) = reset_selection(&root, &profile);
        assert!(selected.settings.check_generated_operator().is_err());
        assert!(
            selected
                .settings
                .check_host(&config, &profile, &peers, &[])
                .is_err()
        );
        let store = config.store.clone();
        assert!(
            run_with_actor_services(
                config,
                loaded,
                &peers,
                false,
                None,
                None,
                None,
                Some(&profile),
                None,
                Some(&selected),
                || panic!("unsupported reset selection reached the original clock")
            )
            .is_err()
        );
        assert!(!store.exists());
        assert!(!selected.settings.socket.exists());
        assert!(!profile.socket.exists());
    }
}

#[test]
fn resident_successors_keep_the_first_reset_selection_without_requiring_another_capture() {
    let root = Root::new();
    let config = configured_reset(&root);
    let path = restart_fixture(&root);
    let mut first = recipe::load(&path, &config, true).unwrap();
    first.checkpoint_on_generation = Some(checkpoint());
    let mut next = recipe::load(&path, &config, true).unwrap();
    next.request = 2;
    let peers = fixture::peers(&root, &config);
    let first_actor = actor_profile(&root, &config, 1);
    let next_actor = actor_profile(&root, &config, 2);
    let (_, selected) = reset_selection(&root, &first_actor);
    selected
        .check(&config, &first, &first_actor, &peers, None)
        .unwrap();
    selected
        .check_resident_successor(&config, &next, &next_actor, &peers, None)
        .unwrap();
    // The ordinary entry point still requires a real first capture.
    assert!(
        selected
            .check(&config, &next, &next_actor, &peers, None)
            .is_err()
    );
    next.checkpoint_on_generation = Some(checkpoint());
    assert!(
        selected
            .check_resident_successor(&config, &next, &next_actor, &peers, None)
            .is_err()
    );
    assert!(!config.store.exists());
    assert!(!selected.settings.socket.exists());
}
