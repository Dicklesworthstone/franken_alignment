//! Independent Stop interrupts the explicit Rebound/refresh gap even while the
//! operator holds a partial frame. No fresh source or numerical work follows.
use super::*;

#[test]
fn independent_stop_after_rebind_wins_before_fresh_certification_with_partial_operator_input() {
    let root = Root::new();
    let case = selected(&root);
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
            && observed(&case.config, &case.recipe).control.ledger.epoch
                > prior_epoch.load(Ordering::Acquire)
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
    let state = observed(&case.config, &case.recipe);
    assert!(state.stop.is_some());
    assert_eq!(
        (
            state.executions,
            state.control.ledger.charged,
            state.control.ledger.reserved
        ),
        (0, 0, 0)
    );
    assert!(state.control.ledger.stages.is_empty());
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
}
