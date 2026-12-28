//! Actual recovered command, independent governor, explicit Tower transition,
//! fresh native review and separate human approve/reject through Message/Finish.
use super::*;

#[test]
fn independent_recovered_topology_governor() {
    let Some(root) = std::env::var_os(CHILD_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    wait(&root.join("defer-ready"));
    let selected = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let scope = live_governor::protocol::scope_json(selected.scope);
    let mut socket = crate::test_directory::connect(&selected.socket);
    selected.supervisor.verify(&socket).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    let request = format!(
        r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"1"}}"#
    );
    socket
        .write_all(&u32::try_from(request.len()).unwrap().to_be_bytes())
        .unwrap();
    socket.write_all(request.as_bytes()).unwrap();
    socket.flush().unwrap();
    write_complete(
        &root.join("governor-queued"),
        b"fresh recovered governor frame queued",
    );
    wait(&root.join("check-deferred"));
    socket.set_nonblocking(true).unwrap();
    let mut byte = [0; 1];
    assert!(matches!(socket.read(&mut byte), Err(error)
        if error.kind() == std::io::ErrorKind::WouldBlock));
    write_complete(
        &root.join("governor-deferred"),
        b"no callback inside original quiet window",
    );
    socket.set_nonblocking(false).unwrap();
    let mut header = [0; 4];
    socket.read_exact(&mut header).unwrap();
    let length = usize::try_from(u32::from_be_bytes(header)).unwrap();
    assert!(length > 0 && length <= live_governor::protocol::MAX_RESPONSE_BYTES);
    let mut bytes = vec![0; length];
    socket.read_exact(&mut bytes).unwrap();
    let response = json(&bytes);
    let resumed = known(&response, "inspect");
    assert_eq!(field(resumed, "authority_epoch").as_str(), Some("4"));
    assert_eq!(field(resumed, "policy_generation").as_str(), Some("1"));
    assert_eq!(
        at(resumed, &["numerical_replay", "remaining_events"]).as_str(),
        Some("8192")
    );
    drop(socket);
    write_complete(
        &root.join("governor-resumed"),
        b"same recovered governor resumed",
    );
}

#[test]
fn recovered_topology_succession_retains_spent_work_and_independent_human_authority() {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Root::new();
        let case = prepared(&root);
        let input_source = fs::read(root.0.join("source-1.bin")).unwrap();
        let input_history = fs::read(root.0.join("history-1.bin")).unwrap();
        let mut peers = Peers::new(&root, &case.config, &case.entries);
        let mut child = GovernorChild(
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", CHILD_TEST, "--nocapture"])
                .env(CHILD_ROOT, &root.0)
                .spawn()
                .unwrap(),
        );
        assert_ne!(child.0.id(), std::process::id());
        let operator_path = settings(&root, &case.entries[1].actor, child.0.id(), 2);
        let selected =
            learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
        let args = args(&root, &case, None);
        let reader = Reader::new(&root, &case.paths[0]);
        let rebound = Arc::new(AtomicBool::new(false));
        let human_ready = Arc::new(AtomicBool::new(false));
        let (release_actor, release_human) = (Arc::clone(&rebound), Arc::clone(&human_ready));
        let directory = root.0.clone();
        let source_recipe = case.paths[0].clone();
        let second_human = peers.reviewer.socket(2);
        let scope = case.entries[1].actor.scope;
        let replacement = case.successor.clone();
        let old_checks = case.previous.work().checks;
        let observer = thread::spawn(move || {
            let source_config =
                Config::read_learned_generation(&directory.join("command-host.json")).unwrap();
            let source_loaded = recipe::load(&source_recipe, &source_config, false).unwrap();
            let source_reader = Reader {
                config: source_config,
                loaded: source_loaded,
            };
            let mut socket = connect_operator(&selected);
            let (action, before) = await_window(&mut socket, scope);
            assert_eq!(
                (before.graph_generation, before.inventory_generation),
                (2, 2)
            );
            assert_eq!(before.authority_epoch, 3);
            assert_eq!(before.source_checks, old_checks + 1);
            assert_eq!(
                before.source_read_bytes,
                before.source_checks * TOPOLOGY_REFRESH_READ_BYTES
            );
            check_deferred_governor(&directory, &mut socket, scope);
            write_complete(&directory.join("live-2.json"), replacement);
            fs::remove_file(directory.join("selected-topology-3.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-3.json")).unwrap();
            let completed = rebind_recovered(&mut socket, &action, before);
            wait(&directory.join("governor-resumed"));
            let old = source_reader.snapshot();
            assert_eq!(
                (old.executions, old.payload.as_slice()),
                (1, b"A".as_slice())
            );
            assert_eq!(old.control.ledger.epoch, 4);
            release_actor.store(true, Ordering::Release);
            wait(&second_human);
            assert_eq!(
                source_reader.snapshot().executions,
                1,
                "recovered governance and topology never replace fresh human approval"
            );
            let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
            assert_eq!(operator_exchange(&mut socket, &action), completed);
            assert_eq!(
                fs::read(directory.join("store/delivery.bin")).unwrap(),
                canonical,
                "a retained historical control receipt cannot repeat the original source work"
            );
            release_human.store(true, Ordering::Release);
        });
        let outcome = resident::command_with_clock(&args, None, || {
            let released = rebound.load(Ordering::Acquire);
            peers.poll(
                [
                    None,
                    released.then_some(Actor::Observe),
                    released.then_some(Actor::Observe),
                ],
                [
                    None,
                    human_ready.load(Ordering::Acquire).then_some(decision),
                    released.then_some(ReviewDecision::Approve),
                ],
            );
            ElapsedTick(1000)
        });
        eprintln!("the service ended with {outcome:?}");
        observer.join().unwrap();
        child.finish();
        let (responses, packets) = peers.join();
        assert!(responses[0].is_none() && packets[0].is_none());
        let second = packets[1].as_ref().unwrap();
        assert_ne!(case.first.binding().session, second.binding().session);
        assert_eq!(second.action().spec().policy_epoch, 4);
        assert_eq!(second.policy_generation(), 1);
        assert_eq!(second.views().len(), 2);
        let state = reader.snapshot();
        if decision == ReviewDecision::Approve {
            assert!(outcome.is_ok(), "{outcome:?}");
            assert!(
                responses[1..]
                    .iter()
                    .all(|response| confirmed(response.as_ref().unwrap()))
            );
            let finish = packets[2].as_ref().unwrap();
            assert_ne!(finish.binding().session, second.binding().session);
            assert_eq!(finish.action().spec().policy_epoch, 4);
            assert_eq!(finish.policy_generation(), 1);
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (3, b"AA".as_slice())
            );
            assert_eq!(
                state.control.ledger.charged,
                case.first.action().spec().units
                    + second.action().spec().units
                    + finish.action().spec().units
            );
        } else {
            assert!(outcome.is_err());
            assert!(!confirmed(responses[1].as_ref().unwrap()));
            assert!(responses[2].is_none() && packets[2].is_none());
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (1, b"A".as_slice())
            );
            assert_eq!(
                state.control.ledger.charged,
                case.first.action().spec().units
            );
        }
        assert_eq!(state.control.ledger.epoch, 4);
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            case.config.profile.delivery.total
        );
        let saved = checkpoint(&root.0.join("source-2.bin"));
        assert_eq!(saved.expected().graph().spec().generation, 3);
        assert_eq!(
            saved.expected().source_limits(),
            case.previous.expected().source_limits()
        );
        assert_eq!(saved.topology_bytes(), case.successor.as_bytes());
        assert!(saved.available());
        assert!(saved.work().checks >= case.previous.work().checks + 2);
        assert!(saved.work().checks <= 32);
        assert_eq!(
            saved.work().reserved_read_bytes,
            saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert_eq!(
            saved.history_anchor(),
            &anchors::load(&root.0.join("final.anchor")).unwrap()
        );
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert_eq!(saved.minimum().authority_epoch, state.control.ledger.epoch);
        assert_eq!(fs::read(root.0.join("source-1.bin")).unwrap(), input_source);
        assert_eq!(
            fs::read(root.0.join("history-1.bin")).unwrap(),
            input_history
        );
        let (host, _) = inspect_retained(
            &root,
            &case.paths[0],
            case.config.profile.delivery.policy.clone(),
            2,
        );
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
        let stream = host.stream_snapshot().unwrap();
        assert_eq!(
            stream.confirmed.messages().count(),
            if decision == ReviewDecision::Approve {
                2
            } else {
                1
            }
        );
        assert_eq!(
            stream.confirmed.finished(),
            decision == ReviewDecision::Approve
        );
        quiescent(&root);
    }
}
