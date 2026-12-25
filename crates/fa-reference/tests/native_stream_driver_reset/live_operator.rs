//! The live native reset route must retain the driver's original helper and key
//! cleanup boundary. Socket fixture results do not qualify process containment.
use super::*;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileStreamResetOutcome as Outcome, FileStreamResetReceipt, FileStreamResetRequest,
    FileStreamResetSelection, FileSupervisorStreamResetGrant, FileSupervisorStreamResetPort,
};
use fa_reference::action::consequence::oversight::actor::Knowledge;

fn queued(
    rig: &mut Rig,
    checkpoint: u64,
    incident: u64,
    allowance: DecoderBudget,
) -> (
    FileSupervisorStreamResetPort,
    FileSupervisorStreamResetGrant,
    FileStreamResetRequest,
    usize,
) {
    let control = instruction(&rig.driver, 900);
    let selection = FileStreamResetSelection::new(
        checkpoint,
        incident,
        control.binding,
        control.retained_targets,
        allowance,
    )
    .unwrap();
    let maximum = usize::try_from(rig.driver.supervisor().host().unwrap().revision()).unwrap() + 8;
    let (port, grant) = rig
        .driver
        .supervisor()
        .decoder_stream_reset_port(4, 1, maximum, maximum, budget())
        .unwrap();
    rig.driver
        .supervisor_mut()
        .set_stream_reset_opportunity(true)
        .unwrap();
    let Knowledge::Known { value: plan, .. } = port.next(900, selection).unwrap() else {
        panic!("original native reset plan expected");
    };
    let request = plan.request().expect("valid original stream checkpoint");
    let Knowledge::Known { value: receipt, .. } = port.reset(request.clone()).unwrap() else {
        panic!("original queued receipt expected");
    };
    assert_eq!(receipt.outcome(), Outcome::Pending);
    assert_eq!(grant.remaining_operations(), 0);
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
    (port, grant, request, maximum)
}

fn complete_reset(rig: &mut Rig, maximum: usize) -> FileStreamResetReceipt {
    let bytes = journal(rig);
    let mut saw_ready = false;
    for _ in 0..maximum + 8 {
        let receipt = rig.driver.advance_stream_reset(1).unwrap().unwrap();
        match receipt.outcome() {
            Outcome::PreparingCompletion | Outcome::CompletionReady => {
                assert_eq!(journal(rig), bytes);
                saw_ready |= receipt.outcome() == Outcome::CompletionReady;
            }
            Outcome::Completed => {
                assert!(saw_ready);
                return receipt;
            }
            other => panic!("unexpected native driver reset phase {other:?}: {receipt:?}"),
        }
    }
    panic!("native driver reset exceeded original history bound");
}

#[test]
fn live_native_driver_finalizer_retires_old_keys_then_reviews_a_fresh_message() {
    let (mut rig, first_human) = first();
    let saved = capture(&mut rig, 1, 91);
    let incident = frontier(&mut rig);
    generate(&mut rig, 8);
    let cancelled = submit(&mut rig, 92, 8);
    rig.reviewed(92);
    let old_human = rig.human(1002, 30);
    assert!(step(&mut rig, Some(&first_human)).is_err());
    let before = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(
        before.control.ledger.stages[&cancelled],
        ActionState::Authorized
    );
    assert!(before.control.ledger.reserved > 0);
    let (port, grant, request, maximum) = queued(&mut rig, saved.id(), incident, budget());
    let completed = complete_reset(&mut rig, maximum);
    let original = completed.completion().unwrap().as_ref().unwrap();
    assert!(original.control().restored);
    assert_eq!(original.control().cancelled, vec![cancelled]);
    assert_eq!(
        original.control().refunded_units,
        before.control.ledger.reserved
    );
    {
        let host = rig.driver.supervisor().host().unwrap();
        assert_eq!(host.inspect().control.ledger.reserved, 0);
        assert_eq!(
            host.inspect().control.ledger.charged,
            before.control.ledger.charged
        );
        assert_eq!(
            host.human_status(1002).unwrap().disposition,
            HumanDisposition::Revoked
        );
    }
    stopped(&mut rig, 92);
    rig.driver
        .supervisor_mut()
        .set_stream_reset_opportunity(false)
        .unwrap();
    let fresh = rig
        .driver
        .prepare_decoder_text_after_stream_reset(&saved, 900, 9, model::request(b"ab", 2))
        .unwrap();
    rig.driver
        .begin_decoder_text_after_stream_reset(&saved, 900, fresh)
        .unwrap();
    complete(&mut rig, 9);
    submit(&mut rig, 93, 9);
    rig.start(93, 193);
    let deadline = rig.driver.next_review_deadline();
    let bytes = journal(&rig);
    let Knowledge::Known {
        value: historical, ..
    } = port.reset(request).unwrap()
    else {
        panic!("historical original reset receipt expected");
    };
    assert_eq!(historical, completed);
    assert_eq!(journal(&rig), bytes);
    assert_eq!(rig.driver.next_review_deadline(), deadline);
    assert!(matches!(
        rig.review_event(Verdict::Allow, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    assert!(step(&mut rig, Some(&old_human)).is_err());
    let human = rig.human(1003, 30);
    publish(&mut rig, &human);
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .stream_snapshot()
            .unwrap()
            .confirmed
            .messages()
            .collect::<Vec<_>>(),
        ["A", "A"]
    );
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
}

#[test]
fn live_native_budget_refusal_keeps_the_same_valid_socket_review_and_human_path() {
    let (mut rig, _) = first();
    let saved = capture(&mut rig, 1, 91);
    let incident = frontier(&mut rig);
    generate(&mut rig, 8);
    submit(&mut rig, 92, 8);
    rig.start(92, 192);
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let numerical = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap()
        .numerical;
    let deadline = rig.driver.next_review_deadline();
    assert!(deadline.is_some());
    let (port, grant, request, maximum) = queued(
        &mut rig,
        saved.id(),
        incident,
        DecoderBudget { scalar_products: 0 },
    );
    let completed = complete_reset(&mut rig, maximum);
    assert_eq!(completed.completion(), Some(&Err(Error::Limit)));
    assert_eq!(
        rig.driver.supervisor().host().unwrap().inspect().control,
        before.control
    );
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap()
            .numerical,
        numerical
    );
    assert_eq!(rig.driver.next_review_deadline(), deadline);
    assert_eq!(
        rig.driver.phase(),
        FileDriverPhase::Reviewing { request: 92 }
    );
    let bytes = journal(&rig);
    let Knowledge::Known {
        value: historical, ..
    } = port.reset(request).unwrap()
    else {
        panic!("acknowledged refusal expected");
    };
    assert_eq!(historical, completed);
    assert_eq!(journal(&rig), bytes);
    assert!(matches!(
        rig.review_event(Verdict::Allow, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    let human = rig.human(1002, 30);
    publish(&mut rig, &human);
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .stream_snapshot()
            .unwrap()
            .confirmed
            .messages()
            .collect::<Vec<_>>(),
        ["A", "A"]
    );
    assert_eq!(grant.remaining_operations(), 0);
}

#[test]
fn live_native_entered_replay_failure_retires_keys_without_refunding_original_liability() {
    let mut rig = owner_with_config(model::stopped_with_probe_budget(16));
    generate(&mut rig, 7);
    submit(&mut rig, 91, 7);
    rig.reviewed(91);
    let first_human = rig.human(1001, 30);
    publish(&mut rig, &first_human);
    let saved = capture(&mut rig, 1, 91);
    let incident = frontier(&mut rig);
    generate(&mut rig, 8);
    let attempt = submit(&mut rig, 92, 8);
    rig.reviewed(92);
    let _human = rig.human(1002, 30);
    assert!(step(&mut rig, Some(&first_human)).is_err());
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    let audience = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .stream_snapshot()
        .unwrap()
        .confirmed;
    assert_eq!(
        before.control.ledger.stages[&attempt],
        ActionState::Authorized
    );
    assert!(before.control.ledger.reserved > 0);
    let (port, grant, request, maximum) = queued(&mut rig, saved.id(), incident, budget());
    let completed = complete_reset(&mut rig, maximum);
    assert!(completed.completion().unwrap().is_err());
    let after = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(after.control.ledger, before.control.ledger);
    assert_eq!(after.executions, 1);
    {
        let host = rig.driver.supervisor().host().unwrap();
        assert_ne!(
            host.decoder_inspection().unwrap().numerical.status,
            MonitoringStatus::Ready
        );
        let spent = host.decoder_recovery_usage().unwrap();
        assert_eq!(spent.replay_attempts, usage.replay_attempts + 1);
        assert!(spent.admitted_products > usage.admitted_products);
        assert_eq!(
            host.human_status(1002).unwrap().disposition,
            HumanDisposition::Revoked
        );
        assert_eq!(host.stream_snapshot().unwrap().confirmed, audience);
    }
    assert!(
        rig.driver
            .step_with_evidence(
                || panic!("failed native reset acquired time"),
                |_, _| panic!("failed native reset acquired evidence"),
                None,
            )
            .is_err()
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), after);
    assert!(
        rig.driver
            .prepare_decoder_text_after_stream_reset(&saved, 900, 9, model::request(b"ab", 2),)
            .is_err()
    );
    let bytes = journal(&rig);
    let spent = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    let Knowledge::Known {
        value: historical, ..
    } = port.reset(request).unwrap()
    else {
        panic!("acknowledged original numerical failure expected");
    };
    assert_eq!(historical, completed);
    assert_eq!(journal(&rig), bytes);
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_recovery_usage()
            .unwrap(),
        spent
    );
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
    // Local key retirement is not authority to refund a live reservation.
    // Only the original separate cancellation can make that ledger transition.
    rig.driver.cancel_active().unwrap();
    let host = rig.driver.supervisor().host().unwrap();
    assert_eq!(
        host.inspect().control.ledger.stages[&attempt],
        ActionState::Cancelled
    );
    assert_eq!(host.inspect().control.ledger.reserved, 0);
    assert_eq!(
        host.inspect().control.ledger.charged,
        before.control.ledger.charged
    );
    assert_eq!(host.stream_snapshot().unwrap().confirmed, audience);
}
