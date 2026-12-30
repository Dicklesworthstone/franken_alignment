//! Native leased source capture at the actual driver evidence boundaries.
#![cfg(unix)]
#[path = "support/file_driver_source.rs"]
mod fixture;
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::observed::FileHumanPermit;
use fa_reference::action::consequence::delivery::persistent::observed::driver::{
    FileDriverEvent, FileDriverPhase,
};
use fa_reference::action::consequence::delivery::persistent::observed::publication::PublicationBasis;
use fa_reference::action::consequence::delivery::persistent::observed::source::FileSourceError;
use fa_reference::action::consequence::delivery::persistent::{JournalError, Reconciliation};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceError, FileEvidenceSource, MAX_EVIDENCE_FILE_BYTES,
};
use fa_reference::action::consequence::oversight::human::HumanDisposition;
use fa_reference::action::consequence::oversight::policy_state::StateLimits;
use fa_reference::action::consequence::oversight::supervised::DriverEvidence;
use fa_reference::action::{ActionState, ElapsedTick};
use fa_reference::round::Verdict;
use fixture::*;
use std::fs;
use std::io::ErrorKind;

#[test]
fn file_reads_renew_original_leases_through_human_dispatch_and_first_publication() {
    let mut file = configured(1, 3, StateLimits::default());
    reviewed(&mut file);
    let baseline = capture_count(&file);
    // The previous observation expires at tick 4. A NEW read permits the same
    // reviewed bytes without silently widening their original three-tick lease.
    let key = human(&mut file, 4);
    assert_eq!(capture_count(&file), baseline + 1);
    let dispatch = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(6), Some(&key));
    assert!(matches!(
        dispatch.result,
        Ok(FileDriverEvent::Dispatched { .. })
    ));
    assert_eq!(dispatch.source_updates, vec![Ok(document(1).identity()); 2]);
    assert_eq!(capture_count(&file), baseline + 3);
    let published = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(8), None);
    assert!(
        matches!(published.result, Ok(FileDriverEvent::PublicationChecked { publication, .. })
        if publication.basis == PublicationBasis::Revalidated)
    );
    assert_eq!(published.source_updates, vec![Ok(document(1).identity())]);
    assert_eq!(capture_count(&file), baseline + 4);
    assert_eq!(
        file.rig
            .driver
            .supervisor()
            .host()
            .unwrap()
            .inspect()
            .executions,
        1
    );
    let reads = file.source.status().read_attempts;
    fs::remove_file(&file.path).unwrap();
    let settled = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(12), None);
    assert!(matches!(
        settled.result,
        Ok(FileDriverEvent::Reconciled {
            outcome: Reconciliation::Resolved(_),
            ..
        })
    ));
    assert!(settled.source_updates.is_empty());
    assert!(settled.observations.is_empty());
    assert_eq!(file.source.status().read_attempts, reads);
    let state = file.rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!(state.control.ledger.charged, 16);
    assert_eq!(state.executions, 1);
}

#[test]
fn stored_callback_evidence_cannot_renew_a_source_but_a_real_file_read_can() {
    let mut file = configured(1, 3, StateLimits::default());
    reviewed(&mut file);
    let key = human(&mut file, 1);
    let input = {
        let host = file.rig.driver.supervisor().host().unwrap();
        document(1)
            .inputs_for(
                host.request_action(1).unwrap(),
                &driver::profile().committee,
            )
            .unwrap()
    };
    let count = capture_count(&file);
    let refused = file.rig.driver.step_with_evidence(
        || ElapsedTick(4),
        |_, _| {
            Ok(DriverEvidence {
                snapshot: document(1).snapshot().clone(),
                inputs: Some(input.clone()),
            })
        },
        Some(&key),
    );
    assert!(matches!(refused, Err(JournalError::Contract(Error::Stale))));
    assert_eq!(capture_count(&file), count);
    assert_eq!(
        file.rig
            .driver
            .supervisor()
            .host()
            .unwrap()
            .inspect()
            .executions,
        0
    );
    // Same action, original reviewer key and same tick; only the real observation
    // path differs. Neither a new review nor a new automatic grant is fabricated.
    let accepted = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(4), Some(&key));
    assert!(matches!(
        accepted.result,
        Ok(FileDriverEvent::Dispatched { .. })
    ));
    assert_eq!(accepted.source_updates, vec![Ok(document(1).identity()); 2]);
    assert_eq!(capture_count(&file), count + 2);
}

#[test]
fn newly_constructed_reader_cannot_bypass_the_durable_producer_floor() {
    let mut file = configured(2, 10, StateLimits::default());
    reviewed(&mut file);
    let key = human(&mut file, 1);
    replace(&file.path, &document(1));
    file.source = FileEvidenceSource::new(
        &file.path,
        SOURCE,
        driver::profile().delivery.scope,
        MAX_EVIDENCE_FILE_BYTES,
    )
    .unwrap();
    let report = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(1), Some(&key));
    assert_eq!(
        report.source_updates,
        vec![Err(FileSourceError::Refused(Error::Stale))]
    );
    assert!(matches!(
        report.result,
        Err(JournalError::Contract(Error::Stale))
    ));
    let host = file.rig.driver.supervisor().host().unwrap();
    let source = host.file_source_status().unwrap();
    assert_eq!(source.producer.unwrap().generation, 2);
    assert_eq!(source.capture.closed, None);
    // The refused read came before authorization, so nothing was reserved.
    assert_eq!(
        host.inspect().control.ledger.stages[&1],
        ActionState::Reviewing
    );
    assert_eq!(host.inspect().control.ledger.reserved, 0);
    assert_eq!(host.inspect().executions, 0);
    assert_eq!(
        host.human_status(1001).unwrap().disposition,
        HumanDisposition::Revoked
    );
}

#[test]
fn loss_during_the_second_authorization_read_keeps_the_spent_reservation_and_withdraws_source() {
    let mut file = configured(1, 10, StateLimits::default());
    reviewed(&mut file);
    let key = human(&mut file, 1);
    let path = file.path.clone();
    let mut calls = 0;
    let report = file.rig.driver.step_from_file(
        &mut file.source,
        || {
            calls += 1;
            // Initial driver clock; first read start; first read completion; then
            // second read start, which follows original automatic authorization.
            if calls == 4 {
                fs::remove_file(&path).unwrap();
            }
            ElapsedTick(1)
        },
        Some(&key),
    );
    assert!(matches!(
        report.result,
        Err(JournalError::Contract(Error::Incomplete))
    ));
    assert_eq!(report.source_updates.len(), 2);
    assert_eq!(report.source_updates[0], Ok(document(1).identity()));
    assert_eq!(
        report.source_updates[1],
        Err(FileSourceError::Read {
            error: EvidenceError::Io(ErrorKind::NotFound),
            withdrawal: None,
        })
    );
    let host = file.rig.driver.supervisor().host().unwrap();
    assert_eq!(
        host.inspect().control.ledger.stages[&1],
        ActionState::Authorized
    );
    assert_eq!(host.inspect().control.ledger.reserved, 16);
    assert_eq!(host.file_source_status().unwrap().capture.closed, None);
    assert_eq!(
        host.human_status(1001).unwrap().disposition,
        HumanDisposition::Revoked
    );
    assert_eq!(host.inspect().executions, 0);
}

#[test]
fn read_failure_and_failed_withdrawal_are_both_retained_without_candidate_evidence() {
    let mut file = configured(1, 10, StateLimits::default());
    reviewed(&mut file);
    let key = human(&mut file, 1);
    fs::remove_file(&file.path).unwrap();
    fs::write(
        file.rig.root.store().join("delivery.pending"),
        b"inert staging",
    )
    .unwrap();
    let report = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(1), Some(&key));
    assert!(matches!(report.result, Err(JournalError::Io(_))));
    assert!(matches!(
        &report.source_updates[..],
        [Err(FileSourceError::Read {
            error: EvidenceError::Io(ErrorKind::NotFound),
            withdrawal: Some(JournalError::Io(_)),
        })]
    ));
    assert_eq!(
        report.observations,
        vec![Err(EvidenceError::Io(ErrorKind::NotFound))]
    );
    let host = file.rig.driver.supervisor().host().unwrap();
    assert!(host.storage_failure().is_some());
    assert!(host.file_source_status().unwrap().interrupted);
    // The failed read came before authorization, so nothing was reserved.
    assert_eq!(host.inspect().control.ledger.reserved, 0);
    assert_eq!(host.inspect().executions, 0);
}

#[test]
fn source_update_at_publication_is_durable_but_does_not_reauthorize_the_consumed_keys() {
    let mut file = configured(1, 10, StateLimits::default());
    reviewed(&mut file);
    let key = human(&mut file, 1);
    file.dispatch(&key);
    replace(&file.path, &document(2));
    let report = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(1), None);
    assert_eq!(report.source_updates, vec![Ok(document(2).identity())]);
    assert!(
        matches!(report.result, Ok(FileDriverEvent::PublicationChecked { publication, .. })
        if matches!(publication.basis, PublicationBasis::Rejected(_)))
    );
    assert_eq!(
        file.rig.driver.phase(),
        FileDriverPhase::AwaitingReconciliation { request: 1 }
    );
    {
        let host = file.rig.driver.supervisor().host().unwrap();
        assert_eq!(
            host.file_source_status()
                .unwrap()
                .producer
                .unwrap()
                .generation,
            2
        );
        assert_eq!(host.inspect().control.ledger.charged, 16);
        assert_eq!(host.inspect().executions, 0);
    }
    fs::remove_file(&file.path).unwrap();
    let result = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(2), None);
    assert!(result.source_updates.is_empty());
    assert!(matches!(
        result.result,
        Ok(FileDriverEvent::Reconciled {
            outcome: Reconciliation::Resolved(_),
            ..
        })
    ));
    assert_eq!(
        file.rig
            .driver
            .supervisor()
            .host()
            .unwrap()
            .inspect()
            .control
            .ledger
            .available,
        100
    );
}

#[test]
fn time_after_a_committed_capture_cannot_extend_its_read_start_lease() {
    for complete_at in [4, 5] {
        let mut file = configured(1, 3, StateLimits::default());
        reviewed(&mut file);
        let mut calls = 0;
        let report = file.rig.driver.request_human_approval_from_file(
            &mut file.source,
            1001,
            ElapsedTick(30),
            || {
                calls += 1;
                ElapsedTick(match calls {
                    1 => 1,
                    2 => 2,
                    _ => complete_at,
                })
            },
        );
        assert_eq!(report.source_updates, vec![Ok(document(1).identity())]);
        if complete_at == 4 {
            assert!(report.result.is_ok());
        } else {
            assert!(matches!(
                report.result,
                Err(JournalError::Contract(Error::Stale))
            ));
        }
        assert_eq!(
            file.rig
                .driver
                .supervisor()
                .host()
                .unwrap()
                .inspect()
                .executions,
            0
        );
    }
}

/// As if nobody had written the evidence for an hour.
fn grow_old(path: &std::path::Path) {
    let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(hour_ago)
        .unwrap();
}
fn watched() -> fixture::FileRig {
    let mut file = configured(1, 10, StateLimits::default());
    file.source = FileEvidenceSource::new(
        &file.path,
        fixture::SOURCE,
        file.source.scope(),
        MAX_EVIDENCE_FILE_BYTES,
    )
    .unwrap()
    .with_max_silence(std::time::Duration::from_secs(60))
    .unwrap();
    reviewed(&mut file);
    file
}

#[test]
fn a_dead_producer_authorizes_nothing_and_a_sign_of_life_keeps_the_review_and_the_key() {
    for alive in [true, false] {
        let mut file = watched();
        let key = human(&mut file, 1);
        grow_old(&file.path);
        if alive {
            // The same bytes once more: no new generation, only a sign of life.
            replace(&file.path, &document(1));
        }
        let report =
            file.rig
                .driver
                .step_from_file(&mut file.source, || ElapsedTick(1), Some(&key));
        let host = file.rig.driver.supervisor().host().unwrap();
        assert_eq!(host.inspect().executions, 0);
        if alive {
            assert!(matches!(
                report.result,
                Ok(FileDriverEvent::Dispatched { .. })
            ));
            continue;
        }
        assert!(matches!(
            report.result,
            Err(JournalError::Contract(Error::Stale))
        ));
        assert_eq!(
            report.source_updates,
            vec![Err(FileSourceError::Read {
                error: EvidenceError::Silent,
                withdrawal: None,
            })]
        );
        assert_eq!(host.inspect().control.ledger.reserved, 0);
        assert_eq!(host.inspect().control.ledger.charged, 0);
        assert_eq!(host.file_source_status().unwrap().capture.closed, None);
        assert_eq!(
            host.human_status(1001).unwrap().disposition,
            HumanDisposition::Revoked
        );
    }
}

#[test]
fn a_producer_that_dies_after_the_dispatch_stops_the_first_publication() {
    for alive in [true, false] {
        let mut file = watched();
        let key = human(&mut file, 1);
        file.dispatch(&key);
        grow_old(&file.path);
        if alive {
            replace(&file.path, &document(1));
        }
        let report = file
            .rig
            .driver
            .step_from_file(&mut file.source, || ElapsedTick(1), None);
        let Ok(FileDriverEvent::PublicationChecked { publication, .. }) = report.result else {
            panic!("unexpected {:?}", report.result);
        };
        assert_eq!(
            publication.basis == PublicationBasis::Revalidated,
            alive,
            "{publication:?}"
        );
        assert_eq!(
            matches!(publication.basis, PublicationBasis::Rejected(_)),
            !alive
        );
        let reconciled = file
            .rig
            .driver
            .step_from_file(&mut file.source, || ElapsedTick(2), None);
        assert!(matches!(
            reconciled.result,
            Ok(FileDriverEvent::Reconciled {
                outcome: Reconciliation::Resolved(_),
                ..
            })
        ));
        let host = file.rig.driver.supervisor().host().unwrap();
        assert_eq!(host.inspect().executions, u64::from(alive));
        assert_eq!(
            host.inspect().control.ledger.available,
            if alive { 84 } else { 100 }
        );
    }
}

fn key(file: &mut fixture::FileRig, request: u64) -> FileHumanPermit {
    let report = file.rig.driver.request_human_approval_from_file(
        &mut file.source,
        request,
        ElapsedTick(31),
        || ElapsedTick(1),
    );
    let request = report.result.unwrap();
    let mut host = file.rig.driver.supervisor_mut().host_mut().unwrap();
    let revision = host.revision();
    file.rig
        .reviewer
        .approve(&mut host, revision, &request)
        .unwrap()
}

#[test]
fn a_changed_world_needs_new_votes_and_a_new_key_and_an_unchanged_one_gets_neither() {
    let mut file = configured(1, 10, StateLimits::default());
    reviewed(&mut file);
    let old = key(&mut file, 1001);
    // The same world: the same question can't be judged again until the answer fits.
    assert!(matches!(
        file.rig.driver.release_outdated_review(1),
        Err(JournalError::Contract(Error::WrongState))
    ));

    replace(&file.path, &document(2));
    let step = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(1), Some(&old));
    assert!(matches!(
        step.result,
        Err(JournalError::Contract(Error::Stale))
    ));
    assert!(matches!(
        file.rig.driver.release_outdated_review(2),
        Err(JournalError::Contract(Error::Binding))
    ));
    file.rig.driver.release_outdated_review(1).unwrap();
    assert_eq!(file.rig.driver.phase(), FileDriverPhase::Idle);
    assert!(matches!(
        file.rig.driver.release_outdated_review(1),
        Err(JournalError::Contract(Error::Missing))
    ));

    let second = launch(&mut file, 102);
    let judged = file
        .rig
        .driver
        .start_file_review(&mut file.source, second, || ElapsedTick(1))
        .unwrap();
    assert_eq!(judged, document(2).identity());
    assert!(matches!(
        finish(&mut file, 1, Verdict::Allow).result,
        Ok(FileDriverEvent::ReviewApplied { .. })
    ));
    // The person approved the old world. That key opens nothing in the new one.
    let refused = file
        .rig
        .driver
        .step_from_file(&mut file.source, || ElapsedTick(1), Some(&old));
    assert!(refused.result.is_err());
    let state = file.rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!((state.executions, state.control.ledger.charged), (0, 0));

    let new = key(&mut file, 1002);
    assert!(matches!(
        file.rig
            .driver
            .step_from_file(&mut file.source, || ElapsedTick(1), Some(&new))
            .result,
        Ok(FileDriverEvent::Dispatched { .. })
    ));
    assert!(matches!(
        file.rig
            .driver
            .step_from_file(&mut file.source, || ElapsedTick(1), None)
            .result,
        Ok(FileDriverEvent::PublicationChecked { .. })
    ));
    let state = file.rig.driver.supervisor().host().unwrap().inspect();
    assert_eq!((state.executions, state.control.ledger.charged), (1, 16));
}

#[test]
fn a_review_that_has_reserved_its_units_is_cancelled_and_not_released() {
    let mut file = configured(1, 10, StateLimits::default());
    reviewed(&mut file);
    let key = human(&mut file, 1);
    let path = file.path.clone();
    let mut calls = 0;
    let report = file.rig.driver.step_from_file(
        &mut file.source,
        || {
            calls += 1;
            // The start of the second reading, after the automatic authorization.
            if calls == 4 {
                replace(&path, &document(2));
            }
            ElapsedTick(1)
        },
        Some(&key),
    );
    assert!(report.result.is_err());
    assert_eq!(report.source_updates[1], Ok(document(2).identity()));
    let ledger = |file: &fixture::FileRig| {
        let host = file.rig.driver.supervisor().host().unwrap();
        let ledger = host.inspect().control.ledger;
        (ledger.stages[&1], ledger.reserved, ledger.charged)
    };
    assert_eq!(ledger(&file), (ActionState::Authorized, 16, 0));
    assert!(matches!(
        file.rig.driver.release_outdated_review(1),
        Err(JournalError::Contract(Error::WrongState))
    ));
    file.rig.driver.cancel_active().unwrap();
    assert_eq!(ledger(&file), (ActionState::Cancelled, 0, 0));
}
