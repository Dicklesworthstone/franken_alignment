use super::super::super::recovery_tests::stopping_at;
use super::*;

#[test]
fn independent_topology_creation_rebinds_before_exact_precheck_and_preserves_human_and_source_keys()
{
    for (rebound, cause) in [
        (false, "approve"),
        (true, "approve"),
        (true, "reject"),
        (true, "source"),
        (true, "stale_precheck"),
    ] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let epoch = u64::from(rebound);
        config.programs = fixture::native_programs_at_epoch(&root, epoch);
        exact::select(
            &root,
            &mut entries,
            if cause == "stale_precheck" { 0 } else { epoch },
        );
        let reader = Reader::new(&config, &entries[0]);
        let store = config.store.clone();
        let host_profile = config.profile.clone();
        let (_custody, settings) =
            select_control(&root, &config, &entries[0].actor, Mode::Create, 0);
        let args = command_arguments(&root, &config, &entries, Mode::Create, epoch);
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let actor = profiles[0].clone();
        let mut output = exact::CheckedOutput::new(
            &entries,
            &reader,
            &peers,
            if cause == "stale_precheck" { 0 } else { epoch },
        );
        let (offered, offers) = mpsc::channel();
        let (release, decisions) = mpsc::channel();
        let count = if cause == "approve" { 3 } else { 1 };
        let human = (cause != "stale_precheck").then(|| {
            tower::held_reviews(
                peers.clone(),
                REQUESTS[..count].to_vec(),
                offered,
                decisions,
            )
        });
        let directory = root.0.clone();
        let controller = thread::spawn(move || {
            // Load read-only replay inputs on this peer; the numerical owner's
            // Rc-backed recipe is never transferred to another thread.
            let loaded = recipe::load(
                &directory.join("recipe.json"),
                host_profile.delivery.scope.tenant,
                host_profile.delivery.limits.bytes,
            )
            .unwrap();
            let observed = Reader {
                store,
                profile: host_profile,
                decoder: loaded.decoder,
                tokenizer: loaded.tokenizer,
                stream: loaded.stream,
            };
            let action = if rebound {
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                }
            } else {
                FileTopologyAction::Refresh
            };
            let (mut socket, command, before) = await_window(&settings, &actor, action);
            assert_eq!(
                (
                    before.graph_generation,
                    before.inventory_generation,
                    before.authority_epoch
                ),
                (1, 1, 0)
            );
            observed.no_generation(7);
            assert_eq!(observed.publication().executions, 0);
            if rebound {
                fs::write(directory.join("graph-1.json"), graph(2)).unwrap();
            }
            remove_successors(&directory);
            let completed = complete_control(&mut socket, &settings, &command, before, rebound);
            if cause == "stale_precheck" {
                return before;
            }
            for (index, expected) in REQUESTS[..count].iter().enumerate() {
                let (request, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
                assert_eq!(request, *expected);
                assert_eq!(packet.action().spec().policy_epoch, epoch);
                assert_eq!(
                    packet.policy_generation(),
                    1,
                    "source control silently changed policy"
                );
                assert_eq!(
                    observed.publication().executions,
                    index as u64,
                    "a source receipt or exact precheck supplied a human effect key"
                );
                if index == 0 && cause == "source" {
                    fs::remove_file(directory.join("graph-1.json")).unwrap();
                }
                let canonical = fs::read(observed.store.join("delivery.bin")).unwrap();
                assert_eq!(
                    tower::exchange(&mut socket, &command, settings.response_bytes),
                    completed
                );
                drop(socket);
                socket = tower::connect(&settings);
                assert_eq!(
                    tower::exchange(&mut socket, &command, settings.response_bytes),
                    completed
                );
                assert_eq!(
                    fs::read(observed.store.join("delivery.bin")).unwrap(),
                    canonical,
                    "retry/reconnect repeated original source work or restored coverage"
                );
                let mut another = tower::request(&actor, "spent-topology-opportunity", Verb::Next);
                another.arguments = ReadArguments::TopologyNext {
                    operation: OPERATION + 1,
                    action: FileTopologyAction::Refresh,
                };
                let refused = tower::exchange(&mut socket, &another, settings.response_bytes);
                let plan = value(&refused, "topology-next");
                assert_eq!(plan.get("can_apply").unwrap().as_bool(), Some(false));
                assert_eq!(plan.get("action"), Some(&Json::Null));
                release
                    .send(Some(if cause == "reject" {
                        ReviewDecision::Reject
                    } else {
                        ReviewDecision::Approve
                    }))
                    .unwrap();
            }
            before
        });
        let result = profile::command_with_clock(&args, None, || ElapsedTick(1000), &mut output);
        let before = controller.join().unwrap();
        let packets = human.map(|human| human.join().unwrap()).unwrap_or_default();
        let replies = output.join();
        let state = reader.publication();
        let saved = checkpoint(&root, 1);
        assert_eq!(
            saved.expected().graph().spec().generation,
            1 + u64::from(rebound)
        );
        assert_eq!(
            saved.topology_bytes(),
            graph(1 + u64::from(rebound)).as_bytes()
        );
        let added_checks = match cause {
            "approve" => 6,
            "source" => 2,
            _ => 1,
        };
        assert_eq!(saved.work().checks, before.source_checks + added_checks);
        assert!(saved.work().checks <= 32);
        assert_eq!(
            saved.last_operation(),
            saved.work().checks + u64::from(rebound)
        );
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            4096
        );
        if cause == "approve" {
            result.unwrap();
            assert_eq!(replies.len(), 3);
            assert!(replies.iter().all(executed));
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (3, b"AA".as_slice())
            );
            assert_eq!(state.control.ledger.epoch, epoch);
            assert!(reader.stream().confirmed.finished());
            assert!(saved.available());
            assert_eq!(reader.progress(8).numerical.numerical.position, 8);
            assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
            let mut sessions = BTreeSet::new();
            let charged = packets
                .iter()
                .map(|packet| {
                    assert!(sessions.insert(packet.binding().session));
                    packet.action().spec().units
                })
                .sum::<u64>();
            assert_eq!(state.control.ledger.charged, charged);
        } else {
            assert!(result.is_err(), "{cause}: {result:?}");
            assert_eq!((state.executions, state.control.ledger.charged), (0, 0));
            assert!(state.payload.is_empty());
            if cause == "stale_precheck" {
                assert!(result.unwrap_err().contains("epoch"));
                assert!(replies.is_empty() && packets.is_empty());
                reader.no_generation(7);
            } else {
                assert_eq!(replies.len(), 1);
                assert!(!executed(&replies[0]));
                assert_eq!(packets.len(), 1);
            }
            reader.no_generation(8);
        }
        reader.no_generation(9);
        assert!(!root.0.join("selected-graph.json").exists());
        assert!(!root.0.join("governor.json").exists());
        assert!(!root.0.join("governor.sock").exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(&profiles, &peers);
    }
}

#[test]
fn independent_topology_stop_or_source_loss_between_rebind_and_certification_prevents_sampling() {
    for independent_stop in [true, false] {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let (custody, settings) =
            select_control(&root, &config, &entries[0].actor, Mode::Create, 0);
        let reader = Reader::new(&config, &entries[0]);
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let actor = profiles[0].clone();
        let queued = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let checks = Arc::new(AtomicU64::new(0));
        let (sent, done, observed_checks) = (
            Arc::clone(&queued),
            Arc::clone(&finished),
            Arc::clone(&checks),
        );
        let directory = root.0.clone();
        let controller = thread::spawn(move || {
            let (mut socket, command, before) = await_window(
                &settings,
                &actor,
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                },
            );
            observed_checks.store(before.source_checks, Ordering::Release);
            fs::write(directory.join("graph-1.json"), graph(2)).unwrap();
            remove_successors(&directory);
            sent.store(true, Ordering::Release);
            socket
                .write_all(encode_request(&command).unwrap().as_bytes())
                .unwrap();
            socket.write_all(b"\n").unwrap();
            socket.flush().unwrap();
            wait_flag(&done);
        });
        let mut interrupted = false;
        let mut stop = None;
        let mut output = Vec::new();
        let result = mediated::run(
            config,
            entries,
            &peers,
            None,
            Mode::Create,
            &custody,
            || {
                if !interrupted
                    && queued.load(Ordering::Acquire)
                    && reader.publication().control.ledger.epoch > 0
                {
                    reader.no_generation(7);
                    if independent_stop {
                        stop = Some(stopping_at(&peers, REQUESTS[0]));
                    } else {
                        fs::remove_file(root.0.join("graph-1.json")).unwrap();
                    }
                    interrupted = true;
                }
                ElapsedTick(1000)
            },
            &mut output,
        );
        finished.store(true, Ordering::Release);
        controller.join().unwrap();
        assert!(
            interrupted,
            "rebind failed to yield to independent Stop before source verification"
        );
        assert!(result.is_err(), "{result:?}");
        assert!(output.is_empty());
        if independent_stop {
            let receipt = stop.unwrap().join().unwrap();
            assert!(receipt.acknowledged() && receipt.drained());
            assert_eq!(receipt.binding.operation, REQUESTS[0]);
        }
        let state = reader.publication();
        assert!(state.stop.is_some());
        assert_eq!(
            (
                state.executions,
                state.control.ledger.charged,
                state.control.ledger.reserved
            ),
            (0, 0, 0)
        );
        for generation in [7, 8, 9] {
            reader.no_generation(generation);
        }
        let saved = checkpoint(&root, 1);
        // A Stop ends the work and leaves the source readable. Only the removed
        // graph makes it unavailable.
        assert_eq!(saved.available(), independent_stop);
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.topology_bytes(), graph(2).as_bytes());
        assert_eq!(
            saved.work().checks,
            checks.load(Ordering::Acquire) + u64::from(!independent_stop)
        );
        assert_eq!(saved.last_operation(), saved.work().checks + 1);
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert!(!root.0.join("governor.json").exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(&profiles, &peers);
    }
}
