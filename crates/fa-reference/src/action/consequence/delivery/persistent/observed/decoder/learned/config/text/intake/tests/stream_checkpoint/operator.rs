//! Original-owner queue custody, cumulative work and Stop before finalization.
//! Synthetic histories establish protocol behavior, not restart qualification.
use super::*;
use crate::action::consequence::delivery::StopRequest;
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileActorSupervisor, FileStreamResetBlockReason as Block, FileStreamResetBudget,
    FileStreamResetError as ResetError, FileStreamResetObservation,
    FileStreamResetOutcome as Outcome, FileStreamResetPlan, FileStreamResetReceipt,
    FileStreamResetRequest, FileStreamResetSelection, FileSupervisorStreamResetGrant,
    FileSupervisorStreamResetPort,
};
use crate::action::consequence::oversight::actor::Knowledge;

type Supervisor = FileActorSupervisor<FileOversight>;

fn selection(host: &FileOversight, first_incident: u64) -> FileStreamResetSelection {
    FileStreamResetSelection::new(
        1,
        first_incident,
        instruction(host, 900).binding,
        vec![host.inspect().target],
        budget(host),
    )
    .unwrap()
}

fn gateway(
    host: FileOversight,
    queries: usize,
    operations: usize,
    paid_operations: usize,
) -> (
    Supervisor,
    FileSupervisorStreamResetPort,
    FileSupervisorStreamResetGrant,
    usize,
) {
    let maximum = usize::try_from(host.revision()).unwrap() + 8;
    let allowance = budget(&host);
    let (_, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let (port, grant) = supervisor
        .learned_stream_reset_port(
            queries,
            operations,
            maximum,
            2 * maximum * paid_operations,
            allowance,
        )
        .unwrap();
    (supervisor, port, grant, maximum)
}

fn next(
    port: &FileSupervisorStreamResetPort,
    operation: u64,
    selection: FileStreamResetSelection,
) -> FileStreamResetPlan {
    match port.next(operation, selection).unwrap() {
        Knowledge::Known { value, .. } => value,
        other => panic!("expected original-owner reset plan: {other:?}"),
    }
}

fn acknowledged(value: FileStreamResetObservation) -> FileStreamResetReceipt {
    match value {
        Knowledge::Known { value, .. } => value,
        other => panic!("expected original-owner reset progress: {other:?}"),
    }
}

fn drive_to(supervisor: &mut Supervisor, expected: Outcome) -> FileStreamResetReceipt {
    for _ in 0..4096 {
        let receipt = supervisor.advance_stream_reset(1).unwrap().unwrap();
        assert_ne!(receipt.outcome(), Outcome::Failed, "{receipt:?}");
        if receipt.outcome() == expected {
            return receipt;
        }
        assert_ne!(
            receipt.outcome(),
            Outcome::Completed,
            "missed required phase"
        );
    }
    panic!("bounded fixture did not reach its reset phase");
}

#[test]
fn original_stream_reset_queue_is_read_only_until_owner_advances_distinct_phases() {
    let root = Directory::new();
    let config = stream_config();
    let (host, checkpoint, first_incident) = prepared(&root, &config);
    let selected = selection(&host, first_incident);
    let before = bytes(&host);
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    let (mut supervisor, port, grant, maximum) = gateway(host, 12, 1, 1);

    let closed = next(&port, 900, selected.clone());
    assert_eq!(closed.block_reason(), Some(Block::OutsideOpportunity));
    assert!(closed.request().is_none());
    assert_eq!(bytes(&supervisor.host().unwrap()), before);
    supervisor.set_stream_reset_opportunity(true).unwrap();
    let request = next(&port, 900, selected.clone()).request().unwrap();

    // Full predecessor refusal is pre-entry: it cannot spend an operation or
    // authorize a reset merely because the actor/control fields still match.
    {
        let mut host = supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    assert_eq!(
        port.reset(request).err(),
        Some(ResetError::StalePredecessor)
    );
    assert_eq!(grant.remaining_operations(), 1);
    assert_eq!(grant.remaining_numerical_replay_events(), 2 * maximum);

    let request = next(&port, 900, selected.clone()).request().unwrap();
    let before = bytes(&supervisor.host().unwrap());
    let queued = acknowledged(port.reset(request.clone()).unwrap());
    assert_eq!(queued.outcome(), Outcome::Pending);
    assert!(queued.after().is_none() && queued.completion().is_none());
    assert_eq!(queued.replayed_events(), 0);
    assert_eq!(bytes(&supervisor.host().unwrap()), before);
    assert!(
        supervisor
            .host()
            .unwrap()
            .pending_learned_reset()
            .unwrap()
            .is_none()
    );
    assert_eq!(grant.remaining_operations(), 0);
    assert_eq!(grant.remaining_numerical_replay_events(), 0);

    let clone = port.clone();
    assert_eq!(acknowledged(clone.reset(request.clone()).unwrap()), queued);
    let FileStreamResetBudget::Learned(mut altered_budget) = selected.budget() else {
        panic!("the learned grant must retain its original budget kind");
    };
    altered_budget.cache_values -= 1;
    let altered = FileStreamResetSelection::new(
        selected.checkpoint(),
        selected.first_incident_sequence(),
        selected.binding(),
        selected.retained_targets().to_vec(),
        altered_budget,
    )
    .unwrap();
    let conflict = FileStreamResetRequest::new(900, request.expected(), altered).unwrap();
    assert_eq!(
        clone.reset(conflict).err(),
        Some(ResetError::IdempotencyConflict)
    );

    let revision = supervisor.host().unwrap().revision();
    let mut previous = queued;
    let mut saw_intent_ready = false;
    let mut saw_begun = false;
    let mut saw_completion_ready = false;
    let mut turns = 0;
    let completed = loop {
        assert!(
            turns < 4 * maximum + 16,
            "bounded fixture stopped making progress"
        );
        turns += 1;
        let receipt = supervisor.advance_stream_reset(1).unwrap().unwrap();
        assert!(receipt.replayed_events() >= previous.replayed_events());
        assert!(receipt.replayed_events() - previous.replayed_events() <= 1);
        assert_ne!(receipt.outcome(), Outcome::Failed, "{receipt:?}");
        let host = supervisor.host().unwrap();
        match receipt.outcome() {
            Outcome::IntentReady => {
                saw_intent_ready = true;
                assert!(host.pending_learned_reset().unwrap().is_none());
                assert_eq!(host.revision(), revision);
            }
            Outcome::Begun => {
                assert!(saw_intent_ready);
                saw_begun = true;
                assert!(host.pending_learned_reset().unwrap().is_some());
                assert_eq!(host.revision(), revision + 1);
            }
            Outcome::CompletionReady => {
                assert!(saw_begun);
                saw_completion_ready = true;
                assert!(host.pending_learned_reset().unwrap().is_some());
                assert_eq!(host.revision(), revision + 1);
            }
            Outcome::Completed => {
                assert!(saw_completion_ready);
                assert_eq!(host.revision(), revision + 2);
                break receipt;
            }
            _ => {}
        }
        assert!(receipt.after().is_none() && receipt.completion().is_none());
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
        assert!(receipt.replayed_events() <= 2 * maximum);
        previous = receipt;
    };
    let original = completed.completion().unwrap().as_ref().unwrap();
    assert!(original.control().restored);
    assert_eq!(original.position(), checkpoint.info().position);
    let host = supervisor.host().unwrap();
    assert_eq!(
        host.learned_generation_inspection()
            .unwrap()
            .numerical
            .availability,
        LearnedAvailability::Empty
    );
    assert_eq!(host.actor_snapshot().unwrap().incident_count, 1);
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 1);
    no_publication(&host);
    let completed_bytes = bytes(&host);
    drop(host);
    supervisor.set_stream_reset_opportunity(false).unwrap();
    assert_eq!(acknowledged(clone.reset(request).unwrap()), completed);
    assert_eq!(bytes(&supervisor.host().unwrap()), completed_bytes);
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
}

#[test]
fn revocation_before_and_after_durable_begin_cannot_resume_or_replace_custody() {
    for begun in [false, true] {
        let root = Directory::new();
        let config = stream_config();
        let (host, _, first_incident) = prepared(&root, &config);
        let selected = selection(&host, first_incident);
        let allowance = budget(&host);
        let (mut supervisor, port, grant, maximum) = gateway(host, 8, 2, 2);
        supervisor.set_stream_reset_opportunity(true).unwrap();
        let request = next(&port, 900, selected.clone()).request().unwrap();
        let queued = acknowledged(port.reset(request.clone()).unwrap());
        assert_eq!(queued.outcome(), Outcome::Pending);
        if begun {
            drive_to(&mut supervisor, Outcome::Begun);
        }
        let before = bytes(&supervisor.host().unwrap());
        let pending = supervisor.host().unwrap().pending_learned_reset().unwrap();
        assert_eq!(pending.is_some(), begun);
        grant.revoke();
        assert!(matches!(
            port.clone().reset(request).unwrap(),
            Knowledge::Withheld { .. }
        ));
        assert!(matches!(
            port.next(901, selected).unwrap(),
            Knowledge::Withheld { .. }
        ));
        assert_eq!(
            supervisor.advance_stream_reset(1).err(),
            Some(ResetError::Unavailable)
        );
        assert!(
            supervisor
                .learned_stream_reset_port(8, 2, maximum, 4 * maximum, allowance,)
                .is_err()
        );
        let host = supervisor.host().unwrap();
        assert_eq!(bytes(&host), before);
        assert_eq!(host.pending_learned_reset().unwrap(), pending);
        assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
        assert_eq!(host.actor_snapshot().unwrap().incident_count, 0);
        no_publication(&host);
    }
}

#[test]
fn failed_entered_work_keeps_shared_cumulative_reservation_across_port_clones() {
    let root = Directory::new();
    let config = stream_config();
    let (host, _, first_incident) = prepared(&root, &config);
    let selected = selection(&host, first_incident);
    let (mut supervisor, port, grant, maximum) = gateway(host, 8, 2, 1);
    supervisor.set_stream_reset_opportunity(true).unwrap();
    let request = next(&port, 900, selected.clone()).request().unwrap();
    let clone = port.clone();
    assert_eq!(
        acknowledged(port.reset(request.clone()).unwrap()).outcome(),
        Outcome::Pending
    );
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
    assert_eq!(grant.remaining_operations(), 1);

    // A genuine control transition invalidates the queued instruction. Its
    // prepaid worst-case replay must remain spent even before the first audit.
    {
        let mut host = supervisor.host_mut().unwrap();
        frontier(&mut host, 801);
    }
    let changed = bytes(&supervisor.host().unwrap());
    let failed = supervisor.advance_stream_reset(1).unwrap().unwrap();
    assert_eq!(failed.outcome(), Outcome::Failed);
    assert_eq!(failed.failure(), Some(ResetError::StalePredecessor));
    assert!(failed.after().is_none() && failed.completion().is_none());
    assert_eq!(acknowledged(clone.reset(request).unwrap()), failed);
    let refused = next(&clone, 901, selected);
    assert_eq!(refused.block_reason(), Some(Block::NumericalReplayLimit));
    assert!(refused.request().is_none());
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
    assert_eq!(grant.remaining_operations(), 1);
    assert_eq!(grant.max_replay_events(), maximum);
    let host = supervisor.host().unwrap();
    assert_eq!(bytes(&host), changed);
    assert!(host.pending_learned_reset().unwrap().is_none());
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
    no_publication(&host);
}

#[test]
fn shared_query_allowance_cannot_be_refilled_by_a_new_port_clone() {
    let root = Directory::new();
    let config = stream_config();
    let (host, _, first_incident) = prepared(&root, &config);
    let selected = selection(&host, first_incident);
    let (mut supervisor, port, grant, maximum) = gateway(host, 2, 1, 1);
    supervisor.set_stream_reset_opportunity(true).unwrap();
    assert!(next(&port, 900, selected.clone()).can_reset());
    assert!(next(&port.clone(), 900, selected.clone()).can_reset());
    assert_eq!(grant.remaining_queries(), 0);
    assert_eq!(
        port.clone().next(900, selected).err(),
        Some(ResetError::Capacity)
    );
    assert_eq!(grant.remaining_operations(), 1);
    assert_eq!(grant.remaining_numerical_replay_events(), 2 * maximum);
    assert!(
        supervisor
            .host()
            .unwrap()
            .pending_learned_reset()
            .unwrap()
            .is_none()
    );
}

#[test]
fn original_stop_and_recovery_fence_win_before_ready_reset_finalization() {
    for stop in [false, true] {
        let root = Directory::new();
        let config = stream_config();
        let (host, _, first_incident) = prepared(&root, &config);
        let selected = selection(&host, first_incident);
        let (mut supervisor, port, _grant, _) = gateway(host, 4, 1, 1);
        supervisor.set_stream_reset_opportunity(true).unwrap();
        let request = next(&port, 900, selected).request().unwrap();
        port.reset(request.clone()).unwrap();
        let ready = drive_to(&mut supervisor, Outcome::CompletionReady);
        assert!(ready.completion().is_none());
        {
            let mut host = supervisor.host_mut().unwrap();
            let revision = host.revision();
            if stop {
                let control = host.inspect().control;
                host.request_stop(
                    revision,
                    StopRequest {
                        operation: 901,
                        expected_control_sequence: control.sequence,
                        expected_authority_epoch: control.ledger.epoch,
                    },
                )
                .unwrap();
            } else {
                host.fence(revision).unwrap();
            }
        }
        let changed = bytes(&supervisor.host().unwrap());
        let failed = supervisor.advance_stream_reset(1).unwrap().unwrap();
        assert_eq!(failed.outcome(), Outcome::Failed);
        assert!(failed.after().is_none() && failed.completion().is_none());
        assert_eq!(acknowledged(port.reset(request).unwrap()), failed);
        let host = supervisor.host().unwrap();
        assert_eq!(bytes(&host), changed);
        assert_eq!(host.inspect().stop.is_some(), stop);
        assert!(host.pending_learned_reset().unwrap().unwrap().interrupted);
        assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
        assert_eq!(host.actor_snapshot().unwrap().incident_count, 0);
        no_publication(&host);
    }
}

#[test]
fn retained_port_and_grant_cannot_keep_the_original_owner_or_lock_alive() {
    let root = Directory::new();
    let config = stream_config();
    let (host, _, first_incident) = prepared(&root, &config);
    let selected = selection(&host, first_incident);
    let (mut supervisor, port, grant, maximum) = gateway(host, 4, 1, 1);
    supervisor.set_stream_reset_opportunity(true).unwrap();
    let request = next(&port, 900, selected.clone()).request().unwrap();
    port.reset(request.clone()).unwrap();
    let numerical = supervisor
        .host()
        .unwrap()
        .learned_generation_inspection()
        .unwrap()
        .numerical;
    drop(supervisor);

    assert!(matches!(
        port.clone().reset(request).unwrap(),
        Knowledge::Unknown { .. }
    ));
    assert!(matches!(
        port.next(901, selected).unwrap(),
        Knowledge::Unknown { .. }
    ));
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
    assert_eq!(grant.max_replay_events(), maximum);
    // Opening requires the original store lock. Neither retained weak port nor
    // finite custodian can keep that lock or resurrect its old reset task.
    let (host, _) = FileOversight::open_with_learned_text_stream(
        root.store(),
        stream_delivery_profile(),
        &config,
    )
    .unwrap();
    assert!(host.pending_learned_reset().unwrap().is_none());
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        numerical
    );
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
    no_publication(&host);
}

#[test]
fn failed_completion_storage_hides_even_cached_progress_from_live_ports() {
    for barrier in [JournalIo::Stage, JournalIo::DirectorySync] {
        let root = Directory::new();
        let config = stream_config();
        let (host, _, first_incident) = prepared(&root, &config);
        let selected = selection(&host, first_incident);
        let (mut supervisor, port, grant, _) = gateway(host, 8, 1, 1);
        supervisor.set_stream_reset_opportunity(true).unwrap();
        let request = next(&port, 900, selected.clone()).request().unwrap();
        assert_eq!(
            acknowledged(port.reset(request.clone()).unwrap()).outcome(),
            Outcome::Pending
        );
        drive_to(&mut supervisor, Outcome::CompletionReady);
        supervisor.host_mut().unwrap().store.fail_once(barrier);
        let failed = supervisor.advance_stream_reset(1).unwrap().unwrap();
        assert_eq!(failed.outcome(), Outcome::Failed);
        assert_eq!(failed.failure(), Some(ResetError::Unavailable));
        assert!(failed.after().is_none() && failed.completion().is_none());
        assert!(supervisor.host().unwrap().storage_failure().is_some());
        // A retained, live custodian does not make an unavailable owner or an
        // ambiguously visible replacement's cached progress authoritative.
        assert!(matches!(
            port.clone().reset(request).unwrap(),
            Knowledge::Unknown { .. }
        ));
        assert!(matches!(
            port.next(901, selected).unwrap(),
            Knowledge::Unknown { .. }
        ));
        assert_eq!(
            supervisor.advance_stream_reset(1).err(),
            Some(ResetError::Unavailable)
        );
        assert_eq!(grant.remaining_numerical_replay_events(), 0);
    }
}

#[test]
fn completed_checkpoint_narrow_key_cannot_be_reused_for_a_cooperative_reset() {
    let root = Directory::new();
    let config = stream_config();
    let mut host = start(&root, &config);
    let checkpoint = capture(&mut host);
    let control = instruction(&host, 900);
    let narrow = checkpoint::FileLearnedStreamNarrowRequest::new(
        host.revision(),
        *checkpoint.info(),
        checkpoint::FileLearnedStreamNarrowControl {
            operation: control.operation,
            expected_control_sequence: control.expected_control_sequence,
            expected_actor_revision: control.expected_actor_revision,
            expected_authority_epoch: control.expected_authority_epoch,
            binding: control.binding,
            retained_targets: control.retained_targets,
        },
    )
    .unwrap();
    let narrowed = host.narrow_learned_stream_checkpoint(&narrow).unwrap();
    let first_incident = narrowed.sequence;
    assert!(checkpoint.info().control_sequence < first_incident);
    step(&mut host);
    let before = bytes(&host);
    assert_eq!(
        host.prepare_learned_stream_reset_intent(
            host.revision(),
            &checkpoint,
            instruction(&host, 900),
            budget(&host),
            first_incident,
        )
        .err(),
        Some(Error::Binding.into())
    );
    assert_eq!(bytes(&host), before);
    assert!(host.pending_learned_reset().unwrap().is_none());

    let selected = selection(&host, first_incident);
    let (mut supervisor, port, grant, maximum) = gateway(host, 4, 1, 1);
    supervisor.set_stream_reset_opportunity(true).unwrap();
    let refused = next(&port, 900, selected.clone());
    assert_eq!(refused.block_reason(), Some(Block::UnsupportedHistory));
    assert!(refused.request().is_none());
    assert!(next(&port, 901, selected).can_reset());
    assert_eq!(grant.remaining_operations(), 1);
    assert_eq!(grant.remaining_numerical_replay_events(), 2 * maximum);
    assert_eq!(bytes(&supervisor.host().unwrap()), before);
    assert!(
        supervisor
            .host()
            .unwrap()
            .pending_learned_reset()
            .unwrap()
            .is_none()
    );
}
