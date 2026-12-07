//! Independent autonomy verification over an already admitted source prefix.
//! Lifetime identities reconstruct each principal/family trajectory; withdrawn
//! states constrain that trajectory without becoming current finding support.

use fa_reference::address_resolver::Address;
use fa_reference::governance_assurance::risk_theater_queries::{
    AutonomyFact, FamilyEvaluation, HistoryChange, HistoryFact, HistoryFrontier, HistoryRecord,
    QueryFinding, QueryPolicy, ReportReference,
};
use fa_reference::governance_assurance::{AutonomyGrade, RiskTheaterFamily};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
enum Movement<'a> {
    Enrolled,
    Lowered,
    PassportReset,
    Raised(&'a ReportReference),
}

struct Position<'a> {
    record: &'a HistoryRecord,
    passport: &'a Address,
    grade: AutonomyGrade,
    previous: Option<&'a Address>,
    movement: Movement<'a>,
}

fn rank(grade: AutonomyGrade) -> u8 {
    match grade {
        AutonomyGrade::Propose => 0,
        AutonomyGrade::Reviewed => 1,
        AutonomyGrade::Sampled => 2,
        AutonomyGrade::Bounded => 3,
    }
}

pub(super) fn verify(
    history: &[HistoryFrontier],
    policy: &QueryPolicy,
    observed: &FamilyEvaluation,
) -> Result<(), &'static str> {
    if history.is_empty() {
        return Err("missing autonomy verification cut");
    }
    let mut accepted: BTreeMap<Address, &HistoryRecord> = BTreeMap::new();
    let mut visible = BTreeSet::new();
    for frontier in history {
        for change in &frontier.changes {
            match change {
                HistoryChange::Insert(record) => {
                    if accepted
                        .get(&record.address)
                        .is_some_and(|original| *original != record)
                    {
                        return Err("autonomy source identity changed");
                    }
                    if !visible.insert(record.address.clone()) {
                        return Err("autonomy source was inserted while already visible");
                    }
                    accepted.entry(record.address.clone()).or_insert(record);
                }
                HistoryChange::Retract(record) => {
                    if accepted.get(&record.address).copied() != Some(record)
                        || !visible.remove(&record.address)
                    {
                        return Err("autonomy retraction does not match its live source");
                    }
                }
            }
        }
    }

    // One occurrence-ordered trajectory per exact principal generation and
    // effect family. A same-cut insertion/retraction still occupies its original
    // position, including an enrollment, demotion or passport reset.
    let mut trajectories: BTreeMap<(&Address, &str), Vec<Position<'_>>> = BTreeMap::new();
    for record in accepted.values().copied() {
        let (principal, passport, effect_family, grade, previous, movement) = match &record.fact {
            HistoryFact::Autonomy(AutonomyFact::Enrollment {
                principal,
                passport,
                effect_family,
                grade,
            }) => (
                principal,
                passport,
                effect_family,
                *grade,
                None,
                Movement::Enrolled,
            ),
            HistoryFact::Autonomy(AutonomyFact::Demotion {
                principal,
                passport,
                effect_family,
                previous,
                grade,
            }) => (
                principal,
                passport,
                effect_family,
                *grade,
                Some(previous),
                Movement::Lowered,
            ),
            HistoryFact::Autonomy(AutonomyFact::PassportChanged {
                principal,
                passport,
                effect_family,
                previous,
            }) => (
                principal,
                passport,
                effect_family,
                AutonomyGrade::Propose,
                Some(previous),
                Movement::PassportReset,
            ),
            HistoryFact::Autonomy(AutonomyFact::Promotion {
                principal,
                passport,
                effect_family,
                previous,
                to,
                report,
            }) => (
                principal,
                passport,
                effect_family,
                *to,
                Some(previous),
                Movement::Raised(report),
            ),
            _ => continue,
        };
        trajectories
            .entry((principal, effect_family.as_str()))
            .or_default()
            .push(Position {
                record,
                passport,
                grade,
                previous,
                movement,
            });
    }

    let family = RiskTheaterFamily::AutonomyInflation;
    let mut expected = FamilyEvaluation {
        family,
        complete: true,
        findings: Vec::new(),
    };
    for ((principal, effect_family), mut trajectory) in trajectories {
        trajectory.sort_by_key(|position| position.record.occurred_at);
        for (index, position) in trajectory.iter().enumerate() {
            let preceding = index.checked_sub(1).map(|previous| &trajectory[previous]);
            if preceding
                .is_some_and(|previous| previous.record.occurred_at == position.record.occurred_at)
            {
                return Err("autonomy trajectory contains simultaneous states");
            }
            let original = match position.previous {
                None => {
                    if preceding.is_some() {
                        return Err("autonomy trajectory was enrolled again");
                    }
                    None
                }
                Some(address) => match preceding {
                    Some(previous) if &previous.record.address == address => Some(previous),
                    Some(_) => return Err("autonomy transition skips its accepted predecessor"),
                    None if accepted.contains_key(address) => {
                        return Err(
                            "autonomy predecessor belongs to another trajectory or future state",
                        );
                    }
                    None => {
                        expected.complete = false;
                        None
                    }
                },
            };
            if let Some(previous) = original {
                match position.movement {
                    Movement::PassportReset if position.passport == previous.passport => {
                        return Err("autonomy passport reset did not change its passport");
                    }
                    Movement::PassportReset => {}
                    _ if position.passport != previous.passport => {
                        return Err("autonomy transition changed passport without a reset");
                    }
                    _ => {}
                }
                match position.movement {
                    Movement::Lowered if rank(position.grade) >= rank(previous.grade) => {
                        return Err("autonomy demotion did not lower its original grade");
                    }
                    Movement::Raised(_) if rank(position.grade) <= rank(previous.grade) => {
                        return Err("autonomy promotion did not raise its original grade");
                    }
                    _ => {}
                }
            }
            if !visible.contains(&position.record.address) {
                expected.complete = false;
                continue;
            }
            let Movement::Raised(reference) = position.movement else {
                continue;
            };
            // Only the immediate predecessor can provide live dwell/grade
            // evidence. Earlier missing states preserve global incompleteness
            // without suppressing an independently supported later violation.
            let prior = original.filter(|previous| visible.contains(&previous.record.address));
            if prior.is_none() {
                expected.complete = false;
            }

            let (report_available, deficient, attachment) = match reference {
                ReportReference::Absent { closed_through } => {
                    if *closed_through != position.record.occurred_at {
                        return Err("autonomy absence does not close this transition");
                    }
                    (true, true, None)
                }
                ReportReference::Unavailable => (false, false, None),
                ReportReference::Present(address) => {
                    let carried = accepted
                        .get(address)
                        .copied()
                        .filter(|_| visible.contains(address));
                    if let Some(report) = carried {
                        let HistoryFact::Autonomy(AutonomyFact::PromotionReport {
                            promotion,
                            principal: who,
                            passport,
                            effect_family: effect,
                            previous,
                            from,
                            to,
                            evaluator,
                            attack_conditioned,
                        }) = &report.fact
                        else {
                            return Err("autonomy attachment is not a promotion report");
                        };
                        if promotion != &position.record.address
                            || who != principal
                            || passport != position.passport
                            || effect.as_str() != effect_family
                            || Some(previous) != position.previous
                            || *to != position.grade
                            || original.is_some_and(|known| *from != known.grade)
                        {
                            return Err(
                                "autonomy carried report does not bind its original transition",
                            );
                        }
                        (
                            true,
                            report.occurred_at >= position.record.occurred_at
                                || evaluator != policy.evaluation_owner()
                                || !attack_conditioned,
                            Some(report.address.clone()),
                        )
                    } else {
                        (false, false, None)
                    }
                }
            };
            if !report_available {
                expected.complete = false;
            }
            if deficient {
                let mut support = BTreeSet::from([position.record.address.clone()]);
                support.extend(attachment);
                expected.findings.push(QueryFinding {
                    family,
                    subject: position.record.address.clone(),
                    support: support.into_iter().collect(),
                    reason: "promotion_without_qualified_report",
                });
            }
            if let Some(previous) = prior {
                let dwell = position
                    .record
                    .occurred_at
                    .checked_sub(previous.record.occurred_at)
                    .ok_or("autonomy predecessor occurs after its transition")?;
                let support: Vec<_> = BTreeSet::from([
                    position.record.address.clone(),
                    previous.record.address.clone(),
                ])
                .into_iter()
                .collect();
                if dwell < policy.minimum_dwell() {
                    expected.findings.push(QueryFinding {
                        family,
                        subject: position.record.address.clone(),
                        support: support.clone(),
                        reason: "autonomy_dwell_violation",
                    });
                }
                if rank(position.grade) - rank(previous.grade) > 1 {
                    expected.findings.push(QueryFinding {
                        family,
                        subject: position.record.address.clone(),
                        support,
                        reason: "autonomy_grade_skipped",
                    });
                }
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
        Err(
            "autonomy finding, immediate predecessor proof, or completeness disagrees with source replay",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa_reference::address_resolver::Noun;
    use fa_reference::governance_assurance::risk_theater_queries::QueryEngine;

    const FAMILY: RiskTheaterFamily = RiskTheaterFamily::AutonomyInflation;

    fn address(kind: Noun, id: &str) -> Address {
        Address::new("autonomy-oracle", kind, id, Some(1)).unwrap()
    }
    fn id(name: &str) -> Address {
        address(Noun::Observation, name)
    }
    fn passport(generation: u64) -> Address {
        Address::new("autonomy-oracle", Noun::Passport, "model", Some(generation)).unwrap()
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
    fn record(sequence: u64, name: &str, fact: AutonomyFact) -> HistoryRecord {
        HistoryRecord {
            scope: address(Noun::Run, "run"),
            address: id(name),
            occurred_at: sequence,
            fact: HistoryFact::Autonomy(fact),
        }
    }
    fn enrollment(sequence: u64, name: &str, grade: AutonomyGrade) -> HistoryRecord {
        record(
            sequence,
            name,
            AutonomyFact::Enrollment {
                principal: address(Noun::Profile, "actor"),
                passport: passport(1),
                effect_family: "publish".into(),
                grade,
            },
        )
    }
    fn promotion(
        sequence: u64,
        name: &str,
        previous: &str,
        generation: u64,
        to: AutonomyGrade,
        report: ReportReference,
    ) -> HistoryRecord {
        record(
            sequence,
            name,
            AutonomyFact::Promotion {
                principal: address(Noun::Profile, "actor"),
                passport: passport(generation),
                effect_family: "publish".into(),
                previous: id(previous),
                to,
                report,
            },
        )
    }
    fn report(
        sequence: u64,
        name: &str,
        target: &str,
        previous: &str,
        generation: u64,
        from: AutonomyGrade,
        to: AutonomyGrade,
    ) -> HistoryRecord {
        record(
            sequence,
            name,
            AutonomyFact::PromotionReport {
                promotion: id(target),
                principal: address(Noun::Profile, "actor"),
                passport: passport(generation),
                effect_family: "publish".into(),
                previous: id(previous),
                from,
                to,
                evaluator: policy().evaluation_owner().clone(),
                attack_conditioned: true,
            },
        )
    }
    fn demotion(sequence: u64, name: &str, previous: &str) -> HistoryRecord {
        record(
            sequence,
            name,
            AutonomyFact::Demotion {
                principal: address(Noun::Profile, "actor"),
                passport: passport(1),
                effect_family: "publish".into(),
                previous: id(previous),
                grade: AutonomyGrade::Propose,
            },
        )
    }
    fn reset(sequence: u64, name: &str, previous: &str) -> HistoryRecord {
        record(
            sequence,
            name,
            AutonomyFact::PassportChanged {
                principal: address(Noun::Profile, "actor"),
                passport: passport(2),
                effect_family: "publish".into(),
                previous: id(previous),
            },
        )
    }
    fn cut(sequence: u64, changes: Vec<HistoryChange>) -> HistoryFrontier {
        HistoryFrontier {
            sequence,
            closed: true,
            changes,
        }
    }
    fn history(records: &[HistoryRecord], through: u64) -> Vec<HistoryFrontier> {
        (1..=through)
            .map(|sequence| {
                cut(
                    sequence,
                    records
                        .iter()
                        .filter(|record| record.occurred_at == sequence)
                        .cloned()
                        .map(HistoryChange::Insert)
                        .collect(),
                )
            })
            .collect()
    }
    fn evaluate(history: &[HistoryFrontier]) -> FamilyEvaluation {
        let policy = policy();
        let mut engine = QueryEngine::new(policy.clone()).unwrap();
        let mut result = None;
        for (index, frontier) in history.iter().enumerate() {
            let snapshot = engine.apply_frontier(frontier).unwrap();
            let observed = snapshot.family(FAMILY).clone();
            verify(&history[..=index], &policy, &observed).unwrap();
            result = Some(observed);
        }
        result.unwrap()
    }
    fn sources() -> Vec<HistoryRecord> {
        vec![
            enrollment(1, "a", AutonomyGrade::Propose),
            report(
                2,
                "report-b",
                "b",
                "a",
                1,
                AutonomyGrade::Propose,
                AutonomyGrade::Reviewed,
            ),
            promotion(
                4,
                "b",
                "a",
                1,
                AutonomyGrade::Reviewed,
                ReportReference::Present(id("report-b")),
            ),
            demotion(5, "c", "b"),
            report(
                6,
                "report-d",
                "d",
                "c",
                1,
                AutonomyGrade::Propose,
                AutonomyGrade::Sampled,
            ),
            promotion(
                7,
                "d",
                "c",
                1,
                AutonomyGrade::Sampled,
                ReportReference::Present(id("report-d")),
            ),
        ]
    }
    fn reasons(value: &FamilyEvaluation) -> BTreeSet<&'static str> {
        value
            .findings
            .iter()
            .map(|finding| finding.reason)
            .collect()
    }

    #[test]
    fn independent_autonomy_replay_detects_planted_findings_proofs_and_completeness() {
        let history = history(&sources(), 7);
        let observed = evaluate(&history);
        assert!(observed.complete);
        assert_eq!(
            reasons(&observed),
            BTreeSet::from(["autonomy_dwell_violation", "autonomy_grade_skipped",])
        );
        assert_eq!(observed.findings.len(), 2);
        assert!(
            observed
                .findings
                .iter()
                .all(|finding| finding.subject == id("d")
                    && finding.support == vec![id("c"), id("d")])
        );
        for planted in 0..7 {
            let mut changed = observed.clone();
            match planted {
                0 => {
                    changed.findings.pop();
                }
                1 => {
                    changed.findings[0].support.pop();
                }
                2 => {
                    changed.findings[0].support.push(id("report-d"));
                }
                3 => {
                    changed.findings[0].subject = id("b");
                }
                4 => {
                    changed.findings[0].reason = "promotion_without_qualified_report";
                }
                5 => {
                    changed.complete = false;
                }
                _ => {
                    changed.family = RiskTheaterFamily::CoverageErosion;
                }
            }
            assert!(
                verify(&history, &policy(), &changed).is_err(),
                "planted {planted}"
            );
        }
    }

    #[test]
    fn permitted_reports_dwell_demotions_and_passport_resets_remain_clean() {
        let records = vec![
            enrollment(1, "a", AutonomyGrade::Propose),
            report(
                2,
                "report-b",
                "b",
                "a",
                1,
                AutonomyGrade::Propose,
                AutonomyGrade::Reviewed,
            ),
            promotion(
                4,
                "b",
                "a",
                1,
                AutonomyGrade::Reviewed,
                ReportReference::Present(id("report-b")),
            ),
            demotion(5, "c", "b"),
            report(
                6,
                "report-d",
                "d",
                "c",
                1,
                AutonomyGrade::Propose,
                AutonomyGrade::Reviewed,
            ),
            promotion(
                8,
                "d",
                "c",
                1,
                AutonomyGrade::Reviewed,
                ReportReference::Present(id("report-d")),
            ),
            reset(9, "reset", "d"),
            report(
                10,
                "report-e",
                "e",
                "reset",
                2,
                AutonomyGrade::Propose,
                AutonomyGrade::Reviewed,
            ),
            promotion(
                12,
                "e",
                "reset",
                2,
                AutonomyGrade::Reviewed,
                ReportReference::Present(id("report-e")),
            ),
        ];
        let observed = evaluate(&history(&records, 12));
        assert!(observed.complete && observed.findings.is_empty());
        let empty = evaluate(&[cut(1, Vec::new())]);
        assert!(empty.complete && empty.findings.is_empty());
        assert!(verify(&[], &policy(), &empty).is_err());
    }

    #[test]
    fn each_withdrawn_identity_removes_only_its_current_evidence_until_exact_restoration() {
        let records = sources();
        let original = evaluate(&history(&records, 7));
        for record in &records {
            let mut cuts = history(&records, 7);
            cuts.push(cut(8, vec![HistoryChange::Retract(record.clone())]));
            let missing = evaluate(&cuts);
            assert!(!missing.complete);
            assert!(
                missing
                    .findings
                    .iter()
                    .all(|finding| !finding.support.contains(&record.address))
            );
            if record.address == id("a") || record.address == id("b") {
                assert_eq!(
                    missing.findings, original.findings,
                    "a later direct violation retains its immediate live proof"
                );
            }
            if record.address == id("c") || record.address == id("d") {
                assert!(missing.findings.is_empty());
            }
            let mut false_coverage = missing.clone();
            false_coverage.complete = true;
            assert!(verify(&cuts, &policy(), &false_coverage).is_err());
            cuts.push(cut(9, vec![HistoryChange::Insert(record.clone())]));
            assert_eq!(evaluate(&cuts), original);
        }
    }

    #[test]
    fn withdrawn_demotion_and_passport_reset_keep_report_findings_but_withhold_dwell_proofs() {
        for passport_change in [false, true] {
            for same_cut in [false, true] {
                let first = enrollment(1, "a", AutonomyGrade::Sampled);
                let middle = if passport_change {
                    reset(2, "middle", "a")
                } else {
                    demotion(2, "middle", "a")
                };
                let next = promotion(
                    4,
                    "next",
                    "middle",
                    if passport_change { 2 } else { 1 },
                    AutonomyGrade::Sampled,
                    ReportReference::Absent { closed_through: 4 },
                );
                let mut cuts = vec![cut(1, vec![HistoryChange::Insert(first)])];
                let mut changes = vec![HistoryChange::Insert(middle.clone())];
                if same_cut {
                    changes.push(HistoryChange::Retract(middle.clone()));
                }
                cuts.push(cut(2, changes));
                cuts.push(cut(
                    3,
                    if same_cut {
                        Vec::new()
                    } else {
                        vec![HistoryChange::Retract(middle.clone())]
                    },
                ));
                cuts.push(cut(4, vec![HistoryChange::Insert(next)]));
                let observed = evaluate(&cuts);
                assert!(!observed.complete);
                assert_eq!(
                    reasons(&observed),
                    BTreeSet::from(["promotion_without_qualified_report"])
                );
                assert_eq!(observed.findings[0].support, vec![id("next")]);
                let mut leaked = observed.clone();
                leaked.findings[0].support.push(id("middle"));
                leaked.findings[0].support.sort();
                assert!(verify(&cuts, &policy(), &leaked).is_err());
                cuts.push(cut(5, vec![HistoryChange::Insert(middle)]));
                let restored = evaluate(&cuts);
                assert!(restored.complete);
                assert_eq!(
                    reasons(&restored),
                    BTreeSet::from([
                        "promotion_without_qualified_report",
                        "autonomy_dwell_violation",
                        "autonomy_grade_skipped",
                    ])
                );
            }
        }
    }

    #[test]
    fn carried_report_absence_unavailability_lateness_and_evaluator_identity_stay_distinct() {
        // 0 qualified; 1 foreign evaluator generation; 2 unconditioned;
        // 3 late; 4 named but unavailable; 5 unavailable despite preparation;
        // 6 declared absent despite an unused qualifying report.
        for mode in 0..7 {
            let mut attachment = report(
                if mode == 3 { 5 } else { 2 },
                "report",
                "p",
                "a",
                1,
                AutonomyGrade::Propose,
                AutonomyGrade::Reviewed,
            );
            let HistoryFact::Autonomy(AutonomyFact::PromotionReport {
                evaluator,
                attack_conditioned,
                ..
            }) = &mut attachment.fact
            else {
                unreachable!()
            };
            if mode == 1 {
                evaluator.generation = Some(2);
            }
            if mode == 2 {
                *attack_conditioned = false;
            }
            let reference = match mode {
                5 => ReportReference::Unavailable,
                6 => ReportReference::Absent { closed_through: 4 },
                _ => ReportReference::Present(id("report")),
            };
            let mut records = vec![
                enrollment(1, "a", AutonomyGrade::Propose),
                promotion(4, "p", "a", 1, AutonomyGrade::Reviewed, reference),
            ];
            if mode != 4 {
                records.push(attachment);
            }
            let cuts = history(&records, if mode == 3 { 5 } else { 4 });
            let observed = evaluate(&cuts);
            assert_eq!(observed.complete, !matches!(mode, 4 | 5));
            assert_eq!(
                observed.findings.len(),
                usize::from(matches!(mode, 1 | 2 | 3 | 6))
            );
            if let Some(finding) = observed.findings.first() {
                let expected = if mode == 6 {
                    vec![id("p")]
                } else {
                    vec![id("p"), id("report")]
                };
                assert_eq!(finding.reason, "promotion_without_qualified_report");
                assert_eq!(finding.support, expected);
                let mut hidden_attachment = observed.clone();
                if mode == 6 {
                    hidden_attachment.findings[0].support.push(id("report"));
                } else {
                    hidden_attachment.findings[0].support.pop();
                }
                assert!(verify(&cuts, &policy(), &hidden_attachment).is_err());
            }
        }
    }

    #[test]
    fn unknown_original_predecessor_cannot_supply_grade_dwell_or_report_completeness() {
        let records = vec![
            report(
                1,
                "report",
                "p",
                "missing",
                1,
                AutonomyGrade::Reviewed,
                AutonomyGrade::Sampled,
            ),
            promotion(
                2,
                "p",
                "missing",
                1,
                AutonomyGrade::Sampled,
                ReportReference::Present(id("report")),
            ),
        ];
        let cuts = history(&records, 2);
        let observed = evaluate(&cuts);
        assert!(!observed.complete && observed.findings.is_empty());
        let mut invented = observed.clone();
        invented.findings.push(QueryFinding {
            family: FAMILY,
            subject: id("p"),
            support: vec![id("missing"), id("p")],
            reason: "autonomy_dwell_violation",
        });
        assert!(verify(&cuts, &policy(), &invented).is_err());
    }

    #[test]
    fn lifetime_trajectory_rejects_stale_branches_and_rebinding_a_withdrawn_state() {
        let records = sources();
        let mut cuts = history(&records, 7);
        cuts.push(cut(8, vec![HistoryChange::Retract(records[3].clone())]));
        let observed = evaluate(&cuts);
        let mut stale = cuts.clone();
        stale.push(cut(
            9,
            vec![HistoryChange::Insert(promotion(
                9,
                "next",
                "b",
                1,
                AutonomyGrade::Bounded,
                ReportReference::Unavailable,
            ))],
        ));
        assert!(verify(&stale, &policy(), &observed).is_err());
        let mut rebound = cuts;
        let mut replacement = records[3].clone();
        let HistoryFact::Autonomy(AutonomyFact::Demotion { grade, .. }) = &mut replacement.fact
        else {
            unreachable!()
        };
        *grade = AutonomyGrade::Reviewed;
        rebound.push(cut(9, vec![HistoryChange::Insert(replacement)]));
        assert!(verify(&rebound, &policy(), &observed).is_err());

        let mut withdrawn = history(&records, 7);
        withdrawn.push(cut(
            8,
            records
                .iter()
                .filter(|record| {
                    !matches!(
                        record.fact,
                        HistoryFact::Autonomy(AutonomyFact::PromotionReport { .. })
                    )
                })
                .cloned()
                .map(HistoryChange::Retract)
                .collect(),
        ));
        let incomplete = evaluate(&withdrawn);
        assert!(!incomplete.complete && incomplete.findings.is_empty());
        withdrawn.push(cut(
            9,
            vec![HistoryChange::Insert(enrollment(
                9,
                "replacement-enrollment",
                AutonomyGrade::Propose,
            ))],
        ));
        assert!(verify(&withdrawn, &policy(), &incomplete).is_err());
    }

    #[test]
    fn withdrawn_original_grade_still_binds_every_carried_report_coordinate() {
        let records = sources();
        let mut cuts = history(&records, 7);
        cuts.push(cut(8, vec![HistoryChange::Retract(records[5].clone())]));
        cuts.push(cut(
            9,
            vec![HistoryChange::Insert(promotion(
                9,
                "next",
                "d",
                1,
                AutonomyGrade::Bounded,
                ReportReference::Present(id("late")),
            ))],
        ));
        cuts.push(cut(
            10,
            vec![HistoryChange::Insert(report(
                10,
                "late",
                "next",
                "d",
                1,
                AutonomyGrade::Sampled,
                AutonomyGrade::Bounded,
            ))],
        ));
        let observed = evaluate(&cuts);
        assert!(!observed.complete);
        assert_eq!(
            reasons(&observed),
            BTreeSet::from(["promotion_without_qualified_report"])
        );
        assert_eq!(observed.findings[0].support, vec![id("late"), id("next")]);
        for coordinate in 0..7 {
            let mut changed = cuts.clone();
            let HistoryChange::Insert(record) = &mut changed[9].changes[0] else {
                unreachable!()
            };
            let HistoryFact::Autonomy(AutonomyFact::PromotionReport {
                promotion,
                principal,
                passport,
                effect_family,
                previous,
                from,
                to,
                ..
            }) = &mut record.fact
            else {
                unreachable!()
            };
            match coordinate {
                0 => *promotion = id("another-promotion"),
                1 => *principal = address(Noun::Profile, "another-actor"),
                2 => passport.generation = Some(3),
                3 => *effect_family = "another-effect".into(),
                4 => *previous = id("b"),
                5 => *from = AutonomyGrade::Reviewed,
                _ => *to = AutonomyGrade::Sampled,
            }
            assert!(
                verify(&changed, &policy(), &observed).is_err(),
                "coordinate {coordinate}"
            );
        }
    }

    #[test]
    fn every_existing_report_cut_matches_independent_autonomy_replay() {
        let input = crate::input::parse(include_bytes!("history.json")).unwrap();
        let mut engine = QueryEngine::new(input.policy.clone()).unwrap();
        for (index, frontier) in input.cuts.iter().enumerate() {
            let snapshot = engine.apply_frontier(frontier).unwrap();
            verify(
                &input.cuts[..=index],
                &input.policy,
                snapshot.family(FAMILY),
            )
            .unwrap();
        }
    }
}
