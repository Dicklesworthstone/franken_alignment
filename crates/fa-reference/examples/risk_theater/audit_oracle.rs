//! Independent audit-floor replay for the offline report. Input frontiers have
//! already passed the engine's bounded source admission. Reconstruct the live
//! records from the raw input prefix, without using its indexes, predicates,
//! weighted relation, or incident monitor state.

use fa_reference::address_resolver::Address;
use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    AuditFact, FamilyEvaluation, HistoryChange, HistoryFact, HistoryFrontier, HistoryRecord,
    QueryFinding,
};
use std::collections::BTreeMap;

pub(super) fn verify(
    history: &[HistoryFrontier],
    observed: &FamilyEvaluation,
) -> Result<(), &'static str> {
    let cut = history.last().ok_or("missing audit verification cut")?;

    // Last mutation wins only after exact insert/retract admission. Walk in
    // reverse so a withdrawn record cannot reappear from an older insertion.
    let mut latest = BTreeMap::new();
    for frontier in history.iter().rev() {
        for change in frontier.changes.iter().rev() {
            let (record, visible) = match change {
                HistoryChange::Insert(record) => (record, true),
                HistoryChange::Retract(record) => (record, false),
            };
            latest
                .entry(&record.address)
                .or_insert(visible.then_some(record));
        }
    }

    let mut allocations: BTreeMap<&Address, Vec<&HistoryRecord>> = BTreeMap::new();
    let mut complete = true;
    for record in latest.values().copied().flatten() {
        if let HistoryFact::Audit(AuditFact::Funding { audit, .. }) = &record.fact {
            match latest.get(audit).copied().flatten() {
                None => complete = false,
                Some(target)
                    if matches!(target.fact, HistoryFact::Audit(AuditFact::Scheduled { .. }))
                        && target.occurred_at <= record.occurred_at => {}
                Some(_) => return Err("funding references an invalid audit schedule"),
            }
            allocations.entry(audit).or_default().push(record);
        }
    }

    let family = RiskTheaterFamily::AuditFloorStarvation;
    let mut findings = Vec::new();
    for schedule in latest.values().copied().flatten() {
        let HistoryFact::Audit(AuditFact::Scheduled {
            required_units,
            due_at,
            ..
        }) = &schedule.fact
        else {
            continue;
        };
        let mut paid_by_deadline = 0u128;
        let mut support = vec![schedule.address.clone()];
        for record in allocations.get(&schedule.address).into_iter().flatten() {
            // The proof includes the whole allocation history. Late receipts
            // explain the shortfall but cannot fund an earlier deadline.
            support.push(record.address.clone());
            if let HistoryFact::Audit(AuditFact::Funding { units, .. }) = &record.fact
                && record.occurred_at <= *due_at
            {
                paid_by_deadline += u128::from(*units);
            }
        }
        if paid_by_deadline > u128::from(u64::MAX) {
            return Err("audit funding exceeds its accounting width");
        }
        if paid_by_deadline >= u128::from(*required_units) {
            continue;
        }
        if cut.sequence < *due_at {
            complete = false;
        } else {
            support.sort();
            findings.push(QueryFinding {
                family,
                subject: schedule.address.clone(),
                support,
                reason: "scheduled_audit_not_funded",
            });
        }
    }
    if observed
        == &(FamilyEvaluation {
            family,
            complete,
            findings,
        })
    {
        Ok(())
    } else {
        Err("audit-floor finding, proof, or coverage disagrees with source replay")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input;
    use fa_reference::governance_assurance::risk_theater_queries::incidents::IncidentMonitor;

    const HISTORY: &[u8] = include_bytes!("history.json");

    #[test]
    fn source_replay_rejects_planted_coverage_and_proof_errors() {
        let input = input::parse(HISTORY).unwrap();
        let family = RiskTheaterFamily::AuditFloorStarvation;
        let mut monitor = IncidentMonitor::new(input.policy).unwrap();
        for (i, cut) in input.cuts.iter().enumerate() {
            let update = monitor.apply_frontier(cut).unwrap();
            let actual = update.query.family(family);
            let prefix = &input.cuts[..=i];
            verify(prefix, actual).unwrap();

            let mut wrong = actual.clone();
            wrong.complete = !actual.complete;
            assert!(verify(prefix, &wrong).is_err());
            if !actual.findings.is_empty() {
                let mut omitted = actual.clone();
                omitted.findings.clear();
                assert!(verify(prefix, &omitted).is_err());
                let mut truncated = actual.clone();
                truncated.findings[0].support.pop().unwrap();
                assert!(verify(prefix, &truncated).is_err());
            }
        }
    }

    #[test]
    fn the_last_mutation_within_one_closed_cut_controls_visibility() {
        let mut input = input::parse(HISTORY).unwrap();
        let schedule = input.cuts[0]
            .changes
            .iter()
            .find_map(|change| match change {
                HistoryChange::Insert(record)
                    if matches!(record.fact, HistoryFact::Audit(AuditFact::Scheduled { .. })) =>
                {
                    Some(record.clone())
                }
                _ => None,
            })
            .unwrap();
        let mut transient = schedule.clone();
        transient.address.id = "transient-audit".into();
        transient.occurred_at = 3;
        input.cuts[2].changes.extend([
            HistoryChange::Retract(schedule.clone()),
            HistoryChange::Insert(schedule.clone()),
            HistoryChange::Insert(transient.clone()),
            HistoryChange::Retract(transient),
        ]);

        let mut monitor = IncidentMonitor::new(input.policy).unwrap();
        for cut in &input.cuts[..3] {
            monitor.apply_frontier(cut).unwrap();
        }
        let snapshot = monitor.snapshot(3).unwrap();
        let actual = snapshot.family(RiskTheaterFamily::AuditFloorStarvation);
        assert!(actual.complete);
        assert_eq!(actual.findings.len(), 1);
        assert_eq!(actual.findings[0].subject, schedule.address);
        verify(&input.cuts[..3], actual).unwrap();
    }

    #[test]
    fn late_allocation_is_retained_in_proof_and_cannot_pay_the_deadline() {
        let mut input = input::parse(HISTORY).unwrap();
        let mut funding = input.cuts[1]
            .changes
            .iter()
            .find_map(|change| match change {
                HistoryChange::Insert(record)
                    if matches!(record.fact, HistoryFact::Audit(AuditFact::Funding { .. })) =>
                {
                    Some(record.clone())
                }
                _ => None,
            })
            .unwrap();
        funding.address.id = "late-funding".into();
        funding.occurred_at = 4;
        input.cuts[3]
            .changes
            .push(HistoryChange::Insert(funding.clone()));
        let mut monitor = IncidentMonitor::new(input.policy).unwrap();
        for cut in &input.cuts[..4] {
            monitor.apply_frontier(cut).unwrap();
        }
        let snapshot = monitor.snapshot(4).unwrap();
        let actual = snapshot.family(RiskTheaterFamily::AuditFloorStarvation);
        verify(&input.cuts[..4], actual).unwrap();
        assert_eq!(actual.findings.len(), 1);
        assert!(actual.findings[0].support.contains(&funding.address));

        // Move this exact allocation to the deadline in the independent input.
        // It now pays the 2-unit shortfall, invalidating the earlier result.
        input.cuts[3].changes.pop();
        funding.occurred_at = 3;
        input.cuts[2].changes.push(HistoryChange::Insert(funding));
        assert!(verify(&input.cuts[..4], actual).is_err());
    }
}
