//! Resume sparse placement at the exact next edge, not at the start of a search.
//! The original synchronous planner remains an independent scheduling oracle.
use super::storage::{Layout, Residual, Rows, Search, Step, filled, project};
use super::{
    AuthorityGraph, CutPlan, CutPlanOutcome, CutPlanningLimits, CutPlanningWork, EnforcerCost,
    Error, begin_at_actors, block, cut_gates, path_to_a_sink, unreachable_sinks,
};
use std::fmt;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutPlanningStatus {
    Planning,
    Ready,
    Failed(Error),
    Interrupted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutPlanningProgress {
    pub status: CutPlanningStatus,
    pub work: CutPlanningWork,
    /// Next atomic edge allowance, not the remaining cost. Augmenting a
    /// forward/reverse pair requires two visits in the SAME poll.
    pub minimum_edge_visits: usize,
}

#[derive(Clone, Copy)]
enum Phase {
    Original,
    AllGates,
    Residual,
    Final,
    Bottleneck { at: usize, amount: u64 },
    Augment { at: usize, amount: u64, next: u64 },
}

/// Frozen graph, costs and lifetime limits; private partial flow/partitions.
/// No host borrow, deployment handle, credential or accepted cut is retained.
/// Polling preserves the original sparse ordering, parallel channels and exact
/// work accounting. A result is still only input to the independent verifier.
///
/// Construction/projection, residual allocation, queue bookkeeping, path and
/// result materialization remain bounded synchronous work. Edge quanta are NOT
/// wall-clock, allocation, syscall or cancellation-latency guarantees.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::mediation::planning::CutPlanningCursor;
/// fn fork(run: CutPlanningCursor) { let _ = run.clone(); }
/// ```
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::mediation::{VerifiedCut, planning::CutPlanningCursor};
/// fn certify(run: CutPlanningCursor) -> VerifiedCut { run.finish().unwrap() }
/// ```
#[must_use = "finish the complete plan or cancel without installing a partial cut"]
pub struct CutPlanningCursor {
    graph: AuthorityGraph,
    units: Vec<u64>,
    finite_bound: u64,
    infinity: u64,
    limits: CutPlanningLimits,
    layout: Layout,
    rows: Rows<Step>,
    blocked: Vec<bool>,
    search: Search,
    /// The steps or arcs of the current row that are still to be read.
    row: Range<usize>,
    residual: Option<Residual>,
    flow: u64,
    gates: Vec<u64>,
    phase: Phase,
    work: CutPlanningWork,
    status: CutPlanningStatus,
    interrupted: bool,
    minimum: usize,
    outcome: Option<CutPlanOutcome>,
}
impl fmt::Debug for CutPlanningCursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CutPlanningCursor")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl AuthorityGraph {
    /// Same admission as plan_minimum_cut; no searches or augmentations yet.
    /// Every poll spends the original FIXED lifetime allowance. Repeated polls
    /// cannot buy a larger search, reset prices, or change the selected graph.
    pub fn begin_minimum_cut(
        &self,
        costs: &[EnforcerCost],
        limits: CutPlanningLimits,
    ) -> Result<CutPlanningCursor, Error> {
        limits.validate()?;
        self.begin_within(costs, limits)
    }

    pub(super) fn begin_within(
        &self,
        costs: &[EnforcerCost],
        limits: CutPlanningLimits,
    ) -> Result<CutPlanningCursor, Error> {
        let start = self.start(costs, limits)?;
        let spec = self.spec();
        let mut search = Search::new(2 * spec.nodes.len() + 2)?;
        begin_at_actors(spec, &mut search);
        Ok(CutPlanningCursor {
            graph: self.clone(),
            units: start.units,
            finite_bound: start.total,
            infinity: start.infinity,
            limits,
            layout: start.layout,
            // The immutable graph shares its original declaration.
            rows: project(spec)?,
            blocked: filled(spec.nodes.len(), false)?,
            search,
            row: 0..0,
            residual: None,
            flow: 0,
            gates: Vec::new(),
            phase: Phase::Original,
            work: CutPlanningWork::of(spec, &start.layout),
            status: CutPlanningStatus::Planning,
            interrupted: false,
            minimum: 1,
            outcome: None,
        })
    }
}

impl CutPlanningCursor {
    pub fn graph(&self) -> &AuthorityGraph {
        &self.graph
    }
    pub fn progress(&self) -> CutPlanningProgress {
        CutPlanningProgress {
            status: if self.interrupted {
                CutPlanningStatus::Interrupted
            } else {
                self.status
            },
            work: self.work,
            minimum_edge_visits: if self.status == CutPlanningStatus::Planning && !self.interrupted
            {
                self.minimum
            } else {
                0
            },
        }
    }

    /// Zero does no work. Completed polls may run bounded phase bookkeeping
    /// after the last charged edge, so the exact lifetime allowance can finish.
    /// Errors and unwinds are terminal; neither exports an incumbent cut.
    pub fn advance(&mut self, max_edge_visits: usize) -> Result<CutPlanningProgress, Error> {
        if self.interrupted {
            return Err(Error::WrongState);
        }
        match self.status {
            CutPlanningStatus::Failed(error) => return Err(error),
            CutPlanningStatus::Ready => return Ok(self.progress()),
            CutPlanningStatus::Interrupted => return Err(Error::WrongState),
            CutPlanningStatus::Planning => {}
        }
        if max_edge_visits == 0 {
            return Ok(self.progress());
        }
        self.interrupted = true;
        let result = self.run(max_edge_visits);
        self.interrupted = false;
        if let Err(error) = result {
            self.status = CutPlanningStatus::Failed(error);
            return Err(error);
        }
        Ok(self.progress())
    }

    pub fn cancel(self) -> CutPlanningWork {
        self.work
    }

    /// Complete proposal data only. The original verifier, not this optimizer,
    /// owns coverage certification. Consuming an incomplete job returns no plan.
    pub fn finish(self) -> Result<CutPlan, Error> {
        if self.interrupted {
            return Err(Error::WrongState);
        }
        match self.status {
            CutPlanningStatus::Ready => Ok(CutPlan {
                outcome: self.outcome.ok_or(Error::Incomplete)?,
                work: self.work,
            }),
            CutPlanningStatus::Failed(error) => Err(error),
            _ => Err(Error::Incomplete),
        }
    }

    fn run(&mut self, mut left: usize) -> Result<(), Error> {
        while self.status == CutPlanningStatus::Planning {
            // Resolve only bounded, zero-edge bookkeeping. Searches visit the
            // complete reachable residual side, exactly as the original solver.
            let cost = self.next_cost()?;
            if self.status == CutPlanningStatus::Ready {
                break;
            }
            self.minimum = cost;
            if cost > left {
                break;
            }
            self.work.visit(cost, self.limits.edge_visits)?;
            left -= cost;
            self.step()?;
        }
        Ok(())
    }

    fn next_cost(&mut self) -> Result<usize, Error> {
        loop {
            match self.phase {
                Phase::Bottleneck { at, amount } => {
                    if at != self.source() {
                        return Ok(1);
                    }
                    let next = self.flow.checked_add(amount).ok_or(Error::Overflow)?;
                    if amount == 0 || next > self.finite_bound {
                        return Err(Error::Binding);
                    }
                    self.phase = Phase::Augment {
                        at: self.sink(),
                        amount,
                        next,
                    };
                }
                Phase::Augment { at, next, .. } => {
                    if at != self.source() {
                        return Ok(2);
                    }
                    self.flow = next;
                    self.work.augmentations += 1;
                    self.phase = Phase::Residual;
                    self.start_search(true);
                }
                _ => {
                    if !self.row.is_empty() {
                        return Ok(1);
                    }
                    if let Some(from) = self.search.take() {
                        self.row = match &self.residual {
                            Some(residual) if matches!(self.phase, Phase::Residual) => {
                                residual.rows.range(from)
                            }
                            _ => self.rows.range(from),
                        };
                        continue;
                    }
                    self.end_search()?;
                    if self.status == CutPlanningStatus::Ready {
                        return Ok(0);
                    }
                }
            }
        }
    }

    fn step(&mut self) -> Result<(), Error> {
        match self.phase {
            Phase::Bottleneck { at, amount } => {
                let arc = self.search.by(at).ok_or(Error::Binding)?;
                let residual = self.residual.as_ref().ok_or(Error::Incomplete)?;
                self.phase = Phase::Bottleneck {
                    at: residual.origin(arc),
                    amount: amount.min(residual.rows.items[arc].remaining),
                };
            }
            Phase::Augment { at, amount, next } => {
                let arc = self.search.by(at).ok_or(Error::Binding)?;
                let residual = self.residual.as_mut().ok_or(Error::Incomplete)?;
                residual.push(arc, amount)?;
                self.phase = Phase::Augment {
                    at: residual.origin(arc),
                    amount,
                    next,
                };
            }
            Phase::Residual => {
                let index = self.row.next().ok_or(Error::Incomplete)?;
                let residual = self.residual.as_ref().ok_or(Error::Incomplete)?;
                let arc = residual.rows.items[index];
                if arc.remaining > 0 {
                    self.search.find(arc.to as usize, index);
                }
            }
            Phase::Original | Phase::AllGates | Phase::Final => {
                let index = self.row.next().ok_or(Error::Incomplete)?;
                let step = self.rows.items[index];
                if !self.blocked[step.to as usize] {
                    self.search.find(step.to as usize, step.edge as usize);
                }
            }
        }
        Ok(())
    }

    fn source(&self) -> usize {
        2 * self.graph.spec().nodes.len()
    }
    fn sink(&self) -> usize {
        self.source() + 1
    }
    fn start_search(&mut self, residual: bool) {
        if residual {
            let source = self.source();
            self.search.begin();
            self.search.root(source);
        } else {
            begin_at_actors(self.graph.spec(), &mut self.search);
        }
    }
    fn ready(&mut self, outcome: CutPlanOutcome) {
        self.outcome = Some(outcome);
        self.status = CutPlanningStatus::Ready;
        self.minimum = 0;
    }
    fn end_search(&mut self) -> Result<(), Error> {
        let spec = self.graph.spec();
        match self.phase {
            Phase::Original => {
                let sinks = unreachable_sinks(spec, &self.search);
                if !sinks.is_empty() {
                    self.ready(CutPlanOutcome::Unreachable { sinks });
                } else {
                    let gates = spec.enforcers.iter().map(|gate| gate.node);
                    block(spec, &mut self.blocked, gates);
                    self.phase = Phase::AllGates;
                    self.start_search(false);
                }
            }
            Phase::AllGates => {
                if let Some(path) = path_to_a_sink(spec, &self.search) {
                    self.ready(CutPlanOutcome::Bypass(path));
                } else {
                    let residual = Residual::of(spec, &self.units, self.infinity)?;
                    self.work.residual(&residual, &self.layout)?;
                    self.residual = Some(residual);
                    self.phase = Phase::Residual;
                    self.start_search(true);
                }
            }
            Phase::Residual => {
                if self.search.seen(self.sink()) {
                    self.phase = Phase::Bottleneck {
                        at: self.sink(),
                        amount: u64::MAX,
                    };
                } else {
                    self.gates = cut_gates(spec, &self.units, &self.search, self.flow)?;
                    block(spec, &mut self.blocked, self.gates.iter().copied());
                    self.phase = Phase::Final;
                    self.start_search(false);
                }
            }
            Phase::Final => {
                let gates = std::mem::take(&mut self.gates);
                let planned = self.graph.planned(gates, self.flow, &self.search)?;
                self.ready(CutPlanOutcome::Candidate(planned));
            }
            _ => return Err(Error::WrongState),
        }
        Ok(())
    }
}
