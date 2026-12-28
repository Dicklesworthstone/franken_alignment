//! What observation plans cost, charged from their runs (FA-071, plan §§14.6, 14.9, 18.1, 18.7).
//!
//! An attempt is admitted with the forecast of its plan and charged for what its run took. Nobody
//! types in either. There are three accounts. One pays only for settling what earlier attempts
//! promised, one only for the audit floor, and the third for all other work. A new attempt is
//! refused when the first account could no longer pay for every promise that is still open.
//!
//! The costs are counts of concrete things, never a number for risk. The ledger lives in memory.
//! It does not know whether an answer was useful, or whether the plan that settles an attempt
//! looks at the right thing.

use std::{collections::BTreeMap, time::Duration};

use super::{
    Basis, Knowledge, Obligation, ObligationKind,
    physical_plan::{
        PhysicalPlan, PlanRefusalReason, operator_dependencies, validate_physical_plan,
    },
    plan_run::{PlanRun, PlanRunError, PlanSource, PlanWork, forecast, run_metered},
};

pub const MAX_ATTEMPTS: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkClass {
    /// Takes the kept steps of an earlier attempt again, or finds out what became of it. It ends
    /// that attempt's promises if it has an answer.
    ExistingObligation {
        attempt: u64,
    },
    AuditFloor,
    Required,
    /// Waits while an outcome is unknown or something has to be resolved.
    Optional,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostLimits {
    pub obligations: PlanWork,
    pub audit_floor: PlanWork,
    pub work: PlanWork,
    /// How many promises may be open at the same time.
    pub open_promises: usize,
    pub refined_bytes_per_attempt: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostRefusal {
    AttemptUsed,
    TooManyAttempts,
    UnknownAttempt,
    Plan(PlanRefusalReason),
    /// The plan waits for messages that have not arrived.
    NotArrived,
    OtherBasis,
    OverRefinementLimit {
        planned: usize,
        limit: usize,
    },
    TooManyPromises {
        open: usize,
        added: usize,
    },
    /// The account for obligations could not pay for every open promise and the new ones.
    UnfundedPromises,
    /// This attempt has to be settled before optional work.
    ObligationsFirst {
        attempt: u64,
    },
    NothingToSettle {
        attempt: u64,
    },
    OverAllowance,
    /// The attempt has begun or was withdrawn.
    NotWaiting,
    /// The attempt began and never reported an end, so nothing is given back.
    OutcomeUnknown,
    Run(PlanRunError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Account {
    Obligations,
    AuditFloor,
    Work,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Answered,
    Held,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Waiting,
    /// A run that ends says so before anyone else can look. If this is seen, the run was cut off.
    Begun {
        began: Duration,
    },
    Ended {
        began: Duration,
        ended: Duration,
        outcome: Outcome,
    },
    Withdrawn,
}

#[derive(Clone, Debug)]
struct Attempt {
    class: WorkClass,
    account: Account,
    plan: PhysicalPlan,
    under_attack: bool,
    asked: Duration,
    state: State,
    /// For each step of the plan.
    forecast: Vec<PlanWork>,
    spent: Vec<PlanWork>,
    settled: bool,
}

impl Attempt {
    /// The whole forecast until the run has ended.
    fn charge(&self) -> PlanWork {
        match self.state {
            State::Waiting | State::Begun { .. } => total(&self.forecast),
            State::Ended { .. } => total(&self.spent),
            State::Withdrawn => PlanWork::default(),
        }
    }

    fn promises(&self) -> Promises {
        match self.state {
            _ if self.settled => Promises::default(),
            State::Waiting | State::Begun { .. } => Promises::of(&self.plan, &self.forecast),
            State::Ended { .. } => Promises::of(&self.plan, &self.spent),
            State::Withdrawn => Promises::default(),
        }
    }

    fn has_begun(&self) -> bool {
        matches!(self.state, State::Begun { .. } | State::Ended { .. })
    }

    fn is_unsettled(&self) -> bool {
        !self.settled
            && match self.state {
                State::Begun { .. } => true,
                State::Ended { .. } => !self.promises().open.is_empty(),
                State::Waiting | State::Withdrawn => false,
            }
    }

    fn comes_before_optional_work(&self) -> bool {
        self.is_unsettled()
            && (matches!(self.state, State::Begun { .. })
                || self
                    .promises()
                    .open
                    .iter()
                    .any(|promise| promise.kind == ObligationKind::ResolveBeforeRelease))
    }
}

/// What steps have promised, and what it takes to take the kept steps once more.
#[derive(Clone, Debug, Default)]
struct Promises {
    open: Vec<Obligation>,
    work: PlanWork,
}

impl Promises {
    /// A step with an obligation keeps what it read and what its inputs read. Steps that never
    /// began promised nothing.
    fn of(plan: &PhysicalPlan, steps: &[PlanWork]) -> Self {
        let mut open = Vec::new();
        let mut kept = vec![false; plan.nodes.len()];
        for (index, node) in plan.nodes.iter().enumerate() {
            let taken_on = node.context.cancellation.entries();
            if steps[index].steps == 0 || taken_on.is_empty() {
                continue;
            }
            for obligation in taken_on {
                if !open.contains(obligation) {
                    open.push(*obligation);
                }
            }
            kept[index] = true;
            for input in operator_dependencies(&node.operator) {
                kept[input] = true;
            }
        }
        let work = steps
            .iter()
            .zip(kept)
            .filter(|&(_, kept)| kept)
            .fold(PlanWork::default(), |sum, (step, _)| sum.plus(*step));
        Self {
            open,
            // Reading the evidence again asks no judge and searches nothing.
            work: PlanWork {
                candidates: 0,
                judge_inputs: 0,
                ..work
            },
        }
    }
}

fn total(steps: &[PlanWork]) -> PlanWork {
    steps
        .iter()
        .fold(PlanWork::default(), |sum, step| sum.plus(*step))
}

/// The attempts of one kind, by how they ended, and what they took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub refused: usize,
    pub withdrawn: usize,
    pub waiting: usize,
    pub answered: usize,
    /// The run ended without an answer, as the plan allows.
    pub held: usize,
    pub failed: usize,
    /// The run never reported its end.
    pub unknown: usize,
    /// Of the attempts that began. An unknown one counts with its whole forecast.
    pub work: PlanWork,
    /// The part of `work` that settled earlier attempts.
    pub recovery: PlanWork,
    pub time_waiting: Duration,
    pub longest_wait: Duration,
    pub time_running: Duration,
}

impl Tally {
    /// Every attempt that was asked for, the refused ones too.
    pub fn asked(&self) -> usize {
        self.refused
            + self.withdrawn
            + self.waiting
            + self.answered
            + self.held
            + self.failed
            + self.unknown
    }

    fn count(&mut self, attempt: &Attempt) {
        let began = match attempt.state {
            State::Waiting => {
                self.waiting += 1;
                return;
            }
            State::Withdrawn => {
                self.withdrawn += 1;
                return;
            }
            State::Begun { began } => {
                self.unknown += 1;
                began
            }
            State::Ended {
                began,
                ended,
                outcome,
            } => {
                match outcome {
                    Outcome::Answered => self.answered += 1,
                    Outcome::Held => self.held += 1,
                    Outcome::Failed => self.failed += 1,
                }
                self.time_running = self.time_running.saturating_add(ended - began);
                began
            }
        };
        let waited = began - attempt.asked;
        self.time_waiting = self.time_waiting.saturating_add(waited);
        self.longest_wait = self.longest_wait.max(waited);
        self.work = self.work.plus(attempt.charge());
        if matches!(attempt.class, WorkClass::ExistingObligation { .. }) {
            self.recovery = self.recovery.plus(attempt.charge());
        }
    }
}

/// Costs, with every attempt in the denominator. A report permits nothing:
///
/// ```compile_fail,E0599
/// use fa_reference::observation_algebra::cost_accounting::CostReport;
/// fn forge_permit(report: CostReport) {
///     let _ = report.into_permit();
/// }
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CostReport {
    pub all: Tally,
    /// The attempts that the caller marked as made under an attack.
    pub under_attack: Tally,
    pub open_promises: usize,
    /// What the open promises keep, and so what reading it again takes.
    pub kept: PlanWork,
    /// How long the first run took that ended. It started cold.
    pub first_run: Option<Duration>,
}

/// The attempts to answer one question, and the three accounts that pay for them.
#[derive(Clone, Debug)]
pub struct ObservationCosts {
    basis: Basis,
    limits: CostLimits,
    attempts: BTreeMap<u64, Attempt>,
    refused: usize,
    refused_under_attack: usize,
    first_run: Option<Duration>,
    /// The latest time that a caller named. It never goes back.
    now: Duration,
}

impl ObservationCosts {
    pub fn new(basis: Basis, limits: CostLimits) -> Self {
        Self {
            basis,
            limits,
            attempts: BTreeMap::new(),
            refused: 0,
            refused_under_attack: 0,
            first_run: None,
            now: Duration::ZERO,
        }
    }

    /// Reserves what the plan forecasts. `under_attack` is the caller's own label.
    pub fn admit(
        &mut self,
        attempt: u64,
        class: WorkClass,
        plan: PhysicalPlan,
        under_attack: bool,
        now: Duration,
    ) -> Result<(), CostRefusal> {
        self.now = self.now.max(now);
        let account = self.admission(attempt, class, &plan).inspect_err(|_| {
            self.refused += 1;
            self.refused_under_attack += usize::from(under_attack);
        })?;
        let forecast = forecast(&plan);
        self.attempts.insert(
            attempt,
            Attempt {
                class,
                account,
                under_attack,
                asked: self.now,
                state: State::Waiting,
                spent: vec![PlanWork::default(); forecast.len()],
                forecast,
                plan,
                settled: false,
            },
        );
        Ok(())
    }

    fn admission(
        &self,
        attempt: u64,
        class: WorkClass,
        plan: &PhysicalPlan,
    ) -> Result<Account, CostRefusal> {
        if self.attempts.contains_key(&attempt) {
            return Err(CostRefusal::AttemptUsed);
        }
        if self.attempts.len() >= MAX_ATTEMPTS {
            return Err(CostRefusal::TooManyAttempts);
        }
        let Knowledge::Known { value: summary, .. } =
            validate_physical_plan(plan).map_err(CostRefusal::Plan)?
        else {
            return Err(CostRefusal::NotArrived);
        };
        if summary.root_basis() != self.basis {
            return Err(CostRefusal::OtherBasis);
        }
        let steps = forecast(plan);
        let planned = total(&steps);
        if planned.bytes_refined > self.limits.refined_bytes_per_attempt {
            return Err(CostRefusal::OverRefinementLimit {
                planned: planned.bytes_refined,
                limit: self.limits.refined_bytes_per_attempt,
            });
        }
        if let WorkClass::ExistingObligation { attempt } = class
            && !self
                .attempts
                .get(&attempt)
                .is_some_and(Attempt::is_unsettled)
        {
            return Err(CostRefusal::NothingToSettle { attempt });
        }
        if class == WorkClass::Optional
            && let Some((&attempt, _)) = self
                .attempts
                .iter()
                .find(|(_, earlier)| earlier.comes_before_optional_work())
        {
            return Err(CostRefusal::ObligationsFirst { attempt });
        }

        let added = Promises::of(plan, &steps);
        let (open, kept) = self.open_promises(None);
        if !added.open.is_empty() && open + added.open.len() > self.limits.open_promises {
            return Err(CostRefusal::TooManyPromises {
                open,
                added: added.open.len(),
            });
        }
        let obligations = self.charged(Account::Obligations);
        let is_new_work = matches!(class, WorkClass::Required | WorkClass::Optional);
        if ((is_new_work && open > 0) || !added.open.is_empty())
            && !obligations
                .plus(kept)
                .plus(added.work)
                .fits(self.limits.obligations)
        {
            return Err(CostRefusal::UnfundedPromises);
        }

        match class {
            WorkClass::ExistingObligation { attempt } => {
                let kept_for_others = self.open_promises(Some(attempt)).1;
                if obligations
                    .plus(kept_for_others)
                    .plus(planned)
                    .fits(self.limits.obligations)
                {
                    return Ok(Account::Obligations);
                }
                self.fits(Account::Work, self.limits.work, planned)
            }
            WorkClass::AuditFloor => {
                self.fits(Account::AuditFloor, self.limits.audit_floor, planned)
            }
            WorkClass::Required | WorkClass::Optional => {
                self.fits(Account::Work, self.limits.work, planned)
            }
        }
    }

    fn fits(
        &self,
        account: Account,
        limit: PlanWork,
        planned: PlanWork,
    ) -> Result<Account, CostRefusal> {
        if !self.charged(account).plus(planned).fits(limit) {
            return Err(CostRefusal::OverAllowance);
        }
        Ok(account)
    }

    fn charged(&self, account: Account) -> PlanWork {
        self.attempts
            .values()
            .filter(|attempt| attempt.account == account)
            .fold(PlanWork::default(), |sum, attempt| {
                sum.plus(attempt.charge())
            })
    }

    /// The open promises of all attempts but one, and what they keep.
    fn open_promises(&self, except: Option<u64>) -> (usize, PlanWork) {
        self.attempts
            .iter()
            .filter(|&(&attempt, _)| Some(attempt) != except)
            .map(|(_, attempt)| attempt.promises())
            .fold((0, PlanWork::default()), |(open, work), promises| {
                (open + promises.open.len(), work.plus(promises.work))
            })
    }

    /// Runs the plan of an admitted attempt, once. What the run did not need becomes free again.
    /// If the source panics, the attempt keeps its whole reservation and its outcome is unknown.
    pub fn run(
        &mut self,
        attempt: u64,
        source: &mut impl PlanSource,
        clock: &mut impl FnMut() -> Duration,
    ) -> Result<PlanRun, CostRefusal> {
        let began = self.now.max(clock());
        self.now = began;
        let record = self
            .attempts
            .get_mut(&attempt)
            .ok_or(CostRefusal::UnknownAttempt)?;
        if record.state != State::Waiting {
            return Err(CostRefusal::NotWaiting);
        }
        record.state = State::Begun { began };
        let run = run_metered(&record.plan, source, &[], &mut record.spent);
        let ended = began.max(clock());
        let outcome = match &run {
            Ok(run) if run.answer().is_some() => Outcome::Answered,
            Ok(_) => Outcome::Held,
            Err(_) => Outcome::Failed,
        };
        record.state = State::Ended {
            began,
            ended,
            outcome,
        };
        let class = record.class;
        self.now = ended;
        self.first_run.get_or_insert(ended - began);
        if outcome == Outcome::Answered
            && let WorkClass::ExistingObligation { attempt } = class
            && let Some(settled) = self.attempts.get_mut(&attempt)
        {
            settled.settled = true;
        }
        run.map_err(CostRefusal::Run)
    }

    /// Gives back what was reserved for an attempt that never began.
    pub fn withdraw(&mut self, attempt: u64) -> Result<(), CostRefusal> {
        let record = self
            .attempts
            .get_mut(&attempt)
            .ok_or(CostRefusal::UnknownAttempt)?;
        match record.state {
            State::Waiting => {
                record.state = State::Withdrawn;
                Ok(())
            }
            State::Begun { .. } => Err(CostRefusal::OutcomeUnknown),
            State::Ended { .. } | State::Withdrawn => Err(CostRefusal::NotWaiting),
        }
    }

    pub fn report(&self) -> Knowledge<CostReport> {
        let mut report = CostReport {
            first_run: self.first_run,
            ..CostReport::default()
        };
        report.all.refused = self.refused;
        report.under_attack.refused = self.refused_under_attack;
        for attempt in self.attempts.values() {
            report.all.count(attempt);
            if attempt.under_attack {
                report.under_attack.count(attempt);
            }
            if attempt.has_begun() {
                let promises = attempt.promises();
                report.open_promises += promises.open.len();
                report.kept = report.kept.plus(promises.work);
            }
        }
        Knowledge::known(report, self.basis)
    }
}
