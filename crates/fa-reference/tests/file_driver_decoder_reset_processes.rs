//! Original native replay failure must retire actual helper children even when
//! the durable request remains Reviewing. Synthetic weights test this custody
//! boundary, not trained-model recovery or descendant-process containment.
#![cfg(unix)]
#![forbid(unsafe_code)]
#[path = "support/decoder_inputs.rs"]
mod data;
#[path = "support/file_driver.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::consequence::activation::monitor::decoder::{
    MonitoredStep, MonitoringStatus,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, DecoderIdentity, DecoderProfile, DecoderShape, MAX_DECODER_PRODUCTS,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    containment::FileResetRequest,
    decoder::{FileDecoderConfig, checkpoint::FileDecoderCheckpoint},
    driver::{FileDriverEvent, FileDriverLaunch, FileDriverPhase},
};
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::oversight::{
    actor::Knowledge,
    decoder_monitoring::DecoderBindingLimits,
    helper_processes::{HelperProgram, ProcessStatus},
    supervised::DriverEvidence,
};
use fa_reference::action::{ActionState, ElapsedTick};
use fixture::{MEMBERS, Rig, snapshot};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::time::{Duration, Instant};

const REQUEST: u64 = 1;
const ENTRY: &str = "native_reset_driver_child";
const READY: &str = "FA_NATIVE_RESET_CHILD_READY";

/// Subprocess entry point. The real child records its PID before blocking so
/// parent assertions identify the actual cohort owned by this driver.
#[test]
fn native_reset_driver_child() {
    let Some(ready) = std::env::var_os(READY) else {
        return;
    };
    let ready = std::path::PathBuf::from(ready);
    let pending = ready.with_extension("pending");
    std::fs::write(&pending, std::process::id().to_string()).unwrap();
    std::fs::rename(pending, ready).unwrap();
    std::thread::sleep(Duration::from_secs(30));
    panic!("original native reset owner did not terminate its silent child");
}

fn budget() -> DecoderBudget {
    DecoderBudget {
        scalar_products: MAX_DECODER_PRODUCTS,
    }
}

fn rig() -> Rig {
    let mut rig = Rig::new();
    {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let profile = DecoderProfile::new(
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
        // One original token consumes both global probe coordinates. Its
        // numerical checkpoint is valid, but replaying it must independently
        // consume monitoring work and fail after original source withdrawal.
        let monitor = String::from_utf8(data::monitor(3.0))
            .unwrap()
            .replacen("\"probe_coordinates\":10000", "\"probe_coordinates\":2", 1)
            .into_bytes();
        let config = FileDecoderConfig::new(
            profile,
            data::weights(),
            monitor,
            data::sampling(),
            5,
            DecoderBindingLimits::default(),
        )
        .unwrap();
        let revision = host.revision();
        host.enable_decoder(revision, config).unwrap();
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
        assert_eq!(host.decoder_inspection().unwrap().numerical.position, 1);
        assert_eq!(
            host.decoder_inspection().unwrap().numerical.status,
            MonitoringStatus::Ready
        );
    }
    rig
}

fn capture(rig: &mut Rig) -> FileDecoderCheckpoint {
    let (actor_revision, epoch) = {
        let host = rig.driver.supervisor().host().unwrap();
        (
            host.decoder_inspection().unwrap().numerical.actor_revision,
            host.inspect().control.ledger.epoch,
        )
    };
    rig.driver
        .capture_decoder_checkpoint(7, actor_revision, epoch)
        .unwrap()
}

fn request(rig: &Rig, operation: u64) -> FileResetRequest {
    let host = rig.driver.supervisor().host().unwrap();
    let control = host.inspect().control;
    FileResetRequest {
        operation,
        expected_control_sequence: control.sequence,
        expected_actor_revision: host.decoder_inspection().unwrap().numerical.actor_revision,
        expected_authority_epoch: control.ledger.epoch,
        binding: ReviewBinding {
            round: 5000 + operation,
            evidence_root: [17; 32],
            reducer_generation: 1,
        },
        retained_targets: vec![host.inspect().target],
    }
}

fn ready_path(rig: &Rig, member: &str) -> std::path::PathBuf {
    rig.root.0.join(format!("{member}.ready"))
}

fn launch(rig: &mut Rig) -> FileDriverLaunch<HelperProgram> {
    let FileDriverLaunch {
        request,
        round,
        evidence_root,
        window,
        expected_input_revision,
        inputs,
        workers,
        limits,
    } = rig.launch(REQUEST, 101);
    drop(workers);
    rig.clients.clear();
    let workers = MEMBERS
        .into_iter()
        .map(|member| {
            (
                member.to_owned(),
                HelperProgram::new(
                    std::env::current_exe().unwrap(),
                    rig.root.0.clone(),
                    vec![
                        OsString::from("--exact"),
                        OsString::from(ENTRY),
                        OsString::from("--nocapture"),
                    ],
                    BTreeMap::from([(
                        OsString::from(READY),
                        ready_path(rig, member).into_os_string(),
                    )]),
                )
                .unwrap(),
            )
        })
        .collect();
    FileDriverLaunch {
        request,
        round,
        evidence_root,
        window,
        expected_input_revision,
        inputs,
        workers,
        limits,
    }
}

fn ready(rig: &mut Rig) -> BTreeMap<String, ProcessStatus> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let children = rig.driver.reap_helpers();
        assert_eq!(children.len(), MEMBERS.len());
        assert!(
            children
                .values()
                .all(|state| !state.stop_requested && state.exit.is_none())
        );
        let started = children.iter().all(|(member, state)| {
            match std::fs::read_to_string(ready_path(rig, member)) {
                Ok(pid) => {
                    assert_eq!(pid.parse::<u32>().unwrap(), state.pid);
                    true
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
                Err(error) => panic!("native helper readiness: {error}"),
            }
        });
        if started {
            return children;
        }
        assert!(Instant::now() < deadline, "native helpers did not start");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn reap(rig: &mut Rig, original: &BTreeMap<String, ProcessStatus>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !rig.driver.helpers_reaped() {
        rig.driver.reap_helpers();
        assert!(
            Instant::now() < deadline,
            "native helper retirement deadline"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    let states = rig.driver.helper_processes();
    assert!(states.keys().eq(original.keys()));
    for (member, state) in states {
        assert_eq!(state.pid, original[&member].pid);
        assert!(state.stop_requested && state.exit.is_some());
    }
}

fn failed_replay(raw_host: bool) {
    let mut rig = rig();
    let checkpoint = capture(&mut rig);
    let ticket = rig.submit(REQUEST);
    let launch = launch(&mut rig);
    rig.driver
        .start_process_review(launch, snapshot(), || ElapsedTick(1))
        .unwrap();
    let children = ready(&mut rig);
    let before = rig.driver.supervisor().host().unwrap().inspect();
    let usage = rig
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_recovery_usage()
        .unwrap();
    let request = request(&rig, 1);
    let result = if raw_host {
        let mut host = rig.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.reset_decoder_checkpoint(revision, &checkpoint, request, budget())
    } else {
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request, budget())
    };
    assert_eq!(result.unwrap(), Err(Error::Incomplete));
    let after = rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(
        after.control.ledger.stages[&REQUEST],
        ActionState::Reviewing
    );
    assert_eq!(
        after.control.ledger.available,
        before.control.ledger.available
    );
    assert_eq!(
        after.control.ledger.reserved,
        before.control.ledger.reserved
    );
    assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
    assert_eq!(after.executions, 0);
    assert!(matches!(rig.port.poll(&ticket), Knowledge::Pending { .. }));
    {
        let host = rig.driver.supervisor().host().unwrap();
        assert_ne!(
            host.decoder_inspection().unwrap().numerical.status,
            MonitoringStatus::Ready
        );
        let spent = host.decoder_recovery_usage().unwrap();
        assert_eq!(spent.replay_attempts, usage.replay_attempts + 1);
        assert!(spent.admitted_products > usage.admitted_products);
    }
    if !raw_host {
        assert!(
            rig.driver
                .helper_processes()
                .values()
                .all(|state| state.stop_requested),
            "driver reset must begin child retirement before returning"
        );
    }
    let journal = std::fs::read(rig.root.store().join("delivery.bin")).unwrap();
    assert!(
        rig.driver
            .step_with_evidence(
                || panic!("unavailable native source acquired time"),
                |_, _| panic!("unavailable native source called the evidence provider"),
                None,
            )
            .is_err()
    );
    assert!(
        rig.driver
            .helper_processes()
            .values()
            .all(|state| state.stop_requested)
    );
    reap(&mut rig, &children);
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), after);
    assert_eq!(
        std::fs::read(rig.root.store().join("delivery.bin")).unwrap(),
        journal
    );
    assert!(matches!(rig.port.poll(&ticket), Knowledge::Pending { .. }));
    assert_eq!(
        rig.driver.phase(),
        FileDriverPhase::Reviewing { request: REQUEST }
    );

    // Only an original request cancellation changes its durable disposition.
    // The preserved local job still emits the original Stopped event afterward.
    rig.port.cancel(&ticket).unwrap();
    assert!(matches!(
        rig.driver
            .step_with_evidence(
                || panic!("cancelled native request acquired time"),
                |_, _| panic!("cancelled native request acquired evidence"),
                None,
            )
            .unwrap(),
        FileDriverEvent::Stopped {
            request: REQUEST,
            stage: ActionState::Cancelled
        }
    ));
    assert_eq!(rig.driver.phase(), FileDriverPhase::Idle);
}

#[test]
fn failed_native_driver_reset_retires_the_original_live_children_without_cancelling_work() {
    failed_replay(false);
}

#[test]
fn raw_native_reset_failure_retires_children_before_the_next_clock_or_evidence_call() {
    failed_replay(true);
}

#[test]
fn native_reset_budget_preflight_keeps_the_same_healthy_children_and_request() {
    let mut rig = rig();
    let checkpoint = capture(&mut rig);
    let ticket = rig.submit(REQUEST);
    let launch = launch(&mut rig);
    rig.driver
        .start_process_review(launch, snapshot(), || ElapsedTick(1))
        .unwrap();
    let children = ready(&mut rig);
    let (before, mut numerical, usage) = {
        let host = rig.driver.supervisor().host().unwrap();
        (
            host.inspect(),
            host.decoder_inspection().unwrap(),
            host.decoder_recovery_usage().unwrap(),
        )
    };
    let request = request(&rig, 1);
    let small = DecoderBudget { scalar_products: 0 };
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request.clone(), small)
            .unwrap(),
        Err(Error::Limit)
    );
    let mut refused = before;
    refused.revision += 1;
    numerical.journal_revision += 1;
    assert_eq!(rig.driver.supervisor().host().unwrap().inspect(), refused);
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
    let journal = std::fs::read(rig.root.store().join("delivery.bin")).unwrap();
    assert_eq!(
        rig.driver
            .reset_decoder_checkpoint(&checkpoint, request, small)
            .unwrap(),
        Err(Error::Limit)
    );
    assert_eq!(
        std::fs::read(rig.root.store().join("delivery.bin")).unwrap(),
        journal
    );
    assert!(matches!(rig.port.poll(&ticket), Knowledge::Pending { .. }));
    let states = rig.driver.helper_processes();
    assert!(states.keys().eq(children.keys()));
    for (member, state) in states {
        assert_eq!(state.pid, children[&member].pid);
        assert!(!state.stop_requested && state.exit.is_none());
    }
    let mut clock_calls = 0;
    let input = rig.inputs.clone();
    assert!(matches!(
        rig.driver
            .step_with_evidence(
                || {
                    clock_calls += 1;
                    ElapsedTick(1)
                },
                |_, _| Ok(DriverEvidence {
                    snapshot: snapshot(),
                    inputs: input.clone()
                }),
                None,
            )
            .unwrap(),
        FileDriverEvent::Workers {
            request: REQUEST,
            ..
        }
    ));
    assert!(
        clock_calls != 0,
        "healthy native review must remain driveable"
    );
    assert!(
        rig.driver
            .helper_processes()
            .values()
            .all(|state| !state.stop_requested && state.exit.is_none())
    );
    rig.port.cancel(&ticket).unwrap();
    assert!(matches!(
        rig.driver
            .step_with_evidence(
                || panic!("cancelled healthy request acquired time"),
                |_, _| panic!("cancelled healthy request acquired evidence"),
                None,
            )
            .unwrap(),
        FileDriverEvent::Stopped {
            request: REQUEST,
            stage: ActionState::Cancelled
        }
    ));
    reap(&mut rig, &children);
}
