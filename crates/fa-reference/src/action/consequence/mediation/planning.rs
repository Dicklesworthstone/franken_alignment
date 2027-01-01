//! Sparse, bounded placement of registered enforcers (plan 15.6-15.9).
//!
//! Costs describe the operator's declared placement objective, not risk or
//! permission. Vertex splitting and residual max-flow select a minimum-cost
//! candidate. The result is deliberately NOT a VerifiedCut: the original
//! independent checker must still verify it before any live gate accepts it.
//! Completeness, provenance and functioning enforcers remain assumptions.

mod cooperative;
mod storage;
pub use cooperative::{CutPlanningCursor, CutPlanningProgress, CutPlanningStatus};

use super::{
    AuthorityGraph, CutProposal, GraphSpec, MAX_CUT_NODES, MAX_EDGES, MAX_NODES, NodeKind,
    PathWitness,
};
use crate::Error;
use storage::{Layout, Residual, Rows, Search, Step, filled, ordinal, project};

/// Nobody has shown that every admitted graph has a plan within this. The hardest ones that we
/// could build need less than 5 million visits. A graph that needs more is refused.
pub const MAX_PLANNING_EDGE_VISITS: usize = 8_388_608;
/// Both forward and reverse arcs: one split per vertex, every original edge,
/// and at most one synthetic root/sink edge per original vertex.
pub const MAX_RESIDUAL_ARCS: usize = 2 * (MAX_EDGES + 2 * MAX_NODES);
/// What a plan for the largest graph holds, if every node is an actor or a sink.
pub const MAX_PLANNING_BYTES: usize =
    match Layout::new(MAX_NODES, MAX_EDGES, MAX_NODES, MAX_CUT_NODES) {
        Some(layout) => layout.bytes(),
        None => panic!("the largest admitted graph has a layout"),
    };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnforcerCost {
    pub node: u64,
    /// Positive integer deployment cost; no implicit price for an omitted gate.
    pub units: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutPlanningLimits {
    pub residual_arcs: usize,
    pub edge_visits: usize,
    /// Bytes for the projection and the working memory together. A plan that needs
    /// more is refused before the projection is made.
    pub memory_bytes: usize,
}
impl Default for CutPlanningLimits {
    fn default() -> Self {
        Self {
            residual_arcs: MAX_RESIDUAL_ARCS,
            edge_visits: MAX_PLANNING_EDGE_VISITS,
            memory_bytes: MAX_PLANNING_BYTES,
        }
    }
}
impl CutPlanningLimits {
    fn validate(self) -> Result<(), Error> {
        let within = |limit, most| (1..=most).contains(&limit);
        if within(self.residual_arcs, MAX_RESIDUAL_ARCS)
            && within(self.edge_visits, MAX_PLANNING_EDGE_VISITS)
            && within(self.memory_bytes, MAX_PLANNING_BYTES)
        {
            Ok(())
        } else {
            Err(Error::Limit)
        }
    }
}

/// Sizes and work, not latency. edge_visits counts graph/residual search
/// examinations and every residual arc examined/updated while augmenting.
///
/// The bytes are those of the lists that the planner makes, all with their final
/// length from the start. The declared graph, which the plan shares, and the answer
/// are not among them, nor is what an allocator adds to each list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CutPlanningWork {
    pub projection_nodes: usize,
    pub projection_edges: usize,
    /// The declared edges, ordered by the node where they begin.
    pub projection_bytes: usize,
    pub residual_vertices: usize,
    pub residual_arcs: usize,
    /// Prices, marks, the lists of a search and, once it is needed, the residual graph.
    pub working_bytes: usize,
    pub edge_visits: usize,
    pub augmentations: usize,
}
impl CutPlanningWork {
    fn of(spec: &GraphSpec, layout: &Layout) -> Self {
        Self {
            projection_nodes: spec.nodes.len(),
            projection_edges: spec.edges.len(),
            projection_bytes: layout.projection_bytes,
            working_bytes: layout.search_bytes,
            ..Self::default()
        }
    }

    fn residual(&mut self, residual: &Residual, layout: &Layout) -> Result<(), Error> {
        self.residual_vertices = 2 * self.projection_nodes + 2;
        self.residual_arcs = residual.rows.items.len();
        self.working_bytes += layout.residual_bytes;
        if self.residual_arcs == layout.arcs {
            Ok(())
        } else {
            Err(Error::Binding)
        }
    }

    fn visit(&mut self, count: usize, limit: usize) -> Result<(), Error> {
        let next = self.edge_visits.checked_add(count).ok_or(Error::Limit)?;
        if next > limit {
            return Err(Error::Limit);
        }
        self.edge_visits = next;
        Ok(())
    }
}

/// Editable proposal data, not an optimality certificate or an effect key.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::mediation::{VerifiedCut, planning::PlannedCut};
/// fn elevate(plan: PlannedCut) -> VerifiedCut { plan }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedCut {
    pub proposal: CutProposal,
    pub total_cost: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutPlanOutcome {
    Candidate(PlannedCut),
    /// An actual modeled route avoids ALL registered enforcers. Spending more
    /// on those enforcers cannot cover it; the inventory/topology must change.
    Bypass(PathWitness),
    /// Preserve the original checker's non-vacuity rule for every declared sink.
    Unreachable {
        sinks: Vec<u64>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CutPlan {
    pub outcome: CutPlanOutcome,
    pub work: CutPlanningWork,
}

impl AuthorityGraph {
    /// Plan over ALL actor roots, ALL protected sinks and ONLY registered
    /// enforcers. Every enforcer must have exactly one explicit positive cost.
    /// Non-enforcers, unregistered enforcer-shaped nodes and individual channels
    /// cannot be removed by the optimizer. Parallel/reverse/self-loop channels
    /// are retained separately. Determinism uses the graph's canonical ID order,
    /// not a claim of lexicographically smallest choice among equal-cost cuts.
    ///
    /// Sparse storage is O(V + E); no V-by-V capacity matrix is constructed.
    /// Arcs and bytes of the complete plan are counted from the sizes of the graph
    /// and refused before the projection is allocated. Search and augmentation
    /// share one work ceiling; exhaustion returns no candidate.
    /// These are bounded reference semantics, not qualified production scaling.
    pub fn plan_minimum_cut(
        &self,
        costs: &[EnforcerCost],
        limits: CutPlanningLimits,
    ) -> Result<CutPlan, Error> {
        limits.validate()?;
        self.plan_within(costs, limits)
    }

    fn start(&self, costs: &[EnforcerCost], limits: CutPlanningLimits) -> Result<Start, Error> {
        self.admitted_inventory()?;
        let spec = self.spec();
        let (units, total) = validate_costs(spec, costs)?;
        // An uncuttable arc must cost strictly more than ALL legal cuts. Never
        // saturate an overflowing sum or confuse an expensive gate with infinity.
        let infinity = total.checked_add(1).ok_or(Error::Overflow)?;
        let terminals = spec
            .nodes
            .iter()
            .filter(|node| matches!(node.kind, NodeKind::Actor | NodeKind::Sink))
            .count();
        let (nodes, edges, gates) = (spec.nodes.len(), spec.edges.len(), spec.enforcers.len());
        let layout = Layout::new(nodes, edges, terminals, gates).ok_or(Error::Limit)?;
        if layout.arcs > limits.residual_arcs || layout.bytes() > limits.memory_bytes {
            return Err(Error::Limit);
        }
        Ok(Start {
            units,
            total,
            infinity,
            layout,
        })
    }

    fn plan_within(
        &self,
        costs: &[EnforcerCost],
        limits: CutPlanningLimits,
    ) -> Result<CutPlan, Error> {
        let start = self.start(costs, limits)?;
        let limit = limits.edge_visits;
        let spec = self.spec();
        let mut work = CutPlanningWork::of(spec, &start.layout);
        let rows = project(spec)?;
        let source = 2 * spec.nodes.len();
        let sink = source + 1;
        let mut search = Search::new(sink + 1)?;
        let mut blocked = filled(spec.nodes.len(), false)?;
        reach(spec, &rows, &blocked, &mut search, &mut work, limit)?;
        let unreachable = unreachable_sinks(spec, &search);
        if !unreachable.is_empty() {
            return Ok(CutPlan {
                outcome: CutPlanOutcome::Unreachable { sinks: unreachable },
                work,
            });
        }
        block(
            spec,
            &mut blocked,
            spec.enforcers.iter().map(|gate| gate.node),
        );
        reach(spec, &rows, &blocked, &mut search, &mut work, limit)?;
        if let Some(path) = path_to_a_sink(spec, &search) {
            return Ok(CutPlan {
                outcome: CutPlanOutcome::Bypass(path),
                work,
            });
        }
        // All-gates removal disconnected every originally reachable sink, so a
        // finite cut exists. The two synthetic vertices cannot themselves be cut.
        let mut residual = Residual::of(spec, &start.units, start.infinity)?;
        work.residual(&residual, &start.layout)?;
        let ends = (source, sink);
        let flow = maximum_flow(
            &mut residual,
            ends,
            start.total,
            &mut search,
            &mut work,
            limit,
        )?;
        let gates = cut_gates(spec, &start.units, &search, flow)?;
        // Recompute the ordinary graph partition, not a split-network partition.
        // This remains untrusted input to the separate original cut checker.
        block(spec, &mut blocked, gates.iter().copied());
        reach(spec, &rows, &blocked, &mut search, &mut work, limit)?;
        Ok(CutPlan {
            outcome: CutPlanOutcome::Candidate(self.planned(gates, flow, &search)?),
            work,
        })
    }

    /// The candidate, after a last search without its gates.
    fn planned(&self, gates: Vec<u64>, flow: u64, search: &Search) -> Result<PlannedCut, Error> {
        let spec = self.spec();
        if path_to_a_sink(spec, search).is_some() {
            return Err(Error::Binding);
        }
        let nodes = spec.nodes.iter().enumerate();
        let reachable = nodes.filter(|(index, _)| search.seen(*index));
        Ok(PlannedCut {
            proposal: CutProposal {
                graph: self.clone(),
                gates,
                reachable: reachable.map(|(_, node)| node.id).collect(),
            },
            total_cost: flow,
        })
    }
}

/// What both planners know before their first search.
struct Start {
    /// The price of every enforcer, in the order of the declaration.
    units: Vec<u64>,
    total: u64,
    infinity: u64,
    layout: Layout,
}

fn validate_costs(spec: &GraphSpec, costs: &[EnforcerCost]) -> Result<(Vec<u64>, u64), Error> {
    if costs.len() > MAX_CUT_NODES {
        return Err(Error::Limit);
    }
    // No price is zero, so a zero stays where a price is missing.
    let mut units = filled(spec.enforcers.len(), 0)?;
    let mut total = 0_u64;
    for cost in costs {
        if cost.units == 0 {
            return Err(Error::InvalidInput);
        }
        let gate = spec
            .enforcers
            .binary_search_by_key(&cost.node, |gate| gate.node)
            .map_err(|_| Error::Binding)?;
        if std::mem::replace(&mut units[gate], cost.units) != 0 {
            return Err(Error::Duplicate);
        }
        total = total.checked_add(cost.units).ok_or(Error::Overflow)?;
    }
    if units.contains(&0) {
        return Err(Error::Incomplete);
    }
    Ok((units, total))
}

/// Block these nodes and no others.
fn block(spec: &GraphSpec, blocked: &mut [bool], nodes: impl Iterator<Item = u64>) {
    blocked.fill(false);
    for id in nodes {
        blocked[ordinal(spec, id)] = true;
    }
}

fn begin_at_actors(spec: &GraphSpec, search: &mut Search) {
    search.begin();
    for (index, node) in spec.nodes.iter().enumerate() {
        if node.kind == NodeKind::Actor {
            search.root(index);
        }
    }
}

/// Follow every edge from the actors on, but none into a blocked node.
fn reach(
    spec: &GraphSpec,
    rows: &Rows<Step>,
    blocked: &[bool],
    search: &mut Search,
    work: &mut CutPlanningWork,
    limit: usize,
) -> Result<(), Error> {
    begin_at_actors(spec, search);
    while let Some(from) = search.take() {
        for step in &rows.items[rows.range(from)] {
            work.visit(1, limit)?;
            let to = step.to as usize;
            if !blocked[to] {
                search.find(to, step.edge as usize);
            }
        }
    }
    Ok(())
}

fn sinks(spec: &GraphSpec) -> impl Iterator<Item = (usize, u64)> {
    let nodes = spec.nodes.iter().enumerate();
    let sinks = nodes.filter(|(_, node)| node.kind == NodeKind::Sink);
    sinks.map(|(index, node)| (index, node.id))
}

fn unreachable_sinks(spec: &GraphSpec, search: &Search) -> Vec<u64> {
    let missing = sinks(spec).filter(|(index, _)| !search.seen(*index));
    missing.map(|(_, id)| id).collect()
}

/// The way on which a search of the declared graph came to the first sink it reached.
fn path_to_a_sink(spec: &GraphSpec, search: &Search) -> Option<PathWitness> {
    let (mut at, id) = sinks(spec).find(|(index, _)| search.seen(*index))?;
    let (mut nodes, mut edges) = (vec![id], Vec::new());
    while let Some(edge) = search.by(at) {
        let edge = &spec.edges[edge];
        edges.push(edge.id);
        nodes.push(edge.from);
        at = ordinal(spec, edge.from);
    }
    nodes.reverse();
    edges.reverse();
    Some(PathWitness { nodes, edges })
}

/// The gates whose entrance the last residual search reached and whose exit it did not.
fn cut_gates(
    spec: &GraphSpec,
    units: &[u64],
    search: &Search,
    flow: u64,
) -> Result<Vec<u64>, Error> {
    let mut gates = Vec::new();
    let mut cost = 0_u64;
    for (gate, units) in spec.enforcers.iter().zip(units) {
        let entrance = 2 * ordinal(spec, gate.node);
        if search.seen(entrance) && !search.seen(entrance + 1) {
            gates.push(gate.node);
            cost = cost.checked_add(*units).ok_or(Error::Overflow)?;
        }
    }
    if gates.is_empty() || cost != flow {
        return Err(Error::Binding);
    }
    Ok(gates)
}

/// The last search, which no longer reaches the sink, stays for the caller.
fn maximum_flow(
    residual: &mut Residual,
    (source, sink): (usize, usize),
    finite_bound: u64,
    search: &mut Search,
    work: &mut CutPlanningWork,
    limit: usize,
) -> Result<u64, Error> {
    let mut total = 0_u64;
    loop {
        search.begin();
        search.root(source);
        while let Some(from) = search.take() {
            for index in residual.rows.range(from) {
                work.visit(1, limit)?;
                let arc = residual.rows.items[index];
                if arc.remaining > 0 {
                    search.find(arc.to as usize, index);
                }
            }
        }
        if !search.seen(sink) {
            return Ok(total);
        }
        let mut amount = u64::MAX;
        let mut at = sink;
        while at != source {
            let arc = search.by(at).ok_or(Error::Binding)?;
            work.visit(1, limit)?;
            amount = amount.min(residual.rows.items[arc].remaining);
            at = residual.origin(arc);
        }
        let next = total.checked_add(amount).ok_or(Error::Overflow)?;
        if amount == 0 || next > finite_bound {
            return Err(Error::Binding);
        }
        at = sink;
        while at != source {
            let arc = search.by(at).ok_or(Error::Binding)?;
            work.visit(2, limit)?;
            residual.push(arc, amount)?;
            at = residual.origin(arc);
        }
        total = next;
        work.augmentations += 1;
    }
}

#[cfg(test)]
mod tests;
