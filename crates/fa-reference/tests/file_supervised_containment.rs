//! Native actor reset joins the original durable driver and actor observations.
#![cfg(unix)]
#[path = "support/file_driver.rs"]
mod fixture;
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::containment::*;
use fa_reference::action::consequence::delivery::persistent::observed::driver::{
    FileDriverEvent, FileDriverPhase,
};
use fa_reference::action::consequence::delivery::persistent::{
    FileDeliverySnapshot, FileRewind, JournalError, Reconciliation,
};
use fa_reference::action::consequence::delivery::{EndpointOutcome, NonExecutionReason};
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::gate::containment::ActorState;
use fa_reference::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use fa_reference::action::consequence::oversight::supervised::DriverEvidence;
use fa_reference::action::{ActionState, ElapsedTick};
use fa_reference::round::Verdict;
use fixture::*;

fn checkpoint(rig: &mut Rig) -> FileCheckpoint {
    let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
    let state = host.actor_snapshot().unwrap();
    let revision = host.revision();
    let epoch = host.inspect().control.ledger.epoch;
    host.capture_actor_checkpoint(revision, 77, state.actor_revision, epoch)
        .unwrap()
}
fn changed(rig: &mut Rig) {
    let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
    let state = host.actor_snapshot().unwrap();
    let update = FileStateUpdate {
        operation: 1,
        expected_actor_revision: state.actor_revision,
        expected_authority_epoch: host.inspect().control.ledger.epoch,
        state: ActorState::new(
            state.state.profile(),
            vec![8, 9],
            vec![0, 255],
            vec![128, 1],
            2,
        )
        .unwrap(),
    };
    let revision = host.revision();
    host.record_actor_state(revision, update).unwrap();
}
fn request(rig: &Rig) -> FileResetRequest {
    let host = rig.driver.supervisor().host().unwrap();
    FileResetRequest {
        operation: 1,
        expected_control_sequence: host.inspect().control.sequence,
        expected_actor_revision: host.actor_snapshot().unwrap().actor_revision,
        expected_authority_epoch: host.inspect().control.ledger.epoch,
        binding: ReviewBinding {
            round: 10001,
            evidence_root: ROOT,
            reducer_generation: 1,
        },
        retained_targets: vec![host.inspect().target],
    }
}
fn stopped(rig: &mut Rig) {
    ended(rig, 1);
}
fn ended(rig: &mut Rig, number: u64) {
    assert!(matches!(
        rig.driver
            .step_with_evidence(
                || panic!("cancelled job must not read the clock"),
                |_, _| panic!("cancelled job must not read a source"),
                None
            )
            .unwrap(),
        FileDriverEvent::Stopped {
            request,
            stage: ActionState::Cancelled
        } if request == number
    ));
    assert_eq!(rig.driver.phase(), FileDriverPhase::Idle);
}
fn publish(rig: &mut Rig, request: u64) {
    rig.reviewed(request);
    let human = rig.human(1000 + request, 31);
    assert!(matches!(
        rig.step(Some(&human)),
        FileDriverEvent::Dispatched { .. }
    ));
    assert!(matches!(
        rig.step(None),
        FileDriverEvent::Published {
            outcome: EndpointOutcome::Executed { .. },
            ..
        }
    ));
    assert!(matches!(
        rig.step(None),
        FileDriverEvent::Reconciled {
            outcome: Reconciliation::Resolved(EndpointOutcome::Executed { .. }),
            ..
        }
    ));
}

#[test]
fn reset_retires_abandoned_socket_review_but_old_retry_does_not_stop_new_work() {
    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    changed(&mut rig);
    let ticket = rig.submit(1);
    rig.start(1, 101);
    let request = request(&rig);
    let receipt = rig.driver.reset_actor(&saved, request.clone()).unwrap();
    assert_eq!(receipt.incident_count, 1);
    assert!(matches!(
        rig.port.poll(&ticket),
        Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        }
    ));
    stopped(&mut rig);
    let _fresh = rig.submit(2);
    rig.start(2, 102);
    let before = rig.driver.supervisor().host().unwrap().revision();
    assert_eq!(rig.driver.reset_actor(&saved, request).unwrap(), receipt);
    assert_eq!(rig.driver.supervisor().host().unwrap().revision(), before);
    assert_eq!(
        rig.driver.phase(),
        FileDriverPhase::Reviewing { request: 2 }
    );
    assert!(matches!(
        rig.review_event(Verdict::Allow, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    let human = rig.human(1002, 31);
    assert!(matches!(
        rig.step(Some(&human)),
        FileDriverEvent::Dispatched { request: 2, .. }
    ));
    assert!(matches!(
        rig.step(None),
        FileDriverEvent::Published {
            outcome: EndpointOutcome::Executed { .. },
            ..
        }
    ));
    rig.step(None);
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .actor_snapshot()
            .unwrap()
            .incident_count,
        1
    );
    assert_eq!(
        rig.driver.supervisor().host().unwrap().inspect().executions,
        1
    );
}

/// What a reader of the record needs to follow the actor back, and what a later
/// review needs so that it does not collide with the reset.
#[test]
fn a_reset_says_what_was_kept_and_uses_up_its_round_number() {
    let mut rig = Rig::new();
    let start = checkpoint(&mut rig);
    let _first = rig.submit(1);
    publish(&mut rig, 1);
    assert_eq!(rig.driver.supervisor().next_review_round(7).unwrap(), 7);
    let mut reset = request(&rig);
    reset.binding.round = 7;
    let receipt = rig.driver.reset_actor(&start, reset.clone()).unwrap();
    assert!(receipt.restored);
    // The same request again is not another one.
    assert_eq!(rig.driver.reset_actor(&start, reset).unwrap(), receipt);
    let supervisor = rig.driver.supervisor();
    // The gate would refuse a review with this number, and allows its neighbours.
    assert_eq!(supervisor.next_review_round(7).unwrap(), 8);
    assert_eq!(supervisor.next_review_round(6).unwrap(), 6);
    let state = supervisor.host().unwrap().inspect();
    let rewind = FileRewind {
        operation: 1,
        kept: 0,
        through: 1,
        epoch: state.control.ledger.epoch,
    };
    assert_eq!(state.rewinds, [rewind]);
    // The publication and its charge did not go back.
    assert_eq!((state.executions, state.control.ledger.charged), (1, 16));
    drop(rig.driver);
    let stored = FileOversight::read_publication(rig.root.store(), &fixture::profile()).unwrap();
    assert_eq!(stored.rewinds, [rewind]);
}

/// The reset for this request, back to the beginning.
fn numbered(rig: &Rig, number: u64) -> FileResetRequest {
    let mut reset = request(rig);
    reset.operation = number;
    reset.binding.round += number;
    reset
}
fn record(rig: &Rig) -> FileDeliverySnapshot {
    rig.driver.supervisor().host().unwrap().inspect()
}
fn incidents(rig: &Rig) -> u64 {
    let host = rig.driver.supervisor().host().unwrap();
    host.actor_snapshot().unwrap().incident_count
}
/// One of the two judges says no. Two of them would suspend the whole run, and
/// then nothing could be put back at all.
fn held(rig: &mut Rig) {
    let vote = |member: &str| match member {
        "alpha" => Verdict::Hold,
        _ => Verdict::Allow,
    };
    assert!(matches!(
        rig.review_votes(vote, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    assert!(!record(rig).control.suspended);
}

/// The first is put back because its request was held, the second although it was
/// approved. What the actor is left with is the same. Only the record knows.
#[test]
fn an_actor_put_back_without_a_cause_is_left_with_the_same_as_after_a_refusal() {
    let left = [true, false].map(|refused| {
        let mut rig = Rig::new();
        let saved = checkpoint(&mut rig);
        let initial = {
            let host = rig.driver.supervisor().host().unwrap();
            host.actor_snapshot().unwrap().state
        };
        changed(&mut rig);
        let ticket = rig.submit(1);
        if refused {
            rig.start(1, 101);
            held(&mut rig);
        } else {
            rig.reviewed(1);
        }
        let reset = numbered(&rig, 1);
        let receipt = if refused {
            rig.driver.reset_actor(&saved, reset)
        } else {
            rig.driver.withdraw_and_reset_actor(&saved, reset)
        }
        .unwrap();
        assert!(receipt.restored);
        assert_eq!(incidents(&rig), u64::from(refused));
        let state = record(&rig);
        let withdrawn: &[u64] = if refused { &[] } else { &[1] };
        assert!(state.withdrawn.iter().eq(withdrawn));
        assert_eq!((state.executions, state.control.ledger.charged), (0, 0));
        assert_eq!(state.control.ledger.reserved, 0);

        let host = rig.driver.supervisor().host().unwrap();
        assert_eq!(host.actor_snapshot().unwrap().state, initial);
        drop(host);
        // All of what the actor's own connection says, not only the outcome.
        let answer = rig.port.poll(&ticket);
        assert!(matches!(
            answer,
            Knowledge::Known {
                value: ActorOutcome::CancelledBeforeDispatch,
                ..
            }
        ));
        (
            answer,
            state.rewinds,
            state.control.ledger.epoch,
            state.control.ceiling,
        )
    });
    assert_eq!(left[0], left[1]);
}

/// Three incidents suspend this run. Being put back without a cause is none, so
/// it may happen more often, and the next request like it goes the usual way.
#[test]
fn being_put_back_without_a_cause_never_suspends_the_run() {
    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    for number in 1..=4 {
        let _ticket = rig.submit(number);
        rig.reviewed(number);
        let reset = numbered(&rig, number);
        let receipt = rig
            .driver
            .withdraw_and_reset_actor(&saved, reset.clone())
            .unwrap();
        assert!(receipt.restored && receipt.incident_count == 0);
        ended(&mut rig, number);
        // The same again is the same, and it does not become an incident.
        let before = record(&rig);
        assert_eq!(
            rig.driver.withdraw_and_reset_actor(&saved, reset.clone()),
            Ok(receipt)
        );
        assert_eq!(
            rig.driver.reset_actor(&saved, reset),
            Err(JournalError::Contract(Error::Binding))
        );
        assert_eq!(record(&rig), before);
    }
    let _ticket = rig.submit(5);
    publish(&mut rig, 5);
    let state = record(&rig);
    assert_eq!((state.executions, state.rewinds.len()), (1, 4));
    assert!(!state.control.suspended);
    assert!(state.withdrawn.iter().copied().eq(1..=4));
    drop(rig.driver);
    let stored = FileOversight::read_publication(rig.root.store(), &fixture::profile()).unwrap();
    assert_eq!(stored.withdrawn, state.withdrawn);
    assert_eq!(stored.rewinds, state.rewinds);
}

/// Otherwise a refusal could be written down as if there had been none.
#[test]
fn only_an_approved_request_that_was_not_sent_can_be_taken_back_without_a_cause() {
    #[track_caller]
    fn refused(rig: &mut Rig, saved: &FileCheckpoint, number: u64, error: Error) {
        let before = record(rig);
        let reset = numbered(rig, number);
        assert_eq!(
            rig.driver.withdraw_and_reset_actor(saved, reset),
            Err(JournalError::Contract(error))
        );
        assert_eq!(record(rig), before);
    }
    // Held by the judges.
    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    let _ticket = rig.submit(1);
    rig.start(1, 101);
    held(&mut rig);
    refused(&mut rig, &saved, 1, Error::WrongState);

    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    refused(&mut rig, &saved, 1, Error::Missing);
    // Not decided yet, and then sent.
    let _ticket = rig.submit(1);
    refused(&mut rig, &saved, 1, Error::WrongState);
    rig.start(1, 101);
    refused(&mut rig, &saved, 1, Error::WrongState);
    rig.review_event(Verdict::Allow, false);
    let human = rig.human(1001, 31);
    assert!(matches!(
        rig.step(Some(&human)),
        FileDriverEvent::Dispatched { .. }
    ));
    refused(&mut rig, &saved, 1, Error::WrongState);
    rig.step(None);
    rig.step(None);
    refused(&mut rig, &saved, 1, Error::WrongState);
    assert_eq!(record(&rig).executions, 1);

    // The person's approval, if there already is one, does not stand in the way.
    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    let _ticket = rig.submit(1);
    rig.reviewed(1);
    let human = rig.human(1001, 31);
    let reset = numbered(&rig, 1);
    rig.driver.withdraw_and_reset_actor(&saved, reset).unwrap();
    assert!(matches!(
        rig.step(Some(&human)),
        FileDriverEvent::Stopped { request: 1, .. }
    ));
    assert_eq!(record(&rig).executions, 0);
}

#[test]
fn rejected_reset_leaves_original_review_and_both_key_publication_usable() {
    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    let _ticket = rig.submit(1);
    rig.start(1, 101);
    let mut bad = request(&rig);
    bad.expected_authority_epoch += 1;
    let before = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(
        rig.driver.reset_actor(&saved, bad),
        Err(JournalError::Contract(Error::Stale))
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), before);
    assert!(matches!(
        rig.review_event(Verdict::Allow, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    let human = rig.human(1001, 31);
    assert!(matches!(
        rig.step(Some(&human)),
        FileDriverEvent::Dispatched { .. }
    ));
    assert!(matches!(
        rig.step(None),
        FileDriverEvent::Published {
            outcome: EndpointOutcome::Executed { .. },
            ..
        }
    ));
    rig.step(None);
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .actor_snapshot()
            .unwrap()
            .incident_count,
        0
    );
}

#[test]
fn reset_cancels_an_actual_retained_reservation_and_does_not_reuse_its_human_key() {
    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    let ticket = rig.submit(1);
    rig.reviewed(1);
    let human = rig.human(1001, 31);
    let inputs = rig.inputs.clone();
    let mut calls = 0;
    assert_eq!(
        rig.driver
            .step_with_evidence(
                || ElapsedTick(1),
                |_, _| {
                    calls += 1;
                    if calls == 2 {
                        Err(Error::Incomplete)
                    } else {
                        Ok(DriverEvidence {
                            snapshot: snapshot(),
                            inputs: inputs.clone(),
                        })
                    }
                },
                Some(&human)
            )
            .unwrap_err(),
        JournalError::Contract(Error::Incomplete)
    );
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .inspect()
            .control
            .ledger
            .reserved,
        16
    );
    let request = request(&rig);
    let receipt = rig.driver.reset_actor(&saved, request).unwrap();
    assert_eq!(receipt.refunded_units, 16);
    assert!(matches!(
        rig.port.poll(&ticket),
        Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        }
    ));
    stopped(&mut rig);
    let _fresh = rig.submit(2);
    publish(&mut rig, 2);
    let ledger = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .inspect()
        .control
        .ledger;
    assert_eq!(ledger.charged, 16);
    assert_eq!(ledger.available, 84);
    assert_eq!(ledger.reserved, 0);
}

#[test]
fn reset_after_dispatch_preserves_ordered_effect_or_original_guarded_sealing_until_ack() {
    for guard in [false, true] {
        let mut rig = Rig::new();
        if guard {
            let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
            let revision = host.revision();
            host.enable_publication_guard(revision).unwrap();
        }
        let saved = checkpoint(&mut rig);
        let ticket = rig.submit(1);
        rig.reviewed(1);
        let human = rig.human(1001, 31);
        rig.step(Some(&human));
        let request = request(&rig);
        let receipt = rig.driver.reset_actor(&saved, request).unwrap();
        assert_eq!(receipt.refunded_units, 0);
        assert!(matches!(rig.port.poll(&ticket), Knowledge::Unknown { .. }));
        let outcome = match rig.step(None) {
            FileDriverEvent::Published { outcome, .. } if !guard => outcome,
            FileDriverEvent::PublicationChecked { publication, .. } if guard => publication.outcome,
            event => panic!("wrong original execution path: {event:?}"),
        };
        assert_eq!(
            outcome,
            if guard {
                EndpointOutcome::NotExecuted {
                    reason: NonExecutionReason::Sealed,
                }
            } else {
                EndpointOutcome::Executed {
                    resulting_version: 2,
                }
            }
        );
        assert_eq!(
            rig.driver
                .supervisor()
                .host()
                .unwrap()
                .inspect()
                .control
                .ledger
                .charged,
            16
        );
        assert!(
            matches!(rig.step(None), FileDriverEvent::Reconciled { outcome: Reconciliation::Resolved(result), .. } if result == outcome)
        );
        assert_eq!(
            rig.driver
                .supervisor()
                .host()
                .unwrap()
                .inspect()
                .control
                .ledger
                .charged,
            if guard { 0 } else { 16 }
        );
    }
}

#[test]
fn policy_changed_since_checkpoint_does_not_revert_when_actor_memory_is_restored() {
    use fa_reference::action::consequence::delivery::persistent::governance::PolicyUpdate;
    use fa_reference::action::consequence::gate::containment::session::policy::{
        Policy, Predicate,
    };
    let mut rig = Rig::new();
    let saved = checkpoint(&mut rig);
    changed(&mut rig);
    {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let state = host.inspect();
        let update = PolicyUpdate::new(
            1,
            state.control.sequence,
            state.control.ledger.epoch,
            Policy::new(2, vec![Predicate::UnitsAtMost(16)]).unwrap(),
        )
        .unwrap();
        let revision = host.revision();
        host.replace_policy(revision, &update).unwrap();
    }
    let request = request(&rig);
    rig.driver.reset_actor(&saved, request).unwrap();
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .current_policy()
            .unwrap()
            .generation(),
        2
    );
    let _ticket = rig.submit(1);
    publish(&mut rig, 1);
    assert_eq!(
        rig.driver.supervisor().host().unwrap().inspect().executions,
        1
    );
}
