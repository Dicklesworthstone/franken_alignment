use super::*;
use crate::product_frontier::{
    FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
};
use crate::witness::refinement::{
    RefinementBudget, RefinementOutcome, RefinementReport, WitnessRefinement,
};
use crate::witness::{
    AdapterDomainInput, DomainClosure, DomainProjection, Invalidation, QueryRole, Reuse,
    SnapshotEntry, WitnessRequest, WitnessSnapshot,
};

const LONG: usize = 40;
const ALL: RefinementBudget = RefinementBudget {
    steps: u64::MAX,
    value_bytes: u64::MAX,
};

fn fixture() -> (ProductFrontiers, AdapterDomainInput) {
    let key = ProjectionKey {
        source: 1,
        branch: 2,
        projection: 3,
        source_epoch: 4,
    };
    let marker = TrustedClosingMarker {
        key,
        final_sequence: 1,
        marker_generation: 1,
    };
    let mut frontiers = ProductFrontiers::new(1, 8).unwrap();
    frontiers
        .accept(key, FrontierStage::Authenticated, 1)
        .unwrap();
    frontiers.record_close(marker).unwrap();
    let domain = AdapterDomainInput::new(
        DomainProjection::new(1, 1, key),
        DomainClosure::Closed(marker),
    );
    (frontiers, domain)
}

/// The value of a key at the start: long enough to be kept outside, and different for
/// each key.
fn value(key: u64) -> Vec<u8> {
    vec![key.to_le_bytes()[0]; LONG]
}

fn snapshot(domain: AdapterDomainInput, keys: &[u64]) -> WitnessSnapshot {
    let entries = keys
        .iter()
        .map(|key| SnapshotEntry::new(*key, 1, value(*key)).unwrap())
        .collect();
    WitnessSnapshot::new(10, 20, 30, domain, entries).unwrap()
}

/// One dependency of each kind. Keys 0, 2 and 4 exist.
fn judgment(at: &WitnessSnapshot, frontiers: &ProductFrontiers) -> WitnessJudgment {
    let requests = vec![
        WitnessRequest::ExactValue {
            key: 0,
            role: QueryRole::Subject,
        },
        WitnessRequest::AbsentKey { key: 1 },
        WitnessRequest::RangeMembers { start: 2, end: 6 },
        WitnessRequest::EmptyRange { start: 6, end: 9 },
    ];
    WitnessJudgment::capture(at, frontiers, requests).unwrap()
}

fn store() -> WitnessChunks {
    WitnessChunks::new(MAX_CHUNK_BYTES).unwrap()
}

fn finish(mut cursor: WitnessRefinement<'_>, budget: RefinementBudget) -> RefinementReport {
    for _ in 0..100_000 {
        let report = cursor.advance(budget);
        if !matches!(report.outcome, RefinementOutcome::NeedsRefinement { .. }) {
            return report;
        }
    }
    panic!("a bounded check did not end");
}

/// Every change of one key: gone, there, a new version, other bytes, other lengths.
fn changes(first: &WitnessSnapshot) -> impl Iterator<Item = WitnessSnapshot> {
    (0..10).flat_map(move |key| {
        let entry = |version, value| SnapshotEntry::new(key, version, value).unwrap();
        let mut last = value(key);
        last[LONG - 1] ^= 1;
        [
            None,
            Some(entry(1, value(key))),
            Some(entry(2, value(key))),
            Some(entry(1, last)),
            Some(entry(1, value(key)[1..].to_vec())),
            Some(entry(1, Vec::new())),
        ]
        .map(|change| {
            let mut next = first.clone();
            next.revision += 1;
            next.control_cut += 1;
            match change {
                Some(entry) => next.values.insert(key, entry),
                None => next.values.remove(&key),
            };
            next
        })
    })
}

#[test]
fn a_judgment_whose_values_are_outside_gives_the_same_answers_for_the_same_work() {
    let (frontiers, domain) = fixture();
    let first = snapshot(domain, &[0, 2, 4]);
    let whole = judgment(&first, &frontiers);
    let mut spilled = whole.clone();
    let mut chunks = store();
    spilled.spill(&mut chunks).unwrap();
    assert_eq!(
        (whole.retained_bytes(), whole.outside().count()),
        (3 * LONG, 0)
    );
    assert_eq!(
        (spilled.retained_bytes(), spilled.outside().count()),
        (3 * ChunkId::BYTES, 3)
    );
    assert_eq!((chunks.len(), chunks.kept_bytes()), (3, 3 * LONG));
    assert_eq!(spilled.range_member_bytes(), whole.range_member_bytes());

    let mut answers = [0, 0];
    for next in changes(&first) {
        let expected = match whole.reuse_at(&next, &frontiers).unwrap() {
            Reuse::StillValid { .. } => None,
            Reuse::Invalidated { reason, .. } => Some(reason),
        };
        answers[usize::from(expected.is_none())] += 1;
        for budget in [
            RefinementBudget {
                steps: 1,
                value_bytes: 1,
            },
            RefinementBudget {
                steps: 3,
                value_bytes: 7,
            },
            ALL,
        ] {
            let inside = finish(whole.begin_refinement(&next, &frontiers), budget);
            let outside = finish(
                spilled
                    .begin_refinement(&next, &frontiers)
                    .with_chunks(&chunks),
                budget,
            );
            assert_eq!(outside, inside);
            match outside.outcome {
                RefinementOutcome::StillValid => assert_eq!(expected, None),
                RefinementOutcome::Invalidated { reason, .. } => {
                    assert_eq!(expected, Some(reason));
                }
                other => panic!("{other:?}"),
            }
        }
    }
    // Both answers came up: 60 changes, of which some leave everything as it was.
    assert_eq!(answers.iter().sum::<usize>(), 60);
    assert!(answers.iter().all(|count| *count > 5), "{answers:?}");
}

#[test]
fn a_damaged_chunk_is_refused_and_the_right_one_lets_the_check_finish() {
    let (frontiers, domain) = fixture();
    let first = snapshot(domain, &[0, 2, 4]);
    let mut spilled = judgment(&first, &frontiers);
    let mut written = store();
    spilled.spill(&mut written).unwrap();
    let id = spilled.outside().next().unwrap();
    let right = written.get(id).unwrap().to_vec();
    assert_eq!(right, value(0));

    let mut flipped = right.clone();
    flipped[LONG / 2] ^= 1;
    let damaged = [
        (flipped, Error::Binding),
        (right[1..].to_vec(), Error::Binding),
        ([&right[..], &[0]].concat(), Error::Binding),
        (value(2), Error::Binding),
        (Vec::new(), Error::Limit),
        (vec![0; MAX_VALUE_BYTES + 1], Error::Limit),
    ];
    for (bytes, error) in damaged {
        // Everything is read back, and this one chunk comes back wrong.
        let mut back = store();
        for (other, bytes) in written.iter().filter(|(other, _)| *other != id) {
            back.load(other, bytes).unwrap();
        }
        assert_eq!(back.load(id, &bytes), Err(error));
        assert_eq!((back.get(id), back.len()), (None, 2));
        let check = |chunks: &WitnessChunks| {
            let cursor = spilled.begin_refinement(&first, &frontiers);
            finish(cursor.with_chunks(chunks), ALL).outcome
        };
        assert_eq!(check(&back), RefinementOutcome::Refused(Error::Incomplete));
        back.load(id, &right).unwrap();
        assert_eq!(check(&back), RefinementOutcome::StillValid);
    }
}

/// The dangerous case: the value has changed, and the chunk that comes back holds the new
/// one. Compared without its identity it would confirm the judgment.
#[test]
fn a_chunk_that_was_exchanged_for_todays_value_does_not_confirm_the_old_judgment() {
    let (frontiers, domain) = fixture();
    let first = snapshot(domain, &[0, 2, 4]);
    let mut spilled = judgment(&first, &frontiers);
    let mut written = store();
    spilled.spill(&mut written).unwrap();
    let mut today = first.clone();
    let new = vec![9; LONG];
    today.values.get_mut(&0).unwrap().value.clone_from(&new);
    let id = spilled.outside().next().unwrap();

    let mut back = store();
    assert_eq!(back.load(id, &new), Err(Error::Binding));
    let cursor = spilled.begin_refinement(&today, &frontiers);
    assert_eq!(
        finish(cursor.with_chunks(&back), ALL).outcome,
        RefinementOutcome::Refused(Error::Incomplete)
    );
    back.load(id, written.get(id).unwrap()).unwrap();
    let cursor = spilled.begin_refinement(&today, &frontiers);
    assert_eq!(
        finish(cursor.with_chunks(&back), ALL).outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::ExactValue,
            witness: Some(0),
        }
    );
}

#[test]
fn without_any_chunk_a_visible_change_is_still_seen_and_nothing_is_confirmed() {
    let (frontiers, domain) = fixture();
    let first = snapshot(domain, &[0, 2, 4]);
    let whole = judgment(&first, &frontiers);
    let mut spilled = whole.clone();
    spilled.spill(&mut store()).unwrap();
    let mut seen = 0;
    for next in changes(&first) {
        let eager = spilled.reuse_at(&next, &frontiers);
        let outcome = finish(spilled.begin_refinement(&next, &frontiers), ALL).outcome;
        match outcome {
            RefinementOutcome::Refused(error) => {
                assert_eq!((error, eager), (Error::Incomplete, Err(Error::Incomplete)));
            }
            RefinementOutcome::Invalidated { reason, .. } => {
                assert!(
                    matches!(eager, Ok(Reuse::Invalidated { reason: same, .. }) if same == reason)
                );
                assert!(matches!(whole.reuse_at(&next, &frontiers),
                    Ok(Reuse::Invalidated { reason: same, .. }) if same == reason));
                seen += 1;
            }
            other => panic!("{other:?}"),
        }
    }
    // The value of key 0 comes first and is outside: it is gone, has a new version, one
    // byte less, or is empty. Whatever changes behind it stays unseen without the chunk.
    assert_eq!(seen, 4);

    // Another meaning of the data ends every judgment on it before any value is asked for.
    let mut other_meaning = first.clone();
    other_meaning.semantic_epoch += 1;
    let report = finish(spilled.begin_refinement(&other_meaning, &frontiers), ALL);
    assert_eq!(
        report.outcome,
        RefinementOutcome::Invalidated {
            reason: Invalidation::SemanticEpoch,
            witness: None,
        }
    );
    assert_eq!(report.total.value_bytes, 0);
}

#[test]
fn equal_values_are_kept_once_and_a_full_store_leaves_the_rest_in_the_judgment() {
    let (frontiers, domain) = fixture();
    let first = snapshot(domain, &[0, 2, 4]);
    let whole = judgment(&first, &frontiers);
    let mut chunks = store();
    let mut judgments = vec![whole.clone(); 5];
    for judgment in &mut judgments {
        judgment.spill(&mut chunks).unwrap();
    }
    assert_eq!((chunks.len(), chunks.kept_bytes()), (3, 3 * LONG));
    assert_eq!(chunks.hashed_bytes(), 5 * 3 * LONG as u64);
    // A second time there is nothing left to move.
    judgments[0].spill(&mut chunks).unwrap();
    assert_eq!(chunks.hashed_bytes(), 5 * 3 * LONG as u64);

    // Room for two of the three values.
    let mut small = WitnessChunks::new(3 * LONG - 1).unwrap();
    let mut partly = whole.clone();
    assert_eq!(partly.spill(&mut small), Err(Error::Limit));
    assert_eq!((small.len(), partly.outside().count()), (2, 2));
    assert_eq!(partly.retained_bytes(), 2 * ChunkId::BYTES + LONG);
    for next in changes(&first) {
        let cursor = partly.begin_refinement(&next, &frontiers);
        assert_eq!(
            finish(cursor.with_chunks(&small), ALL),
            finish(whole.begin_refinement(&next, &frontiers), ALL)
        );
    }
    assert!(matches!(WitnessChunks::new(0), Err(Error::Limit)));
    assert!(matches!(
        WitnessChunks::new(MAX_CHUNK_BYTES + 1),
        Err(Error::Limit)
    ));
}

/// Small values use up the places long before the bytes.
#[test]
fn the_last_free_place_is_used_and_the_next_chunk_is_refused() {
    let mut chunks = WitnessChunks::new(MAX_CHUNK_BYTES).unwrap();
    let small = |number: usize| number.to_le_bytes();
    let identity = |number: usize| ChunkId(sha256(&small(number)));
    for number in 0..MAX_CHUNKS {
        assert_eq!(chunks.load(identity(number), &small(number)), Ok(()));
    }
    assert_eq!(
        chunks.load(identity(MAX_CHUNKS), &small(MAX_CHUNKS)),
        Err(Error::Limit)
    );
    assert!(chunks.get(identity(MAX_CHUNKS)).is_none());
    // One that is here already needs no place.
    assert_eq!(chunks.load(identity(0), &small(0)), Ok(()));
    assert_eq!(chunks.len(), MAX_CHUNKS);
    assert_eq!(chunks.kept_bytes(), MAX_CHUNKS * size_of::<usize>());
}

/// Stop after every possible number of small steps and spend what the answer names as the
/// most that finishing can cost.
#[test]
fn the_named_bound_ends_every_check_and_a_valid_judgment_needs_all_of_it() {
    let (frontiers, domain) = fixture();
    let first = snapshot(domain, &[0, 2, 4]);
    let whole = judgment(&first, &frontiers);
    let small = RefinementBudget {
        steps: 1,
        value_bytes: 7,
    };
    let paused_after = |next: &WitnessSnapshot, polls: usize, last: Option<RefinementBudget>| {
        let mut cursor = whole.begin_refinement(next, &frontiers);
        for _ in 0..polls {
            cursor.advance(small);
        }
        cursor.advance(last.unwrap_or_default()).outcome
    };
    let mut pauses = 0;
    for next in std::iter::once(first.clone()).chain(changes(&first)) {
        let valid = matches!(
            whole.reuse_at(&next, &frontiers),
            Ok(Reuse::StillValid { .. })
        );
        for polls in 0.. {
            let RefinementOutcome::NeedsRefinement { minimum, bound } =
                paused_after(&next, polls, None)
            else {
                break;
            };
            pauses += 1;
            assert!(bound.steps >= minimum.steps && bound.value_bytes >= minimum.value_bytes);
            let end = paused_after(&next, polls, Some(bound));
            assert!(!matches!(end, RefinementOutcome::NeedsRefinement { .. }));
            assert_eq!(end == RefinementOutcome::StillValid, valid);
            if valid {
                let mut less = vec![RefinementBudget {
                    steps: bound.steps - 1,
                    ..bound
                }];
                if bound.value_bytes > 0 {
                    less.push(RefinementBudget {
                        value_bytes: bound.value_bytes - 1,
                        ..bound
                    });
                }
                for budget in less {
                    assert!(matches!(
                        paused_after(&next, polls, Some(budget)),
                        RefinementOutcome::NeedsRefinement { .. }
                    ));
                }
            }
        }
    }
    assert!(pauses > 500, "{pauses}");
}
