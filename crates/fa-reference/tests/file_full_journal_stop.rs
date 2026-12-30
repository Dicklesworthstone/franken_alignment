//! A journal without ordinary space left must never stand between a live
//! supervisor and its own Stop. The refused observation stays refused, nothing
//! older takes its place, and the only thing the closed owner may still record
//! is the Stop and the sweep after it.
#![cfg(unix)]
#[path = "support/file_publication_capture.rs"]
mod fixture;
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanReviewer, FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::delivery::persistent::{
    JournalCapacity, JournalError, JournalLimits, RecoveryReserve,
};
use fa_reference::action::consequence::delivery::{EndpointOutcome, StopRequest};
use fa_reference::action::{ActionState, ElapsedTick};
use fixture::*;

const RESERVE: RecoveryReserve = RecoveryReserve::terminal();

fn limited(limits: JournalLimits) -> FileOversightProfile {
    let mut selected = profile();
    selected.delivery.limits = limits;
    selected
}
fn reserved_host(root: &Directory, limits: JournalLimits) -> (FileOversight, FileHumanReviewer) {
    let (mut host, reviewer) = FileOversight::create_with_publication_validation(
        root.store(),
        limited(limits),
        fixture::limits(),
    )
    .unwrap();
    host.enable_recovery_reserve(host.revision(), RESERVE)
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    (host, reviewer)
}
fn stop_request(host: &FileOversight, operation: u64) -> StopRequest {
    let control = host.inspect().control;
    StopRequest {
        operation,
        expected_control_sequence: control.sequence,
        expected_authority_epoch: control.ledger.epoch,
    }
}
fn fullness(host: &FileOversight) -> String {
    let source = host
        .file_source_status()
        .map(|source| (source.capture.retained_events, source.policy.limits.events));
    match host.journal_capacity() {
        Ok(space) => format!(
            "journal {:?} of {:?}, ordinary space left {:?}; source observations, used and allowed: {source:?}; stop {:?}",
            space.used(),
            space.limits(),
            space.ordinary_remaining(),
            host.inspect().stop
        ),
        Err(error) => format!("journal size not known: {error:?}"),
    }
}
/// The space one attempt with both keys needs, and one more unchanged capture.
fn measured() -> (JournalCapacity, JournalCapacity) {
    let root = Directory::new();
    let (mut host, reviewer) = reserved_host(&root, JournalLimits::default());
    let _keys = source_keys(&mut host, &reviewer, &root, 1);
    let ready = host.journal_capacity().unwrap();
    refresh(&mut host, &root, 1);
    (ready, host.journal_capacity().unwrap())
}
/// Every ordinary door of a closed owner: reads, time, new evidence, the effect.
fn assert_only_the_stop_is_open(host: &mut FileOversight, root: &Directory, keys: &Keys) {
    let before = host.inspect();
    let revision = host.revision();
    assert!(host.storage_failure().is_some());
    assert!(!host.clock_ready());
    assert_eq!(
        host.publication_source(1).err(),
        Some(JournalError::Unavailable)
    );
    assert_eq!(
        host.observe_time(revision, ElapsedTick(2)),
        Err(JournalError::Unavailable)
    );
    assert!(matches!(
        host.refresh_publication_from_file(revision, 1, &source(root)),
        Err(JournalError::Unavailable)
    ));
    assert_eq!(
        host.dispatch(
            revision,
            &keys.automatic,
            &keys.human,
            &keys.action,
            &keys.inputs,
            snapshot()
        ),
        Err(JournalError::Unavailable)
    );
    assert_eq!(host.fence(revision), Err(JournalError::Unavailable));
    assert_eq!(host.inspect(), before);
}

#[test]
fn a_capture_refused_by_a_full_journal_leaves_the_live_owner_its_stop() {
    let ready = measured().0.used().events;
    // A capture first withdraws the old inputs, then records the new ones: two
    // events. With one free event only the withdrawal fits, with none neither.
    for (free, atomic) in [(0, false), (1, false), (1, true), (2, false)] {
        let root = Directory::new();
        let limits = JournalLimits {
            events: ready + free + RESERVE.events,
            ..JournalLimits::default()
        };
        let (mut host, reviewer) = reserved_host(&root, limits);
        let keys = source_keys(&mut host, &reviewer, &root, 1);
        let before = host.inspect();
        assert_eq!(
            host.journal_capacity().unwrap().ordinary_remaining().events,
            free
        );
        assert_eq!(before.control.ledger.reserved, 16);
        let result = host.refresh_publication_from_file(host.revision(), 1, &source(&root));
        if free == 2 {
            assert!(matches!(result, Ok(Ok(_))), "{}", fullness(&host));
            assert!(host.storage_failure().is_none());
            assert!(host.publication_source(1).unwrap().unwrap().fresh);
        } else {
            assert!(
                matches!(result, Err(JournalError::Contract(Error::Limit))),
                "{}",
                fullness(&host)
            );
            assert_only_the_stop_is_open(&mut host, &root, &keys);
        }
        let refused = host.inspect();
        assert_eq!(refused.revision, before.revision + free as u64);
        assert_eq!(refused.control.ledger, before.control.ledger);
        assert_eq!(refused.executions, 0);
        assert_eq!(refused.payload, before.payload);

        // A Stop for another epoch is refused and opens nothing.
        let mut wrong = stop_request(&host, 900);
        wrong.expected_authority_epoch += 1;
        assert!(host.request_stop(host.revision(), wrong).is_err());
        assert_eq!(host.inspect(), refused);
        assert_eq!(host.storage_failure().is_some(), free != 2);

        let request = stop_request(&host, 901);
        let progress = if atomic {
            host.stop_and_drain(host.revision(), request, ElapsedTick(2))
                .unwrap()
                .progress
        } else {
            let receipt = host.request_stop(host.revision(), request).unwrap();
            assert_eq!(receipt.request(), request);
            host.progress_stop(host.revision(), ElapsedTick(2))
                .unwrap()
                .progress
        };
        assert!(progress.drained(), "{progress:?}; {}", fullness(&host));
        assert!(host.storage_failure().is_none());
        let stopped = host.inspect();
        assert_eq!(stopped.revision, refused.revision + 2);
        assert_eq!(stopped.stop.as_ref().unwrap().request(), request);
        assert_eq!(stopped.executions, 0);
        assert_eq!(stopped.control.ledger.stages[&1], ActionState::Cancelled);
        assert_eq!(stopped.control.ledger.available, 100);
        // Both keys still exist in memory. Neither can publish after the Stop.
        assert!(
            host.dispatch(
                host.revision(),
                &keys.automatic,
                &keys.human,
                &keys.action,
                &keys.inputs,
                snapshot()
            )
            .is_err()
        );
        assert_eq!(host.inspect(), stopped);
        assert_eq!(
            FileOversight::read_publication(root.store(), &limited(limits)).unwrap(),
            stopped
        );
        drop(host);
        let (reopened, _) = FileOversight::open(root.store(), limited(limits)).unwrap();
        assert_eq!(
            reopened.inspect().stop.unwrap().request(),
            request,
            "the reopened store must show the Stop"
        );
        assert_eq!(reopened.inspect().executions, 0);
    }
}

#[test]
fn a_capture_too_large_for_the_journal_shuts_out_the_smaller_older_one() {
    let after_small = measured().1.used().bytes;
    for large in [false, true] {
        let root = Directory::new();
        let limits = JournalLimits {
            bytes: after_small + RESERVE.bytes + 1024,
            ..JournalLimits::default()
        };
        let (mut host, reviewer) = reserved_host(&root, limits);
        let keys = source_keys(&mut host, &reviewer, &root, 1);
        let small = packet(1, &keys.action, &keys.inputs, 1, &[0, 2, 4]);
        if large {
            let entries = [0, 2, 4].into_iter().chain(100..340).collect::<Vec<_>>();
            replace_source(&root, &packet(1, &keys.action, &keys.inputs, 2, &entries));
        }
        let result = host.refresh_publication_from_file(host.revision(), 1, &source(&root));
        if !large {
            assert!(matches!(result, Ok(Ok(_))), "{}", fullness(&host));
            continue;
        }
        assert!(
            matches!(result, Err(JournalError::Contract(Error::Limit))),
            "{}",
            fullness(&host)
        );
        // The older observation would still fit. It must not replace the newer
        // one that the owner has already read and could not keep.
        let left = host.journal_capacity().unwrap().ordinary_remaining();
        assert!(left.events > 2 && left.bytes > small.to_bytes().unwrap().len());
        replace_source(&root, &small);
        assert_only_the_stop_is_open(&mut host, &root, &keys);
        let request = stop_request(&host, 902);
        host.request_stop(host.revision(), request).unwrap();
        assert!(
            host.progress_stop(host.revision(), ElapsedTick(2))
                .unwrap()
                .progress
                .drained()
        );
        let stopped = host.inspect();
        assert_eq!(stopped.executions, 0);
        assert!(
            host.dispatch(
                host.revision(),
                &keys.automatic,
                &keys.human,
                &keys.action,
                &keys.inputs,
                snapshot()
            )
            .is_err()
        );
        assert_eq!(
            FileOversight::read_publication(root.store(), &limited(limits)).unwrap(),
            stopped
        );
    }
}

/// The gap between sending an effect and its execution. The newest evidence is
/// known to be lost, the owner closes, and its recorded Stop opens it again for
/// settlement. The effect already on its way must not run then on old evidence.
#[test]
fn an_effect_already_sent_cannot_run_after_the_stop_of_a_closed_owner() {
    let mut room = None;
    for lost in [false, true] {
        let root = Directory::new();
        let limits = JournalLimits {
            bytes: room.map_or(JournalLimits::default().bytes, |bytes: usize| {
                bytes + RESERVE.bytes + 256
            }),
            ..JournalLimits::default()
        };
        let (mut host, reviewer) = reserved_host(&root, limits);
        let keys = source_keys(&mut host, &reviewer, &root, 1);
        // Sending and publishing each use up one fresh read of the source.
        refresh(&mut host, &root, 1);
        host.dispatch(
            host.revision(),
            &keys.automatic,
            &keys.human,
            &keys.action,
            &keys.inputs,
            snapshot(),
        )
        .unwrap();
        assert_eq!(host.inspect().control.ledger.charged, 16);
        let publish = |host: &mut FileOversight, tick| {
            let revision = host.revision();
            host.publish_checked(
                revision,
                1,
                Some(&keys.inputs),
                snapshot(),
                ElapsedTick(tick),
            )
        };
        if !lost {
            // The same effect, with nothing lost, runs exactly once.
            refresh(&mut host, &root, 1);
            assert!(matches!(
                publish(&mut host, 1).unwrap().outcome,
                EndpointOutcome::Executed { .. }
            ));
            assert_eq!(host.inspect().executions, 1);
            room = Some(host.journal_capacity().unwrap().used().bytes);
            continue;
        }
        let entries = [0, 2, 4].into_iter().chain(10..250).collect::<Vec<_>>();
        replace_source(&root, &packet(1, &keys.action, &keys.inputs, 2, &entries));
        let result = host.refresh_publication_from_file(host.revision(), 1, &source(&root));
        assert!(
            matches!(result, Err(JournalError::Contract(Error::Limit))),
            "{}",
            fullness(&host)
        );
        assert_eq!(publish(&mut host, 1), Err(JournalError::Unavailable));

        let request = stop_request(&host, 903);
        host.request_stop(host.revision(), request).unwrap();
        // The journal has room for this publication. The Stop withdrew it.
        assert!(host.storage_failure().is_none());
        assert_eq!(
            publish(&mut host, 2),
            Err(JournalError::Contract(Error::Missing)),
            "{}",
            fullness(&host)
        );
        let waiting = host.inspect();
        assert_eq!(waiting.executions, 0);
        // Stopping alone proves nothing about the effect, so it stays charged.
        assert_eq!(waiting.control.ledger.stages[&1], ActionState::Unknown);
        assert_eq!(waiting.control.ledger.charged, 16);
        let progress = host
            .progress_stop(host.revision(), ElapsedTick(2))
            .unwrap()
            .progress;
        assert!(progress.drained(), "{progress:?}");
        let settled = host.inspect();
        assert_eq!(settled.executions, 0);
        assert_eq!(
            settled.control.ledger.stages[&1],
            ActionState::ConfirmedNotExecuted
        );
        assert_eq!(settled.control.ledger.charged, 0);
        // Asking again reports the settled outcome and still runs nothing.
        let repeated = publish(&mut host, 2);
        assert!(
            !matches!(&repeated, Ok(done) if matches!(done.outcome, EndpointOutcome::Executed { .. })),
            "{repeated:?}"
        );
        assert_eq!(host.inspect().executions, 0);
        assert_eq!(
            FileOversight::read_publication(root.store(), &limited(limits))
                .unwrap()
                .executions,
            0
        );
    }
}
