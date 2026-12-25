//! Receipt-only recovery of real generated and independently approved effects.
//! Synthetic model bytes test orchestration, not calibration or deployment.
use super::*;
use crate::workflow::actor_service::native::reconciliation as command;
use fa_reference::{
    action::{
        ActionState,
        consequence::delivery::persistent::{
            observed::{
                decoder::text::progress::FileTextProgressSnapshot, stream::FileStreamSnapshot,
            },
            requests::FileRequestDisposition,
        },
    },
    strict_json::{self, Json, Limits},
};
use std::cell::Cell;

#[path = "reconciliation/failures.rs"]
mod failures;
#[path = "reconciliation/fixture.rs"]
mod fixture;
#[path = "reconciliation/publication.rs"]
mod publication;
use fixture::*;

#[test]
fn native_receipt_recovery_confirms_original_message_and_finish_without_live_sources_or_new_work() {
    for accounted in [false, true] {
        for finish in [false, true] {
            for published in [false, true] {
                let root = Root::new();
                let case = retained(&root, accounted, finish, published, accounted || finish);
                let original = progress(&case);
                let original_stream = stream(&case);
                let saved = checkpoint(&root, 1);
                let inputs = ["history-1.bin", "source-1.bin"]
                    .map(|name| fs::read(root.0.join(name)).unwrap());
                assert!(saved.available());
                assert!(saved.work().checks > 0);
                assert_eq!(
                    saved.history_anchor().revision(),
                    original.publication.revision
                );
                assert_eq!(original_stream.pending, Some(case.attempt));
                remove_live(&root);
                let args = args(&root, &case, 1, 2);
                let calls = Cell::new(0);
                let mut output = Vec::new();
                let result = command::command_with_elapsed(
                    &args,
                    &mut output,
                    || {
                        calls.set(calls.get() + 1);
                        ElapsedTick(1001)
                    },
                    &mut || Duration::ZERO,
                );
                assert_eq!(
                    result.is_ok(),
                    published,
                    "accounted={accounted}, finish={finish}, published={published}: {result:?}"
                );
                assert_eq!(calls.get(), 1);
                let report = value(&output);
                outcome(&report, published.then_some("executed"));
                for flag in ["history_anchor_retained", "topology_checkpoint_retained"] {
                    assert_eq!(report.get(flag).unwrap().as_bool(), Some(true));
                }
                assert_eq!(
                    report.get("source_available").unwrap().as_bool(),
                    Some(false)
                );
                assert_eq!(
                    report.get("request").unwrap().as_str(),
                    Some(case.request.to_string().as_str())
                );
                assert_eq!(
                    report.get("reconciled_from").unwrap().as_str(),
                    Some(original.publication.revision.to_string().as_str())
                );
                let unresolved = report.get("unresolved").unwrap().as_array().unwrap();
                assert_eq!(unresolved.len(), usize::from(!published));
                if !published {
                    assert_eq!(
                        unresolved[0].as_str(),
                        Some(case.attempt.to_string().as_str())
                    );
                }
                let after = progress(&case);
                same_computation(&original, &after);
                let before = &original.publication;
                let state = &after.publication;
                assert_eq!(state.revision, before.revision + 3);
                assert_eq!(
                    state.control.ledger.stages[&case.attempt],
                    if published {
                        ActionState::Confirmed
                    } else {
                        ActionState::Unknown
                    }
                );
                assert_eq!(state.control.ledger.charged, before.control.ledger.charged);
                assert_eq!(
                    state.control.ledger.available,
                    before.control.ledger.available
                );
                assert_eq!(
                    state.control.ledger.reserved,
                    before.control.ledger.reserved
                );
                assert_eq!(
                    (state.executions, &state.payload),
                    (before.executions, &before.payload)
                );
                let current_stream = stream(&case);
                assert_eq!(current_stream.published, original_stream.published);
                if published {
                    assert_eq!(current_stream.confirmed, original_stream.published);
                    assert_eq!(current_stream.pending, None);
                    assert_eq!(current_stream.confirmed.finished(), finish);
                } else {
                    assert_eq!(current_stream.confirmed, original_stream.confirmed);
                    assert_eq!(current_stream.pending, Some(case.attempt));
                }
                let retained = checkpoint(&root, 2);
                same_source(&saved, &retained);
                assert_eq!(retained.history_anchor().revision(), state.revision);

                // A lost response/export may repeat only the same acknowledged
                // triplet, with no second clock, Fence, Sweep or source debit.
                let canonical = fs::read(case.config.store.join("delivery.bin")).unwrap();
                let mut retry = fixture::args(&root, &case, 1, 3);
                retry.push("--recover-receipt-checkpoint".into());
                let mut repeated = Vec::new();
                assert_eq!(
                    command::command_with_elapsed(
                        &retry,
                        &mut repeated,
                        || panic!("exact receipt repair sampled a new clock"),
                        &mut || Duration::ZERO
                    )
                    .is_ok(),
                    published
                );
                assert_eq!(repeated, output);
                assert!(checkpoint(&root, 3) == retained);
                assert_eq!(
                    fs::read(case.config.store.join("delivery.bin")).unwrap(),
                    canonical
                );
                assert_eq!(
                    ["history-1.bin", "source-1.bin"]
                        .map(|name| fs::read(root.0.join(name)).unwrap()),
                    inputs
                );
                for name in [
                    "evidence.json",
                    "live-1.json",
                    "inventory-1.json",
                    "live-2.json",
                    "inventory-2.json",
                ] {
                    assert!(!root.0.join(name).exists());
                }
            }
        }
    }
}

#[test]
fn unknown_native_effect_refunds_only_on_original_endpoint_expiry_and_expired_retention_stays_unknown()
 {
    // Reconcile one still-live missing request, then use its newly retained pair
    // at the exact human-approval expiry (earlier than its action deadline).
    // Only the endpoint's resulting nonexecution receipt
    // releases the original charge; the first successful write does not.
    let root = Root::new();
    let case = retained(&root, true, false, false, true);
    let before = progress(&case);
    let original = checkpoint(&root, 1);
    remove_live(&root);
    for (previous, cut, now, terminal) in [(1, 2, 1999, false), (2, 3, 2000, true)] {
        let mut output = Vec::new();
        assert_eq!(
            command::command_with_elapsed(
                &args(&root, &case, previous, cut),
                &mut output,
                || ElapsedTick(now),
                &mut || Duration::ZERO
            )
            .is_ok(),
            terminal
        );
        outcome(
            &value(&output),
            terminal.then_some("confirmed_not_executed"),
        );
        let after = progress(&case);
        same_computation(&before, &after);
        assert_eq!(
            after.publication.revision,
            before.publication.revision + 3 * (cut - 1)
        );
        assert_eq!(after.publication.executions, 0);
        assert!(after.publication.payload.is_empty());
        assert_eq!(
            after.publication.control.ledger.stages[&case.attempt],
            if terminal {
                ActionState::ConfirmedNotExecuted
            } else {
                ActionState::Unknown
            }
        );
        let refunded = if terminal {
            before.publication.control.ledger.charged
        } else {
            0
        };
        assert_eq!(
            after.publication.control.ledger.charged,
            before.publication.control.ledger.charged - refunded
        );
        assert_eq!(
            after.publication.control.ledger.available,
            before.publication.control.ledger.available + refunded
        );
        same_source(&original, &checkpoint(&root, cut));
    }
    for published in [false, true] {
        let root = Root::new();
        let case = retained(&root, false, false, published, true);
        let before = progress(&case);
        remove_live(&root);
        let expires = ElapsedTick(case.config.profile.delivery.retention_ticks + 1000);
        let mut output = Vec::new();
        assert!(
            command::command_with_elapsed(
                &args(&root, &case, 1, 2),
                &mut output,
                || expires,
                &mut || Duration::ZERO
            )
            .is_err()
        );
        outcome(&value(&output), None);
        let after = progress(&case);
        same_computation(&before, &after);
        assert_eq!(
            after.publication.control.ledger.stages[&case.attempt],
            ActionState::Unknown
        );
        assert_eq!(
            after.publication.control.ledger.charged,
            before.publication.control.ledger.charged
        );
        assert_eq!(
            after.publication.control.ledger.available,
            before.publication.control.ledger.available
        );
        assert_eq!(
            (after.publication.executions, &after.publication.payload),
            (before.publication.executions, &before.publication.payload)
        );
        same_source(&checkpoint(&root, 1), &checkpoint(&root, 2));
    }
}
