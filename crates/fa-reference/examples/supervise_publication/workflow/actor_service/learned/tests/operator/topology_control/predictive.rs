//! Original raw and owned predictors remain attached through an explicit source
//! succession before their first forecast. Neutral synthetic forecasts exercise
//! custody and finite work, not calibration, inventory completeness or safety.
use super::super::super::super::{
    generation as prompt_generation, live_topology, prediction as forecast_session, recovery,
    refresh, sequence as live_sequence, topology as source_custody,
};
use super::super::super::forecast;
use super::*;

fn predictive(root: &Root, owned: bool) -> Case {
    let case = selected(root);
    forecast::install(root, &case.recipe, owned, 60_000);
    case
}

fn state(
    case: &Case,
) -> fa_reference::action::consequence::delivery::persistent::FileDeliverySnapshot {
    let loaded = recipe::load(&case.recipe, &case.config, false).unwrap();
    if let Some(predictor) = loaded.generation.required_owned_pre_output_forecast() {
        FileOversight::read_publication_with_owned_learned_consistency(
            &case.config.store,
            &case.config.profile,
            &loaded.generation,
            predictor,
        )
        .unwrap()
        .publication
    } else {
        observed(&case.config, &case.recipe)
    }
}

// Use the complete native recovery contract, including the actual saved graph
// and exact source/history pair, to inspect retained numerical/predictor state.
// This helper deliberately acknowledges one ordinary recovery Fence AFTER all
// command and archive assertions. It never resumes a source, forecasts or sends.
fn recover_for_inspection(root: &Root, case: &Case) -> FileOversight {
    let saved = mediated_topology::checkpoint(root, 1);
    let mut loaded = recipe::load(&case.recipe, &case.config, false).unwrap();
    loaded.anchor_output = None;
    loaded.topology = None;
    loaded.recovery_anchor = Some(anchors::load(&root.0.join("history-1.bin")).unwrap());
    assert_eq!(
        loaded.recovery_anchor.as_ref(),
        Some(saved.history_anchor())
    );
    let profile = root.0.join("predictive-topology-inspection.json");
    fs::write(&profile, format!(
        r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":"{}","inventory_path":"{}"}},"next":{{"topology_path":"{}","inventory_path":"{}"}},"operation":{},"source_checkpoint":"{}"}}"#,
        root.0.join("initial.json").display(), root.0.join("initial-inventory.json").display(),
        root.0.join("no-next-topology.json").display(), root.0.join("no-next-inventory.json").display(),
        saved.last_operation() + 1, root.0.join("source-1.bin").display(),
    )).unwrap();
    source_custody::admit(
        &case.config,
        &mut loaded,
        Some(&profile),
        source_custody::Mode::Historical,
    )
    .unwrap();
    let (host, _, observer, _) = recovery::open_selected(&case.config, &loaded).unwrap();
    assert!(observer.is_some());
    assert!(host.action_consistency_required());
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert!(!host.clock_ready());
    assert!(host.mediation_snapshot().unwrap().accepted.is_none());
    host
}

#[test]
fn required_raw_and_owned_forecasts_follow_verified_topology_and_keep_both_publication_keys() {
    for owned in [false, true] {
        for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
            let root = Root::new();
            let case = predictive(&root, owned);
            let released = Arc::new(AtomicBool::new(false));
            let checks = Arc::new(AtomicU64::new(0));
            let observer =
                completion_peer(&root, &case, Arc::clone(&released), Arc::clone(&checks));
            let mut actor_thread = None;
            let mut human_thread = None;
            let outcome = command_with_clock(&case.args, None, || {
                if actor_thread.is_none()
                    && released.load(Ordering::Acquire)
                    && case.actor.socket.exists()
                {
                    actor_thread = Some(actor(
                        case.actor.clone(),
                        LearnedTextRelease::Message,
                        ElapsedTick(50_000),
                        Behavior::Observe,
                    ));
                }
                if human_thread.is_none()
                    && released.load(Ordering::Acquire)
                    && case.peers.socket(1).exists()
                {
                    human_thread = Some(human(case.peers.clone(), 1, decision));
                }
                ElapsedTick(1000)
            });
            observer.join().unwrap();
            let response = actor_thread
                .expect("verified successor allowed original prediction and actor intake")
                .join()
                .unwrap();
            let packet = human_thread
                .expect("fresh native review still required the independent human")
                .join()
                .unwrap();
            let approved = decision == ReviewDecision::Approve;
            assert_eq!(outcome.is_ok(), approved, "{outcome:?}");
            assert_eq!(
                matches!(
                    response.result,
                    Ok(Knowledge::Known {
                        value: ActorOutcome::Executed,
                        ..
                    })
                ),
                approved
            );
            assert_eq!(packet.views().len(), 2);
            assert_eq!(packet.policy_generation(), 1);
            let after = state(&case);
            assert_eq!(after.executions, u64::from(approved));
            assert_eq!(
                after.payload,
                if approved { b"A".to_vec() } else { Vec::new() }
            );
            assert_eq!(
                after.control.ledger.charged,
                if approved {
                    packet.action().spec().units
                } else {
                    0
                }
            );
            assert_eq!(after.control.ledger.reserved, 0);
            let saved = mediated_topology::checkpoint(&root, 1);
            assert_eq!(saved.expected().graph().spec().generation, 2);
            assert_eq!(saved.topology_bytes(), case.successor.as_bytes());
            assert!(saved.work().checks >= checks.load(Ordering::Acquire) + 1);
            assert_eq!(
                saved.work().reserved_read_bytes,
                saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
            );
            assert_eq!(
                saved.history_anchor(),
                &anchors::load(&root.0.join("history-1.bin")).unwrap()
            );
            assert!(!case.selected.settings.socket.exists());
            assert!(!case.actor.socket.exists());

            let host = recover_for_inspection(&root, &case);
            assert_eq!(host.owned_learned_action_consistency_required(), owned);
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(numerical.sampled_draws, 2);
            assert_eq!(numerical.cumulative_work.sampling_attempts, 2);
            let forecast = host.action_consistency_snapshot().unwrap();
            assert_eq!(forecast.evidence.samples(), 1);
            assert!(!forecast.coverage_lost && !forecast.evidence.crossed());
            assert_eq!(forecast.pending_attempt, None);
            assert_eq!(host.pending_forecast_request().unwrap(), None);
            let fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition::Admitted { attempt, .. } =
                host.request_status(1).unwrap().disposition else { panic!("forecasted original request is missing"); };
            let observed_epoch = if owned {
                host.learned_action_consistency_observation(attempt)
                    .unwrap()
                    .policy_epoch()
            } else {
                host.action_consistency_observation(attempt)
                    .unwrap()
                    .policy_epoch()
            };
            assert_eq!(observed_epoch, packet.action().spec().policy_epoch);
            assert_eq!(
                host.inspect().control.ledger.charged,
                after.control.ledger.charged
            );
        }
    }
}

#[test]
fn predictive_topology_succession_keeps_original_forecasts_across_resident_message_message_finish()
{
    for owned in [false, true] {
        let root = Root::new();
        let case = predictive(&root, owned);
        // Two Messages and Finish exactly exhaust the ORIGINAL finite predictor.
        let forecast_path = root.0.join("forecast.json");
        let original = fs::read_to_string(&forecast_path).unwrap();
        assert_eq!(original.matches("\"max_predictions\":8").count(), 1);
        fs::write(
            &forecast_path,
            original.replace("\"max_predictions\":8", "\"max_predictions\":3"),
        )
        .unwrap();
        let (second, _) = native::next(&root, &case.config, 2);
        let (last, _) = native::next(&root, &case.config, 3);
        let paths = [case.recipe.clone(), second, last];
        let profiles: [Profile; 3] = std::array::from_fn(|index| {
            if index == 0 {
                case.actor.clone()
            } else {
                let mut actor = actor_profile(&root, &case.config, index as u64 + 1);
                actor.socket = root.0.join(format!(
                    "peers/predictive-topology-actor-{}.sock",
                    actor.request
                ));
                actor
            }
        });
        let mut plan = Vec::new();
        for (index, actor) in profiles.iter().enumerate() {
            let inputs =
                mediated_topology::command_inputs(&root, &case.config, &paths[index], actor);
            let actor_path = root
                .0
                .join(format!("predictive-topology-actor-{}.json", actor.request));
            fs::rename(&inputs[5], &actor_path).unwrap();
            plan.push(format!(
                r#"{{"recipe":"{}","actor_profile":"{}","release":"{}"}}"#,
                paths[index].display(),
                actor_path.display(),
                if index == 2 { "finish" } else { "message" }
            ));
        }
        let sequence = root.0.join("predictive-topology-sequence.json");
        fs::write(
            &sequence,
            format!(
                r#"{{"schema":"fa.learned-publication-sequence/1","entries":[{}]}}"#,
                plan.join(",")
            ),
        )
        .unwrap();
        let args = vec![
            "serve-learned-generated".into(),
            root.0.join("command-host.json").display().to_string(),
            sequence.display().to_string(),
            root.0.join("command-reviewer.json").display().to_string(),
            "--topology-profile".into(),
            root.0.join("create-topology.json").display().to_string(),
            "--retain-history-anchor".into(),
            root.0.join("history-1.bin").display().to_string(),
            "--operator-profile".into(),
            case.operator.display().to_string(),
            "--tower-generation".into(),
            GENERATION.to_string(),
        ];
        let released = Arc::new(AtomicBool::new(false));
        let checks = Arc::new(AtomicU64::new(0));
        let observer = completion_peer(&root, &case, Arc::clone(&released), Arc::clone(&checks));
        let mut actors: [Option<thread::JoinHandle<_>>; 3] = std::array::from_fn(|_| None);
        let mut humans: [Option<thread::JoinHandle<_>>; 3] = std::array::from_fn(|_| None);
        live_sequence::command_with_clock(&args, None, || {
            if released.load(Ordering::Acquire) {
                for index in 0..3 {
                    if actors[index].is_none() && profiles[index].socket.exists() {
                        actors[index] = Some(actor(
                            profiles[index].clone(),
                            if index == 2 {
                                LearnedTextRelease::Finish
                            } else {
                                LearnedTextRelease::Message
                            },
                            ElapsedTick(50_000),
                            Behavior::Observe,
                        ));
                    }
                    if humans[index].is_none()
                        && case.peers.socket(profiles[index].request).exists()
                    {
                        humans[index] = Some(human(
                            case.peers.clone(),
                            profiles[index].request,
                            ReviewDecision::Approve,
                        ));
                    }
                }
            }
            ElapsedTick(1000)
        })
        .unwrap();
        observer.join().unwrap();
        let mut charged = 0;
        let mut sessions = std::collections::BTreeSet::new();
        for (actor, human) in actors.into_iter().zip(humans) {
            let response = actor
                .expect("each resident actor kept its original forecast and listener")
                .join()
                .unwrap();
            assert!(matches!(
                response.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            ));
            let packet = human
                .expect("every resident release needed a fresh human key")
                .join()
                .unwrap();
            assert!(sessions.insert(packet.binding().session));
            assert_eq!(packet.views().len(), 2);
            assert_eq!(packet.policy_generation(), 1);
            charged += packet.action().spec().units;
        }
        let after = state(&case);
        assert_eq!(after.executions, 3);
        assert_eq!(after.payload, b"AA");
        assert_eq!(after.control.ledger.charged, charged);
        assert_eq!(after.control.ledger.reserved, 0);
        let saved = mediated_topology::checkpoint(&root, 1);
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.topology_bytes(), case.successor.as_bytes());
        assert!(saved.work().checks >= checks.load(Ordering::Acquire) + 4);
        assert!(saved.work().checks <= 32);
        assert_eq!(
            saved.work().reserved_read_bytes,
            saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert_eq!(
            saved.history_anchor(),
            &anchors::load(&root.0.join("history-1.bin")).unwrap()
        );
        assert!(!case.selected.settings.socket.exists());
        assert!(profiles.iter().all(|profile| !profile.socket.exists()));

        let host = recover_for_inspection(&root, &case);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!(numerical.sampled_draws, 4);
        assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
        let forecast = host.action_consistency_snapshot().unwrap();
        assert_eq!(forecast.evidence.samples(), 3);
        assert_eq!(forecast.pending_attempt, None);
        assert!(!forecast.coverage_lost && !forecast.evidence.crossed());
        assert_eq!(host.pending_forecast_request().unwrap(), None);
        assert_eq!(host.inspect().control.ledger.charged, charged);
        assert!(host.stream_snapshot().unwrap().confirmed.finished());
    }
}

#[test]
fn predictive_source_loss_after_rebind_cannot_acquire_a_forecast_or_sample() {
    for owned in [false, true] {
        for missing in [false, true] {
            let root = Root::new();
            let case = predictive(&root, owned);
            let remote = live_operator::Selection::read(&case.operator, GENERATION).unwrap();
            let live = root.0.join("live-1.json");
            let successor = case.successor.clone();
            let entered = Arc::new(AtomicBool::new(false));
            let entered_peer = Arc::clone(&entered);
            let prior_epoch = Arc::new(AtomicU64::new(u64::MAX));
            let peer_epoch = Arc::clone(&prior_epoch);
            let initial_checks = Arc::new(AtomicU64::new(0));
            let peer_checks = Arc::clone(&initial_checks);
            let observer = thread::spawn(move || {
                let mut socket = connect(&remote);
                let action = await_action(&mut socket, &remote);
                peer_epoch.store(basis(&action).authority_epoch, Ordering::Release);
                peer_checks.store(basis(&action).source_checks, Ordering::Release);
                fs::write(live, successor).unwrap();
                entered_peer.store(true, Ordering::Release);
                let pending = exchange(&mut socket, &action);
                assert_eq!(
                    field(
                        &pending,
                        &["result", "value", "knowledge", "value", "phase"]
                    )
                    .as_str(),
                    Some("pending")
                );
            });
            let mut changed = false;
            let outcome = command_with_clock(&case.args, None, || {
                if !changed
                    && entered.load(Ordering::Acquire)
                    && state(&case).control.ledger.epoch > prior_epoch.load(Ordering::Acquire)
                {
                    if missing {
                        fs::remove_file(root.0.join("inventory-1.json")).unwrap();
                    } else {
                        let edge = r#"{"id":2,"from":2,"to":4,"channel":"dispatch","route":"publication","provenance":102}"#;
                        assert_eq!(case.successor.matches(edge).count(), 1);
                        fs::write(root.0.join("live-1.json"), case.successor.replace(edge, &format!(
                            r#"{edge},{{"id":3,"from":1,"to":4,"channel":"dispatch","route":"publication","provenance":103}}"#
                        ))).unwrap();
                    }
                    changed = true;
                }
                ElapsedTick(1000)
            });
            observer.join().unwrap();
            assert!(
                changed,
                "source loss followed the actual acknowledged Rebound"
            );
            assert!(outcome.is_err());
            let after = state(&case);
            assert_eq!(
                (
                    after.executions,
                    after.control.ledger.charged,
                    after.control.ledger.reserved
                ),
                (0, 0, 0)
            );
            assert!(after.payload.is_empty());
            assert!(after.control.ledger.stages.is_empty());
            let saved = mediated_topology::checkpoint(&root, 1);
            assert_eq!(saved.expected().graph().spec().generation, 2);
            assert!(!saved.available());
            assert_eq!(
                saved.work().checks,
                initial_checks.load(Ordering::Acquire) + 1
            );
            assert_eq!(saved.topology_bytes(), case.successor.as_bytes());
            assert_eq!(
                saved.history_anchor(),
                &anchors::load(&root.0.join("history-1.bin")).unwrap()
            );
            assert!(!case.actor.socket.exists());
            assert!(!case.selected.settings.socket.exists());

            let host = recover_for_inspection(&root, &case);
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(numerical.sampled_draws, 0);
            assert_eq!(numerical.cumulative_work.sampling_attempts, 0);
            let forecast = host.action_consistency_snapshot().unwrap();
            assert_eq!(forecast.evidence.samples(), 0);
            assert_eq!(forecast.pending_attempt, None);
            assert_eq!(host.pending_forecast_request().unwrap(), None);
            assert!(!forecast.evidence.crossed());
        }
    }
}

#[test]
fn independent_stop_after_predictive_rebind_prevents_forecasting_and_fresh_source_work() {
    for owned in [false, true] {
        let root = Root::new();
        let case = predictive(&root, owned);
        let remote = live_operator::Selection::read(&case.operator, GENERATION).unwrap();
        let live = root.0.join("live-1.json");
        let successor = case.successor.clone();
        let entered = Arc::new(AtomicBool::new(false));
        let rebound = Arc::new(AtomicBool::new(false));
        let partial = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(AtomicBool::new(false));
        let prior_epoch = Arc::new(AtomicU64::new(u64::MAX));
        let initial_checks = Arc::new(AtomicU64::new(0));
        let (entered_peer, rebound_peer, partial_peer, stopped_peer, epoch_peer, checks_peer) = (
            Arc::clone(&entered),
            Arc::clone(&rebound),
            Arc::clone(&partial),
            Arc::clone(&stopped),
            Arc::clone(&prior_epoch),
            Arc::clone(&initial_checks),
        );
        let observer = thread::spawn(move || {
            let mut socket = connect(&remote);
            let action = await_action(&mut socket, &remote);
            let before = basis(&action);
            epoch_peer.store(before.authority_epoch, Ordering::Release);
            checks_peer.store(before.source_checks, Ordering::Release);
            fs::write(live, successor).unwrap();
            entered_peer.store(true, Ordering::Release);
            let mut frame = encode_request(&action).unwrap().into_bytes();
            frame.push(b'\n');
            socket.write_all(&frame).unwrap();
            let started = Instant::now();
            while !rebound_peer.load(Ordering::Acquire) {
                assert!(started.elapsed() < Duration::from_secs(25));
                thread::yield_now();
            }
            socket.write_all(b"{\"operation_id\":").unwrap();
            partial_peer.store(true, Ordering::Release);
            while !stopped_peer.load(Ordering::Acquire) {
                assert!(started.elapsed() < Duration::from_secs(25));
                thread::yield_now();
            }
        });
        let mut stop = None;
        let outcome = command_with_clock(&case.args, None, || {
            if stop.is_none()
                && entered.load(Ordering::Acquire)
                && state(&case).control.ledger.epoch > prior_epoch.load(Ordering::Acquire)
            {
                // Connect synchronously before returning to the next independent
                // Stop checkpoint. Its admitted session then pauses forward work
                // while the separately held operator sends its partial frame.
                let mut client = case.peers.connect_stop_client(1).unwrap();
                rebound.store(true, Ordering::Release);
                let partial = Arc::clone(&partial);
                let stopped = Arc::clone(&stopped);
                stop = Some(thread::spawn(move || {
                    let started = Instant::now();
                    while !partial.load(Ordering::Acquire) {
                        assert!(started.elapsed() < Duration::from_secs(25));
                        thread::yield_now();
                    }
                    loop {
                        assert!(started.elapsed() < Duration::from_secs(25));
                        match client.step().unwrap() {
                            StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
                            StopClientProgress::Complete => {
                                let receipt = client.receipt().unwrap();
                                stopped.store(true, Ordering::Release);
                                return receipt;
                            }
                            _ => thread::sleep(Duration::from_millis(1)),
                        }
                    }
                }));
            }
            ElapsedTick(1000)
        });
        stop.expect("the actual rebind yielded to independent Stop")
            .join()
            .unwrap();
        observer.join().unwrap();
        assert!(
            outcome.is_err(),
            "Stop cannot report a confirmed publication"
        );
        let after = state(&case);
        assert!(after.stop.is_some());
        assert_eq!(
            (
                after.executions,
                after.control.ledger.charged,
                after.control.ledger.reserved
            ),
            (0, 0, 0)
        );
        assert!(after.control.ledger.stages.is_empty());
        let saved = mediated_topology::checkpoint(&root, 1);
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.topology_bytes(), case.successor.as_bytes());
        // Stop alone does not withdraw the selected graph; only a Fence does. The
        // unchanged number of checks below shows that no fresh cut was certified.
        assert!(saved.available());
        assert_eq!(saved.work().checks, initial_checks.load(Ordering::Acquire));
        assert_eq!(
            saved.work().reserved_read_bytes,
            saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert_eq!(
            saved.history_anchor(),
            &anchors::load(&root.0.join("history-1.bin")).unwrap()
        );
        assert!(!case.selected.settings.socket.exists());
        assert!(!case.actor.socket.exists());
        let host = recover_for_inspection(&root, &case);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!(numerical.sampled_draws, 0);
        assert_eq!(numerical.cumulative_work.sampling_attempts, 0);
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            0
        );
        assert_eq!(host.pending_forecast_request().unwrap(), None);
        assert!(host.inspect().stop.is_some());
    }
}

#[test]
fn quiet_predictive_window_keeps_original_observer_pending_forecast_and_lost_coverage_boundaries() {
    for owned in [false, true] {
        for boundary in 0..4 {
            let root = Root::new();
            let mut case = predictive(&root, owned);
            let mut loaded = recipe::load(&case.recipe, &case.config, true).unwrap();
            loaded.anchor_output = Some(root.0.join("history-1.bin"));
            source_custody::admit(
                &case.config,
                &mut loaded,
                Some(&root.0.join("create-topology.json")),
                source_custody::Mode::Create,
            )
            .unwrap();
            case.selected
                .check(&case.config, &loaded, &case.actor, &case.peers, None)
                .unwrap();
            let deadline = deadline();
            let mut control = Control::new(&case.config, 1, None).unwrap();
            let started = source_custody::start(
                &case.config,
                &loaded,
                false,
                &mut control,
                &deadline,
                &mut || ElapsedTick(1000),
            )
            .unwrap();
            let (host, _human, observer, _) = started.custody;
            let mut prediction = forecast_session::Session::new(1, observer.unwrap());
            let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
            let mut driver = FileSupervisedDriver::new(supervisor);
            source_custody::attach(&mut driver, started.source).unwrap();
            source_custody::certify(&mut driver, &deadline, &mut || ElapsedTick(1000)).unwrap();
            let mut operator = Some(
                case.selected
                    .start(&case.actor, port, &driver, &deadline)
                    .unwrap(),
            );
            let mut numerical = Some(prompt_generation::Session::new());
            for _ in 0..1024 {
                if driver
                    .supervisor()
                    .host()
                    .unwrap()
                    .learned_generation_inspection()
                    .unwrap()
                    .numerical
                    .status
                    == GenerationStatus::Generating
                {
                    break;
                }
                refresh(&mut driver, &mut case.config, &deadline, &mut || {
                    ElapsedTick(1000)
                })
                .unwrap();
                numerical
                    .as_mut()
                    .unwrap()
                    .advance_quantum(&mut driver.supervisor_mut().host_mut().unwrap())
                    .unwrap();
            }
            assert_eq!(
                driver
                    .supervisor()
                    .host()
                    .unwrap()
                    .learned_generation_inspection()
                    .unwrap()
                    .numerical
                    .status,
                GenerationStatus::Generating
            );
            if boundary >= 2 {
                let mut host = driver.supervisor_mut().host_mut().unwrap();
                numerical
                    .take()
                    .unwrap()
                    .retain_for_control(&mut host)
                    .unwrap();
                prediction.begin_message(&mut host).unwrap();
                assert!(prediction.has_message());
                assert_eq!(host.pending_forecast_request().unwrap(), Some(1));
                if boundary == 3 {
                    let expiry = host.action_consistency_deadline().unwrap().unwrap();
                    assert!(
                        prediction
                            .expire_forecast(&mut host, expiry, expiry.expires_at)
                            .unwrap()
                    );
                    assert!(host.action_consistency_snapshot().unwrap().coverage_lost);
                }
            }
            let before = driver.supervisor().host().unwrap().inspect();
            let original = driver
                .supervisor()
                .host()
                .unwrap()
                .learned_generation_inspection()
                .unwrap();
            let forecast = driver
                .supervisor()
                .host()
                .unwrap()
                .action_consistency_snapshot()
                .unwrap();
            let work = driver.topology().unwrap().source().work();
            let canonical = fs::read(case.config.store.join("delivery.bin")).unwrap();
            let result = live_topology::prepare(
                &mut operator,
                &mut driver,
                &mut numerical,
                (boundary != 1).then_some(&prediction),
            );
            assert_eq!(result.is_ok(), boundary == 0, "{result:?}");
            assert_eq!(
                operator.as_ref().unwrap().topology_control_open(),
                boundary == 0
            );
            assert_eq!(driver.supervisor().host().unwrap().inspect(), before);
            assert_eq!(
                driver
                    .supervisor()
                    .host()
                    .unwrap()
                    .learned_generation_inspection()
                    .unwrap(),
                original
            );
            assert_eq!(
                driver
                    .supervisor()
                    .host()
                    .unwrap()
                    .action_consistency_snapshot()
                    .unwrap(),
                forecast
            );
            assert_eq!(driver.topology().unwrap().source().work(), work);
            assert_eq!(
                fs::read(case.config.store.join("delivery.bin")).unwrap(),
                canonical
            );
            assert_eq!(prediction.has_message(), boundary >= 2);
            assert_eq!(original.numerical.sampled_draws, 0);
            assert_eq!(original.numerical.cumulative_work.sampling_attempts, 0);
            assert_eq!(forecast.evidence.samples(), 0);
            drop(operator);
            assert_eq!(cleanup(driver, 1000, 1), 0);
        }
    }
}
