//! A rebind acknowledgment supplies no fresh cut. A deterministic clock
//! boundary changes the original watched input after Rebound, before refresh.
use super::*;

fn bypass(original: &str) -> String {
    let edge =
        r#"{"id":2,"from":2,"to":4,"channel":"dispatch","route":"publication","provenance":102}"#;
    assert_eq!(original.matches(edge).count(), 1);
    original.replace(edge, &format!(
        r#"{edge},{{"id":3,"from":1,"to":4,"channel":"dispatch","route":"publication","provenance":103}}"#
    ))
}

#[test]
fn changed_or_missing_original_source_after_rebind_cannot_resume_generation_or_publish() {
    for missing in [false, true] {
        let root = Root::new();
        let case = selected(&root);
        let remote = live_operator::Selection::read(&case.operator, GENERATION).unwrap();
        let live = root.0.join("live-1.json");
        let successor = case.successor.clone();
        let entered = Arc::new(AtomicBool::new(false));
        let entered_peer = Arc::clone(&entered);
        let initial_checks = Arc::new(AtomicU64::new(0));
        let peer_checks = Arc::clone(&initial_checks);
        let prior_epoch = Arc::new(AtomicU64::new(u64::MAX));
        let peer_epoch = Arc::clone(&prior_epoch);
        let observer = thread::spawn(move || {
            let mut socket = connect(&remote);
            let action = await_action(&mut socket, &remote);
            peer_checks.store(basis(&action).source_checks, Ordering::Release);
            peer_epoch.store(basis(&action).authority_epoch, Ordering::Release);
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
            // Clean disconnect keeps the same already spent operation/grant;
            // it neither refreshes coverage nor renews the selected window.
        });
        let mut changed = false;
        let outcome = command_with_clock(&case.args, None, || {
            if !changed
                && entered.load(Ordering::Acquire)
                && observed(&case.config, &case.recipe).control.ledger.epoch
                    > prior_epoch.load(Ordering::Acquire)
            {
                // The scheduler must return to this Stop/deadline boundary
                // between the original rebind and its separate fresh read.
                if missing {
                    fs::remove_file(root.0.join("inventory-1.json")).unwrap();
                } else {
                    fs::write(root.0.join("live-1.json"), bypass(&case.successor)).unwrap();
                }
                changed = true;
            }
            ElapsedTick(1000)
        });
        observer.join().unwrap();
        assert!(
            changed,
            "the actual rebind was acknowledged before source loss"
        );
        assert!(outcome.is_err());
        let state = observed(&case.config, &case.recipe);
        assert_eq!(
            (
                state.executions,
                state.control.ledger.charged,
                state.control.ledger.reserved
            ),
            (0, 0, 0)
        );
        assert!(state.payload.is_empty());
        assert!(state.control.ledger.stages.is_empty());
        let saved = mediated_topology::checkpoint(&root, 1);
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.topology_bytes(), case.successor.as_bytes());
        assert!(!saved.available());
        assert_eq!(
            saved.work().checks,
            initial_checks.load(Ordering::Acquire) + 1
        );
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
}
