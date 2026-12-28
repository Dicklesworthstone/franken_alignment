//! Near-identical forbidden recovered frontiers preserve the original work,
//! source/history pair and confirmed effects instead of opening another run.
use super::*;
use crate::workflow::actor_service::native::sequence::live_topology;

#[test]
fn recovered_topology_requires_exact_draws_and_latest_message_before_source_binding() {
    for (draws, after) in [
        (0, REQUESTS[1]),
        (3, REQUESTS[1]),
        (5, REQUESTS[1]),
        (4, REQUESTS[0]),
    ] {
        let root = Root::new();
        let Prefix {
            reader,
            peers,
            remaining,
            ..
        } = prefix(&root, false);
        let before = reader.publication();
        let numerical = reader.progress(8).numerical.numerical;
        let saved = mediation::checkpoint(&root, 1);
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        let (_, operator) = recovery_control(
            &root,
            &config,
            &remaining[0],
            &saved,
            draws,
            std::process::id().checked_add(10_000).unwrap(),
        );
        live_topology::check_selection(
            Mode::AfterMessage(REQUESTS[1]),
            Release::Message,
            true,
            Some(&operator),
            true,
        )
        .unwrap();
        // A missing next source cannot conceal a wrong numerical frontier: the
        // original paused owner must reject before trying to read that source.
        fs::remove_file(root.0.join("graph-2.json")).unwrap();
        let args = command_arguments(&root, &config, &remaining, Mode::AfterMessage(after), 3);
        let mut output = Vec::new();
        let error = profile::command_with_clock(&args, None, crate::workflow::clock, &mut output)
            .unwrap_err();
        if after == REQUESTS[1] {
            assert!(
                error.contains("exact original quiet sampled-draw boundary"),
                "{error}"
            );
        } else {
            assert!(error.contains("Stale"), "{error}");
        }
        assert!(output.is_empty());
        let current = reader.publication();
        assert_eq!(current.revision, before.revision + 1);
        // One recovery Fence: it withdraws the held graph and revokes the epoch.
        assert!(current.stop.is_none());
        assert_eq!(
            current.control.ledger.epoch,
            before.control.ledger.epoch + 2
        );
        assert_eq!(
            (current.executions, current.payload),
            (before.executions, before.payload)
        );
        assert_eq!(
            current.control.ledger.charged,
            before.control.ledger.charged
        );
        assert_eq!(reader.progress(8).numerical.numerical, numerical);
        reader.no_generation(9);
        let retained = mediation::checkpoint(&root, 2);
        assert_eq!(retained.work(), saved.work());
        assert_eq!(retained.last_operation(), saved.last_operation());
        assert_eq!(retained.expected(), saved.expected());
        assert!(!retained.available());
        assert_eq!(retained.history_anchor().revision(), current.revision);
        assert!(!root.0.join("operator.sock").exists());
        assert!(!root.0.join("governor.sock").exists());
        closed(
            &remaining
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}

#[test]
fn recovered_topology_needs_its_current_inventory_and_confirmed_message_selection() {
    for changed_policy in [false, true] {
        let root = Root::new();
        let Prefix {
            reader,
            peers,
            mut remaining,
            ..
        } = prefix(&root, false);
        let before = reader.publication();
        let numerical = reader.progress(8).numerical.numerical;
        let saved = mediation::checkpoint(&root, 1);
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        let (_, operator) = recovery_control(
            &root,
            &config,
            &remaining[0],
            &saved,
            4,
            std::process::id().checked_add(10_000).unwrap(),
        );
        for (mode, release, topology, governor) in [
            (Mode::Create, Release::Message, true, true),
            (Mode::ContinueGeneration, Release::Message, true, true),
            (Mode::AfterMessage(0), Release::Message, true, true),
            (Mode::AfterMessage(REQUESTS[1]), Release::Finish, true, true),
            (
                Mode::AfterMessage(REQUESTS[1]),
                Release::Message,
                false,
                true,
            ),
            (
                Mode::AfterMessage(REQUESTS[1]),
                Release::Message,
                true,
                false,
            ),
        ] {
            assert!(
                live_topology::check_selection(mode, release, topology, Some(&operator), governor)
                    .is_err()
            );
        }
        let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
        let old_source = fs::read(root.0.join("source-1")).unwrap();
        let old_history = fs::read(root.0.join("history-1")).unwrap();
        let args = if changed_policy {
            let path = root.0.join("native-requirements.json");
            let document = fs::read_to_string(&path).unwrap();
            assert!(document.contains("\"generation\":1"));
            fs::write(
                path,
                document.replacen("\"generation\":1", "\"generation\":2", 1),
            )
            .unwrap();
            command_arguments(
                &root,
                &config,
                &remaining,
                Mode::AfterMessage(REQUESTS[1]),
                3,
            )
        } else {
            remaining.remove(0);
            command_arguments(
                &root,
                &config,
                &remaining,
                Mode::AfterMessage(REQUESTS[1]),
                3,
            )
        };
        let mut output = Vec::new();
        let result = if changed_policy {
            profile::command_with_clock(&args, None, crate::workflow::clock, &mut output)
        } else {
            profile::command_with_clock(
                &args,
                None,
                || panic!("Finish-first recovered topology selection reached the owner clock"),
                &mut output,
            )
        };
        assert!(
            result.is_err(),
            "mismatched original custody acquired a source opportunity"
        );
        assert!(output.is_empty());
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(fs::read(root.0.join("source-1")).unwrap(), old_source);
        assert_eq!(fs::read(root.0.join("history-1")).unwrap(), old_history);
        assert_eq!(reader.publication().revision, before.revision);
        assert_eq!(reader.progress(8).numerical.numerical, numerical);
        reader.no_generation(9);
        for file in ["source-2", "history-2", "operator.sock", "governor.sock"] {
            assert!(!root.0.join(file).exists());
        }
        closed(
            &remaining
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}

#[test]
fn recovered_rebind_preserves_original_spending_when_stop_or_source_loss_precedes_certification() {
    for independent_stop in [true, false] {
        let root = Root::new();
        let Prefix {
            reader,
            peers,
            remaining,
            ..
        } = prefix(&root, false);
        let before = reader.publication();
        let numerical = reader.progress(8).numerical.numerical;
        let saved = mediation::checkpoint(&root, 1);
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        let _ = recovery_control(
            &root,
            &config,
            &remaining[0],
            &saved,
            4,
            std::process::id().checked_add(10_000).unwrap(),
        );
        let args = command_arguments(
            &root,
            &config,
            &remaining,
            Mode::AfterMessage(REQUESTS[1]),
            4,
        );
        let queued = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let epoch = Arc::new(AtomicU64::new(u64::MAX));
        let checks = Arc::new(AtomicU64::new(0));
        let (sent, done, prior_epoch, initial_checks) = (
            Arc::clone(&queued),
            Arc::clone(&finished),
            Arc::clone(&epoch),
            Arc::clone(&checks),
        );
        let directory = root.0.clone();
        let scope = remaining[0].actor.scope;
        let source_epoch = saved.minimum().authority_epoch;
        let source_checks = saved.work().checks;
        let actor_revision = numerical.actor_revision;
        let peer = thread::spawn(move || {
            let operator = live_operator::Settings::read(&directory.join("operator.json")).unwrap();
            let mut socket = operator_tests::connect(&operator);
            let (action, basis) = await_recovered_window(
                &mut socket,
                scope,
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                },
                source_epoch,
                source_checks,
                actor_revision,
            );
            prior_epoch.store(basis.authority_epoch, Ordering::Release);
            initial_checks.store(basis.source_checks, Ordering::Release);
            write_complete(&directory.join("graph-2.json"), mediation::graph(3));
            fs::remove_file(directory.join("selected-topology-3.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-3.json")).unwrap();
            sent.store(true, Ordering::Release);
            socket.write_all(action.as_bytes()).unwrap();
            socket.write_all(b"\n").unwrap();
            socket.flush().unwrap();
            wait_flag(&done);
        });
        let mut interrupted = false;
        let mut stop = None;
        let mut output = Vec::new();
        let result = profile::command_with_clock(
            &args,
            None,
            || {
                if !interrupted
                    && queued.load(Ordering::Acquire)
                    && reader.publication().control.ledger.epoch > epoch.load(Ordering::Acquire)
                {
                    assert_eq!(reader.progress(8).numerical.numerical, numerical);
                    reader.no_generation(9);
                    assert_eq!(reader.publication().executions, before.executions);
                    if independent_stop {
                        stop = Some(stopping_at(&peers, REQUESTS[2]));
                    } else {
                        fs::remove_file(root.0.join("graph-2.json")).unwrap();
                    }
                    interrupted = true;
                }
                crate::workflow::clock()
            },
            &mut output,
        );
        finished.store(true, Ordering::Release);
        peer.join().unwrap();
        assert!(
            interrupted,
            "source withdrawal must yield before verification"
        );
        assert!(result.is_err(), "{result:?}");
        assert!(output.is_empty());
        if independent_stop {
            let receipt = stop.unwrap().join().unwrap();
            assert!(receipt.acknowledged() && receipt.drained());
            assert_eq!(receipt.binding.operation, REQUESTS[2]);
        }
        let current = reader.publication();
        assert!(current.stop.is_some());
        assert_eq!(
            (current.executions, current.payload),
            (before.executions, before.payload)
        );
        assert_eq!(
            current.control.ledger.charged,
            before.control.ledger.charged
        );
        assert_eq!(current.control.ledger.reserved, 0);
        assert_eq!(
            current.control.ledger.available,
            before.control.ledger.available
        );
        assert_eq!(reader.progress(8).numerical.numerical, numerical);
        reader.no_generation(9);
        let retained = mediation::checkpoint(&root, 2);
        // A Stop ends the work and leaves the source readable. Only the removed
        // graph makes it unavailable.
        assert_eq!(retained.available(), independent_stop);
        assert_eq!(retained.expected().graph().spec().generation, 3);
        assert_eq!(retained.topology_bytes(), mediation::graph(3).as_bytes());
        assert_eq!(
            retained.expected().source_limits(),
            saved.expected().source_limits()
        );
        assert_eq!(
            retained.work().checks,
            checks.load(Ordering::Acquire) + u64::from(!independent_stop)
        );
        assert!(retained.last_operation() > saved.last_operation());
        assert_eq!(retained.history_anchor().revision(), current.revision);
        assert_eq!(
            retained.minimum().authority_epoch,
            current.control.ledger.epoch
        );
        assert!(!root.0.join("operator.sock").exists());
        assert!(!root.0.join("governor.sock").exists());
        closed(
            &remaining
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}
