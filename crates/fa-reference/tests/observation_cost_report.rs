//! What the ledger of FA-071 reports about runs on real files, and what the ledger itself costs
//! (plan §§14.6, 14.9, 18.1).
//!
//! The files count for themselves what they hand out, and the report has to say the same. It
//! includes a run that fails halfway, the work of reading its evidence again, an attack that wants
//! more than one attempt may have, and the time that requests wait for each other. Every case
//! runs in a process of its own. Times are printed and not checked, because they belong to one
//! machine: `cargo test --test observation_cost_report -- --nocapture`.

#[path = "support/observation_files.rs"]
mod observation_files;
#[path = "support/observation_plans.rs"]
mod observation_plans;
#[path = "support/own_process.rs"]
mod own_process;

use fa_reference::observation_algebra::{
    Knowledge,
    cost_accounting::{
        CostLimits, CostRefusal, CostReport, MAX_ATTEMPTS, ObservationCosts, Tally, WorkClass,
    },
    physical_plan::{PhysicalOperatorKind, PhysicalPlan},
    plan_run::{PlanRunError, PlanWork},
};
use observation_files::*;
use observation_plans::*;
use own_process::{Cost, for_each_case, forget_the_peak, peak_kib};
use std::time::{Duration, Instant};

const PLENTY: PlanWork = PlanWork {
    steps: 1 << 20,
    bytes_read: 1 << 20,
    bytes_refined: 1 << 20,
    bytes_decoded: 1 << 20,
    candidates: 1 << 20,
    judge_inputs: 1 << 20,
};

const LIMITS: CostLimits = CostLimits {
    obligations: PLENTY,
    audit_floor: PLENTY,
    work: PLENTY,
    open_promises: 1 << 20,
    refined_bytes_per_attempt: 2 * REFINED,
};

/// Two measurements of one unpacked object, then a judge.
fn judged() -> Vec<Step> {
    with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            measurement(4, 71, 9, None),
            measurement(4, 72, -8, None),
            joined(vec![5, 6], BOUNDED),
            opinion(&[8]),
            emission(7, 8),
        ],
    )
}

/// Reads and unpacks the same object once more, and promises nothing new.
fn again() -> PhysicalPlan {
    let mut steps = with(
        verified_object(),
        vec![checkpoint(3, CLOSED_STREAM, lossless())],
    );
    let labels: [&[u64]; 5] = [&[1], &[2], &[], &[], &[]];
    for ((_, step), labels) in steps.iter_mut().zip(labels) {
        let asked = step.requirement();
        *step = context(asked.class, asked.uncertainty, labels, &[]);
    }
    plan(for_files(steps))
}

fn refined(times: usize) -> PhysicalPlan {
    plan(for_files(with(
        vec![capture(CLOSED_STREAM)],
        (0..times).map(refinement).collect(),
    )))
}

fn report(costs: &ObservationCosts) -> CostReport {
    let Knowledge::Known { value, .. } = costs.report() else {
        panic!("a report");
    };
    value
}

fn a_shift() {
    let evidence = Evidence::new("observation-cost-report");
    let mut files = Files::of(&evidence, 9);
    let mut costs = ObservationCosts::new(basis(), LIMITS);
    let begun = Instant::now();
    let mut clock = || begun.elapsed();

    // The plan allows twice what the captured file has.
    let mut plan = plan(for_files(judged()));
    let PhysicalOperatorKind::Tap { bytes, .. } = &mut plan.nodes[0].operator else {
        panic!("a capture");
    };
    *bytes = 2 * CAPTURED;
    for (attempt, plan, under_attack) in
        [(1, &plan, false), (2, &plan, false), (3, &refined(2), true)]
    {
        costs
            .admit(
                attempt,
                WorkClass::Required,
                plan.clone(),
                under_attack,
                clock(),
            )
            .expect("there is enough for all three");
    }
    assert_eq!(
        costs.admit(4, WorkClass::Required, refined(3), true, clock()),
        Err(CostRefusal::OverRefinementLimit {
            planned: 3 * REFINED,
            limit: 2 * REFINED
        })
    );

    let first = costs.run(1, &mut files, &mut clock).expect("it runs");
    assert!(first.answer().is_some());
    // The packed object is away for a moment, so the second run ends halfway.
    let (here, away) = (evidence.0.join("packed"), evidence.0.join("away"));
    std::fs::rename(&here, &away).unwrap();
    assert_eq!(
        costs.run(2, &mut files, &mut clock),
        Err(CostRefusal::Run(PlanRunError::NotSupplied {
            node_index: 4
        }))
    );
    std::fs::rename(&away, &here).unwrap();
    let third = costs.run(3, &mut files, &mut clock).expect("it runs");
    assert!(third.answer().is_some());
    for (attempt, earlier) in [(5, 1), (6, 2)] {
        let class = WorkClass::ExistingObligation { attempt: earlier };
        costs
            .admit(attempt, class, again(), false, clock())
            .expect("what is promised can be paid");
        let read = costs.run(attempt, &mut files, &mut clock).expect("it runs");
        assert!(read.answer().is_some());
    }

    let report = report(&costs);
    let all = report.all;
    let per_run = CAPTURED + PACKED;
    let expected = PlanWork {
        steps: 10 + 5 + 3 + 2 * 5,
        bytes_read: (per_run + SHOWN) + 2 * CAPTURED + 2 * per_run,
        bytes_refined: 2 * REFINED,
        bytes_decoded: 3 * UNPACKED,
        candidates: 0,
        judge_inputs: 1,
    };
    assert_eq!(all.work, expected);
    let handed_out = PlanWork {
        steps: expected.steps,
        ..files.handed_out
    };
    assert_eq!(all.work, handed_out, "the files say the same");
    assert_eq!(
        (all.asked(), all.answered, all.failed, all.refused),
        (6, 4, 1, 1)
    );
    assert_eq!(all.recovery.bytes_read, 2 * per_run);
    let attacked = report.under_attack;
    assert_eq!(
        (attacked.asked(), attacked.answered, attacked.refused),
        (2, 1, 1)
    );
    // Only the attacked attempt still has to keep what it captured.
    assert_eq!(
        (report.open_promises, report.kept.bytes_read),
        (1, CAPTURED)
    );
    let first_run = report.first_run.expect("something ran");
    assert!(all.longest_wait >= first_run, "the others waited for it");
    assert!(all.time_waiting >= all.longest_wait && all.time_running >= first_run);

    let of = |tally: Tally| {
        format!(
            "\"asked\":{},\"answered\":{},\"failed\":{},\"refused\":{},\"bytes_read\":{},\"bytes_read_per_answer\":{},\"bytes_refined\":{},\"bytes_unpacked\":{},\"judge_inputs\":{},\"recovery_bytes_read\":{},\"waiting_us\":{},\"longest_wait_us\":{},\"running_us\":{}",
            tally.asked(),
            tally.answered,
            tally.failed,
            tally.refused,
            tally.work.bytes_read,
            tally.work.bytes_read / tally.answered,
            tally.work.bytes_refined,
            tally.work.bytes_decoded,
            tally.work.judge_inputs,
            tally.recovery.bytes_read,
            tally.time_waiting.as_micros(),
            tally.longest_wait.as_micros(),
            tally.time_running.as_micros(),
        )
    };
    println!(
        "{{\"schema\":\"fa.observation-cost-report/1\",\"optimized\":{},\"first_run_us\":{},\"open_promises\":{},\"kept_bytes\":{},\"all\":{{{}}},\"under_attack\":{{{}}}}}",
        !cfg!(debug_assertions),
        first_run.as_micros(),
        report.open_promises,
        report.kept.bytes_read,
        of(all),
        of(attacked),
    );
}

/// Every attempt but one has run and still has promises open. The last one is worked through
/// completely and then refused, because nothing is left for it.
fn a_full_ledger() {
    let plan = plan(judged());
    let bytes = 64 + 32 + 24;
    let before = forget_the_peak();
    let mut costs = ObservationCosts::new(
        basis(),
        CostLimits {
            work: PlanWork {
                bytes_read: (MAX_ATTEMPTS - 1) * bytes,
                ..PLENTY
            },
            ..LIMITS
        },
    );
    let mut clock = || Duration::ZERO;
    for attempt in 1..MAX_ATTEMPTS as u64 {
        let class = WorkClass::Required;
        costs
            .admit(attempt, class, plan.clone(), false, Duration::ZERO)
            .expect("there is room");
        let run = costs.run(attempt, &mut Lab::of(&plan), &mut clock);
        assert!(run.expect("it runs").answer().is_some());
    }
    let ledger = peak_kib()
        .zip(before)
        .map(|(peak, before)| peak.saturating_sub(before));
    assert!(report(&costs).open_promises >= MAX_ATTEMPTS - 1);

    let (refused, cost) = Cost::of(20, || {
        costs.admit(
            MAX_ATTEMPTS as u64,
            WorkClass::Required,
            plan.clone(),
            false,
            Duration::ZERO,
        )
    });
    assert_eq!(refused, Err(CostRefusal::OverAllowance));
    println!(
        "{{\"schema\":\"fa.observation-ledger-cost/1\",\"attempts\":{},\"steps_per_attempt\":{},\"ledger_kib\":{},{}}}",
        MAX_ATTEMPTS - 1,
        plan.nodes.len(),
        ledger.map_or("null".to_owned(), |kib| kib.to_string()),
        cost.json()
    );
    if let (Some(ledger), Some(peak)) = (ledger, cost.peak_kib) {
        assert!(ledger < 64 * 1_024, "the ledger needs {ledger} KiB");
        assert!(peak < 1_024, "one admission needs {peak} KiB");
    }
}

#[test]
fn a_report_from_real_runs_says_what_the_files_handed_out() {
    for_each_case(
        "a_report_from_real_runs_says_what_the_files_handed_out",
        2,
        |case| [a_shift, a_full_ledger][case](),
    );
}
