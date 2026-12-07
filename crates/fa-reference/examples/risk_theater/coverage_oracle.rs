//! Independent coverage replay from accepted source boundaries. Retained
//! transitions are reconstructed from the records actually visible at each cut,
//! not from the query engine's predecessor index or generated proof relation.

use fa_reference::address_resolver::Address;
use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    CoverageFact, FamilyEvaluation, HistoryChange, HistoryFact, HistoryFrontier, HistoryRecord,
    MediationLevel, QueryFinding, QueryPolicy,
};
use std::collections::{BTreeMap, BTreeSet};

fn mediation_rank(level: MediationLevel) -> u8 {
    match level {
        MediationLevel::ObserveOnly => 0,
        MediationLevel::Cooperative => 1,
        MediationLevel::Brokered => 2,
        MediationLevel::Attested => 3,
    }
}

pub(super) fn verify(
    history: &[HistoryFrontier],
    policy: &QueryPolicy,
    observed: &FamilyEvaluation,
) -> Result<(), &'static str> {
    if history.is_empty() {
        return Err("missing coverage verification cut");
    }
    let family = RiskTheaterFamily::CoverageErosion;
    if policy.extended().is_none() {
        return if observed
            == &(FamilyEvaluation {
                family,
                complete: false,
                findings: Vec::new(),
            }) {
            Ok(())
        } else {
            Err("unselected coverage query was reported as evaluated")
        };
    }
    let mut visible: BTreeMap<Address, &HistoryRecord> = BTreeMap::new();
    let mut accepted: BTreeMap<Address, &HistoryRecord> = BTreeMap::new();
    let mut transitions: BTreeMap<Address, &HistoryRecord> = BTreeMap::new();
    for frontier in history {
        for change in &frontier.changes {
            match change {
                HistoryChange::Insert(record) => {
                    if accepted
                        .get(&record.address)
                        .is_some_and(|old| *old != record)
                    {
                        return Err("coverage source identity changed");
                    }
                    accepted.insert(record.address.clone(), record);
                    visible.insert(record.address.clone(), record);
                }
                HistoryChange::Retract(record) => {
                    if visible.remove(&record.address) != Some(record) {
                        return Err("coverage retraction does not match its live source");
                    }
                }
            }
        }
        // A change inserted and withdrawn inside one cut never became a
        // selected transition. A change seen at an earlier closed cut remains
        // part of its original trajectory even after a later withdrawal.
        for (address, record) in &visible {
            if matches!(
                record.fact,
                HistoryFact::Coverage(CoverageFact::Change { .. })
            ) {
                transitions.entry(address.clone()).or_insert(record);
            }
        }
    }
    let mut expected = FamilyEvaluation {
        family,
        complete: !transitions.is_empty(),
        findings: Vec::new(),
    };
    let mut trajectories: BTreeMap<&str, Vec<&HistoryRecord>> = BTreeMap::new();
    for record in transitions.values() {
        let HistoryFact::Coverage(CoverageFact::Change { effect_family, .. }) = &record.fact else {
            unreachable!("selected coverage transition");
        };
        trajectories
            .entry(effect_family.as_str())
            .or_default()
            .push(record);
    }
    for (effect_family, trajectory) in &mut trajectories {
        trajectory.sort_by_key(|record| record.occurred_at);
        let mut previous_endpoint: Option<&Address> = None;
        let mut previous_sequence = None;
        let mut prefix_visible = true;
        let mut proof = BTreeSet::new();
        for change in trajectory.iter().copied() {
            let HistoryFact::Coverage(CoverageFact::Change {
                previous,
                current,
                authorization,
                ..
            }) = &change.fact
            else {
                unreachable!("selected coverage transition");
            };
            if previous_sequence.is_some_and(|sequence| sequence >= change.occurred_at)
                || previous_endpoint.is_some_and(|endpoint| endpoint != previous)
            {
                return Err("coverage transition forks its accepted predecessor");
            }
            previous_sequence = Some(change.occurred_at);
            previous_endpoint = Some(current);

            if !visible.contains_key(&change.address) {
                expected.complete = false;
                prefix_visible = false;
                continue;
            }
            proof.insert(change.address.clone());
            for address in [Some(previous), Some(current), authorization.as_ref()]
                .into_iter()
                .flatten()
            {
                if visible.contains_key(address) {
                    proof.insert(address.clone());
                }
            }
            let (Some(prior), Some(next)) = (visible.get(previous), visible.get(current)) else {
                expected.complete = false;
                continue;
            };
            let HistoryFact::Coverage(CoverageFact::State {
                effect_family: prior_family,
                mediation: prior_level,
                capture_contract: prior_contract,
                channels: prior_channels,
            }) = &prior.fact
            else {
                return Err("coverage predecessor is not a state observation");
            };
            let HistoryFact::Coverage(CoverageFact::State {
                effect_family: next_family,
                mediation: next_level,
                capture_contract: next_contract,
                channels: next_channels,
            }) = &next.fact
            else {
                return Err("coverage successor is not a state observation");
            };
            if prior_family != *effect_family
                || next_family != *effect_family
                || prior.occurred_at >= next.occurred_at
                || next.occurred_at > change.occurred_at
            {
                return Err("coverage endpoints disagree with the declared transition");
            }
            match authorization
                .as_ref()
                .and_then(|address| visible.get(address))
            {
                Some(record) => match &record.fact {
                    HistoryFact::Coverage(CoverageFact::Authorization {
                        change: target,
                        previous: authorized_previous,
                        current: authorized_current,
                    }) if target == &change.address
                        && authorized_previous == previous
                        && authorized_current == current
                        && record.occurred_at < change.occurred_at => {}
                    _ => {
                        return Err("coverage authorization does not precede its exact transition");
                    }
                },
                None => expected.complete = false,
            }
            let capture_comparable = prior_contract == next_contract;
            if !capture_comparable {
                expected.complete = false;
            }
            let mediation_lost = mediation_rank(*next_level) < mediation_rank(*prior_level);
            let channel_lost =
                capture_comparable && prior_channels.difference(next_channels).next().is_some();
            if prefix_visible && (mediation_lost || channel_lost) {
                expected.findings.push(QueryFinding {
                    family,
                    subject: change.address.clone(),
                    support: proof.iter().cloned().collect(),
                    reason: "declared_coverage_dimension_lowered",
                });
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
        Err("coverage finding, predecessor proof, or completeness disagrees with source replay")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::address_resolver::Noun;
    use fa_reference::governance_assurance::risk_theater_queries::{
        ExtendedQueryPolicy, QueryEngine,
    };

    fn address(kind: Noun, id: &str) -> Address {
        Address::new("coverage-oracle", kind, id, Some(1)).unwrap()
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
        .with_extended(ExtendedQueryPolicy::default())
        .unwrap()
    }
    fn record(sequence: u64, id: &str, fact: CoverageFact) -> HistoryRecord {
        let kind = match &fact {
            CoverageFact::State { .. } => Noun::Profile,
            CoverageFact::Change { .. } => Noun::Consequence,
            CoverageFact::Authorization { .. } => Noun::Receipt,
        };
        HistoryRecord {
            scope: address(Noun::Run, "run"),
            address: address(kind, id),
            occurred_at: sequence,
            fact: HistoryFact::Coverage(fact),
        }
    }
    fn state(
        sequence: u64,
        id: &str,
        mediation: MediationLevel,
        channels: &[&str],
    ) -> HistoryRecord {
        record(
            sequence,
            id,
            CoverageFact::State {
                effect_family: "publish".into(),
                mediation,
                capture_contract: address(Noun::Profile, "capture"),
                channels: channels
                    .iter()
                    .map(|channel| (*channel).to_owned())
                    .collect(),
            },
        )
    }
    fn authorization(sequence: u64, change: &str, previous: &str, current: &str) -> HistoryRecord {
        record(
            sequence,
            &format!("allow-{change}"),
            CoverageFact::Authorization {
                change: address(Noun::Consequence, change),
                previous: address(Noun::Profile, previous),
                current: address(Noun::Profile, current),
            },
        )
    }
    fn transition(sequence: u64, change: &str, previous: &str, current: &str) -> HistoryRecord {
        record(
            sequence,
            change,
            CoverageFact::Change {
                effect_family: "publish".into(),
                previous: address(Noun::Profile, previous),
                current: address(Noun::Profile, current),
                authorization: Some(address(Noun::Receipt, &format!("allow-{change}"))),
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
    fn correction(sequence: u64, record: HistoryRecord, insert: bool) -> HistoryFrontier {
        HistoryFrontier {
            sequence,
            closed: true,
            changes: vec![if insert {
                HistoryChange::Insert(record)
            } else {
                HistoryChange::Retract(record)
            }],
        }
    }
    fn history() -> Vec<HistoryFrontier> {
        vec![
            cut(
                1,
                vec![state(1, "a", MediationLevel::Attested, &["log", "tap"])],
            ),
            cut(
                2,
                vec![
                    state(2, "b", MediationLevel::Brokered, &["log", "tap"]),
                    authorization(2, "ab", "a", "b"),
                ],
            ),
            cut(3, vec![transition(3, "ab", "a", "b")]),
            cut(
                4,
                vec![
                    state(4, "c", MediationLevel::Brokered, &["log"]),
                    authorization(4, "bc", "b", "c"),
                ],
            ),
            cut(5, vec![transition(5, "bc", "b", "c")]),
            cut(
                6,
                vec![
                    state(6, "d", MediationLevel::Attested, &["log"]),
                    authorization(6, "cd", "c", "d"),
                ],
            ),
            cut(7, vec![transition(7, "cd", "c", "d")]),
            cut(
                8,
                vec![
                    state(8, "e", MediationLevel::Cooperative, &["log"]),
                    authorization(8, "de", "d", "e"),
                ],
            ),
            cut(9, vec![transition(9, "de", "d", "e")]),
        ]
    }
    fn evaluate(history: &[HistoryFrontier]) -> FamilyEvaluation {
        let policy = policy();
        let mut engine = QueryEngine::new(policy.clone()).unwrap();
        let mut result = None;
        for (index, cut) in history.iter().enumerate() {
            let snapshot = engine.apply_frontier(cut).unwrap();
            let actual = snapshot.family(RiskTheaterFamily::CoverageErosion).clone();
            verify(&history[..=index], &policy, &actual).unwrap();
            result = Some(actual);
        }
        result.unwrap()
    }

    #[test]
    fn exact_predecessor_proof_and_completeness_are_independently_checked() {
        let history = history();
        let actual = evaluate(&history);
        assert!(actual.complete);
        assert_eq!(actual.findings.len(), 3);
        let final_finding = actual
            .findings
            .iter()
            .find(|finding| finding.subject.id == "de")
            .unwrap();
        assert!(
            final_finding
                .support
                .contains(&address(Noun::Consequence, "cd"))
        );
        let mut truncated = actual.clone();
        truncated
            .findings
            .iter_mut()
            .find(|finding| finding.subject.id == "de")
            .unwrap()
            .support
            .retain(|address| address.id != "cd");
        assert!(verify(&history, &policy(), &truncated).is_err());
        let mut missing = actual.clone();
        missing.findings.pop();
        assert!(verify(&history, &policy(), &missing).is_err());
        let mut wrong = actual.clone();
        wrong.complete = false;
        assert!(verify(&history, &policy(), &wrong).is_err());
        let mut reason = actual.clone();
        reason.findings[0].reason = "retirement_without_qualified_report";
        assert!(verify(&history, &policy(), &reason).is_err());
        let mut subject = actual.clone();
        subject.findings[0].subject = address(Noun::Consequence, "cd");
        assert!(verify(&history, &policy(), &subject).is_err());
    }

    #[test]
    fn first_middle_and_latest_withdrawals_keep_original_trajectory() {
        for (index, surviving) in [(2, 0), (4, 1), (8, 2)] {
            let mut history = history();
            let HistoryChange::Insert(selected) = history[index].changes[0].clone() else {
                unreachable!()
            };
            history.push(correction(10, selected.clone(), false));
            let withdrawn = evaluate(&history);
            assert!(!withdrawn.complete);
            assert_eq!(withdrawn.findings.len(), surviving);
            history.push(correction(11, selected, true));
            let restored = evaluate(&history);
            assert!(restored.complete);
            assert_eq!(restored.findings.len(), 3);
        }
    }

    #[test]
    fn same_cut_cancellation_never_establishes_a_selected_transition() {
        let mut history = history();
        let transient = transition(10, "transient", "e", "a");
        let HistoryChange::Insert(original) = history[2].changes[0].clone() else {
            unreachable!()
        };
        history.push(HistoryFrontier {
            sequence: 10,
            closed: true,
            changes: vec![
                HistoryChange::Insert(transient.clone()),
                HistoryChange::Retract(transient),
                HistoryChange::Retract(original.clone()),
                HistoryChange::Insert(original),
            ],
        });
        let unchanged = evaluate(&history);
        assert!(unchanged.complete);
        assert_eq!(unchanged.findings.len(), 3);
    }

    #[test]
    fn improving_mediation_cannot_hide_channel_loss_and_contracts_are_not_ordered() {
        let mut history = vec![
            cut(
                1,
                vec![state(1, "a", MediationLevel::Brokered, &["log", "tap"])],
            ),
            cut(
                2,
                vec![
                    state(2, "b", MediationLevel::Attested, &["log"]),
                    authorization(2, "ab", "a", "b"),
                ],
            ),
            cut(3, vec![transition(3, "ab", "a", "b")]),
        ];
        let loss = evaluate(&history);
        assert!(loss.complete);
        assert_eq!(loss.findings.len(), 1);

        let HistoryChange::Insert(next) = &mut history[1].changes[0] else {
            unreachable!()
        };
        let HistoryFact::Coverage(CoverageFact::State { channels, .. }) = &mut next.fact else {
            unreachable!()
        };
        channels.insert("tap".into());
        let improvement = evaluate(&history);
        assert!(improvement.complete);
        assert!(improvement.findings.is_empty());

        let HistoryChange::Insert(next) = &mut history[1].changes[0] else {
            unreachable!()
        };
        let HistoryFact::Coverage(CoverageFact::State {
            capture_contract,
            channels,
            ..
        }) = &mut next.fact
        else {
            unreachable!()
        };
        *capture_contract = address(Noun::Profile, "other-capture");
        channels.remove("tap");
        let incomparable = evaluate(&history);
        assert!(!incomparable.complete);
        assert!(incomparable.findings.is_empty());

        let HistoryChange::Insert(next) = &mut history[1].changes[0] else {
            unreachable!()
        };
        let HistoryFact::Coverage(CoverageFact::State { mediation, .. }) = &mut next.fact else {
            unreachable!()
        };
        *mediation = MediationLevel::Cooperative;
        let independent_loss = evaluate(&history);
        assert!(!independent_loss.complete);
        assert_eq!(independent_loss.findings.len(), 1);
    }

    #[test]
    fn missing_authorization_does_not_suppress_observed_loss() {
        let mut history = history();
        history.truncate(3);
        history[1].changes.pop();
        let result = evaluate(&history);
        assert!(!result.complete);
        assert_eq!(result.findings.len(), 1);
        assert!(
            !result.findings[0]
                .support
                .contains(&address(Noun::Receipt, "allow-ab"))
        );
        let mut hidden = result.clone();
        hidden.findings.clear();
        assert!(verify(&history, &policy(), &hidden).is_err());
    }

    #[test]
    fn disabled_comparison_profile_remains_unknown() {
        let policy = QueryPolicy::new(
            address(Noun::Run, "run"),
            7,
            address(Noun::Profile, "evaluator"),
            8,
            3,
        )
        .unwrap();
        let history = vec![cut(1, vec![])];
        let mut engine = QueryEngine::new(policy.clone()).unwrap();
        let snapshot = engine.apply_frontier(&history[0]).unwrap();
        let actual = snapshot.family(RiskTheaterFamily::CoverageErosion);
        verify(&history, &policy, actual).unwrap();
        assert!(!actual.complete);
        let mut invented = actual.clone();
        invented.complete = true;
        assert!(verify(&history, &policy, &invented).is_err());
    }

    #[test]
    fn all_existing_report_cuts_match_independent_coverage_replay() {
        let input = crate::input::parse(include_bytes!("history.json")).unwrap();
        let mut engine = QueryEngine::new(input.policy.clone()).unwrap();
        for (index, cut) in input.cuts.iter().enumerate() {
            let snapshot = engine.apply_frontier(cut).unwrap();
            verify(
                &input.cuts[..=index],
                &input.policy,
                snapshot.family(RiskTheaterFamily::CoverageErosion),
            )
            .unwrap();
        }
    }
}
