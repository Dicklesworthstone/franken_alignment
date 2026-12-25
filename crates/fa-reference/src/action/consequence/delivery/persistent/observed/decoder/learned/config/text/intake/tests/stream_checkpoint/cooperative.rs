//! Cooperative stream reset uses the original durable intent, audit and reducer.
//! These synthetic histories test accounting and custody, not model qualification.
use super::*;
use crate::action::consequence::delivery::persistent::observed::decoder::learned::{
    FileLearnedStepPreparationStatus as Status,
    checkpoint::{FileLearnedResetPreparation, FileLearnedStreamResetIntentPreparation},
};

fn prepare_intent(
    host: &FileOversight,
    checkpoint: &FileLearnedStreamCheckpoint,
    first_incident: u64,
) -> FileLearnedStreamResetIntentPreparation {
    host.prepare_learned_stream_reset_intent(
        host.revision(),
        checkpoint,
        instruction(host, 900),
        budget(host),
        first_incident,
    )
    .unwrap()
}

fn drain_intent(
    run: &mut FileLearnedStreamResetIntentPreparation,
    host: &FileOversight,
    quantum: usize,
) {
    while run.progress().status == Status::Replaying {
        let before = run.progress();
        let after = run.advance(host, before.replayed_events, quantum).unwrap();
        assert!(after.replayed_events - before.replayed_events <= quantum);
    }
    assert_eq!(run.progress().status, Status::Ready);
}

fn prepare_completion(host: &FileOversight) -> FileLearnedResetPreparation {
    host.prepare_learned_stream_reset_completion(host.revision(), 900)
        .unwrap()
}

fn drain_completion(run: &mut FileLearnedResetPreparation, host: &FileOversight, quantum: usize) {
    while run.progress().status == Status::Replaying {
        let before = run.progress();
        let after = run.advance(host, before.replayed_events, quantum).unwrap();
        assert!(after.replayed_events - before.replayed_events <= quantum);
    }
    assert_eq!(run.progress().status, Status::Ready);
}

#[test]
fn cooperative_stream_reset_matches_original_cold_bytes_and_numerical_outcome() {
    for quantum in [1, 3, 32] {
        let config = stream_config();
        let cold_root = Directory::new();
        let cooperative_root = Directory::new();
        let (mut cold, cold_checkpoint, cold_incident) = prepared(&cold_root, &config);
        let (mut host, checkpoint, first_incident) = prepared(&cooperative_root, &config);
        for original in [&mut cold, &mut host] {
            for _ in 0..35 {
                original
                    .observe_time(original.revision(), ElapsedTick(2))
                    .unwrap();
            }
            original.clear_learned_replay_cache();
        }
        let request = instruction(&cold, 900);
        let allowance = budget(&cold);
        let expected = cold
            .reset_learned_stream_checkpoint(
                cold.revision(),
                &cold_checkpoint,
                request,
                allowance,
                cold_incident,
            )
            .unwrap()
            .unwrap();

        let before = bytes(&host);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let usage = host.learned_recovery_usage().unwrap();
        let revision = host.revision();
        let mut intent = prepare_intent(&host, &checkpoint, first_incident);
        assert_eq!(intent.progress().operation, 900);
        assert_eq!(intent.progress().checkpoint, checkpoint.id());
        while intent.progress().status == Status::Replaying {
            let cursor = intent.progress().replayed_events;
            intent.advance(&host, cursor, quantum).unwrap();
            assert!(intent.progress().replayed_events - cursor <= quantum);
            assert_eq!(bytes(&host), before);
            assert!(host.pending_learned_reset().unwrap().is_none());
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(host.learned_recovery_usage().unwrap(), usage);
            assert_eq!(host.actor_snapshot().unwrap().incident_count, 0);
        }
        assert_eq!(intent.progress().status, Status::Ready);
        intent.finish(&mut host).unwrap();
        assert_eq!(host.revision(), revision + 1);
        assert_eq!(host.learned_recovery_usage().unwrap(), usage);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );

        let pending = host.pending_learned_reset().unwrap();
        assert!(pending.as_ref().is_some_and(|value| !value.interrupted));
        assert!(
            host.prepare_learned_reset_completion(host.revision(), 900)
                .is_err()
        );
        let begun = bytes(&host);
        let mut completion = prepare_completion(&host);
        while completion.progress().status == Status::Replaying {
            let cursor = completion.progress().replayed_events;
            completion.advance(&host, cursor, quantum).unwrap();
            assert!(completion.progress().replayed_events - cursor <= quantum);
            assert_eq!(bytes(&host), begun);
            assert_eq!(host.pending_learned_reset().unwrap(), pending);
            assert_eq!(host.learned_recovery_usage().unwrap(), usage);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
        }
        // Ready is verified history, not an acknowledged restore or audit.
        assert_eq!(completion.progress().status, Status::Ready);
        assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
        let receipt = completion.finish(&mut host).unwrap().unwrap();
        assert!(receipt.control.restored);
        assert_eq!(receipt.control, expected.control);
        assert_eq!(host.revision(), revision + 2);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            cold.learned_generation_inspection().unwrap().numerical
        );
        assert_eq!(
            host.learned_recovery_usage().unwrap(),
            cold.learned_recovery_usage().unwrap()
        );
        let original_events = events(&cold, &config);
        assert_eq!(
            bytes(&host),
            journal::encode(&host.profile, host.store.identity(), &original_events).unwrap()
        );
        assert_eq!(
            host.learned_generation_inspection()
                .unwrap()
                .numerical
                .availability,
            LearnedAvailability::Empty
        );
        no_publication(&host);

        let acknowledged = bytes(&host);
        let usage = host.learned_recovery_usage().unwrap();
        assert_eq!(
            host.complete_learned_stream_reset(0, 900)
                .unwrap()
                .unwrap()
                .control,
            receipt.control
        );
        assert!(host.complete_learned_reset(0, 900).is_err());
        assert_eq!(bytes(&host), acknowledged);
        assert_eq!(host.learned_recovery_usage().unwrap(), usage);
        assert_eq!(host.actor_snapshot().unwrap().incident_count, 1);
    }
}

#[test]
fn stream_preparations_reject_foreign_handles_cursors_and_unfinished_work() {
    let root = Directory::new();
    let foreign_root = Directory::new();
    let config = stream_config();
    let (mut host, checkpoint, first_incident) = prepared(&root, &config);
    let (foreign, foreign_checkpoint, _) = prepared(&foreign_root, &config);
    let before = bytes(&host);
    let mut task = prepare_intent(&host, &checkpoint, first_incident);
    let progress = task.progress();
    assert_eq!(
        task.advance(&foreign, 0, 1).err(),
        Some(Error::Binding.into())
    );
    assert_eq!(task.advance(&host, 1, 1).err(), Some(Error::Stale.into()));
    assert_eq!(
        task.advance(&host, 0, 0).err(),
        Some(Error::InvalidInput.into())
    );
    assert_eq!(
        task.advance(&host, 0, usize::MAX).err(),
        Some(Error::Limit.into())
    );
    assert_eq!(task.progress(), progress);
    assert_eq!(task.finish(&mut host).err(), Some(Error::Incomplete.into()));
    assert_eq!(bytes(&host), before);
    assert_eq!(
        host.prepare_learned_stream_reset_intent(
            host.revision(),
            &foreign_checkpoint,
            instruction(&host, 900),
            budget(&host),
            first_incident,
        )
        .err(),
        Some(Error::Binding.into()),
    );
    for invalid_incident in [
        checkpoint.info().control_sequence,
        host.inspect().control.sequence + 1,
    ] {
        assert!(
            host.prepare_learned_stream_reset_intent(
                host.revision(),
                &checkpoint,
                instruction(&host, 900),
                budget(&host),
                invalid_incident,
            )
            .is_err()
        );
        assert_eq!(bytes(&host), before);
    }

    let mut intent = prepare_intent(&host, &checkpoint, first_incident);
    drain_intent(&mut intent, &host, 1);
    intent.finish(&mut host).unwrap();
    let begun = bytes(&host);
    let mut completion = prepare_completion(&host);
    let progress = completion.progress();
    assert_eq!(
        completion.advance(&foreign, 0, 1).err(),
        Some(Error::Binding.into())
    );
    assert_eq!(
        completion.advance(&host, 1, 1).err(),
        Some(Error::Stale.into())
    );
    assert_eq!(
        completion.advance(&host, 0, 0).err(),
        Some(Error::InvalidInput.into())
    );
    assert_eq!(completion.progress(), progress);
    assert_eq!(
        completion.finish(&mut host).err(),
        Some(Error::Incomplete.into())
    );
    assert_eq!(bytes(&host), begun);
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
}

#[test]
fn explicit_stream_catch_up_accepts_time_but_ready_work_cannot_cross_a_fence() {
    let root = Directory::new();
    let config = stream_config();
    let (mut host, checkpoint, first_incident) = prepared(&root, &config);
    let mut intent = prepare_intent(&host, &checkpoint, first_incident);
    intent.advance(&host, 0, 1).unwrap();
    let old = intent.progress();
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let observed = bytes(&host);
    assert_eq!(
        intent.advance(&host, old.replayed_events, 1).err(),
        Some(Error::Stale.into())
    );
    assert_eq!(intent.progress(), old);
    intent
        .catch_up(&host, host.revision(), old.replayed_events, 1)
        .unwrap();
    drain_intent(&mut intent, &host, 2);
    assert_eq!(bytes(&host), observed);
    intent.finish(&mut host).unwrap();

    let mut completion = prepare_completion(&host);
    completion.advance(&host, 0, 1).unwrap();
    let old = completion.progress();
    host.observe_time(host.revision(), ElapsedTick(3)).unwrap();
    assert_eq!(
        completion.advance(&host, old.replayed_events, 1).err(),
        Some(Error::Stale.into())
    );
    assert_eq!(completion.progress(), old);
    completion
        .catch_up(&host, host.revision(), old.replayed_events, 1)
        .unwrap();
    drain_completion(&mut completion, &host, 2);
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
    host.fence(host.revision()).unwrap();
    let fenced = bytes(&host);
    let old = completion.progress();
    assert!(
        completion
            .catch_up(&host, host.revision(), old.replayed_events, 1)
            .is_err()
    );
    assert_eq!(completion.progress(), old);
    assert!(completion.finish(&mut host).is_err());
    assert_eq!(bytes(&host), fenced);
    assert!(host.pending_learned_reset().unwrap().unwrap().interrupted);
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
    assert_eq!(host.actor_snapshot().unwrap().incident_count, 0);
    assert!(
        host.complete_learned_stream_reset(host.revision(), 900)
            .is_err()
    );
    no_publication(&host);
}

#[test]
fn control_changes_do_not_rebase_either_ready_stream_reset_phase() {
    for completion_phase in [false, true] {
        let root = Directory::new();
        let config = stream_config();
        let (mut host, checkpoint, first_incident) = prepared(&root, &config);
        let mut intent = prepare_intent(&host, &checkpoint, first_incident);
        drain_intent(&mut intent, &host, 2);
        if completion_phase {
            intent.finish(&mut host).unwrap();
            let mut task = prepare_completion(&host);
            drain_completion(&mut task, &host, 2);
            frontier(&mut host, 801);
            let changed = bytes(&host);
            let progress = task.progress();
            assert!(
                task.catch_up(&host, host.revision(), progress.replayed_events, 1)
                    .is_err()
            );
            assert_eq!(task.progress(), progress);
            assert!(task.finish(&mut host).is_err());
            assert_eq!(bytes(&host), changed);
            assert!(host.pending_learned_reset().unwrap().is_some());
        } else {
            frontier(&mut host, 801);
            let changed = bytes(&host);
            let progress = intent.progress();
            assert!(
                intent
                    .catch_up(&host, host.revision(), progress.replayed_events, 1)
                    .is_err()
            );
            assert_eq!(intent.progress(), progress);
            assert!(intent.finish(&mut host).is_err());
            assert_eq!(bytes(&host), changed);
            assert!(host.pending_learned_reset().unwrap().is_none());
        }
        assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
        assert_eq!(host.actor_snapshot().unwrap().incident_count, 0);
        no_publication(&host);
    }
}

#[test]
fn cooperative_stream_storage_failures_never_release_an_unacknowledged_result() {
    for completion_phase in [false, true] {
        for barrier in BARRIERS {
            let root = Directory::new();
            let config = stream_config();
            let (mut host, checkpoint, first_incident) = prepared(&root, &config);
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let mut intent = prepare_intent(&host, &checkpoint, first_incident);
            drain_intent(&mut intent, &host, 2);
            let result = if completion_phase {
                intent.finish(&mut host).unwrap();
                let mut completion = prepare_completion(&host);
                drain_completion(&mut completion, &host, 2);
                host.store.fail_once(barrier);
                completion.finish(&mut host).map(|_| ())
            } else {
                host.store.fail_once(barrier);
                intent.finish(&mut host)
            };
            let JournalError::Io(failure) = result.unwrap_err() else {
                panic!("expected original canonical replacement failure");
            };
            assert_eq!(failure.operation, barrier);
            assert_eq!(
                host.pending_learned_reset().err(),
                Some(JournalError::Unavailable)
            );
            assert_eq!(
                host.learned_reset_result(900).err(),
                Some(JournalError::Unavailable)
            );
            drop(host);

            let (mut host, _) = FileOversight::open_with_learned_text_stream(
                root.store(),
                stream_delivery_profile(),
                &config,
            )
            .unwrap();
            let restored = completion_phase && barrier == JournalIo::DirectorySync;
            assert_eq!(
                host.actor_snapshot().unwrap().incident_count,
                u64::from(restored)
            );
            assert_eq!(
                host.learned_recovery_usage().unwrap().restart_attempts,
                usize::from(restored)
            );
            assert_eq!(
                host.learned_generation_inspection()
                    .unwrap()
                    .numerical
                    .position,
                if restored {
                    checkpoint.info().position
                } else {
                    numerical.position
                }
            );
            let recovered = bytes(&host);
            if restored {
                assert!(host.pending_learned_reset().unwrap().is_none());
                assert!(
                    host.complete_learned_stream_reset(0, 900)
                        .unwrap()
                        .unwrap()
                        .control
                        .restored
                );
            } else if completion_phase || barrier == JournalIo::DirectorySync {
                assert!(host.pending_learned_reset().unwrap().unwrap().interrupted);
                assert!(
                    host.prepare_learned_stream_reset_completion(host.revision(), 900)
                        .is_err()
                );
                assert!(
                    host.complete_learned_stream_reset(host.revision(), 900)
                        .is_err()
                );
            } else {
                assert!(host.pending_learned_reset().unwrap().is_none());
            }
            assert_eq!(bytes(&host), recovered);
            no_publication(&host);
        }
    }
}

#[test]
fn acknowledged_stream_audit_refusal_is_preserved_without_refunding_or_retrying() {
    let config = stream_config();
    let cold_root = Directory::new();
    let cooperative_root = Directory::new();
    let (mut cold, cold_checkpoint, cold_incident) = prepared(&cold_root, &config);
    let (mut host, checkpoint, first_incident) = prepared(&cooperative_root, &config);
    let mut small = budget(&host);
    small.cache_values = 0;
    let cold_request = instruction(&cold, 900);
    let expected = cold
        .reset_learned_stream_checkpoint(
            cold.revision(),
            &cold_checkpoint,
            cold_request,
            small,
            cold_incident,
        )
        .unwrap();
    assert!(expected.is_err());

    let mut intent = host
        .prepare_learned_stream_reset_intent(
            host.revision(),
            &checkpoint,
            instruction(&host, 900),
            small,
            first_incident,
        )
        .unwrap();
    drain_intent(&mut intent, &host, 1);
    intent.finish(&mut host).unwrap();
    let mut completion = prepare_completion(&host);
    drain_completion(&mut completion, &host, 1);
    let result = completion.finish(&mut host).unwrap();
    assert_eq!(result.err(), expected.err());
    assert!(host.learned_reset_result(900).unwrap().is_err());
    assert_eq!(
        host.learned_recovery_usage().unwrap(),
        cold.learned_recovery_usage().unwrap()
    );
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        cold.learned_generation_inspection().unwrap().numerical
    );
    assert_eq!(
        bytes(&host),
        journal::encode(
            &host.profile,
            host.store.identity(),
            &events(&cold, &config)
        )
        .unwrap()
    );
    let acknowledged = bytes(&host);
    let usage = host.learned_recovery_usage().unwrap();
    assert!(host.complete_learned_stream_reset(0, 900).unwrap().is_err());
    assert_eq!(bytes(&host), acknowledged);
    assert_eq!(host.learned_recovery_usage().unwrap(), usage);
    no_publication(&host);
}
