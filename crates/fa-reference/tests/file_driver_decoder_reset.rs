//! Native paired recovery consumed by the original durable socket driver.
//! Deterministic coefficients exercise custody and accounting, not accuracy.
#![cfg(unix)]
#![forbid(unsafe_code)]
#[path = "support/decoder_inputs.rs"]
mod data;
#[path = "support/file_driver.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::MonitoredSampledStep;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::{
    GenerationBudget, GenerationRequest,
};
use fa_reference::action::consequence::activation::monitor::decoder::{
    MonitoredStep, MonitoringStatus,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::sampling::{
    SampleBudget, SamplingBudget,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, DecoderIdentity, DecoderProfile, DecoderShape, MAX_DECODER_PRODUCTS,
};
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanPermit, FileOversight,
    containment::FileResetRequest,
    decoder::{
        FileDecoderConfig, checkpoint::FileDecoderCheckpoint, generation::FileGenerationCommand,
    },
    driver::{FileDriverEvent, FileDriverPhase, FileSupervisedDriver},
};
use fa_reference::action::consequence::delivery::persistent::{JournalError, Reconciliation};
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::oversight::{
    actor::{ActorOutcome, Knowledge},
    decoder_monitoring::DecoderBindingLimits,
    human::HumanDisposition,
    supervised::DriverEvidence,
};
use fa_reference::action::{ActionState, ElapsedTick};
use fa_reference::round::Verdict;
use fixture::{ROOT, Rig, profile, snapshot};

const REQUEST: u64 = 90;

fn budget() -> DecoderBudget {
    DecoderBudget {
        scalar_products: MAX_DECODER_PRODUCTS,
    }
}
fn sample_budget() -> SampleBudget {
    SampleBudget {
        decoder: budget(),
        sampling: SamplingBudget { vocabulary: 2 },
    }
}
fn config(exhaust_after_first: bool) -> FileDecoderConfig {
    let decoder = DecoderProfile::new(
        DecoderIdentity {
            tenant: 1,
            model: 9,
            model_generation: 1,
            tokenizer_generation: 1,
            profile_generation: 1,
        },
        DecoderShape {
            vocabulary: 2,
            hidden: 2,
            intermediate: 2,
            layers: 1,
            query_heads: 1,
            cache_heads: 1,
            context: 4,
        },
        1e-5,
        10000.0,
    )
    .unwrap();
    let mut monitor = String::from_utf8(data::monitor(3.0)).unwrap();
    if exhaust_after_first {
        monitor = monitor.replacen("\"probe_coordinates\":10000", "\"probe_coordinates\":2", 1);
    }
    FileDecoderConfig::new(
        decoder,
        data::weights(),
        monitor.into_bytes(),
        data::sampling(),
        5,
        DecoderBindingLimits::default(),
    )
    .unwrap()
}
fn native_rig(exhaust_after_first: bool) -> Rig {
    let mut rig = Rig::new();
    {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.enable_decoder(revision, config(exhaust_after_first))
            .unwrap();
        let numerical = host.decoder_inspection().unwrap().numerical;
        let revision = host.revision();
        assert!(matches!(
            host.advance_decoder_forced(
                revision,
                numerical.actor_revision,
                numerical.position,
                0,
                budget()
            )
            .unwrap()
            .unwrap(),
            MonitoredStep::Released(_)
        ));
    }
    rig
}
fn capture(driver: &mut FileSupervisedDriver) -> FileDecoderCheckpoint {
    let (actor_revision, epoch) = {
        let host = driver.supervisor().host().unwrap();
        (
            host.decoder_inspection().unwrap().numerical.actor_revision,
            host.inspect().control.ledger.epoch,
        )
    };
    driver
        .capture_decoder_checkpoint(7, actor_revision, epoch)
        .unwrap()
}
fn reset_request(driver: &FileSupervisedDriver, operation: u64) -> FileResetRequest {
    let host = driver.supervisor().host().unwrap();
    let state = host.inspect();
    FileResetRequest {
        operation,
        expected_control_sequence: state.control.sequence,
        expected_actor_revision: host.decoder_inspection().unwrap().numerical.actor_revision,
        expected_authority_epoch: state.control.ledger.epoch,
        binding: ReviewBinding {
            round: 5000 + operation,
            evidence_root: ROOT,
            reducer_generation: 1,
        },
        retained_targets: vec![state.target],
    }
}
fn sampled(driver: &mut FileSupervisedDriver) -> MonitoredSampledStep {
    let mut host = driver.supervisor_mut().host_mut().unwrap();
    let numerical = host.decoder_inspection().unwrap().numerical;
    let revision = host.revision();
    host.advance_decoder_sampled(
        revision,
        numerical.actor_revision,
        numerical.position,
        sample_budget(),
    )
    .unwrap()
    .unwrap()
}
fn step(rig: &mut Rig, human: Option<&FileHumanPermit>) -> Result<FileDriverEvent, JournalError> {
    let inputs = rig.inputs.clone();
    rig.driver.step_with_evidence(
        || ElapsedTick(1),
        |_, _| {
            Ok(DriverEvidence {
                snapshot: snapshot(),
                inputs: inputs.clone(),
            })
        },
        human,
    )
}
fn stopped(rig: &mut Rig) {
    assert!(matches!(
        rig.driver
            .step_with_evidence(
                || panic!("cancelled review acquired time"),
                |_, _| panic!("cancelled review acquired evidence"),
                None,
            )
            .unwrap(),
        FileDriverEvent::Stopped {
            request: REQUEST,
            stage: ActionState::Cancelled,
        }
    ));
    assert_eq!(rig.driver.phase(), FileDriverPhase::Idle);
}
fn publish(rig: &mut Rig, human: &FileHumanPermit) {
    assert!(matches!(
        step(rig, Some(human)).unwrap(),
        FileDriverEvent::Dispatched { .. }
    ));
    assert!(
        matches!(step(rig, None).unwrap(), FileDriverEvent::PublicationChecked {
        publication, ..
    } if matches!(publication.outcome, EndpointOutcome::Executed { .. }))
    );
    assert!(matches!(
        step(rig, None).unwrap(),
        FileDriverEvent::Reconciled {
            outcome: Reconciliation::Resolved(EndpointOutcome::Executed { .. }),
            ..
        }
    ));
}

#[test]
fn native_replay_preserves_next_sample_then_fresh_socket_review_and_two_keys_publish() {
    let mut rig = native_rig(false);
    let checkpoint = capture(&mut rig.driver);
    let MonitoredSampledStep::Released(expected) = sampled(&mut rig.driver) else {
        panic!("original quiet sample held");
    };
    let old_ticket = rig.submit(REQUEST);
    rig.reviewed(REQUEST);
    let old_human = rig.human(1001, 30);
    let old_inputs = rig.inputs.clone().unwrap();
    let (old_action, old_automatic) = {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let action = host.request_action(REQUEST).unwrap().clone();
        let revision = host.revision();
        let automatic = host
            .authorize(revision, 1, &old_inputs, snapshot())
            .unwrap();
        (action, automatic)
    };
    let request = reset_request(&rig.driver, 1);
    let receipt = rig
        .driver
        .reset_decoder_checkpoint(&checkpoint, request.clone(), budget())
        .unwrap()
        .unwrap();
    assert!(receipt.control.restored);
    assert_eq!(receipt.control.cancelled, vec![1]);
    assert_eq!(receipt.control.refunded_units, 16);
    assert_eq!(receipt.position, 1);
    assert_eq!(receipt.sampled_draws, 0);
    assert_eq!(receipt.resumed_stream, Some(6));
    assert!(matches!(
        rig.port.poll(&old_ticket),
        Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        }
    ));
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .human_status(1001)
            .unwrap()
            .disposition,
        HumanDisposition::Revoked
    );
    {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        assert!(
            host.dispatch(
                revision,
                &old_automatic,
                &old_human,
                &old_action,
                &old_inputs,
                snapshot()
            )
            .is_err()
        );
        assert_eq!(host.inspect().executions, 0);
    }
    stopped(&mut rig);
    let MonitoredSampledStep::Released(actual) = sampled(&mut rig.driver) else {
        panic!("replayed quiet sample held");
    };
    assert_eq!(actual.choice(), expected.choice());

    let fresh_ticket = rig.submit(REQUEST + 1);
    rig.start(REQUEST + 1, 300);
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    let bytes = std::fs::read(rig.root.store().join("delivery.bin")).unwrap();
    // The OLD successful receipt cannot retire this new original child/socket cohort.
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request.clone(), budget())
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), before);
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .decoder_recovery_usage()
            .unwrap(),
        usage
    );
    assert_eq!(
        std::fs::read(rig.root.store().join("delivery.bin")).unwrap(),
        bytes
    );
    assert_eq!(
        rig.driver.phase(),
        FileDriverPhase::Reviewing {
            request: REQUEST + 1
        }
    );
    assert!(matches!(
        rig.review_event(Verdict::Allow, false),
        FileDriverEvent::ReviewApplied { .. }
    ));
    assert!(step(&mut rig, Some(&old_human)).is_err());
    assert_eq!(
        rig.driver.supervisor().host().unwrap().inspect().executions,
        0
    );
    let reserved = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(reserved.control.ledger.reserved, 16);
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request, budget())
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), reserved);
    let fresh_human = rig.human(1002, 30);
    publish(&mut rig, &fresh_human);
    assert!(matches!(
        rig.port.poll(&fresh_ticket),
        Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        }
    ));
    let after = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(after.executions, 1);
    assert_eq!(after.control.ledger.reserved, 0);
    assert_eq!(after.control.ledger.charged, 16);
}

#[test]
fn foreign_checkpoint_and_unadmitted_replay_preserve_a_live_reserved_two_key_review() {
    let mut rig = native_rig(false);
    let checkpoint = capture(&mut rig.driver);
    let mut foreign = native_rig(false);
    let foreign_checkpoint = capture(&mut foreign.driver);
    foreign.submit(REQUEST);
    foreign.reviewed(REQUEST);
    let foreign_human = foreign.human(1001, 30);
    let ticket = rig.submit(REQUEST);
    rig.reviewed(REQUEST);
    let human = rig.human(1001, 30);
    assert_eq!(
        step(&mut rig, Some(&foreign_human)).unwrap_err(),
        JournalError::Contract(Error::Binding)
    );
    let before = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(before.control.ledger.stages[&1], ActionState::Authorized);
    assert_eq!(before.control.ledger.reserved, 16);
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
    let request = reset_request(&rig.driver, 1);
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&foreign_checkpoint, request.clone(), budget()),
        Err(JournalError::Contract(Error::Binding))
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), before);
    let small = DecoderBudget { scalar_products: 0 };
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request.clone(), small)
            .unwrap(),
        Err(Error::Limit)
    );
    let refused = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(refused.control, before.control);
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
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request, small)
            .unwrap(),
        Err(Error::Limit)
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), refused);
    assert_eq!(
        rig.driver.phase(),
        FileDriverPhase::AwaitingDispatch { request: REQUEST }
    );
    publish(&mut rig, &human);
    assert!(matches!(
        rig.port.poll(&ticket),
        Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        }
    ));
}

#[test]
fn entered_replay_failure_withdraws_local_keys_before_io_without_refunding_reservation() {
    let mut rig = native_rig(true);
    let checkpoint = capture(&mut rig.driver);
    let mut foreign = Rig::new();
    foreign.submit(REQUEST);
    foreign.reviewed(REQUEST);
    let foreign_human = foreign.human(1001, 30);
    let ticket = rig.submit(REQUEST);
    rig.reviewed(REQUEST);
    let _human = rig.human(1001, 30);
    assert_eq!(
        step(&mut rig, Some(&foreign_human)).unwrap_err(),
        JournalError::Contract(Error::Binding)
    );
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    assert_eq!(before.control.ledger.reserved, 16);
    let request = reset_request(&rig.driver, 1);
    assert!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request.clone(), budget())
            .unwrap()
            .is_err()
    );
    let after = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(after.control.ledger, before.control.ledger);
    assert_eq!(after.control.ledger.stages[&1], ActionState::Authorized);
    assert_eq!(after.executions, 0);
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
            host.human_status(1001).unwrap().disposition,
            HumanDisposition::Revoked
        );
    }
    assert!(
        rig.driver
            .step_with_evidence(
                || panic!("withdrawn numerical review acquired time"),
                |_, _| panic!("withdrawn numerical review acquired evidence"),
                None,
            )
            .is_err()
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), after);
    assert!(matches!(
        rig.port.poll(&ticket),
        Knowledge::Pending { request: REQUEST }
    ));
    assert!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request, budget())
            .unwrap()
            .is_err()
    );
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), after);
    // Only an explicit original cancellation may return this undispatched charge.
    rig.driver.cancel_active().unwrap();
    assert_eq!(rig.driver.phase(), FileDriverPhase::Idle);
    assert!(matches!(
        rig.port.poll(&ticket),
        Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        }
    ));
    assert_eq!(
        rig.driver
            .supervisor()
            .host()
            .unwrap()
            .inspect()
            .control
            .ledger
            .reserved,
        0
    );
}

#[test]
fn native_reset_keeps_sent_liability_and_unknown_is_query_only() {
    for unknown in [false, true] {
        let mut rig = native_rig(false);
        let checkpoint = capture(&mut rig.driver);
        let ticket = rig.submit(REQUEST);
        rig.reviewed(REQUEST);
        let human = rig.human(1001, 30);
        assert!(matches!(
            step(&mut rig, Some(&human)).unwrap(),
            FileDriverEvent::Dispatched { attempt: 1, .. }
        ));
        if unknown {
            let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
            let revision = host.revision();
            assert_eq!(
                host.reconcile(revision, 1).unwrap(),
                Reconciliation::AwaitingResolution
            );
        }
        let request = reset_request(&rig.driver, 1);
        let receipt = rig
            .driver
            .reset_decoder_checkpoint(&checkpoint, request, budget())
            .unwrap()
            .unwrap();
        assert!(receipt.control.cancelled.is_empty());
        assert_eq!(receipt.control.refunded_units, 0);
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
        assert!(matches!(rig.port.poll(&ticket), Knowledge::Unknown { .. }));
        if unknown {
            assert!(matches!(
                rig.driver
                    .step_with_evidence(
                        || ElapsedTick(1),
                        |_, _| panic!("Unknown acquired effect evidence"),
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
                host.inspect().control.ledger.stages[&1],
                ActionState::Unknown
            );
            assert_eq!(host.inspect().control.ledger.charged, 16);
            assert_eq!(host.inspect().executions, 0);
        } else {
            assert!(
                matches!(step(&mut rig, None).unwrap(), FileDriverEvent::PublicationChecked {
                publication, ..
            } if matches!(publication.outcome, EndpointOutcome::NotExecuted { .. }))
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
            assert!(matches!(
                step(&mut rig, None).unwrap(),
                FileDriverEvent::Reconciled {
                    outcome: Reconciliation::Resolved(EndpointOutcome::NotExecuted { .. }),
                    ..
                }
            ));
            assert_eq!(
                rig.driver
                    .supervisor()
                    .host()
                    .unwrap()
                    .inspect()
                    .control
                    .ledger
                    .charged,
                0
            );
            assert!(matches!(
                rig.port.poll(&ticket),
                Knowledge::Known {
                    value: ActorOutcome::ConfirmedNotExecuted,
                    ..
                }
            ));
        }
    }
}

#[test]
fn recovered_driver_rebrands_checkpoint_but_reset_does_not_resume_paused_inference() {
    let mut rig = native_rig(false);
    let old = capture(&mut rig.driver);
    let MonitoredSampledStep::Released(expected) = sampled(&mut rig.driver) else {
        panic!("quiet sample held");
    };
    let Rig { root, driver, .. } = rig;
    drop(driver);
    let (host, _) =
        FileOversight::open_with_decoder(root.store(), profile(), &config(false)).unwrap();
    let (_, mut driver) = host.into_supervised_driver();
    let checkpoint = driver.decoder_checkpoint(7).unwrap();
    assert_eq!(checkpoint.info(), old.info());
    let request = reset_request(&driver, 1);
    assert_eq!(
        driver.reset_decoder_checkpoint(&old, request.clone(), budget()),
        Err(JournalError::Contract(Error::Binding))
    );
    assert_eq!(
        driver.reset_decoder_checkpoint(&checkpoint, request.clone(), budget()),
        Err(JournalError::Contract(Error::Incomplete))
    );
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    let reset = driver
        .reset_decoder_checkpoint(&checkpoint, request, budget())
        .unwrap()
        .unwrap();
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        assert!(host.decoder_inspection().unwrap().paused);
        let revision = host.revision();
        assert!(
            host.advance_decoder_sampled(
                revision,
                reset.actor_revision,
                reset.position,
                sample_budget()
            )
            .is_err()
        );
        let revision = host.revision();
        host.resume_decoder(revision, reset.actor_revision, reset.position)
            .unwrap();
    }
    let MonitoredSampledStep::Released(actual) = sampled(&mut driver) else {
        panic!("explicitly resumed quiet sample held");
    };
    assert_eq!(actual.choice(), expected.choice());
}

#[test]
fn driver_reset_cannot_erase_an_unfinished_original_generation() {
    let mut rig = native_rig(false);
    let checkpoint = capture(&mut rig.driver);
    let command = {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let numerical = host.decoder_inspection().unwrap().numerical;
        let command = FileGenerationCommand::new(
            11,
            numerical.actor_revision,
            numerical.position,
            GenerationRequest {
                prompt: vec![0],
                max_new_tokens: 1,
                stop_tokens: Vec::new(),
                budget: GenerationBudget {
                    scalar_products: MAX_DECODER_PRODUCTS,
                    sampling_entries: 2,
                },
            },
        )
        .unwrap();
        let revision = host.revision();
        host.begin_decoder_generation(revision, command.clone())
            .unwrap();
        command
    };
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let request = reset_request(&rig.driver, 1);
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request, budget()),
        Err(JournalError::Contract(Error::Incomplete))
    );
    let host = rig.driver.supervisor().host().unwrap();
    assert_eq!(host.inspect(), before);
    assert_eq!(host.pending_decoder_generation().unwrap(), Some(command));
    assert_eq!(host.decoder_recovery_usage().unwrap().replay_attempts, 0);
}

#[test]
fn cooperative_driver_checkpoint_and_reset_preserve_the_original_next_sample() {
    use fa_reference::action::consequence::delivery::persistent::{
        MAX_JOURNAL_EVENTS,
        observed::decoder::checkpoint::FileDecoderCheckpointPreparationStatus as Status,
    };
    let mut rig = native_rig(false);
    let (actor_revision, epoch) = {
        let host = rig.driver.supervisor().host().unwrap();
        (
            host.decoder_inspection().unwrap().numerical.actor_revision,
            host.inspect().control.ledger.epoch,
        )
    };
    let mut capture = rig
        .driver
        .prepare_decoder_checkpoint(7, actor_revision, epoch, MAX_JOURNAL_EVENTS)
        .unwrap();
    let bytes = std::fs::read(rig.root.store().join("delivery.bin")).unwrap();
    while capture.progress().status != Status::Ready {
        let previous = capture.progress();
        let progress = rig
            .driver
            .advance_decoder_checkpoint_preparation(&mut capture, previous.replayed_events, 1)
            .unwrap();
        assert_eq!(progress.replayed_events, previous.replayed_events + 1);
        assert_eq!(
            std::fs::read(rig.root.store().join("delivery.bin")).unwrap(),
            bytes
        );
        assert!(rig.driver.decoder_checkpoint(7).is_err());
    }
    let checkpoint = rig
        .driver
        .finish_decoder_checkpoint_preparation(capture)
        .unwrap();
    let MonitoredSampledStep::Released(expected) = sampled(&mut rig.driver) else {
        panic!("original quiet sample held");
    };
    let request = reset_request(&rig.driver, 1);
    let mut reset = rig
        .driver
        .prepare_decoder_reset(&checkpoint, request.clone(), budget(), MAX_JOURNAL_EVENTS)
        .unwrap();
    let bytes = std::fs::read(rig.root.store().join("delivery.bin")).unwrap();
    let numerical = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    while reset.progress().status != Status::Ready {
        let previous = reset.progress();
        rig.driver
            .advance_decoder_reset_preparation(&mut reset, previous.replayed_events, 1)
            .unwrap();
        assert_eq!(
            std::fs::read(rig.root.store().join("delivery.bin")).unwrap(),
            bytes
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
    }
    let receipt = rig
        .driver
        .finish_decoder_reset_preparation(reset)
        .unwrap()
        .unwrap();
    assert!(receipt.control.restored);
    assert_eq!(receipt.position, checkpoint.info().position);
    assert_eq!(receipt.sampled_draws, checkpoint.info().sampled_draws);
    let MonitoredSampledStep::Released(actual) = sampled(&mut rig.driver) else {
        panic!("replayed quiet sample held");
    };
    assert_eq!(actual.choice(), expected.choice());
    let numerical = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request, budget())
            .unwrap()
            .unwrap(),
        receipt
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
}
