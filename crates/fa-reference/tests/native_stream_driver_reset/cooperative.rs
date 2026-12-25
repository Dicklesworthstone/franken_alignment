//! Bounded native history preparation inside the original socket-driver lifecycle.
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    MAX_JOURNAL_EVENTS,
    observed::decoder::checkpoint::{
        FileDecoderCheckpointPreparationStatus as Status, stream::FileDecoderStreamResetPreparation,
    },
};

pub(super) fn capture(rig: &mut Rig, id: u64, after_request: u64) -> FileDecoderStreamCheckpoint {
    let (actor_revision, epoch) = {
        let host = rig.driver.supervisor().host().unwrap();
        (
            host.decoder_inspection().unwrap().numerical.actor_revision,
            host.inspect().control.ledger.epoch,
        )
    };
    let mut preparation = rig
        .driver
        .prepare_decoder_stream_checkpoint(
            id,
            actor_revision,
            epoch,
            after_request,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap();
    let bytes = journal(rig);
    while preparation.progress().status != Status::Ready {
        let before = preparation.progress();
        let after = rig
            .driver
            .advance_decoder_stream_checkpoint_preparation(
                &mut preparation,
                before.replayed_events,
                1,
            )
            .unwrap();
        assert_eq!(after.replayed_events, before.replayed_events + 1);
        assert_eq!(after.total_events, before.total_events);
        assert_eq!(journal(rig), bytes);
        assert!(rig.driver.decoder_stream_checkpoint(id).is_err());
    }
    rig.driver
        .finish_decoder_stream_checkpoint_preparation(preparation)
        .unwrap()
}

pub(super) fn prepare_reset(
    rig: &Rig,
    saved: &FileDecoderStreamCheckpoint,
    operation: u64,
    first_incident: u64,
) -> FileDecoderStreamResetPreparation {
    rig.driver
        .prepare_decoder_stream_reset(
            saved,
            instruction(&rig.driver, operation),
            budget(),
            first_incident,
            MAX_JOURNAL_EVENTS,
        )
        .unwrap()
}

pub(super) fn ready(rig: &mut Rig, preparation: &mut FileDecoderStreamResetPreparation) {
    let bytes = journal(rig);
    let numerical = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    let control = rig.driver.supervisor().host().unwrap().inspect().control;
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    let deadline = rig.driver.next_review_deadline();
    while preparation.progress().status != Status::Ready {
        let before = preparation.progress();
        let after = rig
            .driver
            .advance_decoder_stream_reset_preparation(preparation, before.replayed_events, 1)
            .unwrap();
        assert_eq!(after.replayed_events, before.replayed_events + 1);
        assert_eq!(after.total_events, before.total_events);
        assert_eq!(journal(rig), bytes);
        let host = rig.driver.supervisor().host().unwrap();
        assert_eq!(host.decoder_inspection().unwrap(), numerical);
        assert_eq!(host.inspect().control, control);
        assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
        assert_eq!(rig.driver.next_review_deadline(), deadline);
    }
    assert_eq!(
        preparation.progress().replayed_events,
        preparation.progress().total_events
    );
}

#[test]
fn unfinished_or_stale_preparations_preserve_the_current_live_helper_cohort() {
    let (mut rig, _) = first();
    let saved = super::capture(&mut rig, 1, 91);
    let first_incident = frontier(&mut rig);
    generate(&mut rig, 8);
    submit(&mut rig, 92, 8);
    rig.start(92, 192);
    let deadline = rig.driver.next_review_deadline();
    assert!(deadline.is_some());
    let bytes = journal(&rig);
    let incomplete = prepare_reset(&rig, &saved, 900, first_incident);
    assert_eq!(
        rig.driver
            .finish_decoder_stream_reset_preparation(incomplete),
        Err(JournalError::Contract(Error::Incomplete))
    );
    assert_eq!(journal(&rig), bytes);
    assert_eq!(rig.driver.next_review_deadline(), deadline);
    let mut stale = prepare_reset(&rig, &saved, 900, first_incident);
    ready(&mut rig, &mut stale);
    // A real clock acknowledgment appends history. Even a benign new event
    // cannot be silently adopted or rewound by this prepared candidate.
    {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    let bytes = journal(&rig);
    assert_eq!(
        rig.driver.finish_decoder_stream_reset_preparation(stale),
        Err(JournalError::Contract(Error::Stale))
    );
    assert_eq!(journal(&rig), bytes);
    assert_eq!(rig.driver.next_review_deadline(), deadline);
    assert_eq!(
        rig.driver.phase(),
        FileDriverPhase::Reviewing { request: 92 }
    );
    assert!(matches!(
        rig.review_event(Verdict::Allow, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    let human = rig.human(1002, 30);
    publish(&mut rig, &human);
    assert_eq!(
        rig.driver.supervisor().host().unwrap().inspect().executions,
        2
    );
}

#[test]
fn entered_prepared_reset_failure_retires_review_without_refunding_its_reservation() {
    let mut rig = owner_with_config(model::stopped_with_probe_budget(16));
    generate(&mut rig, 7);
    submit(&mut rig, 91, 7);
    rig.reviewed(91);
    let first_human = rig.human(1001, 30);
    publish(&mut rig, &first_human);
    let saved = super::capture(&mut rig, 1, 91);
    let first_incident = frontier(&mut rig);
    generate(&mut rig, 8);
    let attempt = submit(&mut rig, 92, 8);
    rig.reviewed(92);
    let _human = rig.human(1002, 30);
    assert!(step(&mut rig, Some(&first_human)).is_err());
    let before = rig.driver.supervisor().host().unwrap().inspect().control;
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    assert_eq!(before.ledger.stages[&attempt], ActionState::Authorized);
    assert!(before.ledger.reserved > 0);
    let mut preparation = prepare_reset(&rig, &saved, 900, first_incident);
    ready(&mut rig, &mut preparation);
    assert!(
        rig.driver
            .finish_decoder_stream_reset_preparation(preparation)
            .unwrap()
            .is_err()
    );
    let host = rig.driver.supervisor().host().unwrap();
    assert_ne!(
        host.decoder_inspection().unwrap().numerical.status,
        MonitoringStatus::Ready
    );
    assert_eq!(host.inspect().control.ledger, before.ledger);
    assert_eq!(
        host.decoder_recovery_usage().unwrap().replay_attempts,
        usage.replay_attempts + 1
    );
    assert!(host.decoder_recovery_usage().unwrap().admitted_products > usage.admitted_products);
    assert_eq!(
        host.human_status(1002).unwrap().disposition,
        HumanDisposition::Revoked
    );
    drop(host);
    assert_eq!(rig.driver.next_review_deadline(), None);
    assert!(
        rig.driver
            .step_with_evidence(
                || panic!("withdrawn native source acquired time"),
                |_, _| panic!("withdrawn native source acquired evidence"),
                None,
            )
            .is_err()
    );
    rig.driver.cancel_active().unwrap();
    let host = rig.driver.supervisor().host().unwrap();
    assert_eq!(
        host.inspect().control.ledger.stages[&attempt],
        ActionState::Cancelled
    );
    assert_eq!(host.inspect().control.ledger.reserved, 0);
    assert_eq!(host.inspect().control.ledger.charged, before.ledger.charged);
}
