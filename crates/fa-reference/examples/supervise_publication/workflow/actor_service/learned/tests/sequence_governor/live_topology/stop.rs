//! Stop stays live between original revocation and fresh source verification
//! even with a queued governor and an incomplete operator frame.
use super::*;

#[test]
fn stop_after_governed_rebind_preserves_revocation_without_servicing_queued_governance() {
    let root = Root::new();
    let (config, paths, entries, successor) = topology_selected(&root);
    write_complete(&root.0.join("stop-only"), b"independent Stop case");
    let mut child = topology_child(&root);
    let (_, operator_path, _) = topology_settings(&root, &entries[0].actor, child.0.id());
    let selected = learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let args = topology_inputs(&root, &config, &paths, &entries, None);
    let stopping = fixture::peers(&root, &config);
    let reader = Reader::new(&root, &paths[0]);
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
    let directory = root.0.clone();
    let replacement = successor.clone();
    let scope = entries[0].actor.scope;
    let observer = thread::spawn(move || {
        let mut socket = connect_operator(&selected);
        let (action, before) = await_window(&mut socket, scope);
        check_deferred_governor(&directory, &mut socket, scope);
        epoch_peer.store(before.authority_epoch, Ordering::Release);
        checks_peer.store(before.source_checks, Ordering::Release);
        write_complete(&directory.join("live-1.json"), replacement);
        fs::remove_file(directory.join("selected-topology-2.json")).unwrap();
        fs::remove_file(directory.join("selected-inventory-2.json")).unwrap();
        entered_peer.store(true, Ordering::Release);
        socket.write_all(action.as_bytes()).unwrap();
        socket.write_all(b"\n").unwrap();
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
    let directory = root.0.clone();
    let outcome = resident::command_with_clock(&args, None, || {
        if stop.is_none()
            && entered.load(Ordering::Acquire)
            && reader.snapshot().control.ledger.epoch > prior_epoch.load(Ordering::Acquire)
        {
            // Connect before returning to the next independent Stop checkpoint.
            // The original authenticated session prevents the certification turn.
            let mut client = stopping.connect_stop_client(1).unwrap();
            rebound.store(true, Ordering::Release);
            let partial = Arc::clone(&partial);
            let stopped = Arc::clone(&stopped);
            let directory = directory.clone();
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
                            write_complete(
                                &directory.join("stop-complete"),
                                b"independent Stop acknowledged",
                            );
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
    stop.expect("the original rebind yielded before certification")
        .join()
        .unwrap();
    eprintln!("the service ended with {outcome:?}");
    observer.join().unwrap();
    child.finish();
    assert!(outcome.is_err(), "Stop cannot report a confirmed Message");
    let state = reader.snapshot();
    assert!(state.stop.is_some());
    assert!(state.control.ledger.epoch > prior_epoch.load(Ordering::Acquire));
    assert_eq!(
        (
            state.executions,
            state.control.ledger.charged,
            state.control.ledger.reserved
        ),
        (0, 0, 0)
    );
    assert!(state.control.ledger.stages.is_empty());
    let saved = mediated_fixture::checkpoint(&root, 1);
    assert_eq!(saved.expected().graph().spec().generation, 2);
    assert_eq!(saved.topology_bytes(), successor.as_bytes());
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
        &anchors::load(&root.0.join("final.anchor")).unwrap()
    );
    assert!(!root.0.join("approved").exists());
    assert!(!root.0.join("governor-resumed").exists());
    quiescent(&root);
}
