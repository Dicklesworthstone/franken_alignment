//! Live receipt settlement on the original topology-bound generated owner.
//! The endpoint executes only after actual reference helper and human approval.
//! These synthetic weights establish protocol boundaries, not detector quality.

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
use fa_reference::tower::publication::{PublicationLimits, PublicationTower};

fn resolution_settings(
    root: &Root,
    actor: &Profile,
    events: usize,
    numerical: Option<usize>,
) -> Settings {
    let numerical = numerical.map_or_else(String::new, |events| {
        format!(r#", "numerical_replay_events":{events}"#)
    });
    settings_with(
        root,
        actor,
        0,
        &format!(
            r#", "resolution":{{"queries":3,"operations":1,"max_replay_events":{events},
            "authority":"reconcile_existing_receipts"{numerical}}}"#,
        ),
    )
}

/// Retain a real dispatched Message or Finish and its original source contract.
/// A missing receipt is observed before optional execution, so the broker is
/// genuinely Unknown even when the endpoint subsequently records the effect.
pub(in crate::workflow::actor_service::native) fn prepare_unknown(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    config: &mut Config,
    native: &Inputs,
    finishing: bool,
    published: bool,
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
    let text = host.decoder_text_progress(native.generation).unwrap();
    assert_eq!(text.bytes().unwrap(), b"A");
    let message = FileTextMessageRequest {
        request: 91,
        generation: native.generation,
        generation_revision: text.generation_revision(),
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(10_000),
    };
    host.submit_decoder_text_message(host.revision(), message, captured.snapshot().clone())
        .unwrap();
    if !finishing {
        return dispatch(host, human, config, 91, &captured, published, true);
    }
    let first = dispatch(host, human, config, 91, &captured, true, false);
    assert!(matches!(
        host.reconcile(host.revision(), first).unwrap(),
        Reconciliation::Resolved(EndpointOutcome::Executed { .. })
    ));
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
    let attempt = dispatch(host, human, config, 92, &captured, published, true);
    assert_eq!(
        host.decoder_inspection().unwrap().numerical,
        numerical,
        "Finish must not draw another token"
    );
    attempt
}

fn dispatch(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    config: &Config,
    request: u64,
    captured: &EvidenceSnapshot,
    published: bool,
    unknown: bool,
) -> u64 {
    let FileRequestDisposition::Admitted { attempt, .. } =
        host.request_status(request).unwrap().disposition
    else {
        panic!("source-bound generated request was not admitted");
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
    if unknown {
        assert_eq!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::AwaitingResolution
        );
    }
    if published {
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
    }
    attempt
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Exact,
    OneShort,
    Stale,
}

fn exercise(accounted: bool, finishing: bool, published: bool, work: Work, late_failure: bool) {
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
    let topology_bytes = fs::read(root.0.join("live-1.json")).unwrap();
    let inventory_bytes = fs::read(root.0.join("inventory-1.json")).unwrap();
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
    let attempt = prepare_unknown(
        &mut driver.supervisor_mut().host_mut().unwrap(),
        &human,
        &mut config,
        &native,
        finishing,
        published,
    );
    let (before, numerical, stream, text, source, expected, source_cut) = {
        let host = driver.supervisor().host().unwrap();
        let state = host.inspect();
        let status = host.request_status(actor.request).unwrap();
        assert_eq!(state.control.ledger.stages[&attempt], ActionState::Unknown);
        assert_eq!(
            state.executions,
            u64::from(finishing) + u64::from(published)
        );
        assert!(state.control.ledger.charged > 0);
        assert!(host.request_resolution(actor.request).unwrap().is_none());
        let expected = FileHoldDiagnosisBasis {
            scope: actor.scope,
            request: actor.request,
            request_generation: status.generation,
            attempt,
            journal_revision: state.revision,
            control_sequence: state.control.sequence,
            recorded_at: state.control.ledger.elapsed,
        };
        (
            state,
            host.decoder_inspection().unwrap(),
            host.stream_snapshot().unwrap(),
            host.decoder_text_progress(native.generation).unwrap(),
            host.file_source_status().unwrap(),
            expected,
            driver
                .topology()
                .unwrap()
                .checkpoint(&host, &topology_bytes, &inventory_bytes)
                .unwrap(),
        )
    };
    let source_work = config.source.status();
    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let events = usize::try_from(before.revision).unwrap() + 1;
    let settings = resolution_settings(
        &root,
        &actor,
        events,
        Some(if work == Work::OneShort {
            events - 1
        } else {
            events
        }),
    );
    let selection = native_operator::Selection::new(settings, REGISTRATION).unwrap();
    selection.check(&config, &actor, &peers).unwrap();
    topology
        .check_services(Some(&selection), None, evaluation.as_ref())
        .unwrap();
    topology
        .check_resident_services(Some(&selection), None, evaluation.as_ref())
        .unwrap();
    assert!(
        selection.check_recorded().is_err(),
        "live resolution must not admit mutation in recorded receipt-only recovery"
    );
    let address = PublicationTower::new_generated_observer(
        mount(&actor),
        port.clone(),
        PublicationLimits::default(),
    )
    .unwrap()
    .request_address(actor.request)
    .unwrap();
    let mut next = TowerRequest::new("native-topology-receipt-plan", address.clone(), Verb::Next);
    next.arguments = ReadArguments::ResolutionNext { operation: 1701 };
    let mut command = TowerRequest::new("resolve-1701", address, Verb::Resolve);
    command.idempotency_key = Some("1701".into());
    command.arguments = ReadArguments::Resolve {
        operation: 1701,
        expected,
    };
    let mut service = selection.start(&actor, port, &driver, &deadline).unwrap();

    // Receipt settlement needs the original endpoint and retained owner only.
    // Neither missing evidence nor a missing live graph may trigger a new read
    // or publication, or turn a missing receipt into proof of nonexecution.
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
        let plan = exchange(&mut socket, &next, settings.response_bytes);
        if work != Work::OneShort {
            let encoded = encode_request(&command).unwrap();
            assert_eq!(
                field(&plan, &["result", "value", "knowledge", "value", "action"]),
                &strict_json::parse(encoded.as_bytes(), KNOWLEDGE_JSON_LIMITS).unwrap()
            );
        }
        if work == Work::Stale {
            let mut stale = command.clone();
            if let ReadArguments::Resolve { expected, .. } = &mut stale.arguments {
                expected.control_sequence += 1;
            }
            let refused = exchange(&mut socket, &stale, settings.response_bytes);
            assert_eq!(
                field(&refused, &["result", "value", "error", "code"]).as_str(),
                Some("stale_predecessor")
            );
        }
        let response = exchange(&mut socket, &command, settings.response_bytes);
        drop(socket);
        let mut socket = connect(&settings);
        let retry = exchange(&mut socket, &command, settings.response_bytes);
        next.operation_id = "after-native-receipt".into();
        next.arguments = ReadArguments::ResolutionNext { operation: 1702 };
        let later = exchange(&mut socket, &next, settings.response_bytes);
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
        "reconnection must keep the original receipt and spending"
    );
    let paid = work != Work::OneShort;
    let plan = field(&plan, &["result", "value", "knowledge", "value"]);
    assert_eq!(plan.get("can_reconcile").unwrap().as_bool(), Some(paid));
    if paid {
        assert!(plan.get("block_reason").unwrap().is_null());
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
            Some(if published { "confirmed" } else { "unknown" })
        );
        if !published {
            assert_eq!(
                field(
                    &response,
                    &["result", "value", "knowledge", "value", "outcome", "kind"]
                )
                .as_str(),
                Some("awaiting_resolution")
            );
        }
    } else {
        assert_eq!(
            plan.get("block_reason").unwrap().as_str(),
            Some("numerical_replay_limit")
        );
        assert!(plan.get("action").unwrap().is_null());
        assert_eq!(
            field(&response, &["result", "value", "error", "code"]).as_str(),
            Some("capacity")
        );
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
    }
    let later = field(&later, &["result", "value", "knowledge", "value"]);
    assert!(!later.get("can_reconcile").unwrap().as_bool().unwrap());
    assert_eq!(
        later.get("block_reason").unwrap().as_str(),
        Some(if !paid {
            "numerical_replay_limit"
        } else if published {
            "terminal"
        } else {
            "replay_limit"
        })
    );
    let after = {
        let host = driver.supervisor().host().unwrap();
        let after = host.inspect();
        assert_eq!(after.revision, before.revision + u64::from(paid));
        assert_eq!(
            after.control.ledger.stages[&attempt],
            if paid && published {
                ActionState::Confirmed
            } else {
                ActionState::Unknown
            }
        );
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(
            after.control.ledger.available,
            before.control.ledger.available
        );
        assert_eq!(
            after.control.ledger.reserved,
            before.control.ledger.reserved
        );
        assert_eq!(
            (after.executions, &after.payload),
            (before.executions, &before.payload)
        );
        assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch);
        let mut original_numerical = numerical;
        original_numerical.journal_revision = after.revision;
        assert_eq!(host.decoder_inspection().unwrap(), original_numerical);
        let current_text = host.decoder_text_progress(native.generation).unwrap();
        assert_eq!(current_text.command(), text.command());
        assert_eq!(
            current_text.generation_revision(),
            text.generation_revision()
        );
        assert_eq!(current_text.bytes().unwrap(), text.bytes().unwrap());
        assert_eq!(current_text.numerical().tokens(), text.numerical().tokens());
        assert_eq!(host.file_source_status().unwrap(), source);
        let current_stream = host.stream_snapshot().unwrap();
        assert_eq!(current_stream.published, stream.published);
        if paid && published {
            assert_eq!(current_stream.confirmed, stream.published);
            assert!(current_stream.pending.is_none());
        } else {
            assert_eq!(current_stream.confirmed, stream.confirmed);
            assert_eq!(current_stream.pending, Some(attempt));
        }
        after
    };
    assert_eq!(config.source.status(), source_work);
    service.retire();
    let result = custody.retain_driver(
        &driver,
        if late_failure {
            Err("prior workflow error after acknowledged original Resolve".to_owned())
        } else {
            Ok(())
        },
    );
    assert_eq!(result.is_err(), late_failure);
    let retained = topology_fixture::checkpoint(&root, 1);
    assert_eq!(retained.history_anchor().revision(), after.revision);
    assert_eq!(retained.work(), source_cut.work());
    assert_eq!(retained.last_operation(), source_cut.last_operation());
    assert_eq!(retained.expected(), source_cut.expected());
    assert_eq!(retained.available(), source_cut.available());
    assert_eq!(retained.topology_bytes(), source_cut.topology_bytes());
    assert_eq!(retained.inventory_bytes(), source_cut.inventory_bytes());
    for path in [
        config.source.path().to_path_buf(),
        root.0.join("live-1.json"),
        root.0.join("inventory-1.json"),
    ] {
        assert!(!path.exists());
    }
    assert!(!selection.settings.socket.exists());
}

#[test]
fn live_topology_resolution_settles_original_messages_and_finish_with_exact_paid_work() {
    for accounted in [false, true] {
        for finishing in [false, true] {
            for published in [false, true] {
                exercise(accounted, finishing, published, Work::Exact, false);
            }
        }
    }
}

#[test]
fn live_topology_resolution_refuses_short_replay_without_mutating_or_refunding_the_owner() {
    for published in [false, true] {
        exercise(true, true, published, Work::OneShort, false);
    }
}

#[test]
fn stale_live_resolution_keeps_the_original_operation_and_paid_work_for_a_correct_request() {
    exercise(true, false, true, Work::Stale, false);
}

#[test]
fn prior_workflow_error_retains_both_source_and_history_at_the_acknowledged_live_receipt_cut() {
    for published in [false, true] {
        exercise(false, true, published, Work::Exact, true);
    }
}

#[test]
fn live_resolution_grant_preserves_full_native_human_and_final_topology_checks() {
    for behavior in [
        Behavior::Approve,
        Behavior::Reject,
        Behavior::ChangeTopology,
    ] {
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
        let mut settings = resolution_settings(&root, &actor, 1024, Some(1024));
        settings.inspection_queries = 2;
        let operator = native_operator::Selection::new(settings, REGISTRATION).unwrap();
        let store = config.store.clone();
        let profile = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let (result, response, packet) = run_selected(
            &root,
            config,
            native,
            &history,
            &topology,
            0,
            behavior,
            Some(operator),
        );
        if behavior == Behavior::ChangeTopology {
            let error = result.unwrap_err();
            assert!(error.contains("the last wiring check failed"), "{error}");
        } else {
            result.unwrap();
        }
        let expected = behavior == Behavior::Approve;
        let expected_outcome = match behavior {
            Behavior::Approve => ActorOutcome::Executed,
            Behavior::Reject => ActorOutcome::CancelledBeforeDispatch,
            Behavior::ChangeTopology => ActorOutcome::ConfirmedNotExecuted,
            Behavior::Fence => unreachable!("this grant has no Fence authority"),
        };
        assert!(matches!(response.result,
            Ok(Knowledge::Known { value, .. }) if value == expected_outcome));
        let progress =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
                .unwrap();
        assert_eq!(progress.publication.executions, u64::from(expected));
        assert_eq!(progress.numerical.numerical.position, 4);
        assert_eq!(progress.numerical.numerical.sampled_draws, 2);
        assert_eq!(
            ReleaseFrame::decode(&packet.action().spec().payload)
                .unwrap()
                .message(),
            Some("A")
        );
        let retained = topology_fixture::checkpoint(&root, 1);
        assert_eq!(
            retained.work().checks,
            if behavior == Behavior::Reject { 1 } else { 2 }
        );
        if behavior == Behavior::ChangeTopology {
            assert!(!retained.available());
        }
    }
}

#[test]
fn native_topology_resolution_requires_its_explicit_numerical_budget_before_startup() {
    let root = Root::new();
    let config = topology_fixture::configured_at(&root, 0);
    let (actor, peers) = profiles(&root, &config);
    let history = retained(&config, &root, false);
    let topology = mediated::Selection::read(
        &config,
        &topology_fixture::creation(&root),
        false,
        Some(&history),
        None,
    )
    .unwrap();
    let bytes = fs::read(config.source.path()).unwrap();
    let work = config.source.status();
    let unpaid = resolution_settings(&root, &actor, 1024, None);
    let error = native_operator::Selection::new(unpaid, REGISTRATION)
        .err()
        .unwrap();
    assert!(
        error.contains("explicit numerical replay budget"),
        "{error}"
    );
    let paid = native_operator::Selection::new(
        resolution_settings(&root, &actor, 1024, Some(1024)),
        REGISTRATION,
    )
    .unwrap();
    paid.check(&config, &actor, &peers).unwrap();
    topology.check_services(Some(&paid), None, None).unwrap();
    topology
        .check_resident_services(Some(&paid), None, None)
        .unwrap();
    assert!(paid.check_recorded().is_err());
    assert_eq!(config.source.status(), work);
    assert_eq!(fs::read(config.source.path()).unwrap(), bytes);
    for path in [
        &config.store,
        &paid.settings.socket,
        &root.0.join("history-1.bin"),
        &root.0.join("source-1.bin"),
    ] {
        assert!(!path.exists());
    }
}
