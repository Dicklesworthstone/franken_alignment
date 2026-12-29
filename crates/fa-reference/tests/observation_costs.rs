//! Observation plans are charged for what their runs took, and what is already promised comes
//! before new work (FA-071, plan §§14.6, 14.9, 18.1).

#[path = "support/observation_plans.rs"]
mod observation_plans;

use fa_reference::observation_algebra::{
    CancellationObligations, Knowledge, MAX_OPERATOR_BYTES, MAX_OPERATOR_CANDIDATES, Obligation,
    ObligationKind, ObservationRequirement, OperatorContext, PrivacyRestrictions, RequirementClass,
    cost_accounting::{
        CostLimits, CostRefusal, CostReport, MAX_ATTEMPTS, ObservationCosts, Tally, WorkClass,
    },
    physical_plan::{PhysicalOperatorKind, PhysicalPlan, PlanRefusalReason},
    plan_run::{PlanRunError, PlanWork},
};
use observation_plans::*;
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    time::Duration,
};

const PLENTY: PlanWork = PlanWork {
    steps: 200,
    bytes_read: 10_000,
    bytes_refined: 1_000,
    bytes_decoded: 10_000,
    candidates: 10,
    judge_inputs: 10,
};

const LIMITS: CostLimits = CostLimits {
    obligations: PLENTY,
    audit_floor: PLENTY,
    work: PLENTY,
    open_promises: 64,
    refined_bytes_per_attempt: 32,
};

fn reads(bytes_read: usize) -> PlanWork {
    PlanWork {
        bytes_read,
        ..PLENTY
    }
}

fn seconds(seconds: u64) -> Duration {
    Duration::from_secs(seconds)
}

/// One capture, which promises what is listed.
fn reading(bytes: usize, promises: &[ObligationKind]) -> PhysicalPlan {
    let (mut operator, _) = capture(CLOSED_STREAM);
    let PhysicalOperatorKind::Tap { bytes: planned, .. } = &mut operator else {
        panic!("a capture");
    };
    *planned = bytes;
    let context = OperatorContext::new(
        ObservationRequirement {
            class: RequirementClass::Capture,
            uncertainty: EXACT,
            basis: basis(),
        },
        PrivacyRestrictions::new(vec![label(1)]).expect("one label"),
        CancellationObligations::new(
            (1..)
                .zip(promises)
                .map(|(id, &kind)| Obligation { id, kind })
                .collect(),
        )
        .expect("distinct promises"),
        envelope(MAX_OPERATOR_BYTES, MAX_OPERATOR_CANDIDATES),
    );
    plan(vec![(operator, context)])
}

const KEPT: &[ObligationKind] = &[ObligationKind::RetainInput];
const TO_RESOLVE: &[ObligationKind] = &[ObligationKind::ResolveBeforeRelease];

/// Two measurements of one decoded object, then a judge.
fn judged() -> PhysicalPlan {
    plan(with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            measurement(4, 71, 9, None),
            measurement(4, 72, 9, None),
            joined(vec![5, 6], BOUNDED),
            opinion(&[8]),
            emission(7, 8),
        ],
    ))
}

fn admit(
    costs: &mut ObservationCosts,
    attempt: u64,
    class: WorkClass,
    plan: &PhysicalPlan,
) -> Result<(), CostRefusal> {
    costs.admit(attempt, class, plan.clone(), false, Duration::ZERO)
}

fn run(costs: &mut ObservationCosts, attempt: u64, lab: &mut Lab) -> Result<bool, CostRefusal> {
    costs
        .run(attempt, lab, &mut || Duration::ZERO)
        .map(|run| run.answer().is_some())
}

fn settle(costs: &mut ObservationCosts, attempt: u64, earlier: u64, plan: &PhysicalPlan) {
    let class = WorkClass::ExistingObligation { attempt: earlier };
    admit(costs, attempt, class, plan).expect("a promise can be kept");
    assert_eq!(run(costs, attempt, &mut Lab::of(plan)), Ok(true));
}

fn report(costs: &ObservationCosts) -> CostReport {
    let Knowledge::Known {
        value,
        basis: about,
    } = costs.report()
    else {
        panic!("a report");
    };
    assert_eq!(about, basis());
    value
}

#[test]
fn an_attempt_is_charged_for_what_its_run_really_read() {
    let plan = judged();
    // The source has less than the plan allows: 40 of 64 captured bytes and 20 of 32 encoded ones.
    let mut lab = Lab::of(&plan);
    lab.captures
        .values_mut()
        .for_each(|bytes| bytes.truncate(40));
    lab.objects
        .values_mut()
        .for_each(|(encoded, _)| encoded.truncate(20));
    let supplied = 40 + 20 + 24;
    let forecast = 64 + 32 + 24;
    let mut costs = ObservationCosts::new(
        basis(),
        CostLimits {
            work: reads(supplied + forecast),
            ..LIMITS
        },
    );

    // Until it has run, the attempt holds its whole forecast.
    admit(&mut costs, 1, WorkClass::Required, &plan).unwrap();
    assert_eq!(
        admit(&mut costs, 2, WorkClass::Required, &plan),
        Err(CostRefusal::OverAllowance)
    );
    assert_eq!(run(&mut costs, 1, &mut lab), Ok(true));
    assert_eq!(
        report(&costs).all.work,
        PlanWork {
            steps: 10,
            bytes_read: supplied,
            bytes_refined: 0,
            bytes_decoded: 48,
            candidates: 0,
            judge_inputs: 1,
        }
    );
    // What it did not need is free again, to the last byte.
    admit(&mut costs, 2, WorkClass::Required, &plan).unwrap();
    assert_eq!(
        admit(&mut costs, 3, WorkClass::Required, &reading(1, &[])),
        Err(CostRefusal::OverAllowance)
    );
    costs.withdraw(2).unwrap();
    admit(&mut costs, 3, WorkClass::Required, &reading(forecast, &[])).unwrap();
    assert_eq!(costs.withdraw(2), Err(CostRefusal::NotWaiting));
    assert_eq!(costs.withdraw(1), Err(CostRefusal::NotWaiting));
    assert_eq!(costs.withdraw(9), Err(CostRefusal::UnknownAttempt));
}

#[test]
fn new_work_waits_until_every_promise_can_be_kept() {
    let mut costs = ObservationCosts::new(
        basis(),
        CostLimits {
            obligations: reads(100),
            ..LIMITS
        },
    );
    let promising = reading(64, KEPT);
    admit(&mut costs, 1, WorkClass::Required, &promising).unwrap();
    // Nobody could read twice 64 bytes again. The same work without a promise is fine.
    assert_eq!(
        admit(&mut costs, 2, WorkClass::Required, &promising),
        Err(CostRefusal::UnfundedPromises)
    );
    admit(&mut costs, 2, WorkClass::Required, &reading(64, &[])).unwrap();

    assert_eq!(run(&mut costs, 1, &mut Lab::of(&promising)), Ok(true));
    let before = report(&costs);
    assert_eq!((before.open_promises, before.kept.bytes_read), (1, 64));
    settle(&mut costs, 3, 1, &reading(64, &[]));
    let after = report(&costs);
    assert_eq!((after.open_promises, after.kept.bytes_read), (0, 0));
    assert_eq!(after.all.recovery.bytes_read, 64);

    // Keeping the first promise used 64 of the 100 bytes, so 36 are left for others.
    assert_eq!(
        admit(&mut costs, 4, WorkClass::Required, &reading(37, KEPT)),
        Err(CostRefusal::UnfundedPromises)
    );
    admit(&mut costs, 4, WorkClass::Required, &reading(36, KEPT)).unwrap();
}

#[test]
fn a_kept_step_keeps_what_its_input_read() {
    // Only the measurement promises something. What it measured was decoded one step earlier.
    let mut steps = with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            measurement(4, 71, 9, None),
        ],
    );
    let labels: [&[u64]; 5] = [&[1], &[2], &[], &[], &[]];
    for ((_, step), labels) in steps.iter_mut().zip(labels) {
        let asked = step.requirement();
        *step = context(asked.class, asked.uncertainty, labels, &[]);
    }
    let plan = plan(steps);
    let mut costs = ObservationCosts::new(basis(), LIMITS);
    admit(&mut costs, 1, WorkClass::Required, &plan).unwrap();
    assert_eq!(
        report(&costs).open_promises,
        0,
        "nothing is promised before a run"
    );
    assert_eq!(run(&mut costs, 1, &mut Lab::of(&plan)), Ok(true));
    let report = report(&costs);
    assert_eq!(report.open_promises, 1);
    assert_eq!(
        report.kept,
        PlanWork {
            steps: 2,
            bytes_read: 32,
            bytes_decoded: 48,
            ..PlanWork::default()
        }
    );
}

#[test]
fn only_an_answer_ends_a_promise() {
    let promising = reading(64, KEPT);
    let again = reading(64, &[]);
    let settling = WorkClass::ExistingObligation { attempt: 1 };
    let mut costs = ObservationCosts::new(basis(), LIMITS);
    admit(&mut costs, 1, WorkClass::Required, &promising).unwrap();
    assert_eq!(
        admit(&mut costs, 2, settling, &again),
        Err(CostRefusal::NothingToSettle { attempt: 1 }),
        "it has not run"
    );
    assert_eq!(run(&mut costs, 1, &mut Lab::of(&promising)), Ok(true));

    // The source has lost the evidence.
    admit(&mut costs, 2, settling, &again).unwrap();
    assert_eq!(
        run(&mut costs, 2, &mut Lab::default()),
        Err(CostRefusal::Run(PlanRunError::NotSupplied {
            node_index: 0
        }))
    );
    assert_eq!(report(&costs).open_promises, 1);

    // The measurement is too close to call.
    let mut steps = verified_object();
    steps.extend([
        checkpoint(3, CLOSED_STREAM, lossless()),
        measurement(4, 71, 9, None),
    ]);
    let measuring = plan(steps);
    let mut lab = Lab::of(&measuring);
    lab.margins.insert(71, 5);
    admit(&mut costs, 3, settling, &measuring).unwrap();
    assert_eq!(run(&mut costs, 3, &mut lab), Ok(false));
    let held = report(&costs);
    assert_eq!((held.all.failed, held.all.held), (1, 1));
    assert_eq!(
        held.open_promises,
        1 + 4,
        "its own four promises came on top"
    );

    settle(&mut costs, 4, 1, &again);
    assert_eq!(report(&costs).open_promises, 4);
    settle(&mut costs, 5, 3, &again);
    assert_eq!(report(&costs).open_promises, 0);
    for attempt in [1, 3, 4, 99] {
        assert_eq!(
            admit(
                &mut costs,
                6,
                WorkClass::ExistingObligation { attempt },
                &again
            ),
            Err(CostRefusal::NothingToSettle { attempt })
        );
    }
}

#[test]
fn an_unknown_outcome_is_never_given_back() {
    let plan = reading(64, &[]);
    let mut costs = ObservationCosts::new(
        basis(),
        CostLimits {
            work: reads(3 * 64),
            ..LIMITS
        },
    );
    admit(&mut costs, 1, WorkClass::Required, &plan).unwrap();
    // The run is cut off before it can report its end.
    let mut calls = 0;
    let cut_off = catch_unwind(AssertUnwindSafe(|| {
        costs.run(1, &mut Lab::of(&plan), &mut || {
            calls += 1;
            assert!(calls < 2, "cut off");
            Duration::ZERO
        })
    }));
    assert!(cut_off.is_err());
    let unknown = report(&costs).all;
    assert_eq!((unknown.unknown, unknown.asked()), (1, 1));
    assert_eq!(unknown.work.bytes_read, 64, "the whole forecast");

    assert_eq!(costs.withdraw(1), Err(CostRefusal::OutcomeUnknown));
    assert_eq!(
        run(&mut costs, 1, &mut Lab::of(&plan)),
        Err(CostRefusal::NotWaiting),
        "nor is it tried again under the same name"
    );
    assert_eq!(
        admit(&mut costs, 2, WorkClass::Optional, &plan),
        Err(CostRefusal::ObligationsFirst { attempt: 1 })
    );
    admit(&mut costs, 2, WorkClass::Required, &plan).unwrap();

    // Finding out what became of it lets optional work go on, and returns no byte.
    settle(&mut costs, 3, 1, &plan);
    admit(&mut costs, 4, WorkClass::Optional, &plan).unwrap();
    assert_eq!(
        admit(&mut costs, 5, WorkClass::Optional, &reading(1, &[])),
        Err(CostRefusal::OverAllowance)
    );
}

#[test]
fn optional_work_waits_for_what_has_to_be_resolved() {
    for (promises, waits) in [(TO_RESOLVE, true), (KEPT, false), (&[][..], false)] {
        let promising = reading(64, promises);
        let mut costs = ObservationCosts::new(basis(), LIMITS);
        admit(&mut costs, 1, WorkClass::Required, &promising).unwrap();
        assert_eq!(run(&mut costs, 1, &mut Lab::of(&promising)), Ok(true));
        let optional = reading(8, &[]);
        if waits {
            assert_eq!(
                admit(&mut costs, 2, WorkClass::Optional, &optional),
                Err(CostRefusal::ObligationsFirst { attempt: 1 })
            );
            for (attempt, class) in [(3, WorkClass::Required), (4, WorkClass::AuditFloor)] {
                admit(&mut costs, attempt, class, &optional).unwrap();
            }
            settle(&mut costs, 5, 1, &promising_nothing(&promising));
        }
        admit(&mut costs, 2, WorkClass::Optional, &optional).unwrap();
    }
}

fn promising_nothing(plan: &PhysicalPlan) -> PhysicalPlan {
    let PhysicalOperatorKind::Tap { bytes, .. } = plan.nodes[0].operator else {
        panic!("a capture");
    };
    reading(bytes, &[])
}

#[test]
fn each_account_pays_only_for_its_own_work() {
    let plan = reading(64, &[]);
    let mut costs = ObservationCosts::new(
        basis(),
        CostLimits {
            obligations: reads(64),
            audit_floor: reads(64),
            work: reads(3 * 64),
            ..LIMITS
        },
    );
    let promising = reading(64, KEPT);
    admit(&mut costs, 1, WorkClass::Required, &promising).unwrap();
    assert_eq!(run(&mut costs, 1, &mut Lab::of(&promising)), Ok(true));
    admit(&mut costs, 2, WorkClass::Required, &plan).unwrap();

    // The source hands out one byte too many while the promise is kept. That byte counts.
    let settling = WorkClass::ExistingObligation { attempt: 1 };
    let mut generous = Lab::of(&plan);
    generous
        .captures
        .values_mut()
        .for_each(|bytes| bytes.push(7));
    admit(&mut costs, 3, settling, &plan).unwrap();
    assert_eq!(
        run(&mut costs, 3, &mut generous),
        Err(CostRefusal::Run(PlanRunError::LargerThanPlanned {
            node_index: 0
        }))
    );
    assert_eq!(report(&costs).all.recovery.bytes_read, 65);

    // The reserve is gone and the promise is still open. So no new work, although the third
    // account has room for one more. That room goes to the promise.
    assert_eq!(
        admit(&mut costs, 4, WorkClass::Required, &plan),
        Err(CostRefusal::UnfundedPromises)
    );
    admit(&mut costs, 5, settling, &plan).unwrap();
    assert_eq!(run(&mut costs, 5, &mut Lab::of(&plan)), Ok(true));
    assert_eq!(report(&costs).open_promises, 0);
    assert_eq!(
        admit(&mut costs, 6, WorkClass::Required, &plan),
        Err(CostRefusal::OverAllowance)
    );

    // The audit floor never paid for any of that, and pays for nothing else.
    admit(&mut costs, 7, WorkClass::AuditFloor, &plan).unwrap();
    assert_eq!(
        admit(&mut costs, 8, WorkClass::AuditFloor, &reading(1, &[])),
        Err(CostRefusal::OverAllowance)
    );
}

#[test]
fn an_actor_cannot_force_more_refinement_than_one_attempt_may_have() {
    let refined = |times: usize| {
        plan(with(
            vec![capture(CLOSED_STREAM)],
            (0..times).map(refinement).collect(),
        ))
    };
    let mut costs = ObservationCosts::new(
        basis(),
        CostLimits {
            work: PlanWork {
                bytes_refined: 48,
                ..PLENTY
            },
            ..LIMITS
        },
    );
    assert_eq!(
        admit(&mut costs, 1, WorkClass::Required, &refined(3)),
        Err(CostRefusal::OverRefinementLimit {
            planned: 48,
            limit: 32
        })
    );
    let twice = refined(2);
    admit(&mut costs, 1, WorkClass::Required, &twice).unwrap();
    assert_eq!(run(&mut costs, 1, &mut Lab::of(&twice)), Ok(true));
    let work = report(&costs).all.work;
    assert_eq!((work.bytes_read, work.bytes_refined), (64, 32));
    // Asking again under another name draws on the same allowance.
    assert_eq!(
        admit(&mut costs, 2, WorkClass::Required, &twice),
        Err(CostRefusal::OverAllowance)
    );
    admit(&mut costs, 2, WorkClass::Required, &refined(1)).unwrap();
}

#[test]
fn an_attempt_needs_a_valid_plan_a_new_name_and_room() {
    let mut costs = ObservationCosts::new(
        basis(),
        CostLimits {
            open_promises: 2,
            ..LIMITS
        },
    );
    let mut empty = reading(64, &[]);
    empty.nodes.clear();
    assert_eq!(
        admit(&mut costs, 1, WorkClass::Required, &empty),
        Err(CostRefusal::Plan(PlanRefusalReason::EmptyOrOversizedPlan))
    );
    let waiting = plan(vec![
        capture(OPEN_STREAM),
        projection(0, OPEN_STREAM),
        prefix(1, open_requirement()),
    ]);
    assert_eq!(
        admit(&mut costs, 1, WorkClass::Required, &waiting),
        Err(CostRefusal::NotArrived)
    );
    admit(&mut costs, 1, WorkClass::Required, &reading(8, KEPT)).unwrap();
    assert_eq!(
        admit(&mut costs, 1, WorkClass::Required, &reading(8, &[])),
        Err(CostRefusal::AttemptUsed)
    );
    let two = reading(
        8,
        &[ObligationKind::RetainInput, ObligationKind::RetainWitness],
    );
    assert_eq!(
        admit(&mut costs, 2, WorkClass::Required, &two),
        Err(CostRefusal::TooManyPromises { open: 1, added: 2 })
    );
    admit(&mut costs, 2, WorkClass::Required, &reading(8, KEPT)).unwrap();
    assert_eq!(
        run(&mut costs, 3, &mut Lab::default()),
        Err(CostRefusal::UnknownAttempt)
    );

    let mut full = ObservationCosts::new(basis(), LIMITS);
    let nothing = reading(0, &[]);
    for attempt in 0..MAX_ATTEMPTS as u64 {
        admit(&mut full, attempt, WorkClass::Required, &nothing).unwrap();
        full.withdraw(attempt).unwrap();
    }
    assert_eq!(
        admit(&mut full, u64::MAX, WorkClass::Required, &nothing),
        Err(CostRefusal::TooManyAttempts)
    );
}

#[test]
fn the_report_counts_every_attempt_and_every_wait() {
    let mut costs = ObservationCosts::new(basis(), LIMITS);
    let plan = reading(64, &[]);
    let required = WorkClass::Required;
    let mut at = |attempt, attacked, now| {
        costs.admit(attempt, required, plan.clone(), attacked, seconds(now))
    };
    at(1, false, 0).unwrap();
    at(2, true, 2).unwrap();
    assert_eq!(at(2, true, 2), Err(CostRefusal::AttemptUsed));
    assert_eq!(at(1, false, 2), Err(CostRefusal::AttemptUsed));
    at(3, true, 3).unwrap();
    at(4, false, 3).unwrap();
    at(5, false, 3).unwrap();
    costs.withdraw(4).unwrap();

    let mut lab = Lab::of(&plan);
    let mut times = [5, 9].into_iter().map(seconds);
    let mut clock = || times.next().expect("the start and the end");
    costs.run(1, &mut lab, &mut clock).unwrap();
    // The clock goes back for a moment. Time does not.
    let mut times = [8, 12].into_iter().map(seconds);
    let mut clock = || times.next().expect("the start and the end");
    costs.run(2, &mut lab, &mut clock).unwrap();
    let mut times = [12, 13].into_iter().map(seconds);
    let mut clock = || times.next().expect("the start and the end");
    costs
        .run(3, &mut Lab::default(), &mut clock)
        .expect_err("a source without the evidence");

    let report = report(&costs);
    let took = |steps| PlanWork {
        steps,
        bytes_read: 2 * 64,
        ..PlanWork::default()
    };
    assert_eq!(
        report.all,
        Tally {
            refused: 2,
            withdrawn: 1,
            waiting: 1,
            answered: 2,
            failed: 1,
            work: took(3),
            time_waiting: seconds(5 + 7 + 9),
            longest_wait: seconds(9),
            time_running: seconds(4 + 3 + 1),
            ..Tally::default()
        }
    );
    assert_eq!(report.all.asked(), 7);
    assert_eq!(
        report.under_attack,
        Tally {
            refused: 1,
            answered: 1,
            failed: 1,
            work: PlanWork {
                bytes_read: 64,
                ..took(2)
            },
            time_waiting: seconds(7 + 9),
            longest_wait: seconds(9),
            time_running: seconds(3 + 1),
            ..Tally::default()
        }
    );
    assert_eq!(report.first_run, Some(seconds(4)));
}

/// What the test knows about an attempt without asking the ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Waiting,
    Promised,
    Over,
}

#[derive(Clone)]
struct World {
    costs: ObservationCosts,
    /// Bytes and fate of the attempts 1, 2, 3 and so on.
    attempts: Vec<(usize, bool, Fate)>,
    really_read: usize,
}

impl World {
    fn admit(&mut self, class: WorkClass, bytes: usize, promises: bool) -> bool {
        let attempt = self.attempts.len() as u64 + 1;
        let plan = reading(bytes, if promises { KEPT } else { &[] });
        let admitted = admit(&mut self.costs, attempt, class, &plan).is_ok();
        if admitted {
            self.attempts.push((bytes, promises, Fate::Waiting));
        }
        admitted
    }

    fn first(&self, fate: Fate) -> Option<usize> {
        self.attempts.iter().position(|attempt| attempt.2 == fate)
    }

    fn run(&mut self, index: usize) {
        let (bytes, promises, fate) = &mut self.attempts[index];
        let answered = run(
            &mut self.costs,
            index as u64 + 1,
            &mut Lab::of(&reading(*bytes, &[])),
        );
        assert_eq!(answered, Ok(true));
        *fate = if *promises {
            Fate::Promised
        } else {
            Fate::Over
        };
        self.really_read += *bytes;
    }

    fn settle(&mut self, index: usize) -> bool {
        let class = WorkClass::ExistingObligation {
            attempt: index as u64 + 1,
        };
        let admitted = self.admit(class, self.attempts[index].0, false);
        if admitted {
            self.run(self.attempts.len() - 1);
            self.attempts[index].2 = Fate::Over;
        }
        admitted
    }
}

/// Whatever is asked for in whatever order, each promise that the ledger let anyone make can be
/// kept afterwards, and no more is read than the three accounts hold.
#[test]
fn every_promise_can_be_kept_after_any_order_of_events() {
    fn explore(world: &World, depth: usize, seen: &mut [usize; 2]) {
        let mut end = world.clone();
        while let Some(index) = end.first(Fate::Waiting) {
            end.run(index);
        }
        while let Some(index) = end.first(Fate::Promised) {
            assert!(end.settle(index), "{:?}", end.attempts);
        }
        assert!(end.really_read <= 150 + 40 + 200);
        assert_eq!(report(&end.costs).all.work.bytes_read, end.really_read);
        assert_eq!(report(&end.costs).open_promises, 0);
        if depth == 0 {
            return;
        }
        for event in 0..6 {
            let mut next = world.clone();
            let admitted = match event {
                0 => next.admit(WorkClass::Required, 64, true),
                1 => next.admit(WorkClass::Optional, 64, false),
                2 => next.admit(WorkClass::AuditFloor, 32, true),
                3 => match next.first(Fate::Waiting) {
                    Some(index) => {
                        next.run(index);
                        true
                    }
                    None => continue,
                },
                4 => match next.first(Fate::Waiting) {
                    Some(index) => {
                        next.costs.withdraw(index as u64 + 1).unwrap();
                        next.attempts[index].2 = Fate::Over;
                        true
                    }
                    None => continue,
                },
                _ => match next.first(Fate::Promised) {
                    Some(index) => {
                        assert!(next.settle(index));
                        true
                    }
                    None => continue,
                },
            };
            seen[usize::from(admitted)] += 1;
            if admitted {
                explore(&next, depth - 1, seen);
            }
        }
    }
    let world = World {
        costs: ObservationCosts::new(
            basis(),
            CostLimits {
                obligations: reads(150),
                audit_floor: reads(40),
                work: reads(200),
                ..LIMITS
            },
        ),
        attempts: Vec::new(),
        really_read: 0,
    };
    let mut seen = [0, 0];
    explore(&world, 6, &mut seen);
    let [refused, admitted] = seen;
    assert!(refused > 100 && admitted > 1000, "{refused} {admitted}");
}
