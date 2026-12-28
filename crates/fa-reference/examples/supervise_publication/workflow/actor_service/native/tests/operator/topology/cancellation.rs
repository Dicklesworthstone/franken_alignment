//! Original native cancellation under retained topology and finite supervision.
//! Synthetic models establish state-machine boundaries, not detector quality.

use super::*;
use fa_reference::action::{
    ActionState,
    consequence::{
        delivery::{
            EndpointOutcome,
            persistent::{
                Reconciliation,
                requests::{FileRequestDisposition, actor::FileHoldDiagnosisBasis},
            },
        },
        oversight::{ReviewWindow, evidence_source::EvidenceSnapshot},
    },
};
use fa_reference::round::{Verdict, commitment};
use fa_reference::tower::publication::request_address_for;
use std::net::Shutdown;

const OPERATION: u64 = 1801;

fn cancellation_settings(
    root: &Root,
    actor: &Profile,
    events: usize,
    numerical: usize,
) -> Settings {
    settings_with(
        root,
        actor,
        0,
        &format!(
            r#", "cancellation":{{"queries":3,"operations":1,"max_replay_events":{events},
            "numerical_replay_events":{numerical},"authority":"cancel_undispatched_requests"}}"#,
        ),
    )
}

fn next(actor: &Profile, operation: u64) -> TowerRequest {
    let address = request_address_for(actor.scope, &mount(actor), actor.request).unwrap();
    let mut request = TowerRequest::new("native-topology-cancellation-plan", address, Verb::Next);
    request.arguments = ReadArguments::CancellationNext { operation };
    request
}

fn command(actor: &Profile, plan: &Json, operation: u64) -> TowerRequest {
    let basis = field(plan, &["result", "value", "knowledge", "basis"]);
    let mut request = next(actor, operation);
    request.operation_id = format!("cancel-undispatched-{operation}");
    request.verb = Verb::Resolve;
    request.idempotency_key = Some(operation.to_string());
    request.arguments = ReadArguments::CancelUndispatched {
        operation,
        expected: FileHoldDiagnosisBasis {
            scope: actor.scope,
            request: number(basis, &["request"]),
            request_generation: number(basis, &["request_generation"]),
            attempt: number(basis, &["attempt"]),
            journal_revision: number(basis, &["journal_revision"]),
            control_sequence: number(basis, &["control_sequence"]),
            recorded_at: basis
                .get("recorded_at")
                .filter(|tick| !tick.is_null())
                .map(|tick| ElapsedTick(tick.as_str().unwrap().parse().unwrap())),
        },
    };
    request
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Authorized,
    Dispatching,
    Unknown,
    Confirmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Funding {
    Exact,
    OneShort,
    Stale,
}

/// Review the real generated action. Only the dispatched cases obtain the
/// independent human approval; Authorized retains its undispatched reservation.
fn advance_request(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    config: &Config,
    request: u64,
    captured: &EvidenceSnapshot,
    stage: Stage,
) -> u64 {
    let FileRequestDisposition::Admitted { attempt, .. } =
        host.request_status(request).unwrap().disposition
    else {
        panic!("original generated request was not admitted");
    };
    let action = host.request_action(request).unwrap().clone();
    let inputs = captured
        .inputs_for(&action, &config.profile.committee)
        .unwrap();
    let snapshot = captured.snapshot().clone();
    let evidence = captured.reference_root();
    host.record_inputs(host.revision(), attempt, 0, inputs.clone())
        .unwrap();
    host.begin_review(
        host.revision(),
        attempt,
        request,
        evidence,
        ReviewWindow {
            commit_by: ElapsedTick(1005),
            reveal_by: ElapsedTick(1008),
        },
        snapshot.clone(),
    )
    .unwrap();
    for member in ["alpha", "beta"] {
        host.commit_review(
            host.revision(),
            request,
            member,
            commitment(
                request,
                member,
                &evidence,
                Verdict::Allow,
                b"a salt for tests",
            )
            .unwrap(),
        )
        .unwrap();
    }
    host.open_reveals(host.revision(), request).unwrap();
    for member in ["alpha", "beta"] {
        host.reveal_review(
            host.revision(),
            request,
            member,
            Verdict::Allow,
            b"a salt for tests".to_vec(),
        )
        .unwrap();
    }
    host.finish_review(host.revision(), request, Some(&inputs), snapshot.clone())
        .unwrap()
        .unwrap();
    let automatic = host
        .authorize(host.revision(), attempt, &inputs, snapshot.clone())
        .unwrap();
    let approval = host
        .request_human_approval(
            host.revision(),
            1000 + request,
            attempt,
            &inputs,
            ElapsedTick(2000),
        )
        .unwrap();
    if stage == Stage::Authorized {
        assert_eq!(
            host.inspect().control.ledger.stages[&attempt],
            ActionState::Authorized
        );
        return attempt;
    }
    let revision = host.revision();
    let approved = human.approve(host, revision, &approval).unwrap();
    host.dispatch(
        host.revision(),
        &automatic,
        &approved,
        &action,
        &inputs,
        snapshot.clone(),
    )
    .unwrap();
    if stage == Stage::Unknown {
        assert_eq!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::AwaitingResolution
        );
    } else if stage == Stage::Confirmed {
        assert!(matches!(
            host.publish_checked(
                host.revision(),
                attempt,
                Some(&inputs),
                snapshot,
                ElapsedTick(1000)
            )
            .unwrap()
            .outcome,
            EndpointOutcome::Executed { .. }
        ));
        assert!(matches!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::Resolved(EndpointOutcome::Executed { .. })
        ));
    }
    attempt
}

fn prepare(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    config: &mut Config,
    native: &Inputs,
    finishing: bool,
    stage: Stage,
) -> u64 {
    let captured = host
        .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1000))
        .unwrap();
    let numerical = host.decoder_inspection().unwrap().numerical;
    let command = FileTextGenerationCommand::new(
        native.generation,
        numerical.actor_revision,
        numerical.position,
        native.request.clone(),
    )
    .unwrap();
    host.generate_decoder_text(host.revision(), command)
        .unwrap();
    let generated = host.decoder_text_progress(native.generation).unwrap();
    assert_eq!(generated.bytes().unwrap(), b"A");
    let source = FileTextMessageRequest {
        request: 91,
        generation: native.generation,
        generation_revision: generated.generation_revision(),
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(10_000),
    };
    host.submit_decoder_text_message(host.revision(), source, captured.snapshot().clone())
        .unwrap();
    if !finishing {
        return advance_request(host, human, config, 91, &captured, stage);
    }
    advance_request(host, human, config, 91, &captured, Stage::Confirmed);
    let numerical = host.decoder_inspection().unwrap().numerical;
    let captured = host
        .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1000))
        .unwrap();
    let finish = host
        .prepare_decoder_text_finish(91, 92, ElapsedTick(10_000))
        .unwrap();
    let spec = host.stream_finish_spec(finish.deadline).unwrap();
    assert!(ReleaseFrame::decode(&spec.payload).unwrap().is_finish());
    host.submit_request(host.revision(), 92, spec, captured.snapshot().clone())
        .unwrap();
    let attempt = advance_request(host, human, config, 92, &captured, stage);
    assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
    attempt
}

fn exercise(accounted: bool, finishing: bool, stage: Stage, funding: Funding) {
    let root = Root::new();
    let mut config = topology_fixture::configured_at(&root, 0);
    let native = inputs(&root, &config);
    let (mut actor, peers) = profiles(&root, &config);
    actor.request = if finishing { 92 } else { 91 };
    let history = retained(&config, &root, false);
    let topology = mediated::Selection::read(
        &config,
        &topology_fixture::creation(&root),
        false,
        Some(&history),
        None,
    )
    .unwrap();
    let graph = fs::read(root.0.join("live-1.json")).unwrap();
    let inventory = fs::read(root.0.join("inventory-1.json")).unwrap();
    let mut custody = mediated::Custody::admit(&config, &topology, Some(&history)).unwrap();
    let mut control = Control::new(&config, actor.request, None).unwrap();
    let deadline = Deadline {
        logical: ElapsedTick(10_000),
        started: Instant::now(),
        wall: Duration::from_secs(15),
    };
    let evaluation = accounted.then(|| {
        evaluation_tests::selected(&root, &config, &actor, std::process::id() + 100_000).0
    });
    let bootstrap = bootstrap::selection(&config, &native, None).unwrap();
    let (host, human, evaluator) = custody
        .start(
            &config,
            &native,
            bootstrap,
            evaluation.as_ref(),
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
    assert_eq!(evaluator.is_some(), accounted);
    let (port, supervisor) = host.into_generated_text_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    custody.attach(&mut driver).unwrap();
    assert!(
        mediated::certify(&mut driver, &mut control, &human, &deadline, &mut || {
            ElapsedTick(1000)
        })
        .unwrap()
    );
    let attempt = prepare(
        &mut driver.supervisor_mut().host_mut().unwrap(),
        &human,
        &mut config,
        &native,
        finishing,
        stage,
    );
    let (before, numerical, stream, units, source_cut) = {
        let host = driver.supervisor().host().unwrap();
        let before = host.inspect();
        let units = host.request_action(actor.request).unwrap().spec().units;
        assert_eq!(
            before.control.ledger.stages[&attempt],
            match stage {
                Stage::Authorized => ActionState::Authorized,
                Stage::Dispatching => ActionState::Dispatching,
                Stage::Unknown => ActionState::Unknown,
                Stage::Confirmed => ActionState::Confirmed,
            }
        );
        if stage == Stage::Authorized {
            assert_eq!(before.control.ledger.reserved, units);
        } else {
            assert!(before.control.ledger.charged >= units);
        }
        (
            before,
            host.decoder_inspection().unwrap().numerical,
            host.stream_snapshot().unwrap(),
            units,
            driver
                .topology()
                .unwrap()
                .checkpoint(&host, &graph, &inventory)
                .unwrap(),
        )
    };
    let source_work = config.source.status();
    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let events = usize::try_from(before.revision).unwrap() + 1;
    let settings = cancellation_settings(
        &root,
        &actor,
        events,
        if funding == Funding::OneShort {
            events - 1
        } else {
            events
        },
    );
    let selection = native_operator::Selection::new(settings, REGISTRATION).unwrap();
    selection.check(&config, &actor, &peers).unwrap();
    topology
        .check_services(Some(&selection), None, evaluation.as_ref())
        .unwrap();
    topology
        .check_resident_services(Some(&selection), None, evaluation.as_ref())
        .unwrap();
    assert!(selection.check_recorded().is_err());
    let mut service = selection.start(&actor, port, &driver, &deadline).unwrap();

    // Withdrawal uses the retained original request. It needs no new graph,
    // source observation, numerical generation, helper or publication key.
    for path in [
        config.source.path().to_path_buf(),
        root.0.join("live-1.json"),
        root.0.join("inventory-1.json"),
    ] {
        fs::remove_file(path).unwrap();
    }
    let settings = selection.settings.clone();
    let client = std::thread::spawn(move || {
        let mut socket = connect(&settings);
        let plan = exchange(
            &mut socket,
            &next(&actor, OPERATION),
            settings.response_bytes,
        );
        let command = command(&actor, &plan, OPERATION);
        if stage == Stage::Authorized && funding != Funding::OneShort {
            assert_eq!(
                field(&plan, &["result", "value", "knowledge", "value", "action"]),
                &strict_json::parse(
                    encode_request(&command).unwrap().as_bytes(),
                    KNOWLEDGE_JSON_LIMITS
                )
                .unwrap()
            );
        }
        if funding == Funding::Stale {
            let mut stale = command.clone();
            if let ReadArguments::CancelUndispatched { expected, .. } = &mut stale.arguments {
                expected.control_sequence += 1;
            }
            let refusal = exchange(&mut socket, &stale, settings.response_bytes);
            assert_eq!(
                field(&refusal, &["result", "value", "error", "code"]).as_str(),
                Some("stale_predecessor")
            );
        }
        let response = exchange(&mut socket, &command, settings.response_bytes);
        drop(socket);
        let mut socket = connect(&settings);
        let retry = exchange(&mut socket, &command, settings.response_bytes);
        let later = exchange(
            &mut socket,
            &next(&actor, OPERATION + 1),
            settings.response_bytes,
        );
        (plan, response, retry, later)
    });
    let started = Instant::now();
    while !client.is_finished() {
        service.checkpoint();
        assert!(started.elapsed() < Duration::from_secs(20));
        pause(1);
    }
    let (plan, response, retry, later) = client.join().unwrap();
    assert_eq!(
        retry, response,
        "reconnection cannot repeat the original refund"
    );
    let cancelled = stage == Stage::Authorized && funding != Funding::OneShort;
    let plan = field(&plan, &["result", "value", "knowledge", "value"]);
    assert_eq!(plan.get("can_cancel").unwrap().as_bool(), Some(cancelled));
    let expected_block = match stage {
        Stage::Dispatching | Stage::Unknown => Some("already_dispatched"),
        Stage::Confirmed => Some("terminal"),
        Stage::Authorized if funding == Funding::OneShort => Some("numerical_replay_limit"),
        Stage::Authorized => None,
    };
    assert_eq!(plan.get("block_reason").unwrap().as_str(), expected_block);
    if cancelled {
        assert_eq!(
            field(&response, &["result", "value", "knowledge", "state"]).as_str(),
            Some("known")
        );
        assert_eq!(
            field(
                &response,
                &["result", "value", "knowledge", "value", "stage"]
            )
            .as_str(),
            Some("cancelled")
        );
        assert_eq!(
            number(
                &response,
                &["result", "value", "knowledge", "value", "refunded_units"]
            ),
            units
        );
    } else {
        assert_eq!(
            field(&response, &["result", "value", "error", "code"]).as_str(),
            Some(if stage == Stage::Authorized {
                "capacity"
            } else {
                "unsupported"
            })
        );
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
    }
    let later = field(&later, &["result", "value", "knowledge", "value"]);
    assert_eq!(later.get("can_cancel").unwrap().as_bool(), Some(false));
    assert_eq!(
        later.get("block_reason").unwrap().as_str(),
        if cancelled {
            Some("terminal")
        } else {
            expected_block
        }
    );
    let after = {
        let host = driver.supervisor().host().unwrap();
        let after = host.inspect();
        assert_eq!(after.revision, before.revision + u64::from(cancelled));
        assert_eq!(
            after.control.ledger.stages[&attempt],
            if cancelled {
                ActionState::Cancelled
            } else {
                before.control.ledger.stages[&attempt]
            }
        );
        let refund = if cancelled { units } else { 0 };
        assert_eq!(
            after.control.ledger.reserved + refund,
            before.control.ledger.reserved
        );
        assert_eq!(
            after.control.ledger.available,
            before.control.ledger.available + refund
        );
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(after.control.ledger.elapsed, before.control.ledger.elapsed);
        assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch);
        assert_eq!(after.executions, before.executions);
        assert_eq!(after.payload, before.payload);
        assert!(after.stop.is_none());
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
        let current = host.stream_snapshot().unwrap();
        assert_eq!(current.published, stream.published);
        assert_eq!(current.confirmed, stream.confirmed);
        if cancelled {
            assert!(current.pending.is_none());
        }
        if !cancelled {
            assert_eq!(after, before);
        }
        after
    };
    assert_eq!(config.source.status(), source_work);
    service.retire();
    custody.retain_driver(&driver, Ok(())).unwrap();
    let saved = topology_fixture::checkpoint(&root, 1);
    assert_eq!(saved.history_anchor().revision(), after.revision);
    assert_eq!(saved.work(), source_cut.work());
    assert_eq!(saved.last_operation(), source_cut.last_operation());
    assert_eq!(saved.expected(), source_cut.expected());
    assert_eq!(saved.available(), source_cut.available());
    assert_eq!(saved.topology_bytes(), source_cut.topology_bytes());
    assert_eq!(saved.inventory_bytes(), source_cut.inventory_bytes());
    assert!(!config.source.path().exists());
    assert!(!root.0.join("live-1.json").exists());
    assert!(!root.0.join("inventory-1.json").exists());
    assert!(!selection.settings.socket.exists());
}

#[test]
fn native_topology_cancellation_releases_only_original_undispatched_message_or_finish_reservations()
{
    for accounted in [false, true] {
        for finishing in [false, true] {
            exercise(accounted, finishing, Stage::Authorized, Funding::Exact);
        }
    }
}

#[test]
fn native_topology_cancellation_never_refunds_dispatched_unknown_or_confirmed_effects() {
    for finishing in [false, true] {
        for stage in [Stage::Dispatching, Stage::Unknown, Stage::Confirmed] {
            exercise(true, finishing, stage, Funding::Exact);
        }
    }
}

#[test]
fn native_topology_cancellation_requires_its_complete_original_numerical_replay_allowance() {
    exercise(true, true, Stage::Authorized, Funding::OneShort);
}

#[test]
fn stale_native_cancellation_leaves_the_original_operation_available_for_the_exact_predecessor() {
    exercise(false, false, Stage::Authorized, Funding::Stale);
}

pub(super) fn cancel_waiting(actor: &Profile, settings: &Settings, socket: &mut UnixStream) {
    let plan = exchange(socket, &next(actor, OPERATION), settings.response_bytes);
    assert_eq!(
        field(
            &plan,
            &["result", "value", "knowledge", "value", "can_cancel"]
        )
        .as_bool(),
        Some(true)
    );
    let command = command(actor, &plan, OPERATION);
    let receipt = exchange(socket, &command, settings.response_bytes);
    assert_eq!(
        field(
            &receipt,
            &["result", "value", "knowledge", "value", "stage"]
        )
        .as_str(),
        Some("cancelled")
    );
    socket.shutdown(Shutdown::Both).unwrap();
    *socket = connect(settings);
    assert_eq!(exchange(socket, &command, settings.response_bytes), receipt);
}

#[test]
fn authenticated_native_topology_cancellation_interrupts_human_wait_without_acquiring_publication()
{
    for cancel in [false, true] {
        let root = Root::new();
        let config = topology_fixture::configured_at(&root, 0);
        let native = inputs(&root, &config);
        let (actor, _) = profiles(&root, &config);
        let history = retained(&config, &root, false);
        let topology = mediated::Selection::read(
            &config,
            &topology_fixture::creation(&root),
            false,
            Some(&history),
            None,
        )
        .unwrap();
        let mut settings = cancellation_settings(&root, &actor, 1024, 1024);
        settings.inspection_queries = 2;
        let operator = native_operator::Selection::new(settings, REGISTRATION).unwrap();
        let store = config.store.clone();
        let profile = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let action = cancel.then_some(cancel_waiting as fn(&Profile, &Settings, &mut UnixStream));
        let (result, response, packet) = run_selected_control(
            &root,
            config,
            native,
            &history,
            &topology,
            0,
            Behavior::Approve,
            Some(operator),
            action,
        );
        result.unwrap();
        let expected = if cancel {
            ActorOutcome::CancelledBeforeDispatch
        } else {
            ActorOutcome::Executed
        };
        assert!(matches!(response.result, Ok(Knowledge::Known { value, .. }) if value == expected));
        let progress =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
                .unwrap();
        assert_eq!(progress.publication.executions, u64::from(!cancel));
        assert_eq!(progress.publication.control.ledger.reserved, 0);
        assert_eq!(
            progress.publication.control.ledger.charged,
            if cancel {
                0
            } else {
                packet.action().spec().units
            }
        );
        assert!(progress.publication.stop.is_none());
        assert_eq!(progress.numerical.numerical.position, 4);
        assert_eq!(progress.numerical.numerical.sampled_draws, 2);
        let saved = topology_fixture::checkpoint(&root, 1);
        assert_eq!(
            saved.history_anchor().revision(),
            progress.publication.revision
        );
        assert_eq!(saved.work().checks, if cancel { 1 } else { 2 });
    }
}
