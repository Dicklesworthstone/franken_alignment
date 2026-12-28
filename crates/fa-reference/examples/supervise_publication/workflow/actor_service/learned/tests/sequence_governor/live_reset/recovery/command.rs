//! Actual recovery, fresh reset, retained governance, and separate effect keys.
use super::*;

#[test]
fn recovered_promoted_stream_resets_once_with_original_governor_and_separate_human_keys() {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Root::new();
        let (config, paths, entries, input, before) = prepared(&root, false);
        let original_archive = fs::read(&input).unwrap();
        let restored_epoch = before.control.ledger.epoch + 2; // Fence, Reset; narrowing keeps it.
        let mut peers = Peers::new(&root, &config, &entries);
        let mut child = child(&root, restored_epoch);
        let (governor_path, operator_path, _) = settings(&root, &entries[1].actor, child.0.id());
        assert_ne!(child.0.id(), std::process::id());
        let governor = live_governor::Settings::read(&governor_path).unwrap();
        let selected =
            learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
        let args = arguments(&root, &config, &paths, &entries, &input);
        let mut retained = reader(&root, &paths[1]);
        let restored = Arc::new(AtomicBool::new(false));
        let human_ready = Arc::new(AtomicBool::new(false));
        let release_actor = Arc::clone(&restored);
        let release_human = Arc::clone(&human_ready);
        let directory = root.0.clone();
        let source_recipe = paths[1].clone();
        let human_socket = peers.reviewer.socket(entries[1].loaded.request);
        let scope = entries[1].actor.scope;
        let selected_targets = targets(&config);
        let prior_charge = before.control.ledger.charged;
        let observer = thread::spawn(move || {
            let config =
                Config::read_learned_generation(&directory.join("command-host.json")).unwrap();
            let loaded = recipe::load(&source_recipe, &config, false).unwrap();
            let source_reader = Reader { config, loaded };
            let mut socket = connect_operator(&selected);
            wait_for_window(&mut socket, scope, &selected_targets);
            check_deferred(&directory, &mut socket, scope, &selected_targets);
            let incident = narrow(&mut socket, scope, &selected_targets);
            let reset_action = restore_recovered(&mut socket, scope, incident, &selected_targets);
            let after = source_reader.snapshot();
            assert_eq!(
                (after.executions, after.control.ledger.charged),
                (1, prior_charge)
            );
            assert_eq!(after.payload, b"A");
            assert_eq!(after.control.ledger.epoch, restored_epoch);
            wait(&directory.join("governor-resumed"));
            release_actor.store(true, Ordering::Release);
            // The human socket starts only after this restored Message's fresh
            // native review. Socket admission alone cannot grant the effect.
            wait(&human_socket);
            let waiting = source_reader.snapshot();
            assert_eq!(
                (waiting.executions, waiting.control.ledger.charged),
                (1, prior_charge)
            );
            assert_eq!(waiting.control.ledger.epoch, restored_epoch);
            write_complete(
                &directory.join("review-ready"),
                b"fresh native review awaits the independent human",
            );
            wait(&directory.join("governor-checked"));
            let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
            let retry = operator_exchange(&mut socket, &reset_action);
            assert_eq!(
                field(operator_known(&retry, "stream-reset"), "phase").as_str(),
                Some("completed")
            );
            assert_eq!(
                fs::read(directory.join("store/delivery.bin")).unwrap(),
                canonical,
                "an exact reset retry cannot repeat reconstruction or create another opportunity"
            );
            assert_eq!(
                source_reader.snapshot().executions,
                1,
                "resumed governance and reset receipts supply neither effect key"
            );
            release_human.store(true, Ordering::Release);
        });
        let outcome = resident::command_with_clock(&args, None, || {
            let actor = restored.load(Ordering::Acquire);
            let human = human_ready.load(Ordering::Acquire);
            peers.poll(
                [
                    None,
                    actor.then_some(Actor::Observe),
                    actor.then_some(Actor::Observe),
                ],
                [
                    None,
                    human.then_some(decision),
                    human.then_some(ReviewDecision::Approve),
                ],
            );
            ElapsedTick(1000)
        });
        eprintln!("the service ended with {outcome:?}");
        observer.join().unwrap();
        child.finish();
        let (responses, packets) = peers.join();
        assert!(
            responses[0].is_none() && packets[0].is_none(),
            "recovery must not replay the first effect"
        );
        let message = packets[1].as_ref().unwrap();
        assert_eq!(message.policy_generation(), 2);
        assert_eq!(message.action().spec().policy_epoch, restored_epoch);
        assert_eq!(message.views().len(), 2);
        let frame = ReleaseFrame::decode(&message.action().spec().payload).unwrap();
        assert_eq!(frame.prior_messages(), &["A"]);
        assert_eq!(frame.message(), Some("A"));
        let state = retained.snapshot();
        if decision == ReviewDecision::Approve {
            assert!(outcome.is_ok(), "{outcome:?}");
            assert!(
                responses[1..]
                    .iter()
                    .all(|response| confirmed(response.as_ref().unwrap()))
            );
            let finish = packets[2].as_ref().unwrap();
            assert_eq!(finish.policy_generation(), 2);
            assert_eq!(finish.action().spec().policy_epoch, restored_epoch);
            assert_ne!(finish.binding().session, message.binding().session);
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (3, b"AA".as_slice())
            );
            assert_eq!(
                state.control.ledger.charged,
                before.control.ledger.charged
                    + message.action().spec().units
                    + finish.action().spec().units,
            );
        } else {
            assert!(outcome.is_err());
            assert!(!confirmed(responses[1].as_ref().unwrap()));
            assert!(responses[2].is_none() && packets[2].is_none());
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (1, b"A".as_slice())
            );
            assert_eq!(state.control.ledger.charged, before.control.ledger.charged);
        }
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            config.profile.delivery.total
        );
        assert_eq!(fs::read(&input).unwrap(), original_archive);
        retained.loaded.expected_campaigns = Some(governor.campaign_requirement());
        retained.loaded.recovery_anchor =
            Some(anchors::load(&root.0.join("final.anchor")).unwrap());
        assert_eq!(
            retained.loaded.recovery_anchor.as_ref().unwrap().revision(),
            state.revision
        );
        let (host, _, _, _) = recovery::open_selected(&retained.config, &retained.loaded).unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
        assert_eq!(
            numerical.cumulative_work.sampling_attempts, 5,
            "the two original draws, discarded continuation draw and two successor draws stay paid"
        );
        assert_eq!(host.current_policy().unwrap(), &policy());
        assert_eq!(
            host.policy_campaign(ORIGINAL_CAMPAIGN)
                .unwrap()
                .observed_disposition(),
            CampaignDisposition::Promoted
        );
        assert!(
            host.policy_campaign(CAMPAIGN).is_err(),
            "recovery and reset cannot invent a new approved campaign"
        );
        let captured = host.learned_stream_checkpoint(CHECKPOINT).unwrap();
        // Recovery's Fence raises the authority epoch and leaves the control
        // sequence alone; the reset raises the epoch once more.
        assert_eq!(
            captured.info().authority_epoch,
            before.control.ledger.epoch + 1,
            "the reset checkpoint must be freshly captured after the original recovery Fence"
        );
        assert_eq!(captured.info().control_sequence, before.control.sequence);
        assert_eq!(host.actor_snapshot().unwrap().incident_count, 1);
        let usage = host.learned_recovery_usage().unwrap();
        assert_eq!(usage.restart_attempts, 1);
        assert_eq!(usage.reserved_cache_values, MAX_MODEL_KV_VALUES as u64);
        assert_eq!(usage.reserved_audit.monitor_encoded_bytes, 65_536);
        assert!(usage.completed_audit.monitor_encoded_bytes > 0);
        drop(host);
        quiescent(&root);
    }
}

#[test]
fn independent_stop_retains_prior_published_liability_during_recovered_reset_window() {
    let root = Root::new();
    let (config, paths, entries, input, before) = prepared(&root, false);
    let input_bytes = fs::read(&input).unwrap();
    write_complete(
        &root.0.join("stop-only"),
        b"Stop must preempt the recovered reset window",
    );
    let mut child = child(&root, before.control.ledger.epoch + 2);
    let (_, operator, _) = settings(&root, &entries[1].actor, child.0.id());
    let selected = learned_operator::Selection::read_governed(&operator, GENERATION).unwrap();
    let args = arguments(&root, &config, &paths, &entries, &input);
    let stopping = fixture::peers(&root, &config);
    let mut retained = reader(&root, &paths[1]);
    let directory = root.0.clone();
    let scope = entries[1].actor.scope;
    let selected_targets = targets(&config);
    let peer = thread::spawn(move || {
        let mut socket = connect_operator(&selected);
        wait_for_window(&mut socket, scope, &selected_targets);
        check_deferred(&directory, &mut socket, scope, &selected_targets);
        narrow(&mut socket, scope, &selected_targets);
        socket.write_all(b"{\"operation_id\":").unwrap();
        let mut stop = stopping.connect_stop_client(2).unwrap();
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(25));
            match stop.step().unwrap() {
                StopClientProgress::NeedsDecision => stop.request_stop().unwrap(),
                StopClientProgress::Complete => {
                    write_complete(
                        &directory.join("stop-complete"),
                        b"original Stop acknowledged",
                    );
                    return stop.receipt().unwrap();
                }
                _ => thread::sleep(Duration::from_millis(1)),
            }
        }
    });
    let outcome = resident::command_with_clock(&args, None, || ElapsedTick(1000));
    let receipt = peer.join().unwrap();
    assert!(receipt.acknowledged() && receipt.drained());
    assert_eq!(receipt.binding.operation, 2);
    child.finish();
    assert!(outcome.is_err());
    let state = retained.snapshot();
    assert!(state.stop.is_some());
    assert_eq!(state.executions, before.executions);
    assert_eq!(state.payload, before.payload);
    assert_eq!(state.control.ledger.charged, before.control.ledger.charged);
    assert_eq!(state.control.ledger.reserved, 0);
    assert!(!state.control.ledger.stages.contains_key(&2));
    assert_eq!(fs::read(&input).unwrap(), input_bytes);
    retained.loaded.recovery_anchor = Some(anchors::load(&root.0.join("final.anchor")).unwrap());
    let (host, _, _, _) = recovery::open_selected(&retained.config, &retained.loaded).unwrap();
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (5, 3));
    assert_eq!(numerical.cumulative_work.sampling_attempts, 3);
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
    assert_eq!(host.current_policy().unwrap(), &policy());
    assert_eq!(
        host.policy_campaign(ORIGINAL_CAMPAIGN)
            .unwrap()
            .observed_disposition(),
        CampaignDisposition::Promoted
    );
    assert!(host.policy_campaign(CAMPAIGN).is_err());
    drop(host);
    quiescent(&root);
}
