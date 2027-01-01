//! What it costs to find out which judgments a change has touched, against judging
//! everything again (FA-060, plan section 18.7).
//!
//! 256 values of 1 KiB are judged, then one of them changes. Costs are logical: value
//! bytes read or compared, runs of a judge, value bytes that are kept for later checks, and
//! bytes hashed to keep them outside the judgments or to read them back. They are not time,
//! resident memory or allocator overhead. Every number is worked out beforehand, and every
//! judgment that is kept is compared with fresh data.

use fa_reference::product_frontier::{
    FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
};
use fa_reference::witness::chunks::{MAX_CHUNK_BYTES, WitnessChunks};
use fa_reference::witness::refinement::index::routing::{
    InvalidationIndex, RoutingBudget, RoutingLimits, RoutingStrategy, WitnessChange,
};
use fa_reference::witness::refinement::index::{
    IndexFallback, IndexSelection, IndexedJudgment, WitnessChangeIndex,
};
use fa_reference::witness::refinement::{RefinementBudget, RefinementOutcome};
use fa_reference::witness::{
    AdapterDomainInput, DomainClosure, DomainProjection, SnapshotEntry, WitnessRequest,
    WitnessSnapshot,
};

const VALUES: u64 = 256;
const KIB: u64 = 1024;
const CHANGED: u64 = 100;
const NO_LIMIT: RefinementBudget = RefinementBudget {
    steps: u64::MAX,
    value_bytes: u64::MAX,
};

/// `count` judgments of `width` neighbouring values each, `apart` values from one to the next.
#[derive(Clone, Copy)]
struct Judgments {
    count: u64,
    width: u64,
    apart: u64,
}

impl Judgments {
    fn ranges(self) -> impl Iterator<Item = (u64, u64)> {
        (0..self.count).map(move |n| (n * self.apart, n * self.apart + self.width))
    }
}

#[derive(Clone, Copy, Debug)]
enum How {
    JudgeAgain,
    /// Compare what each judgment rests on, up to a limit; judge again what stays open.
    Compare {
        value_bytes: u64,
    },
    /// First find the changed values, then compare only the judgments they touch.
    Index {
        planning: u64,
    },
    /// The same after a restart. The new index does not know what changed before it.
    NewIndex,
    /// As `Index`, with every value kept once and outside the judgments.
    Shared {
        /// The values were written elsewhere and all come back before the check.
        read_back: bool,
    },
}

#[derive(Debug, PartialEq, Eq)]
struct Cost {
    read_kib: u64,
    judge_runs: u64,
    kept_kib: u64,
    hashed_kib: u64,
}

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
    let input = AdapterDomainInput::new(
        DomainProjection::new(1, 1, key),
        DomainClosure::Closed(marker),
    );
    (frontiers, input)
}

fn snapshot(input: AdapterDomainInput, revision: u64) -> WitnessSnapshot {
    let entries = (0..VALUES)
        .map(|key| {
            let (version, byte) = if revision > 1 && key == CHANGED {
                (2, 0xff)
            } else {
                (1, key.to_le_bytes()[0])
            };
            SnapshotEntry::new(key, version, vec![byte; 1024]).unwrap()
        })
        .collect();
    WitnessSnapshot::new(revision, revision, 7, input, entries).unwrap()
}

/// What a judge reads, straight from the values and without any witness.
fn facts(from: &WitnessSnapshot, start: u64, end: u64) -> Vec<(u64, u64, Vec<u8>)> {
    (start..end)
        .map(|key| from.entry(key).unwrap())
        .map(|entry| (entry.key(), entry.version(), entry.value().to_vec()))
        .collect()
}

fn cost(judgments: Judgments, how: How) -> Cost {
    let (frontiers, input) = fixture();
    let (before, after) = (snapshot(input, 1), snapshot(input, 2));
    let mut index = WitnessChangeIndex::new(&before, &frontiers, 4).unwrap();
    let mut captured: Vec<IndexedJudgment> = judgments
        .ranges()
        .map(|(start, end)| {
            let request = WitnessRequest::RangeMembers { start, end };
            index.capture(&frontiers, vec![request]).unwrap()
        })
        .collect();

    let mut chunks = WitnessChunks::new(MAX_CHUNK_BYTES).unwrap();
    if let How::Shared { read_back } = how {
        for judgment in &mut captured {
            judgment.spill(&mut chunks).unwrap();
        }
        if read_back {
            let written = chunks;
            chunks = WitnessChunks::new(MAX_CHUNK_BYTES).unwrap();
            for (id, value) in written.iter() {
                chunks.load(id, value).unwrap();
            }
        }
    }
    let (mut read, mut judge_runs, mut kept) = (0, 0, chunks.kept_bytes() as u64);
    if !matches!(how, How::JudgeAgain) {
        for judgment in &captured {
            kept += judgment.judgment().retained_bytes() as u64;
        }
    }
    if matches!(how, How::Index { .. } | How::Shared { .. }) {
        let change = index.observe(&after, &frontiers).unwrap();
        assert_eq!(change.changed_keys, 1);
        read += change.value_bytes;
    }
    for ((start, end), captured) in judgments.ranges().zip(&captured) {
        let report = match how {
            How::JudgeAgain => None,
            How::Compare { value_bytes } => {
                let mut check = captured.judgment().begin_refinement(&after, &frontiers);
                Some(check.advance(RefinementBudget {
                    value_bytes,
                    ..NO_LIMIT
                }))
            }
            How::Index { planning } => {
                let (lookup, mut check) =
                    index.begin_refinement(captured, &after, &frontiers, planning);
                // One judgment against one change. This looks at keys and reads no value.
                assert_eq!(lookup.dependency_checks, planning.min(1));
                Some(check.advance(NO_LIMIT))
            }
            How::Shared { .. } => {
                let (_, check) = index.begin_refinement(captured, &after, &frontiers, 64);
                Some(check.with_chunks(&chunks).advance(NO_LIMIT))
            }
            How::NewIndex => {
                let new = WitnessChangeIndex::new(&after, &frontiers, 4).unwrap();
                let (lookup, mut check) = new.begin_refinement(captured, &after, &frontiers, 64);
                assert_eq!(
                    lookup.selection,
                    IndexSelection::ExactFallback(IndexFallback::ForeignHistory)
                );
                Some(check.advance(NO_LIMIT))
            }
        };
        read += report.map_or(0, |report| report.total.value_bytes);
        let fresh = facts(&after, start, end);
        if report.is_some_and(|report| report.outcome == RefinementOutcome::StillValid) {
            assert_eq!(
                facts(&before, start, end),
                fresh,
                "{how:?} kept a stale judgment"
            );
        } else {
            judge_runs += 1;
            read += (end - start) * KIB;
        }
    }
    let hashed = chunks.hashed_bytes();
    assert_eq!((read % KIB, kept % KIB, hashed % KIB), (0, 0, 0));
    Cost {
        read_kib: read / KIB,
        judge_runs,
        kept_kib: kept / KIB,
        hashed_kib: hashed / KIB,
    }
}

#[test]
fn finding_what_a_change_touched_costs_reading_and_memory_and_saves_judges() {
    let one = Judgments {
        count: 1,
        width: 4,
        apart: 4,
    };
    let separate = Judgments {
        count: 64,
        width: 4,
        apart: 4,
    };
    let overlapping = Judgments {
        count: 64,
        width: 64,
        apart: 3,
    };
    let compare = How::Compare {
        value_bytes: u64::MAX,
    };
    let half = How::Compare {
        value_bytes: 32 * KIB,
    };
    let index = How::Index { planning: 64 };
    let no_planning = How::Index { planning: 0 };

    // In the overlapping case 21 judgments touch the changed value. A comparison stops
    // there, after 1, 4, ... 61 KiB (651 in all); 43 judgments of 64 KiB are untouched.
    let rows = [
        ("one", one, How::JudgeAgain, 4, 1, 0),
        ("one", one, compare, 4, 0, 4),
        ("one", one, index, 255, 0, 4),
        ("separate", separate, How::JudgeAgain, 256, 64, 0),
        ("separate", separate, compare, 63 * 4 + 4, 1, 256),
        ("separate", separate, index, 255 + 4, 1, 256),
        ("overlapping", overlapping, How::JudgeAgain, 4096, 64, 0),
        (
            "overlapping",
            overlapping,
            compare,
            43 * 64 + 651 + 21 * 64,
            21,
            4096,
        ),
        (
            "overlapping",
            overlapping,
            index,
            255 + 651 + 21 * 64,
            21,
            4096,
        ),
        // After a restart everything is compared once more, as without an index.
        (
            "overlapping",
            overlapping,
            How::NewIndex,
            43 * 64 + 651 + 21 * 64,
            21,
            4096,
        ),
        // A limit of half a judgment: 11 of the 21 are found in time (176 KiB); the other
        // ten and all 43 untouched ones use up their 32 KiB. Everything is judged again.
        (
            "overlapping",
            overlapping,
            half,
            176 + (10 + 43) * 32 + 4096,
            64,
            4096,
        ),
        // Without planning the index is no help, and finding the change was wasted.
        (
            "overlapping",
            overlapping,
            no_planning,
            255 + 43 * 64 + 651 + 21 * 64,
            21,
            4096,
        ),
    ];
    for (name, judgments, how, read_kib, judge_runs, kept_kib) in rows {
        let cost = cost(judgments, how);
        println!("{name:11} {how:?} {cost:?}");
        assert_eq!(
            cost,
            Cost {
                read_kib,
                judge_runs,
                kept_kib,
                hashed_kib: 0,
            },
            "{name} {how:?}"
        );
    }
}

/// Who rests on the changed value? The same 64 judgments on overlapping ranges, asked
/// through the index that notifies them. The costs were worked out beforehand by a second
/// calculation outside the crate, from the sizes of the records that are looked at.
#[test]
fn finding_who_rests_on_a_value_reads_kilobytes_and_no_value() {
    let overlapping = Judgments {
        count: 64,
        width: 64,
        apart: 3,
    };
    let (frontiers, input) = fixture();
    let before = snapshot(input, 1);
    let history = WitnessChangeIndex::new(&before, &frontiers, 4).unwrap();
    let captured: Vec<IndexedJudgment> = overlapping
        .ranges()
        .map(|(start, end)| {
            let request = WitnessRequest::RangeMembers { start, end };
            history.capture(&frontiers, vec![request]).unwrap()
        })
        .collect();
    let touched: Vec<u64> = (0..)
        .zip(overlapping.ranges())
        .filter(|(_, (start, end))| (*start..*end).contains(&CHANGED))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(touched.len(), 21);
    let change = WitnessChange::Key {
        domain: input.domain(),
        key: CHANGED,
    };
    for (strategy, steps, bytes) in [
        (RoutingStrategy::PrefixV1, 178, 12_272),
        (RoutingStrategy::SubtreeV2, 206, 12_904),
    ] {
        let limits = RoutingLimits {
            judgments: 64,
            dependencies: 64,
        };
        let mut index = InvalidationIndex::new_with_strategy(limits, strategy).unwrap();
        // A restart registers every judgment again, and each time the whole index is
        // written anew: 1 + 2 + ... + 64 dependencies, and none of the 256 KiB of values.
        let mut written = 0;
        for (id, judgment) in (0..).zip(&captured) {
            index
                .register(id, Some(judgment.judgment()), false)
                .unwrap();
            written += index.dependencies();
        }
        assert_eq!(written, 2_080);
        let needed = RoutingBudget { steps, bytes };
        let report = index.affected(change, needed);
        println!(
            "{strategy:?}: {:?} after writing {written} dependencies",
            report.spent
        );
        assert_eq!(report.candidates.as_ref(), Ok(&touched), "{strategy:?}");
        assert_eq!(report.spent, needed, "{strategy:?}");
        // One byte less, and there is no answer instead of a part of one.
        let short = RoutingBudget {
            bytes: bytes - 1,
            ..needed
        };
        assert!(index.affected(change, short).candidates.is_err());
    }
}

/// The 64 overlapping judgments rest on 253 different values. Kept outside, each of these
/// is there once, and each judgment has 64 identities of 32 bytes. The first time every
/// value of every judgment is hashed, and when they are read back, each kept one.
#[test]
fn values_kept_outside_the_judgments_cost_memory_once_and_hashing_instead() {
    let overlapping = Judgments {
        count: 64,
        width: 64,
        apart: 3,
    };
    let inside = cost(overlapping, How::Index { planning: 64 });
    for (read_back, hashed_kib) in [(false, 64 * 64), (true, 253)] {
        let how = How::Shared { read_back };
        let outside = cost(overlapping, how);
        println!("overlapping {how:?} {outside:?}");
        assert_eq!(
            outside,
            Cost {
                kept_kib: 253 + 64 * 64 * 32 / KIB,
                hashed_kib,
                ..inside
            }
        );
    }
}

#[test]
fn a_limit_adds_at_most_itself_to_judging_again() {
    let judgments = Judgments {
        count: 64,
        width: 64,
        apart: 3,
    };
    for limit_kib in [0, 1, 7, 32, 63] {
        let how = How::Compare {
            value_bytes: limit_kib * KIB,
        };
        let cost = cost(judgments, how);
        assert!(cost.read_kib <= 4096 + 64 * limit_kib, "{how:?} {cost:?}");
        assert_eq!(cost.judge_runs, 64, "{how:?}");
    }
}
