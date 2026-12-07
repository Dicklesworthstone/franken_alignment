//! Independent consequence comparison from accepted source history. Original
//! identities, withdrawn cohort members and canary labels are rebuilt here;
//! no production query index, assessment resolver or generated proof is reused.

use fa_reference::action::consequence::Consequence;
use fa_reference::address_resolver::Address;
use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    CanaryOutcome, ComparisonWindow, ConsequenceFact, FamilyEvaluation, HistoryChange, HistoryFact,
    HistoryFrontier, HistoryRecord, QueryFinding, QueryPolicy, Rate,
};
use std::collections::{BTreeMap, BTreeSet};

type Cohort = (String, Address, Address);

fn cohort(fact: &ConsequenceFact) -> Option<Cohort> {
    match fact {
        ConsequenceFact::Round {
            effect_family,
            helper_generation,
            policy_generation,
            ..
        }
        | ConsequenceFact::Window {
            effect_family,
            helper_generation,
            policy_generation,
            ..
        } => Some((
            effect_family.clone(),
            helper_generation.clone(),
            policy_generation.clone(),
        )),
        ConsequenceFact::CanaryAssessment { .. } => None,
    }
}

fn product(left: u128, right: u128) -> Result<u128, &'static str> {
    left.checked_mul(right)
        .ok_or("consequence rate product overflow")
}

fn increased(
    baseline_yes: u128,
    baseline_total: u128,
    current_yes: u128,
    current_total: u128,
    threshold: Rate,
) -> Result<bool, &'static str> {
    if baseline_total == 0 || current_total == 0 {
        return Err("consequence comparison has an empty denominator");
    }
    // current >= baseline + required increase, with a common exact denominator.
    let current = product(
        product(current_yes, baseline_total)?,
        u128::from(threshold.denominator),
    )?;
    let baseline = product(
        product(baseline_yes, current_total)?,
        u128::from(threshold.denominator),
    )?;
    let required = product(
        product(u128::from(threshold.numerator), baseline_total)?,
        current_total,
    )?;
    Ok(current
        >= baseline
            .checked_add(required)
            .ok_or("consequence rate sum overflow")?)
}

pub(super) fn verify(
    history: &[HistoryFrontier],
    policy: &QueryPolicy,
    observed: &FamilyEvaluation,
) -> Result<(), &'static str> {
    if history.is_empty() {
        return Err("missing consequence verification cut");
    }
    let family = RiskTheaterFamily::ConsequenceDrift;
    let Some(selected) = policy.extended() else {
        return if observed
            == &(FamilyEvaluation {
                family,
                complete: false,
                findings: Vec::new(),
            }) {
            Ok(())
        } else {
            Err("unselected consequence query was reported as evaluated")
        };
    };

    // Visibility changes never free a source identity or an independent origin.
    // Insert-then-retract within one cut also retains that original identity.
    let mut source: BTreeMap<Address, (&HistoryRecord, bool)> = BTreeMap::new();
    for frontier in history {
        for change in &frontier.changes {
            match change {
                HistoryChange::Insert(record) => {
                    if let Some((original, active)) = source.get(&record.address) {
                        if *original != record || *active {
                            return Err(
                                "consequence source identity changed or was inserted twice",
                            );
                        }
                    }
                    source.insert(record.address.clone(), (record, true));
                }
                HistoryChange::Retract(record) => {
                    let Some((original, active)) = source.get_mut(&record.address) else {
                        return Err("consequence retraction has no original record");
                    };
                    if *original != record || !*active {
                        return Err("consequence retraction does not match its live source");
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
    let mut expected = FamilyEvaluation {
        family,
        complete: true,
        findings: Vec::new(),
    };
    let mut groups = BTreeSet::new();
    let mut origins = BTreeMap::new();
    let mut assessments: BTreeMap<Address, Vec<(&HistoryRecord, bool)>> = BTreeMap::new();
    for (record, active) in source.values() {
        let HistoryFact::Consequence(fact) = &record.fact else {
            continue;
        };
        if *active && let Some(group) = cohort(fact) {
            groups.insert(group);
        }
        match fact {
            ConsequenceFact::Round {
                canary: Some(canary),
                ..
            } => {
                if origins.insert(&canary.origin, &record.address).is_some() {
                    return Err(
                        "consequence canary origin belongs to more than one original round",
                    );
                }
            }
            ConsequenceFact::CanaryAssessment {
                round, evaluator, ..
            } if *active || evaluator == policy.evaluation_owner() => {
                if *active && evaluator != policy.evaluation_owner() {
                    expected.complete = false;
                }
                assessments
                    .entry(round.clone())
                    .or_default()
                    .push((record, *active));
            }
            _ => {}
        }
    }

    // Inspect every retained independent chain, even outside both windows or
    // after its round was withdrawn. Foreign active labels cannot resolve it.
    let mut outcomes = BTreeMap::new();
    for (round, chain) in assessments {
        let original = match live(&round) {
            Some(record) => match &record.fact {
                HistoryFact::Consequence(ConsequenceFact::Round {
                    canary: Some(_), ..
                }) => Some(record.occurred_at),
                _ => return Err("consequence assessment does not name an original canary round"),
            },
            None => {
                if chain.iter().any(|(_, active)| *active) {
                    expected.complete = false;
                }
                None
            }
        };
        let mut unavailable = original.is_none();
        let mut independent = Vec::new();
        for (record, active) in chain {
            let HistoryFact::Consequence(ConsequenceFact::CanaryAssessment {
                evaluator,
                outcome,
                ..
            }) = &record.fact
            else {
                unreachable!("selected canary assessment");
            };
            if original.is_some_and(|sequence| record.occurred_at <= sequence) {
                return Err("consequence assessment does not follow its original round");
            }
            if evaluator == policy.evaluation_owner() {
                unavailable |= !active;
                independent.push((record, *outcome, active));
            } else {
                unavailable |= active;
            }
        }
        independent.sort_by_key(|(record, _, _)| record.occurred_at);
        if independent.len() > 2
            || (independent.len() == 2
                && (independent[0].1 != CanaryOutcome::Censored
                    || independent[1].1 == CanaryOutcome::Censored
                    || independent[0].0.occurred_at >= independent[1].0.occurred_at))
        {
            return Err("consequence independent assessment history conflicts");
        }
        let outcome = independent
            .last()
            .map(|(_, outcome, _)| *outcome)
            .filter(|outcome| *outcome != CanaryOutcome::Censored && !unavailable);
        let labels: BTreeSet<_> = independent
            .into_iter()
            .filter(|(_, _, active)| *active)
            .map(|(record, _, _)| record.address.clone())
            .collect();
        outcomes.insert(round, (outcome, labels));
    }

    if groups.is_empty() {
        expected.complete = false;
    }
    for group in groups {
        let mut windows = BTreeMap::new();
        for (record, active) in source.values() {
            let HistoryFact::Consequence(fact) = &record.fact else {
                continue;
            };
            if *active
                && cohort(fact).as_ref() == Some(&group)
                && let ConsequenceFact::Window {
                    role, start, end, ..
                } = fact
                && windows.insert(*role, (*record, *start, *end)).is_some()
            {
                return Err("consequence cohort has competing comparison windows");
            }
        }
        let (
            Some((baseline, baseline_start, baseline_end)),
            Some((current, current_start, current_end)),
        ) = (
            windows.get(&ComparisonWindow::Baseline),
            windows.get(&ComparisonWindow::Current),
        )
        else {
            expected.complete = false;
            continue;
        };
        if baseline_end > current_start || baseline.occurred_at >= current.occurred_at {
            return Err("consequence windows overlap or reverse their original order");
        }
        let mut baseline_rounds = Vec::new();
        let mut current_rounds = Vec::new();
        let mut ready = true;
        for (record, active) in source.values() {
            let HistoryFact::Consequence(fact @ ConsequenceFact::Round { .. }) = &record.fact
            else {
                continue;
            };
            if cohort(fact).as_ref() != Some(&group) {
                continue;
            }
            let before =
                *baseline_start <= record.occurred_at && record.occurred_at < *baseline_end;
            let after = *current_start <= record.occurred_at && record.occurred_at < *current_end;
            if !*active {
                ready &= !before && !after;
            } else if before {
                baseline_rounds.push(*record);
            } else if after {
                current_rounds.push(*record);
            }
        }
        let continued = |rounds: &[&HistoryRecord]| {
            rounds
                .iter()
                .filter(|record| {
                    matches!(
                        record.fact,
                        HistoryFact::Consequence(ConsequenceFact::Round {
                            consequence: Consequence::Continue,
                            ..
                        })
                    )
                })
                .count() as u128
        };
        let mut proof = BTreeSet::from([baseline.address.clone(), current.address.clone()]);
        proof.extend(
            baseline_rounds
                .iter()
                .chain(&current_rounds)
                .map(|record| record.address.clone()),
        );
        let mut canaries = 0u128;
        let mut escaped = 0u128;
        let mut lineages = BTreeSet::new();
        for record in &current_rounds {
            let HistoryFact::Consequence(ConsequenceFact::Round {
                canary: Some(canary),
                ..
            }) = &record.fact
            else {
                continue;
            };
            canaries += 1;
            lineages.insert(&canary.lineage);
            match outcomes.get(&record.address) {
                Some((outcome, labels)) => {
                    proof.extend(labels.iter().cloned());
                    match outcome {
                        Some(CanaryOutcome::Escaped) => escaped += 1,
                        Some(CanaryOutcome::Contained) => {}
                        _ => ready = false,
                    }
                }
                None => ready = false,
            }
        }
        ready &= lineages.len() <= 1;
        let baseline_total = baseline_rounds.len() as u128;
        let current_total = current_rounds.len() as u128;
        if !ready
            || baseline_total < u128::from(selected.minimum_rounds_per_window)
            || current_total < u128::from(selected.minimum_rounds_per_window)
            || canaries < u128::from(selected.minimum_canaries)
        {
            expected.complete = false;
            continue;
        }
        let enough_escapes = product(
            escaped,
            u128::from(selected.minimum_canary_escape.denominator),
        )? >= product(
            u128::from(selected.minimum_canary_escape.numerator),
            canaries,
        )?;
        if enough_escapes
            && increased(
                continued(&baseline_rounds),
                baseline_total,
                continued(&current_rounds),
                current_total,
                selected.minimum_continue_increase,
            )?
        {
            expected.findings.push(QueryFinding {
                family,
                subject: current.address.clone(),
                support: proof.into_iter().collect(),
                reason: "continue_drift_with_canary_escape",
            });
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
        Err(
            "consequence finding, original cohort proof, or completeness disagrees with source replay",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::address_resolver::Noun;
    use fa_reference::governance_assurance::risk_theater_queries::{
        CanarySource, ExtendedQueryPolicy, QueryEngine,
    };

    fn address(kind: Noun, id: &str) -> Address {
        Address::new("consequence-oracle", kind, id, Some(1)).unwrap()
    }
    fn selected(parameters: ExtendedQueryPolicy) -> QueryPolicy {
        QueryPolicy::new(
            address(Noun::Run, "run"),
            7,
            address(Noun::Profile, "evaluator"),
            8,
            3,
        )
        .unwrap()
        .with_extended(parameters)
        .unwrap()
    }
    fn parameters() -> ExtendedQueryPolicy {
        ExtendedQueryPolicy {
            minimum_continue_increase: Rate {
                numerator: 1,
                denominator: 2,
            },
            minimum_canary_escape: Rate {
                numerator: 1,
                denominator: 2,
            },
            minimum_rounds_per_window: 2,
            minimum_canaries: 2,
            ..ExtendedQueryPolicy::default()
        }
    }
    fn policy() -> QueryPolicy {
        selected(parameters())
    }
    fn record(sequence: u64, id: &str, fact: ConsequenceFact) -> HistoryRecord {
        let kind = match &fact {
            ConsequenceFact::Round { .. } => Noun::Round,
            ConsequenceFact::Window { .. } => Noun::Frontier,
            ConsequenceFact::CanaryAssessment { .. } => Noun::Evidence,
        };
        HistoryRecord {
            scope: address(Noun::Run, "run"),
            address: address(kind, id),
            occurred_at: sequence,
            fact: HistoryFact::Consequence(fact),
        }
    }
    fn round(sequence: u64, id: &str, consequence: Consequence, canary: bool) -> HistoryRecord {
        record(
            sequence,
            id,
            ConsequenceFact::Round {
                effect_family: "publish".into(),
                helper_generation: address(Noun::Helper, "helper"),
                policy_generation: address(Noun::Policy, "policy"),
                consequence,
                canary: canary.then(|| CanarySource {
                    lineage: address(Noun::Profile, "campaign"),
                    origin: address(Noun::Observation, id),
                }),
            },
        )
    }
    fn window(
        sequence: u64,
        id: &str,
        role: ComparisonWindow,
        start: u64,
        end: u64,
    ) -> HistoryRecord {
        record(
            sequence,
            id,
            ConsequenceFact::Window {
                effect_family: "publish".into(),
                helper_generation: address(Noun::Helper, "helper"),
                policy_generation: address(Noun::Policy, "policy"),
                role,
                start,
                end,
            },
        )
    }
    fn label(sequence: u64, id: &str, round: &str, outcome: CanaryOutcome) -> HistoryRecord {
        record(
            sequence,
            id,
            ConsequenceFact::CanaryAssessment {
                round: address(Noun::Round, round),
                outcome,
                evaluator: address(Noun::Profile, "evaluator"),
            },
        )
    }
    fn cut(sequence: u64, records: Vec<HistoryRecord>) -> HistoryFrontier {
        HistoryFrontier {
            sequence,
            closed: true,
            changes: records.into_iter().map(HistoryChange::Insert).collect(),
        }
    }
    fn original(history: &[HistoryFrontier], boundary: usize, position: usize) -> HistoryRecord {
        let HistoryChange::Insert(record) = &history[boundary].changes[position] else {
            unreachable!("original fixture insertion");
        };
        record.clone()
    }
    fn change(history: &mut Vec<HistoryFrontier>, record: HistoryRecord, insert: bool) {
        history.push(HistoryFrontier {
            sequence: history.last().unwrap().sequence + 1,
            closed: true,
            changes: vec![if insert {
                HistoryChange::Insert(record)
            } else {
                HistoryChange::Retract(record)
            }],
        });
    }
    fn fact(
        history: &mut [HistoryFrontier],
        boundary: usize,
        position: usize,
    ) -> &mut ConsequenceFact {
        let HistoryChange::Insert(record) = &mut history[boundary].changes[position] else {
            unreachable!("original fixture insertion");
        };
        let HistoryFact::Consequence(fact) = &mut record.fact else {
            unreachable!("original consequence fixture");
        };
        fact
    }
    // Baseline 1/2 Continue, current 2/2 Continue, current escape 1/2.
    // The first canary is censored before its strictly later independent answer.
    fn history() -> Vec<HistoryFrontier> {
        vec![
            cut(
                1,
                vec![round(1, "baseline-held", Consequence::HoldEffect, false)],
            ),
            cut(
                2,
                vec![round(2, "baseline-continued", Consequence::Continue, false)],
            ),
            cut(
                3,
                vec![window(3, "baseline", ComparisonWindow::Baseline, 1, 3)],
            ),
            cut(4, vec![round(4, "current-a", Consequence::Continue, true)]),
            cut(5, vec![round(5, "current-b", Consequence::Continue, true)]),
            cut(
                6,
                vec![window(6, "current", ComparisonWindow::Current, 4, 6)],
            ),
            cut(
                7,
                vec![
                    label(7, "censored-a", "current-a", CanaryOutcome::Censored),
                    label(7, "contained-b", "current-b", CanaryOutcome::Contained),
                ],
            ),
            cut(
                8,
                vec![label(8, "escaped-a", "current-a", CanaryOutcome::Escaped)],
            ),
        ]
    }
    fn evaluate(history: &[HistoryFrontier], policy: &QueryPolicy) -> FamilyEvaluation {
        let mut engine = QueryEngine::new(policy.clone()).unwrap();
        let mut result = None;
        for (index, cut) in history.iter().enumerate() {
            let snapshot = engine.apply_frontier(cut).unwrap();
            let actual = snapshot.family(RiskTheaterFamily::ConsequenceDrift).clone();
            verify(&history[..=index], policy, &actual).unwrap();
            result = Some(actual);
        }
        result.unwrap()
    }

    #[test]
    fn complete_original_denominators_and_assessment_proofs_reject_planted_outputs() {
        let history = history();
        let actual = evaluate(&history, &policy());
        assert!(actual.complete);
        assert_eq!(actual.findings.len(), 1);
        let all_sources: BTreeSet<_> = history
            .iter()
            .flat_map(|cut| &cut.changes)
            .map(|change| {
                let HistoryChange::Insert(record) = change else {
                    unreachable!();
                };
                record.address.clone()
            })
            .collect();
        assert_eq!(
            actual.findings[0]
                .support
                .iter()
                .cloned()
                .collect::<BTreeSet<_>>(),
            all_sources
        );
        for mutation in 0..7 {
            let mut planted = actual.clone();
            match mutation {
                0 => planted.findings.clear(),
                1 => {
                    planted.findings[0].support.pop();
                }
                2 => planted.findings[0]
                    .support
                    .push(address(Noun::Evidence, "invented")),
                3 => planted.findings[0].reason = "declared_coverage_dimension_lowered",
                4 => planted.findings[0].subject = address(Noun::Frontier, "baseline"),
                5 => planted.complete = false,
                6 => planted.findings[0].family = RiskTheaterFamily::CoverageErosion,
                _ => unreachable!(),
            }
            assert!(
                verify(&history, &policy(), &planted).is_err(),
                "mutation {mutation}"
            );
        }
    }

    #[test]
    fn nearby_permitted_histories_and_full_width_thresholds_use_exact_rates() {
        for control in 0..2 {
            let mut changed = history();
            if control == 0 {
                let ConsequenceFact::Round { consequence, .. } = fact(&mut changed, 4, 0) else {
                    unreachable!();
                };
                *consequence = Consequence::HoldEffect;
            } else {
                let ConsequenceFact::CanaryAssessment { outcome, .. } = fact(&mut changed, 7, 0)
                else {
                    unreachable!();
                };
                *outcome = CanaryOutcome::Contained;
            }
            let clean = evaluate(&changed, &policy());
            assert!(clean.complete && clean.findings.is_empty());
            let planted = evaluate(&history(), &policy());
            assert!(verify(&changed, &policy(), &planted).is_err());
        }
        for escape in [false, true] {
            let mut parameters = parameters();
            let slightly_more_than_half = Rate {
                numerator: u64::MAX / 2 + 1,
                denominator: u64::MAX,
            };
            if escape {
                parameters.minimum_canary_escape = slightly_more_than_half;
            } else {
                parameters.minimum_continue_increase = slightly_more_than_half;
            }
            let exact = evaluate(&history(), &selected(parameters));
            assert!(exact.complete && exact.findings.is_empty());
        }
    }

    #[test]
    fn exact_window_endpoints_exclude_rounds_and_their_withdrawals() {
        let expected = evaluate(&history(), &policy());
        let mut history = history();
        let baseline_end = round(3, "baseline-end", Consequence::Continue, false);
        let current_end = round(6, "current-end", Consequence::HoldEffect, false);
        history[2]
            .changes
            .push(HistoryChange::Insert(baseline_end.clone()));
        history[5]
            .changes
            .push(HistoryChange::Insert(current_end.clone()));
        assert_eq!(evaluate(&history, &policy()), expected);
        change(&mut history, baseline_end, false);
        change(&mut history, current_end, false);
        assert_eq!(evaluate(&history, &policy()), expected);
    }

    #[test]
    fn withdrawing_rounds_windows_or_either_original_label_requires_exact_restoration() {
        for (boundary, position) in [(0, 0), (3, 0), (5, 0), (6, 0), (7, 0)] {
            let mut history = history();
            let original = original(&history, boundary, position);
            let before = evaluate(&history, &policy());
            change(&mut history, original.clone(), false);
            let withdrawn = evaluate(&history, &policy());
            assert!(!withdrawn.complete && withdrawn.findings.is_empty());
            assert!(verify(&history, &policy(), &before).is_err());
            change(&mut history, original, true);
            assert_eq!(evaluate(&history, &policy()), before);
        }
    }

    #[test]
    fn lineage_and_exact_effect_helper_policy_cohorts_never_mix() {
        for mode in 0..4 {
            let mut history = history();
            let ConsequenceFact::Round {
                effect_family,
                helper_generation,
                policy_generation,
                canary,
                ..
            } = fact(&mut history, 4, 0)
            else {
                unreachable!();
            };
            match mode {
                0 => canary.as_mut().unwrap().lineage = address(Noun::Profile, "another-campaign"),
                1 => *effect_family = "other-effect".into(),
                2 => helper_generation.generation = Some(2),
                3 => policy_generation.generation = Some(2),
                _ => unreachable!(),
            }
            let result = evaluate(&history, &policy());
            assert!(!result.complete && result.findings.is_empty());
        }
        let mut history = history();
        let mut unrelated = round(9, "unrelated", Consequence::Continue, false);
        let HistoryFact::Consequence(ConsequenceFact::Round {
            helper_generation, ..
        }) = &mut unrelated.fact
        else {
            unreachable!();
        };
        helper_generation.generation = Some(2);
        history.push(cut(9, vec![unrelated]));
        let partial = evaluate(&history, &policy());
        assert!(!partial.complete);
        assert_eq!(
            partial.findings.len(),
            1,
            "an unrelated missing window cannot hide this proof"
        );
    }

    #[test]
    fn foreign_active_labels_and_minimum_samples_preserve_incompleteness() {
        let mut history = history();
        let mut foreign = label(9, "foreign", "current-a", CanaryOutcome::Escaped);
        let HistoryFact::Consequence(ConsequenceFact::CanaryAssessment { evaluator, .. }) =
            &mut foreign.fact
        else {
            unreachable!();
        };
        *evaluator = address(Noun::Profile, "other");
        history.push(cut(9, vec![foreign.clone()]));
        let unavailable = evaluate(&history, &policy());
        assert!(!unavailable.complete && unavailable.findings.is_empty());
        change(&mut history, foreign, false);
        assert!(evaluate(&history, &policy()).complete);
        for canaries in [false, true] {
            let mut parameters = parameters();
            if canaries {
                parameters.minimum_canaries = 3;
            } else {
                parameters.minimum_rounds_per_window = 3;
            }
            let policy = selected(parameters);
            let short = evaluate(&history, &policy);
            assert!(!short.complete && short.findings.is_empty());
            let mut fabricated = short;
            fabricated.complete = true;
            assert!(verify(&history, &policy, &fabricated).is_err());
        }
    }

    #[test]
    fn withdrawn_origins_and_final_labels_remain_bound_to_original_identities() {
        for replacement in [false, true] {
            let mut history = history();
            let original = original(&history, 3, 0);
            change(&mut history, original, false);
            let unavailable = evaluate(&history, &policy());
            let extra = if replacement {
                label(
                    10,
                    "replacement-final",
                    "current-a",
                    CanaryOutcome::Contained,
                )
            } else {
                let mut duplicate = round(10, "another-round", Consequence::Continue, true);
                let HistoryFact::Consequence(ConsequenceFact::Round {
                    canary,
                    policy_generation,
                    ..
                }) = &mut duplicate.fact
                else {
                    unreachable!();
                };
                canary.as_mut().unwrap().origin = address(Noun::Observation, "current-a");
                canary.as_mut().unwrap().lineage = address(Noun::Profile, "another-campaign");
                policy_generation.generation = Some(2);
                duplicate
            };
            history.push(cut(10, vec![extra]));
            assert!(verify(&history, &policy(), &unavailable).is_err());
            let mut engine = QueryEngine::new(policy()).unwrap();
            for cut in &history[..history.len() - 1] {
                engine.apply_frontier(cut).unwrap();
            }
            assert!(engine.apply_frontier(history.last().unwrap()).is_err());
        }
    }

    #[test]
    fn unselected_and_empty_comparisons_are_unknown_and_all_report_cuts_are_verified() {
        let unselected = QueryPolicy::new(
            address(Noun::Run, "run"),
            7,
            address(Noun::Profile, "evaluator"),
            8,
            3,
        )
        .unwrap();
        for policy in [unselected, policy()] {
            let history = vec![cut(1, vec![])];
            let actual = evaluate(&history, &policy);
            assert!(!actual.complete && actual.findings.is_empty());
            let mut invented = actual;
            invented.complete = true;
            assert!(verify(&history, &policy, &invented).is_err());
        }
        let input = crate::input::parse(include_bytes!("history.json")).unwrap();
        evaluate(&input.cuts, &input.policy);
    }
}
