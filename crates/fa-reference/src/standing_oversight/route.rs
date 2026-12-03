//! Exact reachability between named endpoints over closed authority-edge and gate facts.
use super::{
    BaseFactKind, MAX_DELTA_BATCH_LEN, OversightSnapshot, SemanticGenerationVector,
    SignedFactDelta, StandingOversightError,
};
use crate::observation_algebra::{
    Basis, BasisIdentity, ClaimClass, Knowledge, ProofStates, ScopedProof,
};
use crate::product_frontier::{
    FrontierRequirement, FrontierStage, ProductFrontiers, ProjectionKey,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteHop {
    pub from: u64,
    pub to: u64,
    pub fact_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RouteState {
    /// Every hop is supported and its exact ordered pair has no qualified gate.
    Ungated { witness: Vec<RouteHop> },
    /// An original path exists and no path survives removal of all gated edges.
    Gated { baseline: Vec<RouteHop> },
    /// No path exists even when qualified gates are ignored.
    Disconnected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteObservation {
    pub projection: ProjectionKey,
    pub source: u64,
    pub sink: u64,
    pub sequence: u64,
    pub generations: SemanticGenerationVector,
    pub state: RouteState,
}

/// Each cut is a transaction on one caller-declared projection. Retraction,
/// replacement and multiplicity use the same admission rules as standing findings.
pub struct RouteMonitor {
    snapshot: OversightSnapshot,
    source: u64,
    sink: u64,
    control_seq: u64,
}

impl RouteMonitor {
    pub fn new(
        projection: ProjectionKey,
        source: u64,
        sink: u64,
        generations: SemanticGenerationVector,
    ) -> Result<Self, StandingOversightError> {
        if source == sink {
            return Err(StandingOversightError::InvalidSupportPath);
        }
        let required = FrontierRequirement {
            key: projection,
            stage: FrontierStage::Authenticated,
            through: 0,
            closure: None,
        };
        let frontiers = ProductFrontiers::new(1, 1)
            .map_err(|_| StandingOversightError::IncompleteProductFrontier)?;
        Ok(Self {
            snapshot: OversightSnapshot::new(generations, true, frontiers, required),
            source,
            sink,
            control_seq: 0,
        })
    }

    /// Observe evidence at the previously supplied authority cut (initially
    /// zero). A source sequence never advances the independent control clock.
    pub fn observe_cut(
        &mut self,
        sequence: u64,
        generations: SemanticGenerationVector,
        deltas: &[SignedFactDelta],
        closed: bool,
        negative_domain_closed: bool,
    ) -> Result<Knowledge<RouteObservation>, StandingOversightError> {
        self.observe_cut_at_control_seq(
            self.control_seq,
            sequence,
            generations,
            deltas,
            closed,
            negative_domain_closed,
        )
    }

    /// Explicitly select the independent authority context for this source cut.
    /// It remains caller-declared and grants no effect authority. Both clocks
    /// and the snapshot commit together only after the route oracle succeeds.
    pub fn observe_cut_at_control_seq(
        &mut self,
        control_seq: u64,
        sequence: u64,
        generations: SemanticGenerationVector,
        deltas: &[SignedFactDelta],
        closed: bool,
        negative_domain_closed: bool,
    ) -> Result<Knowledge<RouteObservation>, StandingOversightError> {
        if control_seq < self.control_seq {
            return Err(StandingOversightError::BasisMismatch);
        }
        if !closed || self.snapshot.required_frontier.through.checked_add(1) != Some(sequence) {
            return Err(StandingOversightError::IncompleteProductFrontier);
        }
        if !negative_domain_closed {
            return Err(StandingOversightError::UnclosedNegativeDomain);
        }
        if deltas.len() > MAX_DELTA_BATCH_LEN {
            return Err(StandingOversightError::DeltaBatchLimitExceeded);
        }
        self.snapshot.generations.check_successor(generations)?;
        let mut next = self.snapshot.clone();
        let projection = next.required_frontier.key;
        next.generations = generations;
        for delta in deltas {
            next.apply_fact_delta(*delta)?;
        }
        for stage in [FrontierStage::Captured, FrontierStage::Authenticated] {
            next.frontiers
                .accept(projection, stage, sequence)
                .map_err(|_| StandingOversightError::IncompleteProductFrontier)?;
        }
        next.required_frontier.through = sequence;
        if !next
            .frontiers
            .satisfies(next.required_frontier)
            .unwrap_or(false)
        {
            return Err(StandingOversightError::IncompleteProductFrontier);
        }
        let state = measure(&next, self.source, self.sink)?;
        self.snapshot = next;
        self.control_seq = control_seq;
        let declared = ScopedProof::Declared {
            scope_id: projection.projection,
            generation: projection.source_epoch,
        };
        let basis = Basis::new(
            BasisIdentity {
                subject_id: self.source,
                question_id: self.sink,
                profile_id: projection.projection,
                semantic_generation: generations.monitor_generation,
                policy_epoch: generations.policy_generation,
                model_epoch: generations.model_generation,
                tokenizer_epoch: 0,
                codec_epoch: generations.codec_generation,
                control_seq,
            },
            ClaimClass::BoundedModel,
            ProofStates {
                authentic_origin: ScopedProof::Unsupported {
                    scope_id: projection.source,
                },
                complete_for_contract: declared,
                semantically_valid: declared,
                available_for_replay: declared,
            },
        );
        Ok(Knowledge::known(
            RouteObservation {
                projection,
                source: self.source,
                sink: self.sink,
                sequence,
                generations,
                state,
            },
            basis,
        ))
    }
}

fn measure(
    snapshot: &OversightSnapshot,
    source: u64,
    sink: u64,
) -> Result<RouteState, StandingOversightError> {
    let mut outgoing = BTreeMap::<u64, Vec<RouteHop>>::new();
    let mut gated = BTreeSet::new();
    // Snapshot iteration is by stable fact ID, including parallel edges.
    for (fact, _) in snapshot.facts.values() {
        match fact.kind {
            BaseFactKind::AuthorityEdge { from, to } => {
                outgoing.entry(from).or_default().push(RouteHop {
                    from,
                    to,
                    fact_id: fact.fact_id,
                });
            }
            BaseFactKind::QualifiedGate { from, to } => {
                gated.insert((from, to));
            }
            _ => {}
        }
    }
    let search = |respect_gates: bool| {
        let mut parent = BTreeMap::<u64, RouteHop>::new();
        let mut queue = VecDeque::from([source]);
        while let Some(node) = queue.pop_front() {
            if node == sink {
                break;
            }
            for &hop in outgoing.get(&node).into_iter().flatten() {
                if hop.to == source || (respect_gates && gated.contains(&(hop.from, hop.to))) {
                    continue;
                }
                if let std::collections::btree_map::Entry::Vacant(slot) = parent.entry(hop.to) {
                    slot.insert(hop);
                    queue.push_back(hop.to);
                }
            }
        }
        if !parent.contains_key(&sink) {
            return None;
        }
        let mut path = Vec::new();
        let mut node = sink;
        while node != source {
            let hop = parent[&node];
            path.push(hop);
            node = hop.from;
        }
        path.reverse();
        Some(path)
    };
    let state = if let Some(witness) = search(true) {
        RouteState::Ungated { witness }
    } else if let Some(baseline) = search(false) {
        RouteState::Gated { baseline }
    } else {
        RouteState::Disconnected
    };
    verify(snapshot, source, sink, &state)?;
    Ok(state)
}

// Independently determine shortest distance by walking backwards from the sink.
// Rebuild both relations from the original cut; do not use the forward traversal's
// adjacency, selected paths, or a summary hash for the absence of a gate.
fn verify(
    snapshot: &OversightSnapshot,
    source: u64,
    sink: u64,
    state: &RouteState,
) -> Result<(), StandingOversightError> {
    let mut incoming = BTreeMap::<u64, BTreeSet<u64>>::new();
    let mut gates = BTreeSet::new();
    for (fact, _) in snapshot.facts.values() {
        match fact.kind {
            BaseFactKind::AuthorityEdge { from, to } => {
                incoming.entry(to).or_default().insert(from);
            }
            BaseFactKind::QualifiedGate { from, to } => {
                gates.insert((from, to));
            }
            _ => {}
        }
    }
    let distance = |respect_gates: bool| {
        let mut seen = BTreeSet::from([sink]);
        let mut queue = VecDeque::from([(sink, 0usize)]);
        while let Some((node, steps)) = queue.pop_front() {
            if node == source {
                return Some(steps);
            }
            for &prior in incoming.get(&node).into_iter().flatten() {
                if (!respect_gates || !gates.contains(&(prior, node))) && seen.insert(prior) {
                    queue.push_back((prior, steps + 1));
                }
            }
        }
        None
    };
    let mismatch = StandingOversightError::OracleDivergenceDetected;
    let ungated = distance(true);
    let (path, length, respect_gates) = match state {
        RouteState::Ungated { witness } => (witness, ungated, true),
        RouteState::Gated { baseline } if ungated.is_none() => (baseline, distance(false), false),
        RouteState::Disconnected if ungated.is_none() && distance(false).is_none() => return Ok(()),
        _ => return Err(mismatch),
    };
    if Some(path.len()) != length {
        return Err(mismatch);
    }
    let mut node = source;
    for &RouteHop { from, to, fact_id } in path {
        if from != node
            || snapshot.facts.get(&fact_id).map(|(fact, _)| fact.kind)
                != Some(BaseFactKind::AuthorityEdge { from, to })
            || (respect_gates && gates.contains(&(from, to)))
        {
            return Err(mismatch);
        }
        node = to;
    }
    if node != sink {
        return Err(mismatch);
    }
    Ok(())
}
