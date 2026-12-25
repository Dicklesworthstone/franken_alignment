//! Actual operator use of the original source-certified scalar forecast ladder.
//! Synthetic weights test exact band/budget enforcement, not calibration or
//! a learned-K/V compression claim. Every publication retains native review
//! and its independent human key.
use super::super::super::{anchors, continuation as continuation_flow, prediction};
use super::super::{continuation as native, functional_creation, peer_intake};
use super::*;
use fa_reference::action::consequence::activation::{
    HEADER_BYTES, consistency::Prediction, probe::ProbeOutcome,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    decoder::learned::sidecar::FileLearnedSidecarFinish, reviewer::wire::ReviewDecision,
};
use fa_reference::action::consequence::oversight::consistency::{
    ConsistencyStopCause, ConsistencyStopPolicy,
};

fn ladder(initial: u8, stride: u8, maximum: u8, bytes: usize) -> String {
    format!(
        r#"{{"initial_bits":{initial},"refinement_bits":{stride},"maximum_bits":{maximum},"max_encoded_bytes":{bytes}}}"#
    )
}

fn select(file: &Path, policy: &str, stop: bool, threshold: f32) {
    let original = fs::read_to_string(file).unwrap();
    assert!(original.contains(r#""schema":"fa.learned-forecast/1""#));
    let stop = if stop {
        r#"{"id":91,"generation":1,"operation":901}"#
    } else {
        "null"
    };
    fs::write(
        file,
        original
            .replacen(
                r#""schema":"fa.learned-forecast/1""#,
                &format!(
                    r#""schema":"fa.learned-forecast/4","reset":"disabled","terminal_stop":{stop},"progressive":{policy}"#
                ),
                1,
            )
            .replace(
                r#""threshold_bits":1120403456"#,
                &format!(r#""threshold_bits":{}"#, threshold.to_bits()),
            ),
    )
    .unwrap();
}

fn fixture(root: &Root, policy: &str, stop: bool, threshold: f32) -> (Config, PathBuf, Loaded) {
    let config = configured(root);
    let path = native::write(root);
    let file = install(root, &path, false, 60_000);
    select(&file, policy, stop, threshold);
    evidence(root, &config, 1, true, false);
    let loaded = recipe::load(&path, &config, true).unwrap();
    (config, path, loaded)
}

fn start(
    config: &Config,
    loaded: &Loaded,
) -> (
    FileHumanReviewer,
    prediction::Session,
    FileSupervisedDriver,
    Wire,
) {
    let (host, reviewer, observer, _identity) = recovery::create_selected(config, loaded).unwrap();
    assert_eq!(host.hosted_consistency_layer().unwrap(), Some(1));
    assert!(!host.owned_learned_action_consistency_required());
    let session = prediction::Session::new(loaded.request, observer.unwrap());
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    (
        reviewer,
        session,
        FileSupervisedDriver::new(supervisor),
        ActorWire::new(port),
    )
}

fn publish(
    mut driver: FileSupervisedDriver,
    wire: &mut Wire,
    config: &mut Config,
    loaded: &Loaded,
    reviewer: &FileHumanReviewer,
    deadline: &Deadline,
) -> FileSupervisedDriver {
    submit(&mut driver, wire, config, loaded, deadline, &mut || {
        ElapsedTick(1000)
    })
    .unwrap();
    assert!(
        driver
            .request_learned_human_approval_from_policy_file(
                &mut config.source,
                700 + loaded.request,
                ElapsedTick(50_000),
                || ElapsedTick(1000),
            )
            .result
            .is_err(),
        "a certified forecast cannot replace the original native congress"
    );
    let (mut driver, history) = native::review_current(config, loaded, reviewer, driver, deadline);
    assert!(matches!(
        driver.step_computed_from_policy_file(&mut config.source, || ElapsedTick(1000), None)
            .result.unwrap(),
        FileDriverEvent::AwaitingHuman { request } if request == loaded.request
    ));
    let human = native::approve(&mut driver, config, reviewer, loaded.request);
    native::publish(&mut driver, config, &human);
    assert!(executed(wire, loaded.request));
    drop(history);
    driver
}

#[test]
fn progressive_raw_cli_matches_the_exact_band_and_preserves_independent_human_decisions() {
    let mut exact: Option<Prediction> = None;
    for adaptive in [false, true] {
        for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
            let root = Root::new();
            let config_path = functional_creation::config_file(&root, "audit_only");
            let config = Config::read_learned_generation(&config_path).unwrap();
            let path = native::write(&root);
            let file = install(&root, &path, false, 60_000);
            if adaptive {
                select(&file, &ladder(0, 4, 23, 1024), false, 100.0);
            }
            evidence(&root, &config, 1, true, false);
            let (peer_path, peers) = functional_creation::peers_file(&root, &config);
            let retained = root.0.join("progressive.anchor");
            let args = vec![
                "create-learned-generated".into(),
                config_path.display().to_string(),
                path.display().to_string(),
                peer_path.display().to_string(),
                "--retain-history-anchor".into(),
                retained.display().to_string(),
            ];
            let mut human = None;
            let result = super::super::super::command_with_clock(&args, None, || {
                if human.is_none() && peers.socket(1).exists() {
                    human = Some(peer_intake::human(peers.clone(), 1, decision));
                }
                ElapsedTick(1000)
            });
            let packet = human
                .expect("original native review must reach the separate human")
                .join()
                .unwrap();
            assert_eq!(
                result.is_ok(),
                decision == ReviewDecision::Approve,
                "{result:?}"
            );
            assert_eq!(packet.views().len(), 2);
            let mut loaded = recipe::load(&path, &config, false).unwrap();
            let published = FileOversight::read_publication_with_learned_generation(
                &config.store,
                &config.profile,
                &loaded.generation,
            )
            .unwrap();
            assert_eq!(
                published.executions,
                u64::from(decision == ReviewDecision::Approve)
            );
            if decision == ReviewDecision::Reject {
                assert!(published.payload.is_empty());
                continue;
            }
            assert_eq!(published.payload, b"A");
            assert_eq!(
                published.control.ledger.charged,
                packet.action().spec().units
            );
            loaded.recovery_anchor = Some(anchors::load(&retained).unwrap());
            let (host, _, _, _) = recovery::open_selected(&config, &loaded).unwrap();
            let observed = host.action_consistency_observation(1).unwrap();
            assert!(observed.event());
            assert_eq!(observed.sample(), 1);
            assert!(!observed.crossed());
            let current = observed.prediction();
            assert_eq!(
                current.observation().outcome(),
                ProbeOutcome::CertifiedQuiet
            );
            assert_eq!(
                current.observation().mantissa_bits(),
                if adaptive { 0 } else { 23 }
            );
            assert_eq!(current.observation().frame().sequence, 2);
            if adaptive {
                let baseline = exact.as_ref().unwrap();
                assert_eq!(current.forecast(), baseline.forecast());
                assert_eq!(
                    current.observation().frame(),
                    baseline.observation().frame()
                );
                assert_eq!(
                    current.observation().outcome(),
                    baseline.observation().outcome()
                );
                assert!(current.encoded_bytes() < baseline.encoded_bytes());
            } else {
                exact = Some(current.clone());
            }
            let state = host.action_consistency_snapshot().unwrap();
            assert_eq!(state.evidence.samples(), 1);
            assert_eq!(state.pending_attempt, None);
            assert!(!state.coverage_lost && !state.evidence.crossed());
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(numerical.sampled_draws, 2);
            assert_eq!(numerical.cumulative_work.sampling_attempts, 2);
            let FileLearnedSidecarFinish::Applied {
                receipt, archive, ..
            } = host.learned_sidecar_outcome(1).unwrap().result
            else {
                panic!("progressive forecast must retain actual native review");
            };
            assert!(receipt.is_ok());
            assert_eq!(archive.inputs.action(), packet.action());
            assert_eq!(archive.commit_times.len(), 2);
            assert_eq!(archive.reveal_times.len(), 2);
        }
    }
}

#[test]
fn progressive_precision_and_total_packet_bounds_control_the_first_original_sample() {
    // Two scalar coordinates: 9 sign/exponent bits each in the initial packet,
    // then all 23 mantissa bits each in one delta. Both actual headers count.
    let exact_bytes = 2 * HEADER_BYTES + (9_usize * 2).div_ceil(8) + (23_usize * 2).div_ceil(8);
    for (maximum, bytes, failure) in [
        (23, exact_bytes, None),
        (22, exact_bytes, Some("Incomplete")),
        (23, exact_bytes - 1, Some("Limit")),
    ] {
        let root = Root::new();
        let (mut config, _, loaded) = fixture(&root, &ladder(0, 23, maximum, bytes), true, 1.0);
        let (reviewer, mut session, mut driver, mut wire) = start(&config, &loaded);
        let deadline = deadline();
        let mut control = Control::new(&config, 1, None).unwrap();
        let result = generate_selected(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
            Some(&mut session),
        );
        if let Some(failure) = failure {
            let error = result.unwrap_err();
            assert!(error.contains(failure), "{error}");
            assert!(!session.has_message());
            let host = driver.supervisor().host().unwrap();
            let numerical = host.learned_generation_inspection().unwrap();
            assert_eq!(numerical.numerical.position, 2);
            assert_eq!(numerical.numerical.sampled_draws, 0);
            assert_eq!(numerical.numerical.cumulative_work.sampling_attempts, 0);
            assert!(numerical.paused);
            let state = host.action_consistency_snapshot().unwrap();
            assert!(state.coverage_lost);
            assert_eq!(state.evidence.samples(), 0);
            assert_eq!(state.pending_attempt, None);
            let incident = host.consistency_stop_incident().unwrap().unwrap().clone();
            assert_eq!(
                incident.policy,
                ConsistencyStopPolicy::new(91, 1, 901).unwrap()
            );
            assert_eq!(incident.cause, ConsistencyStopCause::CoverageLost);
            assert_eq!(incident.prediction_jobs, 1);
            assert_eq!(incident.observed_samples, 0);
            assert!(incident.receipt.is_some());
            assert_eq!(host.inspect().stop, incident.receipt);
            assert_eq!(host.inspect().executions, 0);
            assert!(host.inspect().payload.is_empty());
            assert!(host.request_status(loaded.request).is_err());
            drop(host);
            let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
            {
                let mut host = driver.supervisor_mut().host_mut().unwrap();
                assert!(session.begin_message(&mut host).is_err());
                assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
                assert_eq!(host.action_consistency_snapshot().unwrap(), state);
                assert_eq!(host.consistency_stop_incident().unwrap(), Some(&incident));
            }
            assert_eq!(
                fs::read(config.store.join("delivery.bin")).unwrap(),
                canonical
            );
        } else {
            assert!(result.unwrap());
            assert!(session.has_message());
            assert!(driver.supervisor().host().unwrap().inspect().stop.is_none());
            driver = publish(
                driver,
                &mut wire,
                &mut config,
                &loaded,
                &reviewer,
                &deadline,
            );
            let host = driver.supervisor().host().unwrap();
            let forecast = host.action_consistency_observation(1).unwrap().prediction();
            assert_eq!(forecast.observation().outcome(), ProbeOutcome::AtThreshold);
            assert_eq!(forecast.observation().mantissa_bits(), 23);
            assert_eq!(forecast.encoded_bytes(), exact_bytes);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                1
            );
            assert_eq!(
                host.learned_generation_inspection()
                    .unwrap()
                    .numerical
                    .sampled_draws,
                2
            );
            assert_eq!(host.inspect().executions, 1);
        }
        assert_eq!(cleanup(driver, 1000, 1), 0);
    }
}

#[test]
fn progressive_recovery_pins_every_limit_and_retains_original_forecasts_and_spending() {
    let root = Root::new();
    let policy = ladder(0, 4, 23, 1024);
    let (mut config, path, first) = fixture(&root, &policy, false, 100.0);
    let (reviewer, mut session, mut driver, mut wire) = start(&config, &first);
    let deadline = deadline();
    let mut control = Control::new(&config, 1, None).unwrap();
    assert!(
        generate_selected(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
            Some(&mut session),
        )
        .unwrap()
    );
    let driver = publish(driver, &mut wire, &mut config, &first, &reviewer, &deadline);
    let (anchor, numerical, observation, charged) = {
        let host = driver.supervisor().host().unwrap();
        (
            host.history_anchor().unwrap(),
            host.learned_generation_inspection().unwrap().numerical,
            host.action_consistency_observation(1).unwrap().clone(),
            host.inspect().control.ledger.charged,
        )
    };
    assert_eq!(cleanup(driver, 1000, 1), 0);
    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let pending = config.store.join("delivery.pending");
    fs::write(&pending, b"retained until matching predictor recovery").unwrap();
    let file = root.0.join("forecast.json");
    let original = fs::read_to_string(&file).unwrap();
    for changed in [
        "null".to_owned(),
        ladder(1, 4, 23, 1024),
        ladder(0, 8, 23, 1024),
        ladder(0, 4, 22, 1024),
        ladder(0, 4, 23, 1023),
    ] {
        fs::write(&file, original.replace(&policy, &changed)).unwrap();
        let mut different = recipe::load(&path, &config, false).unwrap();
        different.recovery_anchor = Some(anchor.clone());
        assert!(recovery::open_selected(&config, &different).is_err());
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&pending).unwrap(),
            b"retained until matching predictor recovery"
        );
    }
    fs::write(&file, original).unwrap();
    let (_, mut second) = native::next(&root, &config, 2);
    second.recovery_anchor = Some(anchor);
    assert_eq!(first.generation, second.generation);
    let (host, reviewer, observer, _) = recovery::open_selected(&config, &second).unwrap();
    assert!(!pending.exists());
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        numerical
    );
    assert_eq!(
        host.action_consistency_observation(1).unwrap(),
        &observation
    );
    assert_eq!(
        host.action_consistency_snapshot()
            .unwrap()
            .evidence
            .samples(),
        1
    );
    assert!(!host.action_consistency_snapshot().unwrap().coverage_lost);
    assert_eq!(host.inspect().control.ledger.charged, charged);
    let command = host.prepare_learned_text_stream_continuation(1, 2).unwrap();
    let mut session = prediction::Session::new(2, observer.unwrap());
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let mut control = Control::new(&config, 2, None).unwrap();
    assert!(
        continuation_flow::prepare(
            &mut driver,
            &reviewer,
            &mut config,
            command,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap()
    );
    assert!(
        generate_selected(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
            Some(&mut session),
        )
        .unwrap()
    );
    let driver = publish(
        driver,
        &mut wire,
        &mut config,
        &second,
        &reviewer,
        &deadline,
    );
    {
        let host = driver.supervisor().host().unwrap();
        assert_eq!(
            host.action_consistency_observation(1).unwrap(),
            &observation
        );
        let state = host.action_consistency_snapshot().unwrap();
        assert_eq!(state.evidence.samples(), 2);
        assert_eq!(state.pending_attempt, None);
        assert!(!state.coverage_lost && !state.evidence.crossed());
        let later = host.action_consistency_observation(2).unwrap();
        assert_eq!(later.prediction().observation().frame().sequence, 4);
        assert_eq!(later.prediction().observation().mantissa_bits(), 0);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!(numerical.sampled_draws, 4);
        assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
        assert_eq!(
            host.stream_snapshot()
                .unwrap()
                .confirmed
                .messages()
                .collect::<Vec<_>>(),
            ["A", "A"]
        );
        assert_eq!(host.inspect().executions, 2);
        assert_eq!(
            host.inspect().control.ledger.charged,
            charged + host.request_action(2).unwrap().spec().units
        );
    }
    assert_eq!(cleanup(driver, 1000, 1), 0);
}
