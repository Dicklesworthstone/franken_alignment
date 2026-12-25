//! Original source custody, ordered revocation, fresh checks and both effect keys.
use super::*;
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileSupervisorTopologyPort, FileTopologyAction as Action, FileTopologyBlockReason as Block,
    FileTopologyError as Fault, FileTopologyFailure as Failure, FileTopologyOutcome as Outcome,
    FileTopologyRequest,
};
use crate::action::consequence::oversight::actor::Knowledge;

fn replacement(generation: u64, checks: u64, mode: u8) -> String {
    document(
        generation,
        checks,
        checks * TOPOLOGY_REFRESH_READ_BYTES,
        mode,
        crate::action::consequence::mediation::MAX_CHECK_EDGE_VISITS,
    )
}
fn action(
    port: &FileSupervisorTopologyPort,
    operation: u64,
    action: Action,
) -> FileTopologyRequest {
    let Knowledge::Known { value, .. } = port.next(operation, action).unwrap() else {
        panic!("live original plan");
    };
    value.request().expect("eligible original-source action")
}
fn queued(port: &FileSupervisorTopologyPort, request: FileTopologyRequest) {
    let Knowledge::Known { value, .. } = port.apply(request).unwrap() else {
        panic!("queued original source");
    };
    assert_eq!(value.outcome(), Outcome::Pending);
    assert!(value.after().is_none());
}
fn open(case: &mut Case) {
    case.driver.set_topology_control_opportunity(true).unwrap();
}

#[test]
fn queued_rebind_yields_before_fresh_check_then_original_two_keys_publish() {
    let mut case = Case::new(8);
    let next = replacement(2, 8, 0);
    let before = case.root.bytes();
    let work = case.work();
    let (port, grant) = case
        .driver
        .topology_control_port(8, 1, vec![(7, loaded(&next))])
        .unwrap();
    assert_eq!(case.root.bytes(), before);
    open(&mut case);
    let request = action(&port, 40, Action::Rebind { selection: 7 });
    fs::write(case.root.topology(), &next).unwrap();
    queued(&port, request);
    assert_eq!(case.root.bytes(), before);
    assert_eq!(case.work(), work);
    assert_eq!(grant.remaining_operations(), 0);
    let rebound = case.driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(rebound.outcome(), Outcome::Rebound);
    assert_eq!(case.work(), work);
    assert!(rebound.refresh().is_none());
    assert!(rebound.rebind().is_some());
    {
        let host = case.driver.supervisor().host().unwrap();
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert_eq!(host.inspect().executions, 0);
    }
    let complete = case.driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(complete.outcome(), Outcome::Completed);
    assert!(matches!(
        complete.refresh().unwrap().checked,
        Some(Ok(CutCheck::Verified(_)))
    ));
    assert_eq!(case.work().checks, 2);
    let bytes = case.root.bytes();
    assert!(
        matches!(port.apply(request).unwrap(), Knowledge::Known { value, .. } if value == complete)
    );
    assert_eq!(case.root.bytes(), bytes);
    assert_eq!(case.work().checks, 2);
    case.driver.set_topology_control_opportunity(false).unwrap();
    let reviewed = case.review(901);
    case.dispatch(&reviewed);
    assert!(matches!(case.driver.step_with_evidence(|| ElapsedTick(1),
        |_, _| Ok(evidence(&reviewed.inputs)), None).unwrap(),
        FileDriverEvent::PublicationChecked { publication, source_failure: None, .. }
            if matches!(publication.outcome, EndpointOutcome::Executed { .. })));
    assert_eq!(
        case.work().checks,
        3,
        "final publication still reads the same original source"
    );
    case.reconcile(&reviewed);
}

#[test]
fn refresh_detects_changed_files_without_adopting_their_newer_generation() {
    let mut case = Case::new(8);
    let (port, _grant) = case.driver.topology_control_port(4, 1, Vec::new()).unwrap();
    open(&mut case);
    let request = action(&port, 41, Action::Refresh);
    queued(&port, request);
    fs::write(case.root.topology(), replacement(2, 8, 0)).unwrap();
    let receipt = case.driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(receipt.outcome(), Outcome::Completed);
    assert_eq!(
        receipt.refresh().unwrap().refusal,
        Some(TopologySourceRefusal::ChangedInput)
    );
    assert!(receipt.refresh().unwrap().withdrawal.is_some());
    let host = case.driver.supervisor().host().unwrap();
    assert_eq!(
        host.mediation_snapshot().unwrap().graph.spec().generation,
        1
    );
    assert!(host.mediation_snapshot().unwrap().accepted.is_none());
    assert_eq!(host.inspect().executions, 0);
    assert_eq!(case.work().checks, 2);
}

#[test]
fn selected_bypass_and_unreachable_replacements_remain_acknowledged_refusals() {
    for mode in [1, 2] {
        let mut case = Case::new(8);
        let next = replacement(2, 8, mode);
        let (port, _grant) = case
            .driver
            .topology_control_port(4, 1, vec![(7, loaded(&next))])
            .unwrap();
        open(&mut case);
        let request = action(&port, 42, Action::Rebind { selection: 7 });
        queued(&port, request);
        fs::write(case.root.topology(), &next).unwrap();
        assert_eq!(
            case.driver
                .advance_topology_control()
                .unwrap()
                .unwrap()
                .outcome(),
            Outcome::Rebound
        );
        let receipt = case.driver.advance_topology_control().unwrap().unwrap();
        let report = receipt.refresh().unwrap();
        assert_eq!(receipt.outcome(), Outcome::Completed);
        assert_eq!(report.refusal, Some(TopologySourceRefusal::NotCertified));
        assert!(matches!(
            report.checked,
            Some(Ok(CutCheck::Bypass(_))) | Some(Ok(CutCheck::Unreachable { .. }))
        ));
        assert!(report.withdrawal.is_some());
        let host = case.driver.supervisor().host().unwrap();
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert_eq!(host.inspect().executions, 0);
    }
}

#[test]
fn grant_loss_after_rebind_leaves_revocation_and_never_runs_the_fresh_check() {
    let mut case = Case::new(8);
    let next = replacement(2, 8, 0);
    let (port, grant) = case
        .driver
        .topology_control_port(4, 1, vec![(7, loaded(&next))])
        .unwrap();
    open(&mut case);
    let request = action(&port, 43, Action::Rebind { selection: 7 });
    queued(&port, request);
    fs::write(case.root.topology(), &next).unwrap();
    assert_eq!(
        case.driver
            .advance_topology_control()
            .unwrap()
            .unwrap()
            .outcome(),
        Outcome::Rebound
    );
    let bytes = case.root.bytes();
    let work = case.work();
    drop(grant);
    assert!(matches!(
        port.apply(request).unwrap(),
        Knowledge::Withheld { .. }
    ));
    assert_eq!(
        case.driver.advance_topology_control(),
        Err(Fault::Unavailable)
    );
    assert_eq!(case.root.bytes(), bytes);
    assert_eq!(case.work(), work);
    assert!(case.driver.topology_control_port(4, 1, Vec::new()).is_err());
    assert!(
        case.driver
            .supervisor()
            .host()
            .unwrap()
            .mediation_snapshot()
            .unwrap()
            .accepted
            .is_none()
    );
}

#[test]
fn stop_between_rebind_and_check_preserves_sent_liability_and_prevents_certification() {
    let mut case = Case::new(8);
    let reviewed = case.review(901);
    case.dispatch(&reviewed);
    case.driver = case.driver.release().into_driver().unwrap();
    let next = replacement(2, 8, 0);
    let (port, _grant) = case
        .driver
        .topology_control_port(4, 1, vec![(7, loaded(&next))])
        .unwrap();
    open(&mut case);
    let request = action(&port, 44, Action::Rebind { selection: 7 });
    queued(&port, request);
    fs::write(case.root.topology(), &next).unwrap();
    case.driver.advance_topology_control().unwrap();
    let current = case.driver.supervisor().host().unwrap().inspect();
    case.driver
        .request_stop(crate::action::consequence::delivery::StopRequest {
            operation: 800,
            expected_control_sequence: current.control.sequence,
            expected_authority_epoch: current.control.ledger.epoch,
        })
        .unwrap();
    let bytes = case.root.bytes();
    let work = case.work();
    let receipt = case.driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(receipt.outcome(), Outcome::Failed);
    assert_eq!(receipt.failure(), Some(Failure::Stopped));
    assert!(receipt.rebind().is_some());
    assert!(receipt.refresh().is_none());
    assert_eq!(case.root.bytes(), bytes);
    assert_eq!(case.work(), work);
    let host = case.driver.supervisor().host().unwrap();
    assert_eq!(host.inspect().control.ledger.charged, 16);
    assert_eq!(host.inspect().executions, 0);
    assert!(host.mediation_snapshot().unwrap().accepted.is_none());
}

#[test]
fn queries_cannot_open_windows_and_active_reviews_cannot_apply_topology() {
    let mut case = Case::new(8);
    let (port, grant) = case.driver.topology_control_port(2, 1, Vec::new()).unwrap();
    let bytes = case.root.bytes();
    let work = case.work();
    for _ in 0..2 {
        assert!(matches!(port.next(45, Action::Refresh).unwrap(),
            Knowledge::Known { value, .. } if value.block_reason() == Some(Block::OutsideOpportunity)));
    }
    assert_eq!(port.next(45, Action::Refresh), Err(Fault::Capacity));
    assert_eq!(grant.remaining_operations(), 1);
    assert_eq!(case.root.bytes(), bytes);
    assert_eq!(case.work(), work);
    let _reviewed = case.review(901);
    assert_eq!(
        case.driver.set_topology_control_opportunity(true),
        Err(Fault::Unsupported)
    );
}

#[test]
fn source_work_and_finite_grant_survive_handoff_and_reject_changed_retry() {
    let mut case = Case::new(8);
    let (port, grant) = case.driver.topology_control_port(8, 1, Vec::new()).unwrap();
    open(&mut case);
    let request = action(&port, 46, Action::Refresh);
    queued(&port, request);
    case.driver = case.driver.release().into_driver().unwrap();
    assert!(case.driver.topology_control_port(8, 1, Vec::new()).is_err());
    let complete = case.driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(complete.outcome(), Outcome::Completed);
    assert_eq!(case.work().checks, 2);
    assert_eq!(grant.remaining_operations(), 0);
    let altered = FileTopologyRequest::new(
        request.operation(),
        request.expected(),
        Action::Rebind { selection: 9 },
    )
    .unwrap();
    assert_eq!(port.apply(altered), Err(Fault::IdempotencyConflict));
    assert!(
        matches!(port.apply(request).unwrap(), Knowledge::Known { value, .. } if value == complete)
    );
}

#[test]
fn stale_predecessors_and_exhausted_source_cannot_rebind_or_refill() {
    let mut case = Case::new(8);
    let (port, _grant) = case.driver.topology_control_port(8, 1, Vec::new()).unwrap();
    open(&mut case);
    let request = action(&port, 47, Action::Refresh);
    {
        let mut host = case.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    let bytes = case.root.bytes();
    assert_eq!(port.apply(request), Err(Fault::StalePredecessor));
    assert_eq!(case.root.bytes(), bytes);
    let mut exhausted = Case::new(1);
    let next = replacement(2, 1, 0);
    let (port, grant) = exhausted
        .driver
        .topology_control_port(4, 1, vec![(7, loaded(&next))])
        .unwrap();
    open(&mut exhausted);
    let bytes = exhausted.root.bytes();
    assert!(
        matches!(port.next(48, Action::Rebind { selection: 7 }).unwrap(),
        Knowledge::Known { value, .. } if value.block_reason() == Some(Block::SourceBudgetExhausted))
    );
    assert_eq!(exhausted.root.bytes(), bytes);
    assert_eq!(grant.remaining_operations(), 1);
}

#[test]
fn direct_source_refresh_invalidates_a_queued_quiet_window() {
    let mut case = Case::new(8);
    let (port, _grant) = case.driver.topology_control_port(4, 1, Vec::new()).unwrap();
    open(&mut case);
    let request = action(&port, 49, Action::Refresh);
    queued(&port, request);
    case.driver.refresh_topology(case.revision()).unwrap();
    let bytes = case.root.bytes();
    let work = case.work();
    let Knowledge::Known { value: plan, basis } = port.next(500, Action::Refresh).unwrap() else {
        panic!("acknowledged source projection");
    };
    assert_eq!(plan.block_reason(), Some(Block::OutsideOpportunity));
    assert_eq!(basis.journal_revision, case.revision());
    assert_eq!(basis.source_checks, work.checks);
    assert_eq!(basis.source_read_bytes, work.reserved_read_bytes);
    let receipt = case.driver.advance_topology_control().unwrap().unwrap();
    assert_eq!(receipt.failure(), Some(Failure::OpportunityClosed));
    assert_eq!(case.root.bytes(), bytes);
    assert_eq!(case.work(), work);
}

#[test]
fn storage_failures_cannot_disclose_a_cached_success_or_restore_source_eligibility() {
    use crate::action::consequence::delivery::persistent::JournalIo;
    for after_rebind in [false, true] {
        for barrier in [
            JournalIo::Stage,
            JournalIo::Write,
            JournalIo::FileSync,
            JournalIo::Rename,
            JournalIo::DirectorySync,
        ] {
            let mut case = Case::new(8);
            let next = replacement(2, 8, 0);
            let (port, _grant) = case
                .driver
                .topology_control_port(4, 1, vec![(7, loaded(&next))])
                .unwrap();
            open(&mut case);
            let request = action(&port, 50, Action::Rebind { selection: 7 });
            queued(&port, request);
            fs::write(case.root.topology(), &next).unwrap();
            if after_rebind {
                case.driver.advance_topology_control().unwrap();
            }
            case.driver
                .supervisor_mut()
                .host_mut()
                .unwrap()
                .store
                .fail_once(barrier);
            assert_eq!(
                case.driver.advance_topology_control(),
                Err(Fault::Unavailable)
            );
            assert!(matches!(
                port.apply(request).unwrap(),
                Knowledge::Unknown { .. }
            ));
            assert!(
                case.driver
                    .supervisor()
                    .host()
                    .unwrap()
                    .storage_failure()
                    .is_some()
            );
            assert_eq!(case.work().checks, if after_rebind { 2 } else { 1 });
        }
    }
}

#[test]
fn dropping_original_source_does_not_keep_ports_or_file_owner_alive() {
    let mut case = Case::new(8);
    let (port, _grant) = case.driver.topology_control_port(4, 1, Vec::new()).unwrap();
    open(&mut case);
    let mut release = case.driver.release();
    drop(release.topology.take());
    assert!(matches!(
        port.next(51, Action::Refresh).unwrap(),
        Knowledge::Unknown { .. }
    ));
    drop(release);
    assert!(matches!(
        port.next(51, Action::Refresh).unwrap(),
        Knowledge::Unknown { .. }
    ));
}

#[test]
fn successor_admission_rejects_changed_limits_and_duplicate_or_stale_selections_without_io() {
    let case = Case::new(8);
    let bytes = case.root.bytes();
    let different = loaded(&replacement(2, 9, 0));
    let next = loaded(&replacement(2, 8, 0));
    assert!(
        case.driver
            .topology_control_port(4, 1, vec![(1, different)])
            .is_err()
    );
    assert!(
        case.driver
            .topology_control_port(4, 1, vec![(1, next.clone()), (1, next)])
            .is_err()
    );
    assert!(
        case.driver
            .topology_control_port(4, 1, vec![(1, loaded(&replacement(1, 8, 0)))])
            .is_err()
    );
    assert!(case.driver.topology_control_port(4, 1, Vec::new()).is_ok());
    assert_eq!(case.root.bytes(), bytes);
    assert_eq!(case.work().checks, 1);
}

mod tower;
