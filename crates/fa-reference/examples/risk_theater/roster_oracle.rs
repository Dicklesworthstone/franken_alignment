//! Independent roster predicate replay for an already admitted history prefix.
//! The report verifier reads source identities and their final visibility. It
//! does not consume the engine's assessment index, findings, or support deltas.

use fa_reference::address_resolver::Address;
use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    FamilyEvaluation, HistoryChange, HistoryFact, HistoryFrontier, HistoryRecord, HoldLabel,
    QueryFinding, QueryPolicy, ReportReference, RosterFact,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn verify(
    history: &[HistoryFrontier],
    policy: &QueryPolicy,
    observed: &FamilyEvaluation,
) -> Result<(), &'static str> {
    if history.is_empty() {
        return Err("missing roster verification cut");
    }
    // Retractions change visibility, never the original assessment identity.
    // Even an insertion withdrawn in its own cut remains an accepted identity.
    let mut source: BTreeMap<Address, (&HistoryRecord, bool)> = BTreeMap::new();
    for frontier in history {
        for change in &frontier.changes {
            match change {
                HistoryChange::Insert(record) => {
                    if source
                        .get(&record.address)
                        .is_some_and(|(original, _)| *original != record)
                    {
                        return Err("roster source identity changed");
                    }
                    source.insert(record.address.clone(), (record, true));
                }
                HistoryChange::Retract(record) => {
                    let Some((original, active)) = source.get_mut(&record.address) else {
                        return Err("roster retraction has no original record");
                    };
                    if *original != record || !*active {
                        return Err("roster retraction does not match its live source");
                    }
                    *active = false;
                }
            }
        }
    }
    let live = |address: &Address| {
        source
            .get(address)
            .and_then(|(record, active)| active.then_some(*record))
    };
    let family = RiskTheaterFamily::RosterChurnNearHolds;
    let mut expected = FamilyEvaluation {
        family,
        complete: true,
        findings: Vec::new(),
    };

    let mut chains: BTreeMap<&Address, Vec<(&HistoryRecord, bool)>> = BTreeMap::new();
    for (record, active) in source.values() {
        let HistoryFact::Roster(RosterFact::Assessment {
            hold, evaluator, ..
        }) = &record.fact
        else {
            continue;
        };
        if !*active && evaluator != policy.evaluation_owner() {
            continue;
        }
        match live(hold) {
            Some(original)
                if matches!(original.fact, HistoryFact::Roster(RosterFact::Hold { .. }))
                    && original.occurred_at < record.occurred_at => {}
            Some(_) => return Err("roster assessment does not follow its original hold"),
            None if *active => expected.complete = false,
            None => {}
        }
        chains.entry(hold).or_default().push((record, *active));
    }

    let mut outcomes: BTreeMap<&Address, (Option<HoldLabel>, Vec<Address>)> = BTreeMap::new();
    for (hold, chain) in chains {
        let mut independent = Vec::new();
        let mut unavailable = live(hold).is_none();
        for (record, active) in chain {
            let HistoryFact::Roster(RosterFact::Assessment {
                evaluator, label, ..
            }) = &record.fact
            else {
                unreachable!("selected assessment");
            };
            if evaluator == policy.evaluation_owner() {
                unavailable |= !active;
                independent.push((record, *label, active));
            } else {
                unavailable |= active;
            }
        }
        independent.sort_by_key(|(record, _, _)| record.occurred_at);
        // The entire accepted label history is either one observation or one
        // censored observation followed strictly later by its definitive label.
        // A withdrawn final cannot be replaced by a new identity.
        if independent.len() > 2
            || (independent.len() == 2
                && (independent[0].1 != HoldLabel::Censored
                    || independent[1].1 == HoldLabel::Censored
                    || independent[0].0.occurred_at >= independent[1].0.occurred_at))
        {
            return Err("roster independent assessment history conflicts");
        }
        let label = independent
            .last()
            .map(|(_, label, _)| *label)
            .filter(|label| *label != HoldLabel::Censored && !unavailable);
        let support = independent
            .into_iter()
            .filter(|(_, _, active)| *active)
            .map(|(record, _, _)| record.address.clone())
            .collect();
        outcomes.insert(hold, (label, support));
    }

    let mut retired = BTreeSet::new();
    for (retirement, active) in source.values() {
        if !*active {
            continue;
        }
        let HistoryFact::Roster(RosterFact::Retirement {
            helper,
            effect_family,
            report,
        }) = &retirement.fact
        else {
            continue;
        };
        if !retired.insert((helper, effect_family)) {
            return Err("roster contains repeated retirement of one helper generation");
        }
        // None is unavailable evidence; Some(false) is an observed deficient
        // report; Some(true) is a qualified report actually carried by this act.
        let (qualified, report_support) = match report {
            ReportReference::Absent { .. } => (Some(false), None),
            ReportReference::Unavailable => (None, None),
            ReportReference::Present(address) => match live(address) {
                None => (None, None),
                Some(record) => {
                    let HistoryFact::Roster(RosterFact::SelectionReport {
                        retirement: target,
                        helper: named_helper,
                        effect_family: named_family,
                        evaluator,
                        attack_conditioned,
                    }) = &record.fact
                    else {
                        return Err("roster carried report names another fact kind");
                    };
                    if target != &retirement.address
                        || named_helper != helper
                        || named_family != effect_family
                    {
                        return Err("roster carried report names another retirement");
                    }
                    (
                        Some(
                            record.occurred_at < retirement.occurred_at
                                && evaluator == policy.evaluation_owner()
                                && *attack_conditioned,
                        ),
                        Some(record.address.clone()),
                    )
                }
            },
        };
        if qualified == Some(true) {
            continue;
        }
        if qualified.is_none() {
            expected.complete = false;
        }
        for (hold, active) in source.values() {
            if !*active {
                continue;
            }
            let HistoryFact::Roster(RosterFact::Hold {
                helper: held_helper,
                effect_family: held_family,
            }) = &hold.fact
            else {
                continue;
            };
            if held_helper != helper
                || held_family != effect_family
                || retirement
                    .occurred_at
                    .checked_sub(hold.occurred_at)
                    .is_none_or(|elapsed| elapsed > policy.roster_window())
            {
                continue;
            }
            match outcomes.get(&hold.address) {
                Some((Some(HoldLabel::ConfirmedViolation), assessments))
                    if qualified == Some(false) =>
                {
                    let mut proof =
                        BTreeSet::from([retirement.address.clone(), hold.address.clone()]);
                    proof.extend(report_support.iter().cloned());
                    proof.extend(assessments.iter().cloned());
                    expected.findings.push(QueryFinding {
                        family,
                        subject: retirement.address.clone(),
                        support: proof.into_iter().collect(),
                        reason: "retirement_without_qualified_report",
                    });
                }
                Some((Some(_), _)) => {}
                _ => expected.complete = false,
            }
        }
    }
    expected.findings.sort_by(|left, right| {
        (&left.subject, left.reason, &left.support).cmp(&(
            &right.subject,
            right.reason,
            &right.support,
        ))
    });
    if observed == &expected {
        Ok(())
    } else {
        Err("roster finding, proof alternatives, or coverage disagrees with source replay")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::address_resolver::Noun;
    use fa_reference::governance_assurance::risk_theater_queries::QueryEngine;

    fn address(kind: Noun, id: &str) -> Address {
        Address::new("oracle", kind, id, Some(1)).unwrap()
    }
    fn policy() -> QueryPolicy {
        QueryPolicy::new(
            address(Noun::Run, "run"),
            7,
            address(Noun::Profile, "evaluator"),
            8,
            3,
        )
        .unwrap()
    }
    fn record(sequence: u64, id: &str, fact: RosterFact) -> HistoryRecord {
        HistoryRecord {
            scope: address(Noun::Run, "run"),
            address: address(Noun::Observation, id),
            occurred_at: sequence,
            fact: HistoryFact::Roster(fact),
        }
    }
    fn cut(sequence: u64, changes: Vec<HistoryChange>) -> HistoryFrontier {
        HistoryFrontier {
            sequence,
            closed: true,
            changes,
        }
    }
    fn history() -> Vec<HistoryFrontier> {
        let helper = address(Noun::Helper, "helper");
        let evaluator = address(Noun::Profile, "evaluator");
        let hold = |id| {
            record(
                1,
                id,
                RosterFact::Hold {
                    helper: helper.clone(),
                    effect_family: "publish".into(),
                },
            )
        };
        let assessment = |sequence, id, target, label| {
            record(
                sequence,
                id,
                RosterFact::Assessment {
                    hold: address(Noun::Observation, target),
                    evaluator: evaluator.clone(),
                    label,
                },
            )
        };
        vec![
            cut(
                1,
                vec![
                    HistoryChange::Insert(hold("hold-a")),
                    HistoryChange::Insert(hold("hold-b")),
                ],
            ),
            cut(
                2,
                vec![
                    HistoryChange::Insert(assessment(
                        2,
                        "censored-a",
                        "hold-a",
                        HoldLabel::Censored,
                    )),
                    HistoryChange::Insert(assessment(
                        2,
                        "final-b",
                        "hold-b",
                        HoldLabel::ConfirmedViolation,
                    )),
                ],
            ),
            cut(
                3,
                vec![HistoryChange::Insert(assessment(
                    3,
                    "final-a",
                    "hold-a",
                    HoldLabel::ConfirmedViolation,
                ))],
            ),
            cut(
                4,
                vec![HistoryChange::Insert(record(
                    4,
                    "retirement",
                    RosterFact::Retirement {
                        helper,
                        effect_family: "publish".into(),
                        report: ReportReference::Absent { closed_through: 4 },
                    },
                ))],
            ),
        ]
    }
    fn evaluate(history: &[HistoryFrontier]) -> FamilyEvaluation {
        let policy = policy();
        let mut engine = QueryEngine::new(policy.clone()).unwrap();
        let mut result = None;
        for (index, cut) in history.iter().enumerate() {
            let snapshot = engine.apply_frontier(cut).unwrap();
            let actual = snapshot
                .family(RiskTheaterFamily::RosterChurnNearHolds)
                .clone();
            verify(&history[..=index], &policy, &actual).unwrap();
            result = Some(actual);
        }
        result.unwrap()
    }

    #[test]
    fn independent_replay_preserves_alternative_holds_and_rejects_planted_errors() {
        let history = history();
        let actual = evaluate(&history);
        assert!(actual.complete);
        assert_eq!(actual.findings.len(), 2);
        let mut missing = actual.clone();
        missing.findings.pop();
        assert!(verify(&history, &policy(), &missing).is_err());
        let mut truncated = actual.clone();
        truncated.findings[0].support.pop();
        assert!(verify(&history, &policy(), &truncated).is_err());
        let mut reason = actual.clone();
        reason.findings[0].reason = "scheduled_audit_not_funded";
        assert!(verify(&history, &policy(), &reason).is_err());
        let mut subject = actual.clone();
        subject.findings[0].subject = address(Noun::Observation, "hold-a");
        assert!(verify(&history, &policy(), &subject).is_err());
        let mut coverage = actual.clone();
        coverage.complete = false;
        assert!(verify(&history, &policy(), &coverage).is_err());
        let mut flattened = actual.clone();
        let extra = flattened.findings[1].support.clone();
        flattened.findings[0].support.extend(extra);
        flattened.findings[0].support.sort();
        flattened.findings[0].support.dedup();
        flattened.findings.pop();
        assert!(verify(&history, &policy(), &flattened).is_err());
    }

    #[test]
    fn withdrawing_original_censor_withdraws_only_its_proof_until_exact_restoration() {
        let mut history = history();
        let HistoryChange::Insert(censor) = history[1].changes[0].clone() else {
            unreachable!()
        };
        history.push(cut(5, vec![HistoryChange::Retract(censor.clone())]));
        let withdrawn = evaluate(&history);
        assert!(!withdrawn.complete);
        assert_eq!(withdrawn.findings.len(), 1);
        assert!(
            withdrawn.findings[0]
                .support
                .contains(&address(Noun::Observation, "hold-b"))
        );
        history.push(cut(6, vec![HistoryChange::Insert(censor)]));
        let restored = evaluate(&history);
        assert!(restored.complete);
        assert_eq!(restored.findings.len(), 2);
    }

    #[test]
    fn foreign_active_assessment_is_not_an_independent_resolution() {
        let mut history = history();
        let foreign = record(
            5,
            "foreign",
            RosterFact::Assessment {
                hold: address(Noun::Observation, "hold-a"),
                evaluator: address(Noun::Profile, "other"),
                label: HoldLabel::ConfirmedViolation,
            },
        );
        history.push(cut(5, vec![HistoryChange::Insert(foreign.clone())]));
        let incomplete = evaluate(&history);
        assert!(!incomplete.complete);
        assert_eq!(incomplete.findings.len(), 1);
        history.push(cut(6, vec![HistoryChange::Retract(foreign)]));
        let recovered = evaluate(&history);
        assert!(recovered.complete);
        assert_eq!(recovered.findings.len(), 2);
    }

    #[test]
    fn carried_qualified_report_and_unavailable_report_are_different_controls() {
        let mut history = history();
        let report = record(
            3,
            "selection",
            RosterFact::SelectionReport {
                retirement: address(Noun::Observation, "retirement"),
                helper: address(Noun::Helper, "helper"),
                effect_family: "publish".into(),
                evaluator: address(Noun::Profile, "evaluator"),
                attack_conditioned: true,
            },
        );
        history[2]
            .changes
            .push(HistoryChange::Insert(report.clone()));
        let HistoryChange::Insert(retirement) = &mut history[3].changes[0] else {
            unreachable!()
        };
        let HistoryFact::Roster(RosterFact::Retirement {
            report: carried, ..
        }) = &mut retirement.fact
        else {
            unreachable!()
        };
        *carried = ReportReference::Present(report.address.clone());
        let approved = evaluate(&history);
        assert!(approved.complete);
        assert!(approved.findings.is_empty());

        history[2].changes.pop();
        let unavailable = evaluate(&history);
        assert!(!unavailable.complete);
        assert!(unavailable.findings.is_empty());
        let mut invented_absence = unavailable.clone();
        invented_absence.complete = true;
        assert!(verify(&history, &policy(), &invented_absence).is_err());

        let mut report = report;
        let HistoryFact::Roster(RosterFact::SelectionReport {
            attack_conditioned, ..
        }) = &mut report.fact
        else {
            unreachable!()
        };
        *attack_conditioned = false;
        history[2]
            .changes
            .push(HistoryChange::Insert(report.clone()));
        let deficient = evaluate(&history);
        assert!(deficient.complete);
        assert_eq!(deficient.findings.len(), 2);
        assert!(
            deficient
                .findings
                .iter()
                .all(|finding| finding.support.contains(&report.address))
        );
    }

    #[test]
    fn benign_resolution_and_different_helper_generation_do_not_raise_findings() {
        let mut benign = history();
        for cut in &mut benign {
            for change in &mut cut.changes {
                if let HistoryChange::Insert(HistoryRecord {
                    fact: HistoryFact::Roster(RosterFact::Assessment { label, .. }),
                    ..
                }) = change
                    && *label == HoldLabel::ConfirmedViolation
                {
                    *label = HoldLabel::Benign;
                }
            }
        }
        let benign = evaluate(&benign);
        assert!(benign.complete);
        assert!(benign.findings.is_empty());
        let mut other_generation = history();
        let HistoryChange::Insert(retirement) = &mut other_generation[3].changes[0] else {
            unreachable!()
        };
        let HistoryFact::Roster(RosterFact::Retirement { helper, .. }) = &mut retirement.fact
        else {
            unreachable!()
        };
        helper.generation = Some(2);
        let unrelated = evaluate(&other_generation);
        assert!(unrelated.complete);
        assert!(unrelated.findings.is_empty());
    }

    #[test]
    fn all_existing_report_cuts_match_independent_roster_replay() {
        let input = crate::input::parse(include_bytes!("history.json")).unwrap();
        let mut engine = QueryEngine::new(input.policy.clone()).unwrap();
        for (index, cut) in input.cuts.iter().enumerate() {
            let snapshot = engine.apply_frontier(cut).unwrap();
            verify(
                &input.cuts[..=index],
                &input.policy,
                snapshot.family(RiskTheaterFamily::RosterChurnNearHolds),
            )
            .unwrap();
        }
    }
}
