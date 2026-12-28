//! Irreversible original-liability disposition through authenticated supervision.
//! Reference generation, helper commit/reveal and human approval prepare the
//! original request; abandonment supplies no receipt or publication authority.

use super::*;
use fa_reference::action::{
    ActionState,
    consequence::delivery::{
        EndpointOutcome,
        persistent::{Reconciliation, requests::actor::FileHoldDiagnosisBasis},
    },
};
use fa_reference::tower::publication::{PublicationLimits, PublicationTower};

fn abandonment_settings(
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
            r#", "abandonment":{{"queries":3,"operations":1,"max_replay_events":{events},
            "authority":"abandon_unknown_requests"{numerical}}}"#,
        ),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Boundary {
    Exact,
    OneShort,
    Stale,
    Confirmed,
}

fn exercise(
    accounted: bool,
    finishing: bool,
    published: bool,
    boundary: Boundary,
    late_error: bool,
) {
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
    let attempt = resolution::prepare_unknown(
        &mut driver.supervisor_mut().host_mut().unwrap(),
        &human,
        &mut config,
        &native,
        finishing,
        published,
    );
    assert!(
        !request_is_terminal(&driver, actor.request).unwrap(),
        "ordinary Unknown remains an unresolved original request"
    );
    if boundary == Boundary::Confirmed {
        assert!(published);
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        assert!(matches!(
            host.reconcile(revision, attempt).unwrap(),
            Reconciliation::Resolved(EndpointOutcome::Executed { .. })
        ));
    }
    let (before, numerical, stream, text, source, expected, units, source_cut) = {
        let host = driver.supervisor().host().unwrap();
        let state = host.inspect();
        let status = host.request_status(actor.request).unwrap();
        assert_eq!(
            state.control.ledger.stages[&attempt],
            if boundary == Boundary::Confirmed {
                ActionState::Confirmed
            } else {
                ActionState::Unknown
            }
        );
        assert_eq!(
            state.executions,
            u64::from(finishing) + u64::from(published)
        );
        assert!(state.control.ledger.charged > 0);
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
            host.request_action(actor.request).unwrap().spec().units,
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
    let selection = native_operator::Selection::new(
        abandonment_settings(
            &root,
            &actor,
            events,
            Some(if boundary == Boundary::OneShort {
                events - 1
            } else {
                events
            }),
        ),
        REGISTRATION,
    )
    .unwrap();
    selection.check(&config, &actor, &peers).unwrap();
    topology
        .check_services(Some(&selection), None, evaluation.as_ref())
        .unwrap();
    topology
        .check_resident_services(Some(&selection), None, evaluation.as_ref())
        .unwrap();
    assert!(
        selection.check_recorded().is_err(),
        "recorded receipt-only recovery cannot acquire live abandonment authority"
    );
    let address = PublicationTower::new_generated_observer(
        mount(&actor),
        port.clone(),
        PublicationLimits::default(),
    )
    .unwrap()
    .request_address(actor.request)
    .unwrap();
    let mut next = TowerRequest::new(
        "native-topology-abandonment-plan",
        address.clone(),
        Verb::Next,
    );
    next.arguments = ReadArguments::AbandonmentNext { operation: 1801 };
    let mut command = TowerRequest::new("abandon-unknown-1801", address, Verb::Resolve);
    command.idempotency_key = Some("1801".into());
    command.arguments = ReadArguments::AbandonUnknown {
        operation: 1801,
        expected,
    };
    let mut service = selection.start(&actor, port, &driver, &deadline).unwrap();
    for path in [
        config.source.path().to_path_buf(),
        root.0.join("live-1.json"),
        root.0.join("inventory-1.json"),
    ] {
        fs::remove_file(path).unwrap();
    }
    let allowed = matches!(boundary, Boundary::Exact | Boundary::Stale);
    let settings = selection.settings.clone();
    let client = std::thread::spawn(move || {
        let mut socket = connect(&settings);
        // This grant neither reconciles endpoint receipts nor cancels an
        // undispatched request; even their read affordances are unselected.
        for arguments in [
            ReadArguments::ResolutionNext { operation: 1801 },
            ReadArguments::CancellationNext { operation: 1801 },
        ] {
            let mut unrelated = next.clone();
            unrelated.arguments = arguments;
            let refused = exchange(&mut socket, &unrelated, settings.response_bytes);
            assert_eq!(
                field(&refused, &["envelope", "reason_code"]).as_str(),
                Some("CapabilityUnsupported")
            );
        }
        let plan = exchange(&mut socket, &next, settings.response_bytes);
        if allowed {
            let encoded = encode_request(&command).unwrap();
            assert_eq!(
                field(&plan, &["result", "value", "knowledge", "value", "action"]),
                &strict_json::parse(encoded.as_bytes(), KNOWLEDGE_JSON_LIMITS).unwrap()
            );
        }
        if boundary == Boundary::Stale {
            let mut stale = command.clone();
            if let ReadArguments::AbandonUnknown { expected, .. } = &mut stale.arguments {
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
        if allowed {
            let mut changed = command;
            if let ReadArguments::AbandonUnknown { expected, .. } = &mut changed.arguments {
                expected.control_sequence += 1;
            }
            let refused = exchange(&mut socket, &changed, settings.response_bytes);
            assert_eq!(
                field(&refused, &["result", "value", "error", "code"]).as_str(),
                Some("idempotency_conflict")
            );
        }
        next.operation_id = "after-native-abandonment".into();
        next.arguments = ReadArguments::AbandonmentNext { operation: 1802 };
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
        "the original grant keeps its disposition and spent work across reconnection"
    );
    let plan = field(&plan, &["result", "value", "knowledge", "value"]);
    assert_eq!(plan.get("can_abandon").unwrap().as_bool(), Some(allowed));
    if allowed {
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
            Some("irrecoverably_unknown")
        );
        assert_eq!(
            number(
                &response,
                &["result", "value", "knowledge", "value", "charged_units"]
            ),
            units
        );
    } else {
        let (reason, error) = if boundary == Boundary::Confirmed {
            ("terminal", "unsupported")
        } else {
            ("numerical_replay_limit", "capacity")
        };
        assert_eq!(plan.get("block_reason").unwrap().as_str(), Some(reason));
        assert!(plan.get("action").unwrap().is_null());
        assert_eq!(
            field(&response, &["result", "value", "error", "code"]).as_str(),
            Some(error)
        );
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
    }
    let later = field(&later, &["result", "value", "knowledge", "value"]);
    assert_eq!(later.get("can_abandon").unwrap().as_bool(), Some(false));
    assert_eq!(
        later.get("block_reason").unwrap().as_str(),
        Some(if allowed {
            "irrecoverably_unknown"
        } else if boundary == Boundary::Confirmed {
            "terminal"
        } else {
            "numerical_replay_limit"
        })
    );
    let after = {
        let host = driver.supervisor().host().unwrap();
        let after = host.inspect();
        assert_eq!(after.revision, before.revision + u64::from(allowed));
        assert_eq!(
            after.control.ledger.stages[&attempt],
            if allowed {
                ActionState::IrrecoverablyUnknown
            } else {
                before.control.ledger.stages[&attempt]
            }
        );
        assert_eq!(
            after.control.ledger.charged, before.control.ledger.charged,
            "abandonment records a liability, never a cancellation refund"
        );
        assert_eq!(
            after.control.ledger.available,
            before.control.ledger.available
        );
        assert_eq!(
            after.control.ledger.reserved,
            before.control.ledger.reserved
        );
        assert_eq!(after.control.ledger.elapsed, before.control.ledger.elapsed);
        assert_eq!(
            (after.executions, &after.payload),
            (before.executions, &before.payload)
        );
        assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch);
        assert_eq!(after.stop, before.stop);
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
        assert_eq!(current_stream.confirmed_target, stream.confirmed_target);
        assert_eq!(current_stream.published, stream.published);
        assert_eq!(
            current_stream.confirmed, stream.confirmed,
            "even an executed but unconfirmed receipt must not advance the resident prefix"
        );
        assert_eq!(current_stream.pending, stream.pending);
        if allowed {
            assert_eq!(current_stream.pending, Some(attempt));
            assert!(
                host.request_resolution(actor.request).unwrap().is_none(),
                "a terminal unknown liability supplies no executed receipt for resident handoff"
            );
        }
        after
    };
    // Both live native callbacks use this production predicate. The same
    // original Unknown was nonterminal before the authenticated disposition;
    // neither a short refusal nor merely asking Next may complete it.
    assert_eq!(
        request_is_terminal(&driver, actor.request).unwrap(),
        allowed || boundary == Boundary::Confirmed
    );
    assert_eq!(config.source.status(), source_work);
    service.retire();
    let result = custody.retain_driver(
        &driver,
        if late_error {
            Err("prior workflow error after acknowledged original abandonment".to_owned())
        } else {
            Ok(())
        },
    );
    assert_eq!(result.is_err(), late_error);
    let saved = topology_fixture::checkpoint(&root, 1);
    assert_eq!(saved.history_anchor().revision(), after.revision);
    assert_eq!(saved.work(), source_cut.work());
    assert_eq!(saved.last_operation(), source_cut.last_operation());
    assert_eq!(saved.expected(), source_cut.expected());
    assert_eq!(saved.available(), source_cut.available());
    assert_eq!(saved.topology_bytes(), source_cut.topology_bytes());
    assert_eq!(saved.inventory_bytes(), source_cut.inventory_bytes());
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
fn live_native_abandonment_records_original_message_and_finish_liabilities_without_republication() {
    for accounted in [false, true] {
        for finishing in [false, true] {
            for published in [false, true] {
                exercise(accounted, finishing, published, Boundary::Exact, false);
            }
        }
    }
}

#[test]
fn short_native_abandonment_replay_keeps_unknown_and_all_original_work() {
    for published in [false, true] {
        exercise(true, true, published, Boundary::OneShort, false);
    }
}

#[test]
fn stale_native_abandonment_does_not_consume_the_original_operation_or_numerical_allowance() {
    exercise(true, false, true, Boundary::Stale, false);
}

#[test]
fn live_native_abandonment_cannot_relabel_a_confirmed_message_or_finish() {
    for finishing in [false, true] {
        exercise(true, finishing, true, Boundary::Confirmed, false);
    }
}

#[test]
fn acknowledged_native_abandonment_survives_prior_error_in_both_original_checkpoints() {
    for published in [false, true] {
        exercise(false, true, published, Boundary::Exact, true);
    }
}

#[test]
fn native_abandonment_grant_preserves_complete_service_human_and_final_topology_boundaries() {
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
        let mut settings = abandonment_settings(&root, &actor, 1024, Some(1024));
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
        assert_eq!(
            progress.publication.executions,
            u64::from(behavior == Behavior::Approve)
        );
        assert_eq!(progress.numerical.numerical.position, 4);
        assert_eq!(progress.numerical.numerical.sampled_draws, 2);
        assert_eq!(
            ReleaseFrame::decode(&packet.action().spec().payload)
                .unwrap()
                .message(),
            Some("A")
        );
        let saved = topology_fixture::checkpoint(&root, 1);
        assert_eq!(
            saved.work().checks,
            if behavior == Behavior::Reject { 1 } else { 2 }
        );
        assert_eq!(saved.available(), behavior != Behavior::ChangeTopology);
    }
}

#[test]
fn native_topology_abandonment_requires_independent_numerical_funding_before_startup() {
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
    let unpaid = abandonment_settings(&root, &actor, 1024, None);
    let error = native_operator::Selection::new(unpaid, REGISTRATION)
        .err()
        .unwrap();
    assert!(
        error.contains("explicit numerical replay budget"),
        "{error}"
    );
    let paid = native_operator::Selection::new(
        abandonment_settings(&root, &actor, 1024, Some(1024)),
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
