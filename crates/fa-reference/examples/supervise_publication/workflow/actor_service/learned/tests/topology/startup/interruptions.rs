//! Preserve the exact Fence cut on a deadline or a Stop; never archive poisoned custody.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::peer::control::{
    StopClient, StopClientProgress,
};
use std::{os::unix::net::UnixStream, thread};

#[test]
fn late_recovery_startup_deadline_retains_the_acknowledged_pair_without_a_stop() {
    let root = Root::new();
    let (input, before) = first(&root, None);
    let original = input.read();
    let output = Archives::named(&root, "expired-startup");
    let config = configured(&root);
    let (_, loaded) = load_recovery(&root, &config, 2, &input, &output, 2);
    write_next(&root, 2);
    let canonical = config.store.join("delivery.bin");
    let before_image = fs::read(&canonical).unwrap();
    let mut expired = false;
    let mut control = Control::new(&config, loaded.request, None).unwrap();
    let result = custody::start(
        &config,
        &loaded,
        true,
        &mut control,
        &deadline(),
        &mut || {
            if fs::read(&canonical).unwrap() != before_image {
                expired = true;
                ElapsedTick(61_001)
            } else {
                ElapsedTick(1000)
            }
        },
    );
    let error = match result {
        Ok(_) => panic!("the post-Fence deadline must refuse before source binding"),
        Err(error) => error,
    };
    assert!(expired);
    assert!(error.contains("deadline"), "{error}");
    assert!(!error.contains("retention failed"), "{error}");
    let after = observed(&config, &loaded);
    assert_unchanged_effects(&before, &after, 1, 2);
    assert_retained_cut(&output, &original, &after, false);
    assert_eq!(input.read(), original);
}

#[test]
fn failed_native_rebind_cannot_export_an_obsolete_pair_from_a_poisoned_owner() {
    let root = Root::new();
    let (input, before) = first(&root, None);
    let original = input.read();
    let output = Archives::named(&root, "poisoned-startup");
    let config = configured(&root);
    let (_, loaded) = load_recovery(&root, &config, 2, &input, &output, 2);
    write_next(&root, 2);
    let canonical = config.store.join("delivery.bin");
    let before_image = fs::read(&canonical).unwrap();
    let pending = config.store.join("delivery.pending");
    let mut recovered_image = None;
    let mut control = Control::new(&config, loaded.request, None).unwrap();
    let result = custody::start(
        &config,
        &loaded,
        true,
        &mut control,
        &deadline(),
        &mut || {
            let current = fs::read(&canonical).unwrap();
            if recovered_image.is_none() && current != before_image {
                // The Fence is acknowledged. Prevent the next native replacement
                // from staging without changing the retained canonical history.
                recovered_image = Some(current);
                fs::create_dir(&pending).unwrap();
            }
            ElapsedTick(1000)
        },
    );
    let error = match result {
        Ok(_) => panic!("the native source rebind must fail at its staging boundary"),
        Err(error) => error,
    };
    assert!(error.contains("operation: Stage"), "{error}");
    assert!(
        error.contains("recovery history retention failed: Unavailable"),
        "{error}"
    );
    assert!(
        error.contains("recovery topology retention failed: Unavailable"),
        "{error}"
    );
    assert!(pending.is_dir());
    assert_eq!(fs::read(&canonical).unwrap(), recovered_image.unwrap());
    assert!(!output.source.exists());
    assert!(!output.history.exists());
    let after = observed(&config, &loaded);
    assert_unchanged_effects(&before, &after, 1, 2);
    assert_eq!(input.read(), original);
}

/// Confirm every Stop the service offers, until it is answered or cut off.
fn stopper(mut client: StopClient<UnixStream>) -> thread::JoinHandle<StopClient<UnixStream>> {
    thread::spawn(move || {
        let started = Instant::now();
        loop {
            assert!(
                started.elapsed() < Duration::from_secs(25),
                "the Stop was neither answered nor cut off"
            );
            match client.step() {
                Ok(StopClientProgress::NeedsDecision) => client.request_stop().unwrap(),
                Ok(StopClientProgress::Complete) | Err(_) => return client,
                Ok(_) => crate::workflow::pause(1),
            }
        }
    })
}

/// Start the single service for request 2. The caller gives the time and may act first.
fn refused_start(
    root: &Root,
    loaded: Loaded,
    reviewers: &PeerProfile,
    time: impl FnMut() -> ElapsedTick,
) -> String {
    let config = configured(root);
    let actor = peers::actor_profile(root, &config, 2);
    let result = run_with_actor_services(
        config,
        loaded,
        reviewers,
        true,
        None,
        Some(1),
        None,
        Some(&actor),
        None,
        None,
        time,
    );
    result.err().expect("this start must not go live")
}

fn assert_nothing_published(before: &FileDeliverySnapshot, after: &FileDeliverySnapshot) {
    assert_eq!(after.executions, before.executions);
    assert_eq!(after.payload, before.payload);
    assert_eq!(after.target, before.target);
    assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
    assert_eq!(
        after.control.ledger.reserved,
        before.control.ledger.reserved
    );
    assert_eq!(after.control.ledger.stages, before.control.ledger.stages);
}

/// No driver and no source exist in this gap. The recovered owner records the Stop
/// itself, the person gets the receipt, and no later start goes live.
#[test]
fn a_stop_between_the_fence_and_the_source_binding_is_recorded_and_final() {
    stop_in_the_gap(false);
}

/// The start runs out of time in the same moment. Nothing but a Stop can come of it any
/// more, so the Stop is still taken.
#[test]
fn that_stop_is_recorded_although_the_start_has_run_out_of_time() {
    stop_in_the_gap(true);
}

fn stop_in_the_gap(late: bool) {
    let root = Root::new();
    let (input, before) = first(&root, None);
    let original = input.read();
    write_next(&root, 2);
    let reviewers = fixture::peers(&root, &configured(&root));
    let canonical = root.0.join("store/delivery.bin");
    let earlier = fs::read(&canonical).unwrap();
    let stopped_pair = Archives::named(&root, "stopped-startup");
    let (path, loaded) = load_recovery(&root, &configured(&root), 2, &input, &stopped_pair, 2);
    let reader = recipe::load(&path, &configured(&root), false).unwrap();
    let mut stopping = None;
    let error = refused_start(&root, loaded, &reviewers, || {
        // The first clock reading after the Fence belongs to the check directly
        // before the source binding, and that check looks for a Stop next.
        if stopping.is_none() && fs::read(&canonical).unwrap() != earlier {
            stopping = Some(stopper(reviewers.connect_stop_client(2).unwrap()));
        }
        // The next request's time ends 60 seconds after the start at the latest.
        ElapsedTick(if late && stopping.is_some() {
            61_000
        } else {
            1000
        })
    });
    assert!(
        error.starts_with("native Stop acknowledged")
            && error.contains("terminated before live source binding"),
        "{error}"
    );
    assert!(!error.contains("failed"), "{error}");
    let client = stopping
        .expect("the Fence must precede the Stop")
        .join()
        .unwrap();
    assert!(client.receipt().unwrap().drained());
    let stopped = observed(&configured(&root), &reader);
    assert_eq!(stopped.stop.as_ref().unwrap().request().operation, 2);
    assert_nothing_published(&before, &stopped);
    // The kept pair includes the Stop; the new topology was never bound or paid for.
    let saved = stopped_pair.read();
    assert_eq!(saved.history_anchor().revision(), stopped.revision);
    assert!(!saved.available());
    assert_eq!(saved.expected(), original.expected());
    assert_eq!(saved.work(), original.work());
    assert_eq!(saved.last_operation(), original.last_operation());
    assert_eq!(input.read(), original);
    assert_eq!(fs::read_dir(root.0.join("peers")).unwrap().count(), 0);
    if late {
        return;
    }

    // The same start with the pair of the recorded Stop cannot bind any more.
    let refused = Archives::named(&root, "after-the-stop");
    let (_, loaded) = load_recovery(&root, &configured(&root), 2, &stopped_pair, &refused, 2);
    let error = refused_start(&root, loaded, &reviewers, || ElapsedTick(1000));
    assert!(error.contains("WrongState"), "{error}");
    let last = observed(&configured(&root), &reader);
    assert_eq!(last.stop, stopped.stop);
    assert_nothing_published(&before, &last);
    let saved = refused.read();
    assert!(!saved.available());
    assert_eq!(saved.expected(), original.expected());
    assert_eq!(saved.last_operation(), original.last_operation());
    assert_eq!(input.read(), original);
    assert_eq!(fs::read_dir(root.0.join("peers")).unwrap().count(), 0);
}

/// Whoever connects there and hangs up has not asked for a Stop. This start ends all the
/// same, none is recorded, and the next start publishes.
#[test]
fn a_stop_peer_that_hangs_up_in_that_gap_ends_the_start_and_records_nothing() {
    let root = Root::new();
    let (input, before) = first(&root, None);
    let original = input.read();
    write_next(&root, 2);
    let reviewers = fixture::peers(&root, &configured(&root));
    let canonical = root.0.join("store/delivery.bin");
    let earlier = fs::read(&canonical).unwrap();
    let interrupted = Archives::named(&root, "interrupted-startup");
    let (path, loaded) = load_recovery(&root, &configured(&root), 2, &input, &interrupted, 2);
    let reader = recipe::load(&path, &configured(&root), false).unwrap();
    let mut called = false;
    let error = refused_start(&root, loaded, &reviewers, || {
        if !called && fs::read(&canonical).unwrap() != earlier {
            called = true;
            drop(reviewers.connect_stop_client(2).unwrap());
        }
        ElapsedTick(1000)
    });
    assert!(called);
    assert!(
        error.contains("no Stop is confirmed as recorded"),
        "{error}"
    );
    assert!(!error.contains("retention failed"), "{error}");
    let after = observed(&configured(&root), &reader);
    assert_unchanged_effects(&before, &after, 1, 2);
    assert_retained_cut(&interrupted, &original, &after, false);
    assert_eq!(fs::read_dir(root.0.join("peers")).unwrap().count(), 0);

    let output = Archives::named(&root, "next-startup");
    let config = configured(&root);
    let (_, loaded) = load_recovery(&root, &config, 2, &interrupted, &output, 2);
    run_peer(&root, config, loaded, Some(1), None);
    let after = observed(&configured(&root), &reader);
    assert_eq!(
        (after.executions, after.payload.as_slice()),
        (before.executions + 1, b"AA".as_slice())
    );
    assert!(after.stop.is_none());
    assert!(output.read().available());
}

#[test]
fn the_same_start_without_a_stop_binds_the_new_topology_and_publishes() {
    let root = Root::new();
    let (input, before) = first(&root, None);
    let original = input.read();
    write_next(&root, 2);
    let output = Archives::named(&root, "uninterrupted-startup");
    let config = configured(&root);
    let (path, loaded) = load_recovery(&root, &config, 2, &input, &output, 2);
    let reader = recipe::load(&path, &config, false).unwrap();
    run_peer(&root, config, loaded, Some(1), None);
    let after = observed(&configured(&root), &reader);
    assert_eq!(
        (after.executions, after.payload.as_slice()),
        (before.executions + 1, b"AA".as_slice())
    );
    assert!(after.control.ledger.charged > before.control.ledger.charged);
    assert_eq!(after.control.ledger.reserved, 0);
    assert!(after.stop.is_none());
    let saved = output.read();
    assert!(saved.available());
    assert_eq!(
        saved.expected().graph().spec().generation,
        original.expected().graph().spec().generation + 1
    );
    assert_eq!(input.read(), original);
    assert_eq!(fs::read_dir(root.0.join("peers")).unwrap().count(), 0);
}
