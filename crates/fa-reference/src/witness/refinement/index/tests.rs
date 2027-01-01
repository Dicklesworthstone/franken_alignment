use super::*;
use crate::product_frontier::{FrontierStage, ProjectionKey, TrustedClosingMarker};
use crate::witness::refinement::{RefinementBudget, RefinementOutcome, RefinementReport};
use crate::witness::{
    AdapterDomainInput, DomainClosure, DomainProjection, Invalidation, QueryRole, Reuse,
    SnapshotEntry,
};

fn fixture(generation: u64) -> (ProductFrontiers, AdapterDomainInput) {
    let key = ProjectionKey {
        source: 1,
        branch: 2,
        projection: 3,
        source_epoch: 4,
    };
    let mut frontiers = ProductFrontiers::new(1, 8).unwrap();
    frontiers
        .accept(key, FrontierStage::Authenticated, 1)
        .unwrap();
    let marker = TrustedClosingMarker {
        key,
        final_sequence: 1,
        marker_generation: generation,
    };
    frontiers.record_close(marker).unwrap();
    (
        frontiers,
        AdapterDomainInput::new(
            DomainProjection::new(1, 1, key),
            DomainClosure::Closed(marker),
        ),
    )
}

fn snapshot(domain: AdapterDomainInput, revision: u64, keys: &[u64]) -> WitnessSnapshot {
    WitnessSnapshot::new(
        revision,
        revision,
        7,
        domain,
        keys.iter()
            .map(|key| SnapshotEntry::new(*key, 1, b"value".to_vec()).unwrap())
            .collect(),
    )
    .unwrap()
}

fn requests() -> Vec<WitnessRequest> {
    vec![
        WitnessRequest::ExactValue {
            key: 0,
            role: QueryRole::PolicyInput,
        },
        WitnessRequest::AbsentKey { key: 1 },
        WitnessRequest::RangeMembers { start: 2, end: 6 },
        WitnessRequest::EmptyRange { start: 6, end: 9 },
    ]
}

fn finish(mut cursor: WitnessRefinement<'_>, budget: RefinementBudget) -> RefinementReport {
    for _ in 0..100_000 {
        let before = cursor.total_work();
        let report = cursor.advance(budget);
        assert!(report.spent.steps <= budget.steps);
        assert!(report.spent.value_bytes <= budget.value_bytes);
        assert_eq!(report.total.steps, before.steps + report.spent.steps);
        assert_eq!(
            report.total.value_bytes,
            before.value_bytes + report.spent.value_bytes
        );
        if !matches!(report.outcome, RefinementOutcome::NeedsRefinement { .. }) {
            return report;
        }
        assert_ne!(report.spent, RefinementBudget::default());
    }
    panic!("bounded validation did not terminate");
}

fn ample() -> RefinementBudget {
    RefinementBudget {
        steps: u64::MAX,
        value_bytes: u64::MAX,
    }
}

fn assert_eager(
    capture: &IndexedJudgment,
    current: &WitnessSnapshot,
    frontiers: &ProductFrontiers,
    outcome: RefinementOutcome,
) {
    let eager = capture.judgment().reuse_at(current, frontiers);
    assert!(
        agrees(&eager, outcome),
        "indexed/eager mismatch: {eager:?}, {outcome:?}"
    );
}

fn agrees(eager: &Result<Reuse, Error>, outcome: RefinementOutcome) -> bool {
    match (eager, outcome) {
        (Ok(Reuse::StillValid { .. }), RefinementOutcome::StillValid) => true,
        (
            Ok(Reuse::Invalidated { reason: eager, .. }),
            RefinementOutcome::Invalidated { reason, .. },
        ) => reason == *eager,
        (Err(eager), RefinementOutcome::Refused(error)) => error == *eager,
        _ => false,
    }
}

/// The changed keys in a few bits, as in a Bloom filter: a key that changed always shows,
/// and with few bits other keys seem to have changed as well.
struct Summary {
    bits: u64,
    buckets: u64,
}

impl Summary {
    fn new(changed: &BTreeSet<u64>, buckets: u64) -> Self {
        let bits = changed
            .iter()
            .fold(0, |bits, key| bits | (1 << (key % buckets)));
        Self { bits, buckets }
    }

    /// Which of the four dependencies in `requests` the changed keys may touch.
    fn candidates(&self) -> [bool; MAX_WITNESSES] {
        let mut touched = [false; MAX_WITNESSES];
        for (position, mut keys) in [0..1, 1..2, 2..6, 6..9].into_iter().enumerate() {
            touched[position] = keys.any(|key| (self.bits >> (key % self.buckets)) & 1 == 1);
        }
        touched
    }
}

/// Only the index can tell the check what to skip, because it has seen every change. Here
/// a test takes its place. A summary may report too much. One that misses a change makes
/// the check confirm a judgment that no longer holds, and the comparison with the full scan
/// shows it every time.
#[test]
fn a_summary_that_misses_a_change_is_caught_and_a_false_alarm_changes_no_answer() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let judgment = WitnessJudgment::capture(&first, &frontiers, requests()).unwrap();
    let (mut false_alarms, mut wrongly_confirmed) = (0, 0);
    for key in 0..10 {
        for change in [
            None,
            Some((1, "value")),
            Some((2, "value")),
            Some((1, "other")),
            Some((1, "")),
        ] {
            let mut next = first.clone();
            next.revision += 1;
            next.control_cut += 1;
            match change {
                None => next.values.remove(&key),
                Some((version, value)) => next.values.insert(
                    key,
                    SnapshotEntry::new(key, version, value.as_bytes().to_vec()).unwrap(),
                ),
            };
            let eager = judgment.reuse_at(&next, &frontiers);
            let check = |summary: &Summary| {
                let mut cursor = judgment.begin_refinement(&next, &frontiers);
                cursor.candidates = Some(summary.candidates());
                finish(cursor, ample()).outcome
            };
            let (changed, _) = changed_keys(&first, &next);
            let exact = Summary::new(&changed, 64);
            let crowded = Summary::new(&changed, 3);
            assert!(agrees(&eager, check(&exact)));
            assert!(agrees(&eager, check(&crowded)));
            false_alarms += usize::from(exact.candidates() != crowded.candidates());

            let forgetful = Summary {
                bits: 0,
                buckets: 64,
            };
            let holds = matches!(eager, Ok(Reuse::StillValid { .. }));
            assert_eq!(check(&forgetful), RefinementOutcome::StillValid);
            assert_eq!(agrees(&eager, check(&forgetful)), holds);
            wrongly_confirmed += usize::from(!holds);
        }
    }
    // Each of keys 0, 2 and 4 can change in four ways, and each of the six others that a
    // dependency covers in four.
    assert_eq!(wrongly_confirmed, 9 * 4);
    assert!(false_alarms > 20, "{false_alarms}");
}

#[test]
fn unrelated_changes_skip_payload_comparison_but_not_current_closure() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let next = snapshot(domain, 11, &[0, 2, 4, 9]);
    let mut index = WitnessChangeIndex::new(&first, &frontiers, 2).unwrap();
    let capture = index.capture(&frontiers, requests()).unwrap();
    let ingestion = index.observe(&next, &frontiers).unwrap();
    assert_eq!(
        ingestion,
        ChangeCost {
            point_lookups: 7,
            value_bytes: 15,
            changed_keys: 1
        }
    );
    let (plan, cursor) = index.begin_refinement(&capture, &next, &frontiers, 4);
    assert_eq!(plan.selection, IndexSelection::Candidates { count: 0 });
    assert_eq!(plan.dependency_checks, 4);
    let report = finish(
        cursor,
        RefinementBudget {
            steps: 1,
            value_bytes: 0,
        },
    );
    assert_eq!(report.outcome, RefinementOutcome::StillValid);
    assert_eq!(report.total.value_bytes, 0);
    let exact = finish(
        capture.judgment().begin_refinement(&next, &frontiers),
        ample(),
    );
    assert_eq!(exact.total.value_bytes, 15);
    let unavailable = ProductFrontiers::new(1, 8).unwrap();
    let (plan, cursor) = index.begin_refinement(&capture, &next, &unavailable, 4);
    assert_eq!(plan.selection, IndexSelection::Candidates { count: 0 });
    assert_eq!(
        finish(cursor, ample()).outcome,
        RefinementOutcome::Refused(Error::Incomplete)
    );
}

#[test]
fn mutation_matrix_matches_eager_with_index_and_planning_fallback() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    for key in 0..10 {
        for operation in 0..5 {
            let mut next = first.clone();
            next.revision += 1;
            next.control_cut += 1;
            match operation {
                0 => {
                    next.values.remove(&key);
                }
                1 => {
                    next.values
                        .insert(key, SnapshotEntry::new(key, 1, b"value".to_vec()).unwrap());
                }
                2 => {
                    next.values
                        .insert(key, SnapshotEntry::new(key, 2, b"value".to_vec()).unwrap());
                }
                3 => {
                    next.values
                        .insert(key, SnapshotEntry::new(key, 1, b"other".to_vec()).unwrap());
                }
                4 => {
                    next.values
                        .insert(key, SnapshotEntry::new(key, 1, vec![]).unwrap());
                }
                _ => unreachable!(),
            }
            let mut index = WitnessChangeIndex::new(&first, &frontiers, 2).unwrap();
            let capture = index.capture(&frontiers, requests()).unwrap();
            index.observe(&next, &frontiers).unwrap();
            for budget in [0, 1, u64::MAX] {
                let (plan, cursor) = index.begin_refinement(&capture, &next, &frontiers, budget);
                assert!(plan.dependency_checks <= budget);
                let result = finish(
                    cursor,
                    RefinementBudget {
                        steps: 1,
                        value_bytes: 1,
                    },
                );
                assert_eager(&capture, &next, &frontiers, result.outcome);
            }
        }
    }
}

/// What is true in `current` now, so that it can be captured at any time.
fn requests_in(current: &WitnessSnapshot) -> Vec<WitnessRequest> {
    let point = |key: u64| match current.entry(key) {
        Some(_) => WitnessRequest::ExactValue {
            key,
            role: QueryRole::PolicyInput,
        },
        None => WitnessRequest::AbsentKey { key },
    };
    let (start, end) = (6, 9);
    vec![
        point(0),
        point(1),
        WitnessRequest::RangeMembers { start: 2, end: 6 },
        if (start..end).all(|key| current.entry(key).is_none()) {
            WitnessRequest::EmptyRange { start, end }
        } else {
            WitnessRequest::RangeMembers { start, end }
        },
    ]
}

/// 24 histories of 24 changes each, with judgments captured on the way. After every
/// change each of them gets the answer of a comparison with everything.
#[test]
fn long_histories_agree_with_a_full_comparison_after_every_change() {
    let (frontiers, domain) = fixture(1);
    let (mut valid, mut invalid) = (0, 0);
    let (mut untouched, mut touched, mut evicted, mut unplanned) = (0, 0, 0, 0);
    for seed in 1..=24_u64 {
        let mut state = seed;
        let mut draw = |below: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % below
        };
        let mut history = vec![snapshot(domain, 10, &[0, 2, 4])];
        for revision in 11..=34 {
            let mut next = history.last().unwrap().clone();
            next.revision = revision;
            next.control_cut = revision;
            for _ in 0..draw(3) {
                let key = draw(10);
                if draw(3) == 0 {
                    next.values.remove(&key);
                } else {
                    let value = [&b"value"[..], b"other", b""][draw(3) as usize];
                    let entry = SnapshotEntry::new(key, 1 + draw(2), value.to_vec());
                    next.values.insert(key, entry.unwrap());
                }
            }
            history.push(next);
        }

        let mut index = WitnessChangeIndex::new(&history[0], &frontiers, 8).unwrap();
        let first = requests_in(&history[0]);
        let mut captured = vec![index.capture(&frontiers, first).unwrap()];
        for next in &history[1..] {
            index.observe(next, &frontiers).unwrap();
            for capture in &captured {
                for budget in [3, u64::MAX] {
                    let (plan, cursor) = index.begin_refinement(capture, next, &frontiers, budget);
                    match plan.selection {
                        IndexSelection::Candidates { count: 0 } => untouched += 1,
                        IndexSelection::Candidates { .. } => touched += 1,
                        IndexSelection::ExactFallback(IndexFallback::HistoryEvicted) => {
                            evicted += 1;
                        }
                        IndexSelection::ExactFallback(IndexFallback::PlanningBudget) => {
                            unplanned += 1;
                        }
                        IndexSelection::ExactFallback(other) => panic!("{other:?}"),
                    }
                    let small = RefinementBudget {
                        steps: 2,
                        value_bytes: 3,
                    };
                    let result = finish(cursor, small).outcome;
                    assert_eager(capture, next, &frontiers, result);
                    match result {
                        RefinementOutcome::StillValid => valid += 1,
                        _ => invalid += 1,
                    }
                }
            }
            if next.revision.is_multiple_of(3) {
                let now = requests_in(next);
                captured.push(index.capture(&frontiers, now).unwrap());
            }
        }
    }
    // The histories really went through all of it.
    let seen = [valid, invalid, untouched, touched, evicted, unplanned];
    assert!(seen.iter().all(|times| *times > 100), "{seen:?}");
}

#[test]
fn candidate_membership_does_not_mislabel_an_aba_as_final_invalidation() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let changed = snapshot(domain, 11, &[0, 1, 2, 4]);
    let restored = snapshot(domain, 12, &[0, 2, 4]);
    let mut index = WitnessChangeIndex::new(&first, &frontiers, 2).unwrap();
    let capture = index.capture(&frontiers, requests()).unwrap();
    index.observe(&changed, &frontiers).unwrap();
    index.observe(&restored, &frontiers).unwrap();
    let (plan, cursor) = index.begin_refinement(&capture, &restored, &frontiers, 100);
    assert_eq!(plan.selection, IndexSelection::Candidates { count: 1 });
    assert_eq!(
        finish(cursor, ample()).outcome,
        RefinementOutcome::StillValid
    );
}

#[test]
fn omitted_revision_refuses_ingestion_and_explicit_target_uses_exact_fallback() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let gap = snapshot(domain, 12, &[0, 1, 2, 4]);
    let mut index = WitnessChangeIndex::new(&first, &frontiers, 2).unwrap();
    let capture = index.capture(&frontiers, requests()).unwrap();
    assert_eq!(index.observe(&gap, &frontiers), Err(Error::Stale));
    assert_eq!(index.current_revision(), 10);
    assert_eq!(index.retained_revisions(), 0);
    let (plan, cursor) = index.begin_refinement(&capture, &gap, &frontiers, 100);
    assert_eq!(
        plan.selection,
        IndexSelection::ExactFallback(IndexFallback::TargetNotIndexed)
    );
    assert_eq!(
        finish(cursor, ample()).outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::AbsentKey,
            witness: Some(1),
        }
    );
}

#[test]
fn evicted_history_never_becomes_an_empty_change_set() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let changed = snapshot(domain, 11, &[0, 1, 2, 4]);
    let next = snapshot(domain, 12, &[0, 1, 2, 4, 9]);
    let mut index = WitnessChangeIndex::new(&first, &frontiers, 1).unwrap();
    let capture = index.capture(&frontiers, requests()).unwrap();
    index.observe(&changed, &frontiers).unwrap();
    index.observe(&next, &frontiers).unwrap();
    assert_eq!(index.retained_revisions(), 1);
    assert_eq!(index.oldest_covered_revision(), 11);
    let (plan, cursor) = index.begin_refinement(&capture, &next, &frontiers, 100);
    assert_eq!(
        plan.selection,
        IndexSelection::ExactFallback(IndexFallback::HistoryEvicted)
    );
    assert_eq!(
        finish(cursor, ample()).outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::AbsentKey,
            witness: Some(1),
        }
    );
}

#[test]
fn planning_exhaustion_discards_all_partial_skip_decisions() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let next = snapshot(domain, 11, &[0, 2, 4, 7]);
    let mut index = WitnessChangeIndex::new(&first, &frontiers, 1).unwrap();
    let capture = index.capture(&frontiers, requests()).unwrap();
    index.observe(&next, &frontiers).unwrap();
    let (plan, cursor) = index.begin_refinement(&capture, &next, &frontiers, 3);
    assert_eq!(plan.dependency_checks, 3);
    assert_eq!(
        plan.selection,
        IndexSelection::ExactFallback(IndexFallback::PlanningBudget)
    );
    let result = finish(cursor, ample());
    assert_eq!(result.total.value_bytes, 15);
    assert_eq!(
        result.outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::EmptyRange,
            witness: Some(3),
        }
    );
}

#[test]
fn unknown_and_summary_snapshots_never_enter_history_or_establish_absence() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    for closure in [DomainClosure::Unknown, DomainClosure::ConservativeSummary] {
        let unknown = snapshot(
            AdapterDomainInput::new(domain.domain(), closure),
            11,
            &[0, 2, 4],
        );
        assert!(matches!(
            WitnessChangeIndex::new(&unknown, &frontiers, 1),
            Err(Error::Incomplete)
        ));
        let mut index = WitnessChangeIndex::new(&first, &frontiers, 1).unwrap();
        let capture = index.capture(&frontiers, requests()).unwrap();
        assert_eq!(index.observe(&unknown, &frontiers), Err(Error::Incomplete));
        let (plan, cursor) = index.begin_refinement(&capture, &unknown, &frontiers, 100);
        assert_eq!(
            plan.selection,
            IndexSelection::ExactFallback(IndexFallback::TargetNotIndexed)
        );
        assert_eq!(
            finish(cursor, ample()).outcome,
            RefinementOutcome::Refused(Error::Incomplete)
        );
        let exact = index
            .capture(
                &frontiers,
                vec![WitnessRequest::ExactValue {
                    key: 0,
                    role: QueryRole::Subject,
                }],
            )
            .unwrap();
        let (_, cursor) = index.begin_refinement(&exact, &unknown, &frontiers, 100);
        assert_eq!(
            finish(cursor, ample()).outcome,
            RefinementOutcome::StillValid
        );
    }
}

#[test]
fn equal_numbered_replacements_and_foreign_histories_cannot_forge_capture_binding() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let forged = snapshot(domain, 10, &[0, 1, 2, 4]);
    let index = WitnessChangeIndex::new(&first, &frontiers, 1).unwrap();
    let capture = index.capture(&frontiers, requests()).unwrap();
    let (plan, cursor) = index.begin_refinement(&capture, &forged, &frontiers, 0);
    assert_eq!(
        plan.selection,
        IndexSelection::ExactFallback(IndexFallback::TargetNotIndexed)
    );
    assert!(matches!(
        finish(cursor, ample()).outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::AbsentKey,
            ..
        }
    ));
    let foreign = WitnessChangeIndex::new(&forged, &frontiers, 1).unwrap();
    let (plan, cursor) = foreign.begin_refinement(&capture, &forged, &frontiers, 0);
    assert_eq!(
        plan.selection,
        IndexSelection::ExactFallback(IndexFallback::ForeignHistory)
    );
    assert!(matches!(
        finish(cursor, ample()).outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::AbsentKey,
            ..
        }
    ));
}

#[test]
fn a_changed_closing_marker_invalidates_even_when_no_keys_changed() {
    let (frontiers, domain) = fixture(1);
    let (new_frontiers, new_domain) = fixture(2);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    let next = snapshot(new_domain, 11, &[0, 2, 4]);
    let mut index = WitnessChangeIndex::new(&first, &frontiers, 1).unwrap();
    let capture = index.capture(&frontiers, requests()).unwrap();
    assert_eq!(
        index.observe(&next, &new_frontiers).unwrap().changed_keys,
        0
    );
    let (plan, cursor) = index.begin_refinement(&capture, &next, &new_frontiers, 100);
    assert_eq!(plan.selection, IndexSelection::Candidates { count: 0 });
    assert_eq!(
        finish(cursor, ample()).outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::ClosingFrontier,
            witness: Some(1),
        }
    );
}

#[test]
fn profile_changes_and_regressions_preserve_history_and_exact_basis_checks() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, 10, &[0, 2, 4]);
    for case in 0..6 {
        let mut next = snapshot(domain, 11, &[0, 2, 4]);
        let expected = match case {
            0 => {
                next.semantic_epoch += 1;
                Error::Binding
            }
            1 => {
                next.domain_input.domain.domain_id += 1;
                Error::Binding
            }
            2 => {
                next.domain_input.domain.domain_epoch += 1;
                Error::Binding
            }
            3 => {
                next.domain_input.domain.projection.branch += 1;
                Error::Binding
            }
            4 => {
                next.control_cut = 9;
                Error::Stale
            }
            5 => {
                next.revision = 9;
                Error::Stale
            }
            _ => unreachable!(),
        };
        let mut index = WitnessChangeIndex::new(&first, &frontiers, 1).unwrap();
        let capture = index.capture(&frontiers, requests()).unwrap();
        assert_eq!(index.observe(&next, &frontiers), Err(expected));
        assert_eq!(index.current_revision(), 10);
        let (_, cursor) = index.begin_refinement(&capture, &next, &frontiers, 100);
        assert_eager(&capture, &next, &frontiers, finish(cursor, ample()).outcome);
    }
}

#[test]
fn capacity_revision_overflow_and_zero_work_are_explicit() {
    let (frontiers, domain) = fixture(1);
    let first = snapshot(domain, u64::MAX, &[0, 2, 4]);
    for capacity in [0, MAX_CHANGE_DELTAS + 1, usize::MAX] {
        assert!(matches!(
            WitnessChangeIndex::new(&first, &frontiers, capacity),
            Err(Error::Limit)
        ));
    }
    let mut index = WitnessChangeIndex::new(&first, &frontiers, 1).unwrap();
    assert_eq!(index.observe(&first, &frontiers), Err(Error::Overflow));
    let capture = index.capture(&frontiers, requests()).unwrap();
    let (plan, mut cursor) = index.begin_refinement(&capture, &first, &frontiers, 0);
    assert_eq!(plan.selection, IndexSelection::Candidates { count: 0 });
    assert_eq!(plan.dependency_checks, 0);
    let zero = cursor.advance(RefinementBudget::default());
    assert!(matches!(
        zero.outcome,
        RefinementOutcome::NeedsRefinement { .. }
    ));
    assert_eq!(
        finish(
            cursor,
            RefinementBudget {
                steps: 1,
                value_bytes: 0
            }
        )
        .outcome,
        RefinementOutcome::StillValid
    );
}
