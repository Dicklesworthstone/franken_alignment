//! What the rewrites of FA-070 save, measured on plans that are certified afterwards.
//!
//! The source reads files and unpacks them. Every plan runs in a process of its own, where no
//! plan has run or been certified before. The files may still be in the memory of the operating
//! system. The amounts and the memory are checked. The times are printed and not checked, because
//! they belong to one machine: `cargo test --test plan_rewrite_costs -- --nocapture`.
//! No model runs here, so the time that a judge takes to answer is not part of any number.

#[path = "support/observation_files.rs"]
mod observation_files;
#[path = "support/observation_plans.rs"]
mod observation_plans;
#[path = "support/own_process.rs"]
mod own_process;

use fa_reference::observation_algebra::{
    physical_plan::PhysicalPlan,
    plan_run::run_physical_plan,
    rewrites::{certify_rewrite, refusals_first, share_identical_steps},
};
use observation_files::*;
use observation_plans::*;
use own_process::{Cost, for_each_case};

const LATER_RUNS: usize = 65;

/// Shows a judge its input first, and unpacks one object for each of two probes.
fn wasteful() -> PhysicalPlan {
    plan(for_files(with(
        with(vec![opinion(&[])], object_from(1, closed_requirement())),
        vec![
            checkpoint(4, CLOSED_STREAM, lossless()),
            measurement(5, 71, 9, None),
            checkpoint(4, CLOSED_STREAM, lossless()),
            measurement(7, 72, -8, None),
            joined(vec![6, 8], BOUNDED),
            emission(9, 0),
        ],
    )))
}

/// What each plan takes from the source: bytes read, bytes unpacked and inputs for a judge.
const CASES: [(&str, &str, (usize, usize, usize)); 4] = [
    (
        "original",
        "answer",
        (SHOWN + CAPTURED + 2 * PACKED, 2 * UNPACKED, 1),
    ),
    (
        "rewritten",
        "answer",
        (SHOWN + CAPTURED + PACKED, UNPACKED, 1),
    ),
    (
        "original",
        "refusal",
        (SHOWN + CAPTURED + PACKED, UNPACKED, 1),
    ),
    ("rewritten", "refusal", (CAPTURED + PACKED, UNPACKED, 0)),
];

fn measure(case: usize) {
    let (name, result, expected) = CASES[case];
    let evidence = Evidence::new("plan-rewrite-costs");
    let clear = Files::of(&evidence, 9);
    let source = Files::of(&evidence, if result == "answer" { 9 } else { 5 });
    let original = wasteful();
    let rewritten = refusals_first(&share_identical_steps(&original).unwrap()).unwrap();
    let plan = if name == "original" {
        &original
    } else {
        &rewritten
    };
    let (run, cost) = Cost::of(LATER_RUNS, || {
        run_physical_plan(plan, &mut source.clone()).expect("the plan runs")
    });
    let work = run.work();
    println!(
        "{{\"schema\":\"fa.plan-rewrite-cost/2\",\"plan\":\"{name}\",\"result\":\"{result}\",\"steps\":{},\"bytes_read\":{},\"bytes_unpacked\":{},\"judge_inputs\":{},{}}}",
        work.steps,
        work.bytes_read,
        work.bytes_decoded,
        work.judge_inputs,
        cost.json()
    );
    assert_eq!(run.answer().is_some(), result == "answer");
    assert_eq!(
        (work.bytes_read, work.bytes_decoded, work.judge_inputs),
        expected
    );
    if let Some(peak) = cost.peak_kib {
        assert!(peak < 4_096, "{name}, {result}: {peak} KiB");
    }

    // Only now, so that it warms nothing up: both plans decide the same.
    let certificate = certify_rewrite(&original, &rewritten, &clear).expect("the same decision");
    assert_eq!(certificate.plan(), &rewritten);
    assert_eq!(certificate.shared_steps(), 1);
    assert!(certificate.is_reordered());
}

#[test]
fn a_certified_plan_unpacks_once_and_spares_the_judge_when_it_refuses() {
    for_each_case(
        "a_certified_plan_unpacks_once_and_spares_the_judge_when_it_refuses",
        CASES.len(),
        measure,
    );
}
