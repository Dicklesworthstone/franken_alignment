//! Bounded replay of the original durable native history, followed by one
//! explicit original finalizer. Synthetic weights test custody and accounting;
//! these cases do not qualify a trained model or a wall-clock latency bound.
use super::*;
use fa_reference::action::consequence::activation::monitor::decoder::MonitoringStatus;
use fa_reference::action::consequence::delivery::persistent::MAX_JOURNAL_EVENTS;
use fa_reference::action::consequence::delivery::persistent::observed::decoder::checkpoint::{
    FileDecoderCheckpointPreparationStatus as PreparationStatus,
    stream::FileDecoderStreamCheckpointPreparation,
};

fn prepare_stream_capture(
    host: &FileOversight,
    checkpoint: u64,
) -> FileDecoderStreamCheckpointPreparation {
    let numerical = host.decoder_inspection().unwrap().numerical;
    host.prepare_decoder_stream_checkpoint(
        host.revision(),
        checkpoint,
        numerical.actor_revision,
        host.inspect().control.ledger.epoch,
        91,
        MAX_JOURNAL_EVENTS,
    )
    .unwrap()
}

// Every preparation variant must advance the same original history in bounded
// records while leaving the live owner and durable bytes completely unchanged.
macro_rules! drain_unchanged {
    ($task:expr, $host:expr, $root:expr, $quantum:expr) => {{
        let task = &mut $task;
        let host = &$host;
        let root = &$root;
        let quantum = $quantum;
        let bytes = journal(root);
        let state = host.inspect();
        let numerical = host.decoder_inspection().unwrap();
        let usage = host.decoder_recovery_usage().unwrap();
        let audience = host.stream_snapshot().unwrap();
        let total = task.progress().total_events;
        assert_eq!(u64::try_from(total).unwrap(), host.revision());
        while task.progress().status == PreparationStatus::Replaying {
            let before = task.progress();
            let after = task.advance(host, before.replayed_events, quantum).unwrap();
            assert!(after.replayed_events > before.replayed_events);
            assert!(after.replayed_events - before.replayed_events <= quantum);
            assert_eq!(after.total_events, total);
            assert_eq!(after.journal_revision, host.revision());
            assert_eq!(journal(root), bytes);
            assert_eq!(host.inspect(), state);
            assert_eq!(host.decoder_inspection().unwrap(), numerical);
            assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
            assert_eq!(host.stream_snapshot().unwrap(), audience);
        }
        assert_eq!(task.progress().status, PreparationStatus::Ready);
        assert_eq!(task.progress().replayed_events, total);
        assert_eq!(journal(root), bytes);
    }};
}

#[test]
fn cooperative_ordinary_capture_and_reset_match_original_synchronous_results() {
    for quantum in [1, 7] {
        let root = Directory::new();
        let sync_root = Directory::new();
        let (mut host, _) = first(&root);
        let (mut sync, _) = first(&sync_root);
        for _ in 0..5 {
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
            sync.observe_time(sync.revision(), ElapsedTick(1)).unwrap();
        }
        let numerical = host.decoder_inspection().unwrap().numerical;
        let epoch = host.inspect().control.ledger.epoch;
        let expected = sync
            .capture_decoder_checkpoint(sync.revision(), 1, numerical.actor_revision, epoch)
            .unwrap();
        let mut capture = host
            .prepare_decoder_checkpoint(
                host.revision(),
                1,
                numerical.actor_revision,
                epoch,
                MAX_JOURNAL_EVENTS,
            )
            .unwrap();
        assert_eq!(capture.progress().checkpoint, 1);
        assert_eq!(capture.progress().operation, None);
        assert_eq!(capture.progress().replayed_events, 0);
        drain_unchanged!(capture, host, root, quantum);
        let saved = capture.finish(&mut host).unwrap();
        assert_eq!(saved.info(), expected.info());
        assert_eq!(
            host.decoder_recovery_usage().unwrap(),
            sync.decoder_recovery_usage().unwrap()
        );
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
        assert_eq!(host.revision(), sync.revision());

        generate(&mut host, 8);
        generate(&mut sync, 8);
        let control = instruction(&host, 900);
        assert_eq!(control, instruction(&sync, 900));
        let expected = sync
            .reset_decoder_checkpoint(sync.revision(), &expected, control.clone(), budget())
            .unwrap()
            .unwrap();
        let mut reset = host
            .prepare_decoder_reset(
                host.revision(),
                &saved,
                control.clone(),
                budget(),
                MAX_JOURNAL_EVENTS,
            )
            .unwrap();
        assert_eq!(reset.progress().operation, Some(900));
        drain_unchanged!(reset, host, root, quantum);
        let actual = reset.finish(&mut host).unwrap().unwrap();
        assert_eq!(actual, expected);
        assert_eq!(host.inspect().control, sync.inspect().control);
        assert_eq!(
            host.decoder_inspection().unwrap().numerical,
            sync.decoder_inspection().unwrap().numerical
        );
        assert_eq!(
            host.decoder_recovery_usage().unwrap(),
            sync.decoder_recovery_usage().unwrap()
        );

        // Historical exact retries retain the existing synchronous semantics.
        let bytes = journal(&root);
        let usage = host.decoder_recovery_usage().unwrap();
        assert_eq!(
            host.reset_decoder_checkpoint(0, &saved, control, budget(),)
                .unwrap()
                .unwrap(),
            actual
        );
        assert_eq!(journal(&root), bytes);
        assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    }
}

#[test]
fn cooperative_stream_reset_cancels_only_original_undispatched_work_then_publishes_fresh_text() {
    let root = Directory::new();
    let sync_root = Directory::new();
    let (mut host, reviewer) = first(&root);
    let (mut sync, sync_reviewer) = first(&sync_root);
    let mut capture = prepare_stream_capture(&host, 1);
    drain_unchanged!(capture, host, root, 3);
    let saved = capture.finish(&mut host).unwrap();
    let expected_saved = super::capture(&mut sync, 1);
    assert_eq!(saved.info(), expected_saved.info());
    assert_eq!(saved.after_request(), expected_saved.after_request());
    let audience = host.stream_snapshot().unwrap();
    let original_charge = audience.publication.control.ledger.charged;

    generate(&mut host, 8);
    generate(&mut sync, 8);
    let incident = frontier(&mut host, 800);
    assert_eq!(incident, frontier(&mut sync, 800));
    let cancelled = submit(&mut host, 92, 8);
    assert_eq!(cancelled, submit(&mut sync, 92, 8));
    let old_keys = review(&mut host, &reviewer, 92);
    let _expected_keys = review(&mut sync, &sync_reviewer, 92);
    let control = instruction(&host, 900);
    assert_eq!(control, instruction(&sync, 900));
    let expected = sync
        .reset_decoder_stream_checkpoint(
            sync.revision(),
            &expected_saved,
            control.clone(),
            budget(),
            incident,
        )
        .unwrap()
        .unwrap();
    let mut reset = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control.clone(),
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(reset, host, root, 2);
    assert_eq!(
        host.inspect().control.ledger.stages[&cancelled],
        ActionState::Authorized
    );
    assert!(host.inspect().control.ledger.reserved > 0);
    let receipt = reset.finish(&mut host).unwrap().unwrap();
    assert_eq!(receipt, expected);
    assert!(receipt.control.restored);
    assert!(receipt.control.cancelled.contains(&cancelled));
    assert_eq!(
        host.inspect().control.ledger.stages[&cancelled],
        ActionState::Cancelled
    );
    assert_eq!(host.inspect().control.ledger.reserved, 0);
    assert_eq!(host.inspect().control.ledger.charged, original_charge);
    assert_eq!(
        host.stream_snapshot().unwrap().confirmed,
        audience.confirmed
    );
    assert_eq!(
        host.stream_snapshot().unwrap().published,
        audience.published
    );
    assert!(
        host.dispatch(
            host.revision(),
            &old_keys.automatic,
            &old_keys.human,
            &old_keys.action,
            &old_keys.inputs,
            snapshot(),
        )
        .is_err()
    );

    let command = host
        .prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2))
        .unwrap();
    host.begin_decoder_text_after_stream_reset(host.revision(), &saved, 900, command)
        .unwrap();
    complete(&mut host, 9);
    let numerical = host.decoder_inspection().unwrap();
    let bytes = journal(&root);
    let usage = host.decoder_recovery_usage().unwrap();
    assert_eq!(
        host.reset_decoder_stream_checkpoint(0, &saved, control, budget(), incident,)
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.decoder_inspection().unwrap(), numerical);
    assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 10, request(b"ab", 2),)
            .is_err()
    );

    submit(&mut host, 93, 9);
    let message_charge = host.request_action(93).unwrap().spec().units;
    publish(&mut host, &reviewer, 93);
    let finish = host
        .prepare_decoder_text_finish(93, 94, ElapsedTick(100))
        .unwrap();
    let spec = host.stream_finish_spec(finish.deadline).unwrap();
    let finish_charge = spec.units;
    host.submit_request(host.revision(), 94, spec, snapshot())
        .unwrap();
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
    assert_eq!(
        host.decoder_inspection().unwrap().numerical,
        numerical.numerical
    );
}

#[test]
fn bounded_capture_rejects_wrong_owner_cursor_budget_and_unfinished_or_stale_finalization() {
    let root = Directory::new();
    let foreign_root = Directory::new();
    let (mut host, _) = first(&root);
    let (foreign, _) = first(&foreign_root);
    let bytes = journal(&root);
    let n = host.decoder_inspection().unwrap().numerical;
    let epoch = host.inspect().control.ledger.epoch;
    let short = usize::try_from(host.revision() - 1).unwrap();
    assert_eq!(
        host.prepare_decoder_stream_checkpoint(
            host.revision(),
            1,
            n.actor_revision,
            epoch,
            91,
            short,
        )
        .err(),
        Some(JournalError::Contract(Error::Limit))
    );
    assert_eq!(
        host.prepare_decoder_stream_checkpoint(host.revision(), 1, n.actor_revision, epoch, 91, 0,)
            .err(),
        Some(JournalError::Contract(Error::InvalidInput))
    );
    assert_eq!(
        host.prepare_decoder_stream_checkpoint(
            host.revision(),
            1,
            n.actor_revision,
            epoch,
            91,
            MAX_JOURNAL_EVENTS + 1,
        )
        .err(),
        Some(JournalError::Contract(Error::Limit))
    );

    let mut capture = prepare_stream_capture(&host, 1);
    let before = capture.progress();
    assert_eq!(
        capture.advance(&foreign, 0, 1).err(),
        Some(JournalError::Contract(Error::Binding))
    );
    assert_eq!(
        capture.advance(&host, 1, 1).err(),
        Some(JournalError::Contract(Error::Stale))
    );
    assert_eq!(
        capture.advance(&host, 0, 0).err(),
        Some(JournalError::Contract(Error::InvalidInput))
    );
    assert_eq!(capture.progress(), before);
    assert_eq!(journal(&root), bytes);
    assert_eq!(
        capture.finish(&mut host).err(),
        Some(JournalError::Contract(Error::Incomplete))
    );
    assert_eq!(journal(&root), bytes);
    assert!(host.decoder_stream_checkpoint(1).is_err());

    let mut capture = prepare_stream_capture(&host, 1);
    capture.advance(&host, 0, 1).unwrap();
    let before = capture.progress();
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let bytes = journal(&root);
    assert_eq!(
        capture.advance(&host, before.replayed_events, 1).err(),
        Some(JournalError::Contract(Error::Stale))
    );
    assert_eq!(capture.progress(), before);
    assert_eq!(
        capture.finish(&mut host).err(),
        Some(JournalError::Contract(Error::Stale))
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.decoder_recovery_usage().unwrap().checkpoints, 0);

    let mut fresh = prepare_stream_capture(&host, 1);
    drain_unchanged!(fresh, host, root, 5);
    fresh.finish(&mut host).unwrap();
    assert_eq!(host.decoder_recovery_usage().unwrap().checkpoints, 1);
}

#[test]
fn a_prepared_reset_cannot_keep_the_writer_alive_or_cross_recovered_owner_branding() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = super::capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let control = instruction(&host, 900);
    let mut reset = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control,
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(reset, host, root, 4);
    let usage = host.decoder_recovery_usage().unwrap();
    drop(host);
    let (mut host, _) = FileOversight::open_generated_text_stream_with_reserve(
        root.store(),
        profile(),
        stream(),
        &fixture::stopped(),
        &tokenizer(false),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    let bytes = journal(&root);
    assert_eq!(
        reset.finish(&mut host).err(),
        Some(JournalError::Contract(Error::Binding))
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    assert!(host.decoder_reset_result(900).is_err());

    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let control = instruction(&host, 901);
    assert_eq!(
        host.prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control.clone(),
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .err(),
        Some(JournalError::Contract(Error::Binding))
    );
    let fresh_saved = host.decoder_stream_checkpoint(saved.id()).unwrap();
    let mut fresh = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &fresh_saved,
            control,
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(fresh, host, root, 3);
    assert!(fresh.finish(&mut host).unwrap().unwrap().control.restored);
    assert!(host.decoder_inspection().unwrap().paused);
    let command = host
        .prepare_decoder_text_after_stream_reset(&fresh_saved, 901, 9, request(b"ab", 2))
        .unwrap();
    let bytes = journal(&root);
    assert!(
        host.begin_decoder_text_after_stream_reset(
            host.revision(),
            &fresh_saved,
            901,
            command.clone(),
        )
        .is_err()
    );
    assert_eq!(journal(&root), bytes);
    let n = host.decoder_inspection().unwrap().numerical;
    host.resume_decoder(host.revision(), n.actor_revision, n.position)
        .unwrap();
    host.begin_decoder_text_after_stream_reset(host.revision(), &fresh_saved, 901, command)
        .unwrap();
}

#[test]
fn abandoning_a_ready_reset_preserves_original_approval_and_publication_capability() {
    let root = Directory::new();
    let (mut host, reviewer) = first(&root);
    let saved = super::capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    submit(&mut host, 92, 8);
    let keys = review(&mut host, &reviewer, 92);
    let control = instruction(&host, 900);
    let mut reset = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control,
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(reset, host, root, 2);
    let before = host.inspect();
    let bytes = journal(&root);
    drop(reset);
    assert_eq!(host.inspect(), before);
    assert_eq!(journal(&root), bytes);
    assert!(host.decoder_reset_result(900).is_err());
    dispatch(&mut host, &keys);
    publish_dispatched(&mut host, &keys, true);
    assert_eq!(
        host.stream_snapshot()
            .unwrap()
            .confirmed
            .messages()
            .collect::<Vec<_>>(),
        ["A", "A"]
    );
    assert_eq!(host.inspect().executions, 2);
    assert_eq!(host.decoder_recovery_usage().unwrap().replay_attempts, 0);
}

#[test]
fn numerical_budget_refusal_is_committed_only_by_finish_and_funded_new_operation_can_restore() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = super::capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let control = instruction(&host, 900);
    let short = DecoderBudget { scalar_products: 0 };
    let before = host.inspect();
    let numerical = host.decoder_inspection().unwrap();
    let usage = host.decoder_recovery_usage().unwrap();
    let mut reset = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control.clone(),
            short,
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(reset, host, root, 1);
    assert_eq!(reset.finish(&mut host).unwrap(), Err(Error::Limit));
    assert_eq!(host.inspect().control, before.control);
    assert_eq!(host.revision(), before.revision + 1);
    assert_eq!(
        host.decoder_inspection().unwrap().numerical,
        numerical.numerical
    );
    assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    let bytes = journal(&root);
    assert_eq!(
        host.reset_decoder_stream_checkpoint(0, &saved, control.clone(), short, incident,)
            .unwrap(),
        Err(Error::Limit)
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(
        host.prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control.clone(),
            short,
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .err(),
        Some(JournalError::Contract(Error::Duplicate))
    );
    assert_eq!(
        host.reset_decoder_stream_checkpoint(host.revision(), &saved, control, budget(), incident,),
        Err(JournalError::Contract(Error::Binding))
    );
    assert_eq!(journal(&root), bytes);

    let control = instruction(&host, 901);
    let mut funded = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control,
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(funded, host, root, 3);
    assert!(funded.finish(&mut host).unwrap().unwrap().control.restored);
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 901, 9, request(b"ab", 2),)
            .is_ok()
    );
}

#[test]
fn a_new_unknown_liability_stales_a_ready_reset_and_cannot_be_refunded_by_repreparation() {
    let root = Directory::new();
    let (mut host, reviewer) = first(&root);
    let saved = super::capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let pending = submit(&mut host, 92, 8);
    let keys = review(&mut host, &reviewer, 92);
    let control = instruction(&host, 900);
    let mut reset = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control,
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(reset, host, root, 2);
    dispatch(&mut host, &keys);
    assert!(matches!(
        host.reconcile(host.revision(), pending).unwrap(),
        Reconciliation::AwaitingResolution,
    ));
    let state = host.inspect();
    let numerical = host.decoder_inspection().unwrap();
    let audience = host.stream_snapshot().unwrap();
    let usage = host.decoder_recovery_usage().unwrap();
    let bytes = journal(&root);
    assert_eq!(state.control.ledger.stages[&pending], ActionState::Unknown);
    assert!(state.control.ledger.charged > 0);
    assert_eq!(
        reset.finish(&mut host).err(),
        Some(JournalError::Contract(Error::Stale))
    );
    let control = instruction(&host, 901);
    assert!(
        host.prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control,
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .is_err()
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.inspect(), state);
    assert_eq!(host.decoder_inspection().unwrap(), numerical);
    assert_eq!(host.stream_snapshot().unwrap(), audience);
    assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    assert!(host.decoder_reset_result(900).is_err());
    assert!(host.decoder_reset_result(901).is_err());
}

#[test]
fn entered_replay_failure_is_retained_at_finalization_without_refunding_original_liability() {
    let root = Directory::new();
    let (mut host, reviewer) = FileOversight::create_generated_text_stream_with_reserve(
        root.store(),
        profile(),
        stream(),
        fixture::stopped_with_probe_budget(16),
        tokenizer(false),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    generate(&mut host, 7);
    submit(&mut host, 91, 7);
    publish(&mut host, &reviewer, 91);
    let saved = super::capture(&mut host, 1);
    generate(&mut host, 8);
    let incident = frontier(&mut host, 800);
    let pending = submit(&mut host, 92, 8);
    let keys = review(&mut host, &reviewer, 92);
    let control = instruction(&host, 900);
    let before = host.inspect();
    let usage = host.decoder_recovery_usage().unwrap();
    let mut reset = host
        .prepare_decoder_stream_reset(
            host.revision(),
            &saved,
            control.clone(),
            budget(),
            incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    drain_unchanged!(reset, host, root, 3);
    assert_eq!(
        host.decoder_inspection().unwrap().numerical.status,
        MonitoringStatus::Ready
    );
    let result = reset.finish(&mut host).unwrap();
    assert!(result.is_err());
    assert_eq!(host.inspect().control.ledger, before.control.ledger);
    assert_eq!(
        host.inspect().control.ledger.stages[&pending],
        ActionState::Authorized
    );
    assert!(host.inspect().control.ledger.reserved > 0);
    assert_ne!(
        host.decoder_inspection().unwrap().numerical.status,
        MonitoringStatus::Ready
    );
    let spent = host.decoder_recovery_usage().unwrap();
    assert_eq!(spent.replay_attempts, usage.replay_attempts + 1);
    assert!(spent.admitted_products > usage.admitted_products);
    assert!(
        host.dispatch(
            host.revision(),
            &keys.automatic,
            &keys.human,
            &keys.action,
            &keys.inputs,
            snapshot(),
        )
        .is_err()
    );
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2),)
            .is_err()
    );
    let bytes = journal(&root);
    let numerical = host.decoder_inspection().unwrap();
    assert_eq!(
        host.reset_decoder_stream_checkpoint(0, &saved, control, budget(), incident,)
            .unwrap(),
        result
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.decoder_inspection().unwrap(), numerical);
    assert_eq!(host.decoder_recovery_usage().unwrap(), spent);
    assert_eq!(
        host.stream_snapshot()
            .unwrap()
            .confirmed
            .messages()
            .collect::<Vec<_>>(),
        ["A"]
    );
}
