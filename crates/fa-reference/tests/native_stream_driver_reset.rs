//! Native confirmed-stream containment through the SAME original driver owner.
//! Synthetic weights exercise real numerical replay, socket helper review and
//! separate human approval; they do not establish trained-model restart fidelity.
#![cfg(unix)]
#![forbid(unsafe_code)]
#[path = "native_stream_driver_reset/cooperative.rs"]
mod cooperative;
#[path = "native_stream_driver_reset/fixture.rs"]
mod fixture;
#[path = "native_stream_driver_reset/live_operator.rs"]
mod live_operator;
#[path = "native_stream_checkpoint_reset/fixture.rs"]
mod model;
#[path = "support/file_driver.rs"]
mod socket_fixture;

use fa_reference::Error;
use fa_reference::action::consequence::activation::monitor::decoder::MonitoringStatus;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::{
    MAX_SAMPLING_ENTRIES, text::TextGenerationRequest, tokenizer::ByteBpe,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, MAX_DECODER_PRODUCTS,
};
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::{
    JournalError, Reconciliation, RecoveryReserve,
    observed::{
        FileHumanPermit, FileOversight, FileOversightProfile,
        containment::FileResetRequest,
        decoder::{
            FileDecoderConfig, checkpoint::stream::FileDecoderStreamCheckpoint,
            text::FileTextGenerationCommand,
        },
        driver::{FileDriverEvent, FileDriverPhase, FileSupervisedDriver},
        narrowing::FileAuthorityNarrowRequest,
        stream::generated::FileTextMessageRequest,
    },
    requests::FileRequestDisposition,
};
use fa_reference::action::consequence::delivery::stream::{ReleaseFrame, StreamProfile};
use fa_reference::action::consequence::gate::{
    ReviewBinding,
    containment::session::policy::{Policy, Predicate},
};
use fa_reference::action::consequence::oversight::{
    human::HumanDisposition, supervised::DriverEvidence,
};
use fa_reference::action::{ActionState, ElapsedTick, ResolvedTarget};
use fa_reference::round::Verdict;
use fixture::*;
use socket_fixture::{Rig, snapshot};

#[test]
fn driver_stream_reset_retires_old_keys_then_reviews_and_publishes_a_fresh_message_and_finish() {
    stream_reset_publication(false);
}

#[test]
fn cooperative_driver_stream_reset_reaches_fresh_two_key_message_and_finish() {
    stream_reset_publication(true);
}

fn stream_reset_publication(cooperative: bool) {
    let (mut rig, first_human) = first();
    let saved = if cooperative {
        cooperative::capture(&mut rig, 1, 91)
    } else {
        capture(&mut rig, 1, 91)
    };
    let captured = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .stream_snapshot()
        .unwrap();
    let first_incident = frontier(&mut rig);
    generate(&mut rig, 8);
    let cancelled = submit(&mut rig, 92, 8);
    rig.reviewed(92);
    let old_human = rig.human(1002, 30);
    // The consumed first-message key cannot dispatch this successor. The actual
    // driver has already retained its automatic reservation when it refuses.
    assert!(step(&mut rig, Some(&first_human)).is_err());
    let before = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(
        before.control.ledger.stages[&cancelled],
        ActionState::Authorized
    );
    assert!(before.control.ledger.reserved > 0);
    let reset = instruction(&rig.driver, 900);
    let receipt = if cooperative {
        let mut prepared = cooperative::prepare_reset(&rig, &saved, 900, first_incident);
        cooperative::ready(&mut rig, &mut prepared);
        assert!(
            rig.driver
                .prepare_decoder_text_after_stream_reset(&saved, 900, 9, model::request(b"ab", 2),)
                .is_err()
        );
        rig.driver
            .finish_decoder_stream_reset_preparation(prepared)
            .unwrap()
            .unwrap()
    } else {
        rig.driver
            .reset_decoder_stream_checkpoint(&saved, reset.clone(), budget(), first_incident)
            .unwrap()
            .unwrap()
    };
    assert!(receipt.control.restored);
    assert_eq!(receipt.control.cancelled, vec![cancelled]);
    assert_eq!(
        receipt.control.refunded_units,
        before.control.ledger.reserved
    );
    assert_eq!(receipt.position, saved.info().position);
    assert_eq!(receipt.sampled_draws, saved.info().sampled_draws);
    {
        let host = rig.driver.supervisor().host().unwrap();
        assert_eq!(
            host.inspect().control.ledger.charged,
            before.control.ledger.charged
        );
        assert_eq!(host.inspect().control.ledger.reserved, 0);
        assert_eq!(
            host.human_status(1002).unwrap().disposition,
            HumanDisposition::Revoked
        );
        let stream = host.stream_snapshot().unwrap();
        assert_eq!(stream.confirmed, captured.confirmed);
        assert_eq!(stream.published, captured.published);
        assert_eq!(stream.publication.executions, 1);
        assert!(
            host.prepare_decoder_text_continuation(91, 9, model::request(b"ab", 2))
                .is_err()
        );
    }
    stopped(&mut rig, 92);

    let bytes = journal(&rig);
    let prepared = rig
        .driver
        .prepare_decoder_text_after_stream_reset(&saved, 900, 9, model::request(b"ab", 2))
        .unwrap();
    assert_eq!(journal(&rig), bytes);
    rig.driver
        .begin_decoder_text_after_stream_reset(&saved, 900, prepared)
        .unwrap();
    complete(&mut rig, 9);
    submit(&mut rig, 93, 9);
    let next_charge = {
        let host = rig.driver.supervisor().host().unwrap();
        let action = host.request_action(93).unwrap();
        let frame = ReleaseFrame::decode(&action.spec().payload).unwrap();
        assert_eq!(frame.prior_messages(), &["A"]);
        assert_eq!(frame.message(), Some("A"));
        action.spec().units
    };
    rig.start(93, 193);
    let deadline = rig.driver.next_review_deadline();
    let bytes = journal(&rig);
    let current = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    assert_eq!(
        rig.driver
            .reset_decoder_stream_checkpoint(&saved, reset, budget(), first_incident,)
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(journal(&rig), bytes);
    assert_eq!(rig.driver.next_review_deadline(), deadline);
    assert_eq!(
        rig.driver.phase(),
        FileDriverPhase::Reviewing { request: 93 }
    );
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap(),
        current
    );
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_recovery_usage()
            .unwrap(),
        usage
    );
    assert!(
        rig.driver
            .prepare_decoder_text_after_stream_reset(&saved, 900, 10, model::request(b"ab", 2),)
            .is_err()
    );
    assert!(matches!(
        rig.review_event(Verdict::Allow, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    assert!(step(&mut rig, Some(&old_human)).is_err());
    assert_eq!(
        rig.driver.supervisor().host().unwrap().inspect().executions,
        1
    );
    let human = rig.human(1003, 30);
    publish(&mut rig, &human);

    let finish_charge = {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let finish = host
            .prepare_decoder_text_finish(93, 94, ElapsedTick(100))
            .unwrap();
        let spec = host.stream_finish_spec(finish.deadline).unwrap();
        assert_eq!(spec.target, Some(finish.target));
        assert_eq!(spec.policy_epoch, finish.expected_policy_epoch);
        let units = spec.units;
        let revision = host.revision();
        host.submit_request(revision, 94, spec, snapshot()).unwrap();
        units
    };
    let numerical = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap()
        .numerical;
    rig.reviewed(94);
    let human = rig.human(1004, 30);
    publish(&mut rig, &human);
    let host = rig.driver.supervisor().host().unwrap();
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
        captured.publication.control.ledger.charged + next_charge + finish_charge
    );
    assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
}

#[test]
fn native_stream_preflight_refusal_preserves_the_same_live_helper_cohort() {
    let (mut rig, _) = first();
    let saved = capture(&mut rig, 1, 91);
    let (mut foreign, _) = first();
    let foreign_saved = capture(&mut foreign, 1, 91);
    let first_incident = frontier(&mut rig);
    generate(&mut rig, 8);
    submit(&mut rig, 92, 8);
    rig.start(92, 192);
    let reset = instruction(&rig.driver, 900);
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let numerical = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap()
        .numerical;
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    let deadline = rig.driver.next_review_deadline();
    assert!(deadline.is_some());
    let bytes = journal(&rig);
    assert_eq!(
        rig.driver.reset_decoder_stream_checkpoint(
            &foreign_saved,
            reset.clone(),
            budget(),
            first_incident,
        ),
        Err(JournalError::Contract(Error::Binding))
    );
    assert_eq!(journal(&rig), bytes);
    let small = DecoderBudget { scalar_products: 0 };
    assert_eq!(
        rig.driver
            .reset_decoder_stream_checkpoint(&saved, reset.clone(), small, first_incident,)
            .unwrap(),
        Err(Error::Limit)
    );
    let bytes = journal(&rig);
    assert_eq!(
        rig.driver
            .reset_decoder_stream_checkpoint(&saved, reset, small, first_incident,)
            .unwrap(),
        Err(Error::Limit)
    );
    assert_eq!(journal(&rig), bytes);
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
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_recovery_usage()
            .unwrap(),
        usage
    );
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
}

#[test]
fn native_driver_reset_cannot_erase_sent_unknown_unconfirmed_or_newer_audiences() {
    for boundary in 0..4 {
        let (mut rig, _) = first();
        let saved = capture(&mut rig, 1, 91);
        let first_incident = frontier(&mut rig);
        generate(&mut rig, 8);
        let attempt = submit(&mut rig, 92, 8);
        rig.reviewed(92);
        let human = rig.human(1002, 30);
        assert!(matches!(
            step(&mut rig, Some(&human)).unwrap(),
            FileDriverEvent::Dispatched { .. }
        ));
        match boundary {
            0 => {}
            1 => {
                let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
                let revision = host.revision();
                assert_eq!(
                    host.reconcile(revision, attempt).unwrap(),
                    Reconciliation::AwaitingResolution
                );
            }
            2 | 3 => {
                assert!(
                    matches!(step(&mut rig, None).unwrap(), FileDriverEvent::PublicationChecked {
                    publication, ..
                } if matches!(publication.outcome, EndpointOutcome::Executed { .. }))
                );
                if boundary == 3 {
                    assert!(matches!(
                        step(&mut rig, None).unwrap(),
                        FileDriverEvent::Reconciled {
                            outcome: Reconciliation::Resolved(EndpointOutcome::Executed { .. }),
                            ..
                        }
                    ));
                }
            }
            _ => unreachable!(),
        }
        let before = rig
            .driver
            .supervisor()
            .host()
            .unwrap()
            .stream_snapshot()
            .unwrap();
        let numerical = rig
            .driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap();
        let usage = rig
            .driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_recovery_usage()
            .unwrap();
        let bytes = journal(&rig);
        let reset = instruction(&rig.driver, 900);
        assert!(
            rig.driver
                .reset_decoder_stream_checkpoint(&saved, reset, budget(), first_incident,)
                .is_err(),
            "audience boundary {boundary}"
        );
        assert_eq!(journal(&rig), bytes);
        assert_eq!(
            rig.driver
                .supervisor()
                .host()
                .unwrap()
                .stream_snapshot()
                .unwrap(),
            before
        );
        assert_eq!(
            rig.driver
                .supervisor()
                .host()
                .unwrap()
                .decoder_inspection()
                .unwrap(),
            numerical
        );
        assert_eq!(
            rig.driver
                .supervisor()
                .host()
                .unwrap()
                .decoder_recovery_usage()
                .unwrap(),
            usage
        );
        assert!(before.publication.control.ledger.charged > 0);
        if boundary == 1 {
            assert!(matches!(
                rig.driver
                    .step_with_evidence(
                        || ElapsedTick(1),
                        |_, _| panic!("Unknown acquired publication evidence"),
                        None,
                    )
                    .unwrap(),
                FileDriverEvent::Reconciled {
                    outcome: Reconciliation::AwaitingResolution,
                    ..
                }
            ));
            let host = rig.driver.supervisor().host().unwrap();
            assert_eq!(
                host.inspect().control.ledger.stages[&attempt],
                ActionState::Unknown
            );
            assert_eq!(
                host.inspect().control.ledger.charged,
                before.publication.control.ledger.charged
            );
            assert_eq!(host.inspect().executions, 1);
        } else {
            if boundary == 0 {
                assert!(
                    matches!(step(&mut rig, None).unwrap(), FileDriverEvent::PublicationChecked {
                    publication, ..
                } if matches!(publication.outcome, EndpointOutcome::Executed { .. }))
                );
            }
            if boundary < 3 {
                assert!(matches!(
                    step(&mut rig, None).unwrap(),
                    FileDriverEvent::Reconciled {
                        outcome: Reconciliation::Resolved(EndpointOutcome::Executed { .. }),
                        ..
                    }
                ));
            }
            let current = capture(&mut rig, 2, 92);
            assert_eq!(current.after_request(), 92);
            assert_eq!(
                rig.driver.supervisor().host().unwrap().inspect().executions,
                2
            );
        }
    }
}

#[test]
fn recovered_driver_rebrands_stream_custody_and_cannot_implicitly_resume_inference() {
    let (mut rig, _) = first();
    let saved = capture(&mut rig, 1, 91);
    let first_incident = frontier(&mut rig);
    generate(&mut rig, 8);
    let original = instruction(&rig.driver, 900);
    let receipt = rig
        .driver
        .reset_decoder_stream_checkpoint(&saved, original.clone(), budget(), first_incident)
        .unwrap()
        .unwrap();
    let Rig { root, driver, .. } = rig;
    drop(driver);
    let (host, _) = FileOversight::open_generated_text_stream_with_reserve(
        root.store(),
        profile(),
        stream(),
        &model::stopped(),
        &model::tokenizer(false),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    let (_, mut driver) = host.into_supervised_driver();
    let fresh = driver.decoder_stream_checkpoint(saved.id()).unwrap();
    assert_eq!(fresh.info(), saved.info());
    assert_eq!(fresh.after_request(), saved.after_request());
    assert!(driver.decoder_checkpoint(saved.id()).is_err());
    assert_eq!(
        driver.reset_decoder_stream_checkpoint(&saved, original.clone(), budget(), first_incident,),
        Err(JournalError::Contract(Error::Binding))
    );
    assert_eq!(
        driver
            .reset_decoder_stream_checkpoint(&fresh, original, budget(), first_incident,)
            .unwrap()
            .unwrap(),
        receipt
    );
    assert!(
        driver
            .prepare_decoder_text_after_stream_reset(&fresh, 900, 9, model::request(b"ab", 2),)
            .is_err()
    );
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    let next = instruction(&driver, 901);
    assert!(
        driver
            .reset_decoder_stream_checkpoint(&fresh, next, budget(), first_incident,)
            .unwrap()
            .unwrap()
            .control
            .restored
    );
    assert!(
        driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap()
            .paused
    );
    let prepared = driver
        .prepare_decoder_text_after_stream_reset(&fresh, 901, 9, model::request(b"ab", 2))
        .unwrap();
    let bytes = std::fs::read(root.store().join("delivery.bin")).unwrap();
    assert!(
        driver
            .begin_decoder_text_after_stream_reset(&fresh, 901, prepared.clone())
            .is_err()
    );
    assert_eq!(
        std::fs::read(root.store().join("delivery.bin")).unwrap(),
        bytes
    );
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let n = host.decoder_inspection().unwrap().numerical;
        let revision = host.revision();
        host.resume_decoder(revision, n.actor_revision, n.position)
            .unwrap();
    }
    driver
        .begin_decoder_text_after_stream_reset(&fresh, 901, prepared.clone())
        .unwrap();
    let bytes = std::fs::read(root.store().join("delivery.bin")).unwrap();
    assert!(
        driver
            .begin_decoder_text_after_stream_reset(&fresh, 901, prepared.clone())
            .is_err()
    );
    assert_eq!(
        std::fs::read(root.store().join("delivery.bin")).unwrap(),
        bytes
    );
    assert_eq!(
        driver
            .supervisor()
            .host()
            .unwrap()
            .pending_decoder_text()
            .unwrap(),
        Some(prepared)
    );
}

#[test]
fn entered_native_stream_replay_failure_retires_local_keys_without_refunding_the_reservation() {
    // Four actual tokens per Message spend two coordinates each. Both original
    // generations fit exactly; replay must enter, spend work and exhaust its
    // original lifetime monitor instead of getting a replacement allowance.
    let mut rig = owner_with_config(model::stopped_with_probe_budget(16));
    generate(&mut rig, 7);
    submit(&mut rig, 91, 7);
    rig.reviewed(91);
    let first_human = rig.human(1001, 30);
    publish(&mut rig, &first_human);
    let saved = capture(&mut rig, 1, 91);
    let first_incident = frontier(&mut rig);
    generate(&mut rig, 8);
    let attempt = submit(&mut rig, 92, 8);
    rig.reviewed(92);
    let _human = rig.human(1002, 30);
    assert!(step(&mut rig, Some(&first_human)).is_err());
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let audience = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .stream_snapshot()
        .unwrap()
        .confirmed;
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    assert_eq!(
        before.control.ledger.stages[&attempt],
        ActionState::Authorized
    );
    assert!(before.control.ledger.reserved > 0);
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap()
            .numerical
            .status,
        MonitoringStatus::Ready
    );
    let reset = instruction(&rig.driver, 900);
    let result = rig
        .driver
        .reset_decoder_stream_checkpoint(&saved, reset.clone(), budget(), first_incident)
        .unwrap();
    assert!(result.is_err());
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
                || panic!("failed native replay acquired time"),
                |_, _| panic!("failed native replay acquired evidence"),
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
    assert_eq!(
        rig.driver
            .reset_decoder_stream_checkpoint(&saved, reset, budget(), first_incident,)
            .unwrap(),
        result
    );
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
    // Only this separate original cancellation may refund the undispatched
    // reservation; the first confirmed Message stays charged and disclosed.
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
