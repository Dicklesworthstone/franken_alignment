//! Native operator requests retain the original typed stream, owner and keys.
//! Synthetic histories test protocol boundaries, not latency or deployment.
use super::*;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileActorSupervisor, FileStreamResetBlockReason as Block, FileStreamResetBudget,
    FileStreamResetError as ResetError, FileStreamResetOutcome as Outcome, FileStreamResetPlan,
    FileStreamResetReceipt, FileStreamResetRequest, FileStreamResetSelection,
    FileSupervisorStreamResetGrant, FileSupervisorStreamResetPort,
};
use fa_reference::action::consequence::oversight::actor::Knowledge;
use fa_reference::address_resolver::{Address, CallerScope, Noun};
use fa_reference::knowledge_surface::KNOWLEDGE_JSON_LIMITS;
use fa_reference::strict_json;
use fa_reference::tower::publication::{
    OperatorCapabilityKind, PublicationLimits, PublicationResponse, PublicationResult,
    PublicationTower,
};
use fa_reference::tower::{
    ReadArguments, TowerAccess, TowerRequest, Verb, decode_request, encode_request,
};
use fa_reference::typestate_cx::PurposeTag;

type Supervisor = FileActorSupervisor<FileOversight>;

struct Live {
    tower: PublicationTower,
    supervisor: Supervisor,
    port: FileSupervisorStreamResetPort,
    grant: FileSupervisorStreamResetGrant,
    maximum: usize,
}

fn mount() -> Address {
    Address::new("1", Noun::Run, "3", Some(41)).unwrap()
}

fn access(operator: bool, permit: bool) -> TowerAccess {
    TowerAccess::new(
        CallerScope::full_tenant_access("1"),
        operator,
        if permit {
            vec![PurposeTag::Permit]
        } else {
            Vec::new()
        },
        0,
    )
}

fn mounted(host: FileOversight, operations: usize, funded_operations: usize) -> Live {
    let maximum = usize::try_from(host.revision()).unwrap() + 8;
    let (actor, supervisor) = host.into_generated_text_actor_gateway().unwrap();
    let (port, grant) = supervisor
        .decoder_stream_reset_port(
            1024,
            operations,
            maximum,
            maximum * funded_operations,
            budget(),
        )
        .unwrap();
    let mut tower = PublicationTower::new_generated_control_operator(
        mount(),
        actor,
        PublicationLimits::default(),
    )
    .unwrap();
    tower.set_stream_reset(Some(port.clone())).unwrap();
    Live {
        tower,
        supervisor,
        port,
        grant,
        maximum,
    }
}

fn selected(
    host: &FileOversight,
    checkpoint: u64,
    first_incident: u64,
    operation: u64,
) -> FileStreamResetSelection {
    let control = instruction(host, operation);
    FileStreamResetSelection::new(
        checkpoint,
        first_incident,
        control.binding,
        control.retained_targets,
        budget(),
    )
    .unwrap()
}

fn query(operation: u64, selection: FileStreamResetSelection) -> TowerRequest {
    let mut query = TowerRequest::new("select-native-reset", mount(), Verb::Next);
    query.arguments = ReadArguments::StreamResetNext {
        operation,
        selection,
    };
    query
}

fn exchange(tower: &mut PublicationTower, request: &TowerRequest) -> PublicationResponse {
    let encoded = encode_request(request).unwrap();
    assert_eq!(decode_request(encoded.as_bytes()).unwrap(), *request);
    let response = tower.exchange(&access(true, true), encoded.as_bytes());
    strict_json::parse(
        response.to_json().unwrap().as_bytes(),
        KNOWLEDGE_JSON_LIMITS,
    )
    .unwrap();
    response
}

fn plan(response: &PublicationResponse) -> FileStreamResetPlan {
    let PublicationResult::StreamResetNext(linked) = &response.result else {
        panic!("native stream reset plan expected: {response:?}");
    };
    let Ok(Knowledge::Known { value, basis }) = linked.native() else {
        panic!("original owner plan expected: {response:?}");
    };
    assert_eq!(value.basis(), *basis);
    value.clone()
}

fn action(response: &PublicationResponse) -> TowerRequest {
    let PublicationResult::StreamResetNext(linked) = &response.result else {
        panic!("linked reset action expected: {response:?}");
    };
    linked.action().unwrap().unwrap()
}

fn receipt(response: &PublicationResponse) -> FileStreamResetReceipt {
    let PublicationResult::StreamReset(linked) = &response.result else {
        panic!("native stream reset progress expected: {response:?}");
    };
    let Ok(Knowledge::Known { value, basis }) = linked.native() else {
        panic!("original reset receipt expected: {response:?}");
    };
    assert_eq!(
        value.after().unwrap_or(linked.attempted().expected()),
        *basis
    );
    assert!(!response.envelope.retry_safe);
    value.clone()
}

fn enqueue(live: &mut Live, operation: u64, selection: FileStreamResetSelection) -> TowerRequest {
    let response = exchange(&mut live.tower, &query(operation, selection));
    assert!(plan(&response).can_reset(), "{response:?}");
    let reset_action = action(&response);
    assert_eq!(
        receipt(&exchange(&mut live.tower, &reset_action)).outcome(),
        Outcome::Pending
    );
    reset_action
}

fn native_request(action: &TowerRequest) -> FileStreamResetRequest {
    let ReadArguments::StreamReset { request } = &action.arguments else {
        panic!("complete native reset request expected");
    };
    request.clone()
}

fn learned_budget() -> fa_reference::action::consequence::activation::tensor::kv::decoder::monitoring::restart::KvRestartBudget{
    use fa_reference::action::consequence::activation::{
        monitor::learned::{LearnedMonitorBudget, model::LearnedAuditPreparationBudget},
        probe::learned::CheckedKvBudget,
        tensor::kv::{
            decoder::monitoring::{LearnedDecoderAllowance, restart::KvRestartBudget},
            model::learned::CompressionBudget,
        },
    };
    KvRestartBudget {
        cache_values: 1,
        audit: LearnedDecoderAllowance {
            preparation: LearnedAuditPreparationBudget {
                compression: CompressionBudget {
                    source_values: 1,
                    encoded_bytes: 1,
                    work_units: 1,
                },
                source_check: CheckedKvBudget {
                    source_values: 1,
                    encoded_bytes: 1,
                    reconstruction_products: 1,
                },
            },
            monitoring: LearnedMonitorBudget {
                encoded_bytes: 1,
                probe_coordinates: 1,
                reconstruction_products: 1,
                materialized_values: 1,
                refinements: 1,
            },
        },
    }
}

fn drive_to(
    live: &mut Live,
    root: &Directory,
    reset_action: &TowerRequest,
    wanted: Outcome,
    quantum: usize,
) -> FileStreamResetReceipt {
    let bytes = journal(root);
    let (before, numerical, recovery) = {
        let host = live.supervisor.host().unwrap();
        (
            host.inspect(),
            host.decoder_inspection().unwrap(),
            host.decoder_recovery_usage().unwrap(),
        )
    };
    let mut previous = receipt(&exchange(&mut live.tower, reset_action));
    let mut saw_ready = previous.outcome() == Outcome::CompletionReady;
    for _ in 0..live.maximum + 8 {
        let next = live
            .supervisor
            .advance_stream_reset(quantum)
            .unwrap()
            .unwrap();
        assert_eq!(receipt(&exchange(&mut live.tower, reset_action)), next);
        assert!(next.replayed_events() >= previous.replayed_events());
        assert!(next.replayed_events() - previous.replayed_events() <= quantum);
        assert!(next.replayed_events() <= live.maximum);
        let host = live.supervisor.host().unwrap();
        match next.outcome() {
            Outcome::PreparingCompletion | Outcome::CompletionReady => {
                saw_ready |= next.outcome() == Outcome::CompletionReady;
                assert_eq!(journal(root), bytes);
                assert_eq!(host.inspect(), before);
                assert_eq!(host.decoder_inspection().unwrap(), numerical);
                assert_eq!(host.decoder_recovery_usage().unwrap(), recovery);
                assert!(next.after().is_none() && next.completion().is_none());
            }
            Outcome::Completed => {
                assert!(
                    saw_ready,
                    "native finalization needs a separate ready return"
                );
                assert_eq!(
                    next.replayed_events(),
                    usize::try_from(next.request().expected().journal_revision).unwrap()
                );
                assert_eq!(
                    next.after().unwrap().journal_revision,
                    next.request().expected().journal_revision + 1
                );
                assert!(next.completion().is_some());
            }
            other => panic!("unexpected native reset phase {other:?}: {next:?}"),
        }
        if next.outcome() == wanted {
            return next;
        }
        assert_ne!(
            next.outcome(),
            Outcome::Completed,
            "missed required reset phase"
        );
        previous = next;
    }
    panic!("bounded native fixture did not reach {wanted:?}");
}

#[test]
fn tower_native_reset_preserves_confirmed_audience_then_fresh_message_and_finish() {
    let root = Directory::new();
    let (mut host, reviewer) = first(&root);
    let saved = capture(&mut host, 1);
    let captured = host.stream_snapshot().unwrap();
    let original_charge = captured.publication.control.ledger.charged;
    generate(&mut host, 8);
    let first_incident = frontier(&mut host, 800);
    let abandoned = submit(&mut host, 92, 8);
    let old_keys = review(&mut host, &reviewer, 92);
    let selection = selected(&host, saved.id(), first_incident, 900);
    let before = journal(&root);
    let mut live = mounted(host, 1, 1);

    let mut discovery = TowerRequest::new("discover-native-reset", mount(), Verb::Capabilities);
    discovery.arguments = ReadArguments::OperatorCapabilities;
    let response = exchange(&mut live.tower, &discovery);
    let PublicationResult::OperatorCapabilities(linked) = &response.result else {
        panic!("capability discovery expected");
    };
    let entry = linked
        .entries()
        .iter()
        .find(|entry| entry.kind() == OperatorCapabilityKind::StreamReset)
        .unwrap();
    assert!(entry.configured() && entry.route_connected() && entry.purpose_allowed());
    assert_eq!(live.grant.remaining_queries(), 1024);
    assert_eq!(
        live.grant.max_reset_budget(),
        FileStreamResetBudget::Native(budget())
    );
    let closed = exchange(&mut live.tower, &query(900, selection.clone()));
    assert_eq!(
        plan(&closed).block_reason(),
        Some(Block::OutsideOpportunity)
    );
    assert_eq!(journal(&root), before);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let reset_action = enqueue(&mut live, 900, selection);
    assert_eq!(journal(&root), before);
    assert_eq!(live.grant.remaining_operations(), 0);
    assert_eq!(live.grant.remaining_numerical_replay_events(), 0);
    let result = drive_to(&mut live, &root, &reset_action, Outcome::Completed, 1);
    let projected = result.completion().unwrap().as_ref().unwrap();
    {
        let mut host = live.supervisor.host_mut().unwrap();
        let original = host.decoder_reset_result(900).unwrap().unwrap();
        assert_eq!(projected.control(), &original.control);
        assert_eq!(projected.actor_revision(), original.actor_revision);
        assert_eq!(projected.position(), saved.info().position);
        assert!(original.control.restored);
        assert_eq!(
            host.inspect().control.ledger.stages[&abandoned],
            ActionState::Cancelled
        );
        let audience = host.stream_snapshot().unwrap();
        assert_eq!(audience.confirmed, captured.confirmed);
        assert_eq!(audience.published, captured.published);
        assert_eq!(audience.publication.control.ledger.charged, original_charge);
        assert_eq!(audience.publication.control.ledger.reserved, 0);
        let revision = host.revision();
        assert!(
            host.dispatch(
                revision,
                &old_keys.automatic,
                &old_keys.human,
                &old_keys.action,
                &old_keys.inputs,
                snapshot()
            )
            .is_err()
        );
    }
    live.supervisor.set_stream_reset_opportunity(false).unwrap();
    {
        let mut host = live.supervisor.host_mut().unwrap();
        assert!(
            host.prepare_decoder_text_continuation(91, 9, request(b"ab", 2))
                .is_err()
        );
        let fresh = host
            .prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2))
            .unwrap();
        let revision = host.revision();
        host.begin_decoder_text_after_stream_reset(revision, &saved, 900, fresh)
            .unwrap();
        complete(&mut host, 9);
    }
    let advanced = live
        .supervisor
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    let bytes = journal(&root);
    assert_eq!(receipt(&exchange(&mut live.tower, &reset_action)), result);
    assert_eq!(journal(&root), bytes);
    assert_eq!(
        live.supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap(),
        advanced
    );
    {
        let mut host = live.supervisor.host_mut().unwrap();
        submit(&mut host, 93, 9);
        let message_charge = host.request_action(93).unwrap().spec().units;
        publish(&mut host, &reviewer, 93);
        let finish = host
            .prepare_decoder_text_finish(93, 94, ElapsedTick(100))
            .unwrap();
        let spec = host.stream_finish_spec(finish.deadline).unwrap();
        let finish_charge = spec.units;
        let revision = host.revision();
        host.submit_request(revision, 94, spec, snapshot()).unwrap();
        publish(&mut host, &reviewer, 94);
        let finished = host.stream_snapshot().unwrap();
        assert_eq!(
            finished.confirmed.messages().collect::<Vec<_>>(),
            ["A", "A"]
        );
        assert_eq!(finished.confirmed, finished.published);
        assert!(finished.confirmed.finished());
        assert_eq!(finished.publication.executions, 3);
        assert_eq!(
            finished.publication.control.ledger.charged,
            original_charge + message_charge + finish_charge
        );
    }
}

#[test]
fn native_budget_tags_cannot_select_learned_reset_or_spend_original_grant() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let selection = selected(&host, saved.id(), incident, 900);
    let wrong = FileStreamResetSelection::new(
        selection.checkpoint(),
        incident,
        selection.binding(),
        selection.retained_targets().to_vec(),
        learned_budget(),
    )
    .unwrap();
    let mut live = mounted(host, 1, 1);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let before = journal(&root);
    let legacy = query(900, wrong.clone());
    let legacy_wire = encode_request(&legacy).unwrap();
    assert!(legacy_wire.contains("\"action\":\"learned_stream_reset\""));
    assert!(!legacy_wire.contains("\"backend\""));
    assert_eq!(decode_request(legacy_wire.as_bytes()).unwrap(), legacy);
    let refused = exchange(&mut live.tower, &legacy);
    let blocked = plan(&refused);
    assert_eq!(blocked.block_reason(), Some(Block::UnsupportedHistory));
    let wrong_request = FileStreamResetRequest::new(900, blocked.basis(), wrong).unwrap();
    assert_eq!(
        live.port.reset(wrong_request).unwrap_err(),
        ResetError::Unsupported
    );
    assert_eq!(live.grant.remaining_operations(), 1);
    assert_eq!(live.grant.remaining_numerical_replay_events(), live.maximum);
    assert_eq!(journal(&root), before);

    let native = query(900, selection);
    let wire = encode_request(&native).unwrap();
    assert!(wire.contains("\"action\":\"native_stream_reset\""));
    assert!(wire.contains("\"backend\":\"native_decoder\""));
    assert!(wire.contains("\"scalar_products\":\""));
    for malformed in [
        wire.replace("\"native_stream_reset\"", "\"learned_stream_reset\""),
        wire.replace("\"native_decoder\"", "\"learned_decoder\""),
        wire.replace(
            "\"scalar_products\":",
            "\"extra\":\"1\",\"scalar_products\":",
        ),
    ] {
        assert!(decode_request(malformed.as_bytes()).is_err());
    }
    let response = exchange(&mut live.tower, &native);
    let reset_action = action(&response);
    let reset_wire = encode_request(&reset_action).unwrap();
    assert!(reset_wire.contains("\"kind\":\"native_stream\""));
    assert!(
        decode_request(
            reset_wire
                .replace("\"native_stream\"", "\"learned_stream\"")
                .as_bytes()
        )
        .is_err()
    );
    let mut wrong_key = reset_action.clone();
    wrong_key.idempotency_key = Some("901".to_owned());
    assert!(encode_request(&wrong_key).is_err());
    assert_eq!(journal(&root), before);
    assert_eq!(
        receipt(&exchange(&mut live.tower, &reset_action)).outcome(),
        Outcome::Pending
    );
    let completed = drive_to(&mut live, &root, &reset_action, Outcome::Completed, 3);
    assert!(completed.completion().unwrap().is_ok());
}

#[test]
fn native_queue_and_ready_require_the_entire_frozen_predecessor_without_refunds() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let selection = selected(&host, saved.id(), incident, 900);
    let mut live = mounted(host, 2, 2);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let response = exchange(&mut live.tower, &query(900, selection.clone()));
    let stale = native_request(&action(&response));
    {
        let mut host = live.supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    let bytes = journal(&root);
    assert_eq!(
        live.port.reset(stale).unwrap_err(),
        ResetError::StalePredecessor
    );
    assert_eq!(live.grant.remaining_operations(), 2);
    assert_eq!(
        live.grant.remaining_numerical_replay_events(),
        2 * live.maximum
    );
    assert_eq!(journal(&root), bytes);
    let reset_action = enqueue(&mut live, 900, selection);
    drive_to(&mut live, &root, &reset_action, Outcome::CompletionReady, 3);
    {
        let mut host = live.supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(3)).unwrap();
    }
    let bytes = journal(&root);
    let numerical = live
        .supervisor
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    let failed = live.supervisor.advance_stream_reset(1).unwrap().unwrap();
    assert_eq!(failed.outcome(), Outcome::Failed);
    assert_eq!(failed.failure(), Some(ResetError::StalePredecessor));
    assert!(failed.after().is_none() && failed.completion().is_none());
    assert_eq!(receipt(&exchange(&mut live.tower, &reset_action)), failed);
    assert_eq!(journal(&root), bytes);
    assert_eq!(
        live.supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap(),
        numerical
    );
    assert!(
        live.supervisor
            .host()
            .unwrap()
            .decoder_reset_result(900)
            .is_err()
    );
    assert_eq!(live.grant.remaining_operations(), 1);
    assert_eq!(live.grant.remaining_numerical_replay_events(), live.maximum);
    assert!(live.supervisor.advance_stream_reset(1).unwrap().is_none());

    // A new, separately funded operation can use the present cut. Neither it
    // nor an exact retry changes the old failure or refunds its replay prefix.
    let fresh = selected(&live.supervisor.host().unwrap(), saved.id(), incident, 901);
    let next_action = enqueue(&mut live, 901, fresh);
    let completed = drive_to(&mut live, &root, &next_action, Outcome::Completed, 3);
    assert!(completed.completion().unwrap().is_ok());
    assert_eq!(receipt(&exchange(&mut live.tower, &reset_action)), failed);
    assert_eq!(live.grant.remaining_operations(), 0);
    assert_eq!(live.grant.remaining_numerical_replay_events(), 0);
}

#[test]
fn closing_native_opportunity_cancels_only_prepared_work_and_custody_loss_is_terminal() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let selection = selected(&host, saved.id(), incident, 900);
    let mut live = mounted(host, 2, 2);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let reset_action = enqueue(&mut live, 900, selection.clone());
    drive_to(&mut live, &root, &reset_action, Outcome::CompletionReady, 3);
    let bytes = journal(&root);
    let before = live.supervisor.host().unwrap().inspect();
    let numerical = live
        .supervisor
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    live.supervisor.set_stream_reset_opportunity(false).unwrap();
    let failed = live.supervisor.advance_stream_reset(1).unwrap().unwrap();
    assert_eq!(failed.outcome(), Outcome::Failed);
    assert_eq!(failed.failure(), Some(ResetError::Unsupported));
    assert_eq!(receipt(&exchange(&mut live.tower, &reset_action)), failed);
    assert_eq!(journal(&root), bytes);
    assert_eq!(live.supervisor.host().unwrap().inspect(), before);
    assert_eq!(
        live.supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap(),
        numerical
    );
    assert!(
        live.supervisor
            .host()
            .unwrap()
            .decoder_reset_result(900)
            .is_err()
    );
    assert_eq!(live.grant.remaining_operations(), 1);
    assert_eq!(live.grant.remaining_numerical_replay_events(), live.maximum);

    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let fresh = selected(&live.supervisor.host().unwrap(), saved.id(), incident, 901);
    let next_action = enqueue(&mut live, 901, fresh.clone());
    drive_to(&mut live, &root, &next_action, Outcome::CompletionReady, 3);
    assert_eq!(live.grant.remaining_operations(), 0);
    assert_eq!(live.grant.remaining_numerical_replay_events(), 0);
    live.grant.revoke();
    assert!(matches!(
        live.port.next(902, fresh).unwrap(),
        Knowledge::Withheld { .. }
    ));
    assert!(matches!(
        live.port.reset(native_request(&next_action)).unwrap(),
        Knowledge::Withheld { .. }
    ));
    assert_eq!(
        live.supervisor.advance_stream_reset(1).unwrap_err(),
        ResetError::Unavailable
    );
    assert_eq!(
        live.supervisor
            .decoder_stream_reset_port(1, 1, live.maximum, live.maximum, budget())
            .unwrap_err(),
        JournalError::Contract(Error::Duplicate)
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(
        live.supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap(),
        numerical
    );
    assert!(
        live.supervisor
            .host()
            .unwrap()
            .decoder_reset_result(901)
            .is_err()
    );
}

#[test]
fn unknown_effect_after_native_ready_keeps_original_charge_and_blocks_new_reset() {
    let root = Directory::new();
    let (mut host, reviewer) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let pending = submit(&mut host, 92, 8);
    let keys = review(&mut host, &reviewer, 92);
    let selection = selected(&host, saved.id(), incident, 900);
    let mut live = mounted(host, 2, 2);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let reset_action = enqueue(&mut live, 900, selection);
    drive_to(&mut live, &root, &reset_action, Outcome::CompletionReady, 3);
    {
        let mut host = live.supervisor.host_mut().unwrap();
        dispatch(&mut host, &keys);
        let revision = host.revision();
        host.reconcile(revision, pending).unwrap();
        assert_eq!(
            host.inspect().control.ledger.stages[&pending],
            ActionState::Unknown
        );
    }
    let bytes = journal(&root);
    let state = live.supervisor.host().unwrap().stream_snapshot().unwrap();
    let numerical = live
        .supervisor
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    let recovery = live
        .supervisor
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    let failed = live.supervisor.advance_stream_reset(1).unwrap().unwrap();
    assert_eq!(failed.outcome(), Outcome::Failed);
    assert_eq!(failed.failure(), Some(ResetError::StalePredecessor));
    assert_eq!(receipt(&exchange(&mut live.tower, &reset_action)), failed);
    let fresh = selected(&live.supervisor.host().unwrap(), saved.id(), incident, 901);
    let refused = exchange(&mut live.tower, &query(901, fresh));
    assert_eq!(
        plan(&refused).block_reason(),
        Some(Block::UnsupportedHistory)
    );
    assert_eq!(journal(&root), bytes);
    let host = live.supervisor.host().unwrap();
    assert_eq!(host.stream_snapshot().unwrap(), state);
    assert_eq!(host.decoder_inspection().unwrap(), numerical);
    assert_eq!(host.decoder_recovery_usage().unwrap(), recovery);
    assert!(host.decoder_reset_result(900).is_err());
    assert!(host.decoder_reset_result(901).is_err());
    assert_eq!(live.grant.remaining_operations(), 1);
    assert_eq!(live.grant.remaining_numerical_replay_events(), live.maximum);
}

#[test]
fn abandoned_native_queue_cannot_cross_recovery_or_implicitly_resume_inference() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let selection = selected(&host, saved.id(), incident, 900);
    let mut live = mounted(host, 1, 1);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let reset_action = enqueue(&mut live, 900, selection.clone());
    drive_to(&mut live, &root, &reset_action, Outcome::CompletionReady, 3);
    let bytes = journal(&root);
    let Live {
        tower,
        supervisor,
        port,
        grant,
        ..
    } = live;
    drop(tower);
    drop(supervisor);
    assert_eq!(journal(&root), bytes);
    assert!(matches!(
        port.next(901, selection).unwrap(),
        Knowledge::Unknown { .. }
    ));
    assert!(matches!(
        port.reset(native_request(&reset_action)).unwrap(),
        Knowledge::Unknown { .. }
    ));
    assert_eq!(grant.remaining_operations(), 0);
    assert_eq!(grant.remaining_numerical_replay_events(), 0);

    let (mut host, reviewer) = FileOversight::open_generated_text_stream_with_reserve(
        root.store(),
        profile(),
        stream(),
        &fixture::stopped(),
        &tokenizer(false),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    assert!(host.decoder_inspection().unwrap().paused);
    assert!(host.decoder_reset_result(900).is_err());
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2),)
            .is_err()
    );
    let recovered = host.decoder_stream_checkpoint(saved.id()).unwrap();
    assert_eq!(recovered.info(), saved.info());
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let selection = selected(&host, recovered.id(), incident, 901);
    let mut live = mounted(host, 1, 1);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let fresh_action = enqueue(&mut live, 901, selection);
    let completed = drive_to(&mut live, &root, &fresh_action, Outcome::Completed, 3);
    assert!(
        completed
            .completion()
            .unwrap()
            .as_ref()
            .unwrap()
            .control()
            .restored
    );
    live.supervisor.set_stream_reset_opportunity(false).unwrap();
    let mut host = live.supervisor.host_mut().unwrap();
    assert!(host.decoder_inspection().unwrap().paused);
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 901, 9, request(b"ab", 2),)
            .is_err()
    );
    let fresh = host
        .prepare_decoder_text_after_stream_reset(&recovered, 901, 9, request(b"ab", 2))
        .unwrap();
    let bytes = journal(&root);
    let revision = host.revision();
    assert!(
        host.begin_decoder_text_after_stream_reset(revision, &recovered, 901, fresh.clone(),)
            .is_err()
    );
    assert_eq!(journal(&root), bytes);
    let numerical = host.decoder_inspection().unwrap().numerical;
    let revision = host.revision();
    host.resume_decoder(revision, numerical.actor_revision, numerical.position)
        .unwrap();
    let revision = host.revision();
    host.begin_decoder_text_after_stream_reset(revision, &recovered, 901, fresh)
        .unwrap();
    complete(&mut host, 9);
    submit(&mut host, 93, 9);
    publish(&mut host, &reviewer, 93);
    let state = host.stream_snapshot().unwrap();
    assert_eq!(state.confirmed.messages().collect::<Vec<_>>(), ["A", "A"]);
    assert_eq!(state.confirmed, state.published);
}

#[test]
fn original_native_numerical_refusal_is_acknowledged_once_without_reset_authority() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let selection = selected(&host, saved.id(), incident, 900);
    let insufficient = FileStreamResetSelection::new(
        selection.checkpoint(),
        incident,
        selection.binding(),
        selection.retained_targets().to_vec(),
        DecoderBudget { scalar_products: 0 },
    )
    .unwrap();
    let before = host.decoder_inspection().unwrap();
    let mut live = mounted(host, 2, 2);
    live.supervisor.set_stream_reset_opportunity(true).unwrap();
    let reset_action = enqueue(&mut live, 900, insufficient);
    let completed = drive_to(&mut live, &root, &reset_action, Outcome::Completed, 3);
    assert_eq!(completed.completion(), Some(&Err(Error::Limit)));
    assert_eq!(completed.failure(), None);
    let bytes = journal(&root);
    assert_eq!(
        receipt(&exchange(&mut live.tower, &reset_action)),
        completed
    );
    assert_eq!(journal(&root), bytes);
    {
        let host = live.supervisor.host().unwrap();
        assert_eq!(host.decoder_reset_result(900).unwrap(), Err(Error::Limit));
        let after = host.decoder_inspection().unwrap();
        assert_eq!(after.numerical, before.numerical);
        assert_eq!(after.paused, before.paused);
        assert_eq!(after.journal_revision, before.journal_revision + 1);
        assert!(
            host.prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2),)
                .is_err()
        );
    }
    let permitted = selected(&live.supervisor.host().unwrap(), saved.id(), incident, 901);
    let fresh_action = enqueue(&mut live, 901, permitted);
    assert!(
        drive_to(&mut live, &root, &fresh_action, Outcome::Completed, 3)
            .completion()
            .unwrap()
            .is_ok()
    );
    assert_eq!(live.grant.remaining_numerical_replay_events(), 0);
}
