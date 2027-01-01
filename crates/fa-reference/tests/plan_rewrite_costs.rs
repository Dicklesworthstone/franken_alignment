//! What the rewrites of FA-070 save, measured on plans that were certified first.
//!
//! The source reads files and unpacks them. The amounts are checked. The times are printed and not
//! checked, because they belong to one machine:
//! `cargo test --test plan_rewrite_costs -- --nocapture`.
//! No model runs here, so the time that a judge takes to answer is not part of any number.

#[path = "support/observation_plans.rs"]
mod observation_plans;

use fa_reference::{
    full_input::ActualHelperInput,
    observation_algebra::{
        DecodeLaw, LawDeclaration, ReadWitness, WitnessSet,
        physical_plan::{PhysicalOperatorKind, PhysicalPlan},
        plan_run::{PlanRun, PlanSource, run_physical_plan},
        rewrites::{certify_rewrite, refusals_first, share_identical_steps},
    },
    witness::WitnessSnapshot,
};
use observation_plans::*;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const CAPTURED: usize = 1024;
/// Pairs of a length and a byte.
const PACKED: usize = 1024;
const RUN: u8 = 32;
const UNPACKED: usize = PACKED / 2 * RUN as usize;
const SHOWN: usize = 8 * 1024;
const LATER_RUNS: usize = 65;

struct Directory(PathBuf);

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn directory() -> Directory {
    let path = std::env::temp_dir().join(format!("fa-plan-rewrite-costs-{}", std::process::id()));
    std::fs::create_dir(&path).expect("a new directory");
    let packed: Vec<u8> = (0..PACKED / 2)
        .flat_map(|index| [RUN, (index % 251) as u8])
        .collect();
    std::fs::write(path.join("captured"), vec![7; CAPTURED]).expect("the captured object");
    std::fs::write(path.join("packed"), packed).expect("the packed object");
    std::fs::write(path.join("shown"), vec![b'?'; SHOWN - PROFILE_BYTES.len()]).expect("the view");
    Directory(path)
}

#[derive(Clone)]
struct Files<'a> {
    root: &'a Path,
    /// What the first probe measures. Its bound is 5.
    margin: i64,
}

impl Files<'_> {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        std::fs::read(self.root.join(name)).ok()
    }
}

impl PlanSource for Files<'_> {
    fn capture(&mut self, _source_id: u64, _source_generation: u64) -> Option<Vec<u8>> {
        self.read("captured")
    }

    /// Nobody sends anything here.
    fn receive(&mut self, _source_id: u64, _source_generation: u64) -> Option<Vec<u8>> {
        None
    }

    fn object(&mut self, _object_id: u64, _law: DecodeLaw) -> Option<(Vec<u8>, Vec<u8>)> {
        let packed = self.read("packed")?;
        let mut unpacked = Vec::new();
        for pair in packed.as_chunks::<2>().0 {
            unpacked.resize(unpacked.len() + usize::from(pair[0]), pair[1]);
        }
        Some((packed, unpacked))
    }

    fn snapshot(&mut self) -> Option<WitnessSnapshot> {
        None
    }

    fn similar(&mut self, _query_id: u64, _at_most: usize) -> Option<Vec<u64>> {
        None
    }

    fn refinement(
        &mut self,
        _parent: &WitnessSet,
        _law: LawDeclaration,
    ) -> Option<Vec<ReadWitness>> {
        None
    }

    fn margin(&mut self, probe_id: u64, decoded: &[u8]) -> Option<i64> {
        assert_eq!(decoded.len(), UNPACKED);
        Some(if probe_id == 71 { self.margin } else { -8 })
    }

    fn judge_input(&mut self, profile_id: u64, bytes: usize) -> Option<ActualHelperInput> {
        assert_eq!(self.read("shown")?.len() + PROFILE_BYTES.len(), bytes);
        judge_input(profile_id, bytes, b'?')
    }
}

/// Shows a judge its input first, and unpacks one object for each of two probes.
fn wasteful() -> PhysicalPlan {
    let mut steps = with(
        with(vec![opinion(&[])], object_from(1, closed_requirement())),
        vec![
            checkpoint(4, CLOSED_STREAM, lossless()),
            measurement(5, 71, 9, None),
            checkpoint(4, CLOSED_STREAM, lossless()),
            measurement(7, 72, -8, None),
            joined(vec![6, 8], BOUNDED),
            emission(9, 0),
        ],
    );
    for (operator, _) in &mut steps {
        match operator {
            PhysicalOperatorKind::Tap { bytes, .. } => *bytes = CAPTURED,
            PhysicalOperatorKind::Decode {
                encoded_bytes,
                decoded_bytes,
                ..
            } => (*encoded_bytes, *decoded_bytes) = (PACKED, UNPACKED),
            PhysicalOperatorKind::JudgeIndependent {
                submitted_bytes, ..
            } => *submitted_bytes = SHOWN,
            _ => {}
        }
    }
    plan(steps)
}

/// The last run, the time of the first one, and the median and longest time of the later ones.
fn timed(plan: &PhysicalPlan, source: &Files) -> (PlanRun, Duration, Duration, Duration) {
    let once = || {
        let mut source = source.clone();
        let start = Instant::now();
        let run = run_physical_plan(plan, &mut source).expect("the plan runs");
        (start.elapsed(), run)
    };
    let (first, mut run) = once();
    let mut later = Vec::with_capacity(LATER_RUNS);
    for _ in 0..LATER_RUNS {
        let (time, again) = once();
        assert_eq!(again, run);
        run = again;
        later.push(time);
    }
    later.sort_unstable();
    (run, first, later[LATER_RUNS / 2], later[LATER_RUNS - 1])
}

#[test]
fn a_certified_plan_unpacks_once_and_spares_the_judge_when_it_refuses() {
    let root = directory();
    let clear = Files {
        root: &root.0,
        margin: 9,
    };
    let original = wasteful();
    let rewritten = refusals_first(&share_identical_steps(&original).unwrap()).unwrap();
    let certificate = certify_rewrite(&original, &rewritten, &clear).expect("the same decision");
    assert_eq!(certificate.shared_steps(), 1);
    assert!(certificate.is_reordered());

    let too_close = Files {
        margin: 5,
        ..clear.clone()
    };
    println!("plan       result    steps  read  unpacked  shown  first run  later median  longest");
    let mut amounts = Vec::new();
    for (result, source) in [("answer", &clear), ("refusal", &too_close)] {
        for (name, plan) in [("original", &original), ("rewritten", certificate.plan())] {
            let (run, first, median, longest) = timed(plan, source);
            let work = run.work();
            println!(
                "{name:<10} {result:<8} {:>6} {:>5} {:>9} {:>6} {first:>10.1?} {median:>13.1?} {longest:>8.1?}",
                work.steps, work.bytes_read, work.bytes_decoded, work.judge_inputs,
            );
            assert_eq!(run.answer().is_some(), result == "answer");
            amounts.push((work.bytes_read, work.bytes_decoded, work.judge_inputs));
        }
    }
    assert_eq!(
        amounts,
        [
            (SHOWN + CAPTURED + 2 * PACKED, 2 * UNPACKED, 1),
            (SHOWN + CAPTURED + PACKED, UNPACKED, 1),
            (SHOWN + CAPTURED + PACKED, UNPACKED, 1),
            (CAPTURED + PACKED, UNPACKED, 0),
        ]
    );
}
