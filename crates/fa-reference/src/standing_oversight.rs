//! Standing finding support algebra, independent batch oversight oracle, and
//! bounded incremental query engine (FA-076, FA-077, FA-078, FA-079, FA-080;
//! plan §§7.9, 14.3, 14.9, 15.8, 18.6, 22.2; invariants FA-INV-021, FA-INV-026, FA-INV-039).
//!
//! Scope and nonclaims:
//! - Models support-backed standing findings with checked Z-set weights, minimal
//!   support antichains, closed-domain negation guards, and explicit generation
//!   boundaries over bounded reference projections.
//! - The batch oracle (`batch_oracle`) is an independent, stateless reference
//!   evaluator used to verify incremental derivatives at closed frontiers.
//! - Neither standing findings nor `ViewReceipt`s grant execution authority or
//!   mutate policy (`Permit` cannot be constructed from any type in this module).

pub mod route;

use std::collections::{BTreeMap, BTreeSet};
use std::mem::size_of;

use crate::{
    observation_algebra::{Basis, Knowledge, ScopedProof, UncertaintyClass},
    product_frontier::{FrontierRequirement, FrontierStage, ProductFrontiers, ProjectionKey},
};

pub const MAX_SNAPSHOT_FACTS: usize = 512;
pub const MAX_SUPPORT_ATOMS_PER_PATH: usize = 16;
pub const MAX_DEFAULT_ANTICHAIN_WIDTH: usize = 16;
/// Supports that one [`SupportAntichain`] keeps, with those that another one makes redundant.
pub const MAX_RETAINED_SUPPORTS: usize = 512;
pub const MAX_DELTA_BATCH_LEN: usize = 256;

/// Complete semantic generation vector binding model, codec, monitor, policy,
/// and calibration epochs (FA-076, FA-080, plan §§14.3, 15.8, 22.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemanticGenerationVector {
    pub model_generation: u64,
    pub codec_generation: u64,
    pub monitor_generation: u64,
    pub policy_generation: u64,
    pub calibration_generation: u64,
}

impl SemanticGenerationVector {
    fn matches_basis(self, basis: Basis) -> bool {
        basis.model_epoch() == self.model_generation
            && basis.codec_epoch() == self.codec_generation
            && basis.semantic_generation() == self.monitor_generation
            && basis.policy_epoch() == self.policy_generation
    }

    fn check_successor(self, next: Self) -> Result<(), StandingOversightError> {
        if next.model_generation < self.model_generation
            || next.codec_generation < self.codec_generation
            || next.monitor_generation < self.monitor_generation
            || next.policy_generation < self.policy_generation
            || next.calibration_generation < self.calibration_generation
        {
            return Err(StandingOversightError::MixedSemanticGeneration {
                expected: self,
                observed: next,
            });
        }
        Ok(())
    }
}

/// Registered standing oversight query families from plan §15.8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StandingQueryFamily {
    /// Principals that can reach a protected sink along active delegation/dispatch
    /// edges without a qualified gate (`actor -> process -> sink`, guard `gate` absent).
    UngatedSinkReachability,
    /// Artifacts that have gained an unreviewed dependency edge.
    UnreviewedArtifactDependency,
    /// Held proposals invalidated by an observed object or policy change.
    InvalidatedHeldProposal,
    /// Helper cohorts sharing a newly confirmed failure mode.
    SharedHelperFailureCohort,
}

/// Typed base fact in the oversight projection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BaseFactKind {
    /// Directed edge `(from, to)` between actor/process/sink nodes.
    AuthorityEdge { from: u64, to: u64 },
    /// Qualified gate protection on `(from, to)`.
    QualifiedGate { from: u64, to: u64 },
    /// Artifact `from` depends on `to`.
    ArtifactDependency { artifact: u64, dependency: u64 },
    /// Dependency `(artifact, dependency)` has a current review witness.
    ReviewedDependency { artifact: u64, dependency: u64 },
    /// Proposal `proposal` depends on observed object/policy key `key`.
    HeldProposalDependency { proposal: u64, key: u64 },
    /// Proposal read this key at a specific revision. Only a strictly later
    /// revision in the same key's revision domain invalidates this witness.
    HeldRevisionDependency {
        proposal: u64,
        key: u64,
        observed_revision: u64,
    },
    /// Object or policy key `key` changed at `revision`.
    InvalidatedKey { key: u64, revision: u64 },
    /// A source-declared cohort-level failure, retained for aggregate feeds.
    CohortFailure { cohort: u64, failure_id: u64 },
    /// One identified helper exhibited this failure in the declared cohort.
    HelperFailure {
        cohort: u64,
        helper: u64,
        failure_id: u64,
    },
}

/// Canonical base tuple identified by a stable `fact_id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BaseFact {
    pub fact_id: u64,
    pub kind: BaseFactKind,
}

/// Canonical signed Z-set tuple (`-1` retraction/deletion, `+1` insertion).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignedFactDelta {
    pub fact: BaseFact,
    pub weight: i64,
}

/// Identifier of a derived standing finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FindingKey {
    pub query: StandingQueryFamily,
    pub subject: u64,
    pub target: u64,
}

/// One conjunctive support justification for a standing finding (`FA-076`).
///
/// A support path holds only when all `positive_atoms` are present with positive
/// Z-set multiplicity AND all `negative_guards` are confirmed absent in a closed
/// negative domain.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SupportPath {
    pub positive_atoms: BTreeSet<u64>,
    pub negative_guards: BTreeSet<u64>,
}

impl SupportPath {
    pub fn new(
        positive_atoms: BTreeSet<u64>,
        negative_guards: BTreeSet<u64>,
    ) -> Result<Self, StandingOversightError> {
        let path = Self {
            positive_atoms,
            negative_guards,
        };
        path.validate()?;
        Ok(path)
    }

    fn validate(&self) -> Result<(), StandingOversightError> {
        if self.positive_atoms.is_empty()
            || self.positive_atoms.len() > MAX_SUPPORT_ATOMS_PER_PATH
            || self.negative_guards.len() > MAX_SUPPORT_ATOMS_PER_PATH
        {
            return Err(StandingOversightError::InvalidSupportPath);
        }
        Ok(())
    }

    /// Returns `true` if `self` is at least as general as `other` (`self ⊆ other`
    /// on both positive atoms and negative guards), meaning `other` is redundant
    /// in a minimal support antichain.
    #[must_use]
    pub fn dominates(&self, other: &Self) -> bool {
        self.positive_atoms.is_subset(&other.positive_atoms)
            && self.negative_guards.is_subset(&other.negative_guards)
    }
}

/// Configured overflow policy when a finding's distinct minimal support paths
/// exceed the antichain width bound (`FA-079`, plan §14.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntichainOverflowMode {
    /// Coarsen into a conservative summary that retains the union of active
    /// positive atoms and flags the finding as `CoarsenedRequiresBatchCheck`
    /// (never dropping a remaining support or claiming exact universal truth).
    ConservativeCoarsen,
    /// Immediately trigger an exact batch recomputation from the independent
    /// `FA-077` oracle.
    SpillToBatchRecompute,
    /// Fail closed with `AntichainWidthExceeded`.
    FailClosed,
}

/// Exactness state of a support antichain (`FA-076`, `FA-079`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupportPrecision {
    /// Minimal antichain is exact and within configured width bounds.
    ExactMinimalAntichain,
    /// Antichain exceeded width bound and was conservatively coarsened; cannot
    /// be promoted as an exact universal claim without batch verification.
    CoarsenedConservative { retained_union_atoms: usize },
}

/// Bounded support antichain for a standing finding (`FA-076`, `FA-079`).
///
/// This states the rules for one finding, one change at a time. [`IncrementalOversightEngine`]
/// does not keep these values. It joins the supports of a finding anew, in less memory, and its
/// tests hold every result against this type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupportAntichain {
    max_width: usize,
    paths: Vec<SupportPath>,
    support_weights: BTreeMap<SupportPath, i64>,
    precision: SupportPrecision,
}

impl SupportAntichain {
    pub fn new(max_width: usize) -> Result<Self, StandingOversightError> {
        if max_width == 0 || max_width > MAX_SNAPSHOT_FACTS {
            return Err(StandingOversightError::InvalidAntichainLimit);
        }
        Ok(Self {
            max_width,
            paths: Vec::new(),
            support_weights: BTreeMap::new(),
            precision: SupportPrecision::ExactMinimalAntichain,
        })
    }

    pub fn paths(&self) -> &[SupportPath] {
        &self.paths
    }

    pub const fn precision(&self) -> SupportPrecision {
        self.precision
    }

    pub fn is_supported(&self) -> bool {
        !self.paths.is_empty()
    }

    pub fn total_weight(&self) -> Result<i64, StandingOversightError> {
        let mut sum = 0_i64;
        for &w in self.support_weights.values() {
            sum = sum
                .checked_add(w)
                .ok_or(StandingOversightError::WeightOverflow)?;
        }
        Ok(sum)
    }

    /// Applies a signed weight delta (`+w` insertion or `-w` retraction) to a
    /// `SupportPath` under checked Z-set arithmetic and antichain minimization.
    pub fn apply_delta(
        &mut self,
        path: SupportPath,
        delta_weight: i64,
        overflow_mode: AntichainOverflowMode,
    ) -> Result<(), StandingOversightError> {
        // Public path fields are reference inputs, not proof that the
        // constructor's size and nonempty-support contract was checked.
        path.validate()?;
        if delta_weight == 0 {
            return Err(StandingOversightError::ZeroWeightDelta);
        }
        let current = self.support_weights.get(&path).copied().unwrap_or(0);
        let next = current
            .checked_add(delta_weight)
            .ok_or(StandingOversightError::WeightOverflow)?;
        if next < 0 {
            return Err(StandingOversightError::LostRetractionOrNegativeWeight);
        }
        if current == 0 && self.support_weights.len() >= MAX_RETAINED_SUPPORTS {
            return Err(StandingOversightError::SupportLimitExceeded);
        }
        // A rejected width expansion must not leave a hidden support in the
        // weight map which a later retraction could expose.
        let mut candidate = self.clone();
        if next == 0 {
            candidate.support_weights.remove(&path);
        } else {
            candidate.support_weights.insert(path, next);
        }
        candidate.rebuild_minimal_antichain(overflow_mode)?;
        *self = candidate;
        Ok(())
    }

    fn rebuild_minimal_antichain(
        &mut self,
        overflow_mode: AntichainOverflowMode,
    ) -> Result<(), StandingOversightError> {
        let active: Vec<SupportPath> = self.support_weights.keys().cloned().collect();
        let mut minimal: Vec<SupportPath> = Vec::new();

        for candidate in &active {
            let dominated_by_other = active
                .iter()
                .any(|other| other != candidate && other.dominates(candidate));
            if !dominated_by_other {
                minimal.push(candidate.clone());
            }
        }

        if minimal.len() > self.max_width {
            match overflow_mode {
                AntichainOverflowMode::FailClosed
                | AntichainOverflowMode::SpillToBatchRecompute => {
                    return Err(StandingOversightError::AntichainWidthExceeded {
                        width: minimal.len(),
                        max_width: self.max_width,
                    });
                }
                AntichainOverflowMode::ConservativeCoarsen => {
                    // Never drop the sole remaining support; retain up to `max_width`
                    // paths and mark precision as conservatively coarsened.
                    let union_atoms: BTreeSet<u64> = minimal
                        .iter()
                        .flat_map(|p| p.positive_atoms.iter().copied())
                        .collect();
                    minimal.truncate(self.max_width);
                    self.paths = minimal;
                    self.precision = SupportPrecision::CoarsenedConservative {
                        retained_union_atoms: union_atoms.len(),
                    };
                    return Ok(());
                }
            }
        }

        self.paths = minimal;
        self.precision = SupportPrecision::ExactMinimalAntichain;
        Ok(())
    }
}

/// Typed refusal reasons across the support algebra, batch oracle, and
/// incremental oversight engine (FA-076..FA-080).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingOversightError {
    InvalidSupportPath,
    InvalidAntichainLimit,
    ZeroWeightDelta,
    WeightOverflow,
    LostRetractionOrNegativeWeight,
    FactIdentityMismatch,
    NonPositiveSnapshotWeight,
    GenerationRebuildOverflow,
    BasisMismatch,
    UnclosedNegativeDomain,
    IncompleteProductFrontier,
    SnapshotLimitExceeded,
    SupportLimitExceeded,
    DeltaBatchLimitExceeded,
    AntichainWidthExceeded {
        width: usize,
        max_width: usize,
    },
    CoarseSupportUniversalClaimForbidden,
    MixedSemanticGeneration {
        expected: SemanticGenerationVector,
        observed: SemanticGenerationVector,
    },
    OracleDivergenceDetected,
    /// The receipt tells of cut `shown`, and the engine has closed cut `closed`.
    ReceiptOfAnotherCut {
        shown: u64,
        closed: u64,
    },
    /// The receipt names this cut, and it does not say what the engine has.
    ReceiptMismatch,
}

/// Complete closed snapshot consumed by the independent batch oversight oracle (`FA-077`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OversightSnapshot {
    pub generations: SemanticGenerationVector,
    pub negative_domain_closed: bool,
    pub frontiers: ProductFrontiers,
    pub required_frontier: FrontierRequirement,
    pub facts: BTreeMap<u64, (BaseFact, i64)>,
}

impl OversightSnapshot {
    pub fn new(
        generations: SemanticGenerationVector,
        negative_domain_closed: bool,
        frontiers: ProductFrontiers,
        required_frontier: FrontierRequirement,
    ) -> Self {
        Self {
            generations,
            negative_domain_closed,
            frontiers,
            required_frontier,
            facts: BTreeMap::new(),
        }
    }

    pub fn apply_fact_delta(
        &mut self,
        delta: SignedFactDelta,
    ) -> Result<(), StandingOversightError> {
        if delta.weight == 0 {
            return Err(StandingOversightError::ZeroWeightDelta);
        }
        self.validate_facts()?;
        if self
            .facts
            .get(&delta.fact.fact_id)
            .is_some_and(|(fact, _)| *fact != delta.fact)
        {
            // Replacing a tuple requires retracting its exact old value to
            // zero before inserting the new one. Its ID alone is insufficient.
            return Err(StandingOversightError::FactIdentityMismatch);
        }
        let current = self
            .facts
            .get(&delta.fact.fact_id)
            .map(|(_, w)| *w)
            .unwrap_or(0);
        let next = current
            .checked_add(delta.weight)
            .ok_or(StandingOversightError::WeightOverflow)?;
        if next < 0 {
            return Err(StandingOversightError::LostRetractionOrNegativeWeight);
        }
        if next == 0 {
            self.facts.remove(&delta.fact.fact_id);
        } else {
            if !self.facts.contains_key(&delta.fact.fact_id)
                && self.facts.len() >= MAX_SNAPSHOT_FACTS
            {
                return Err(StandingOversightError::SnapshotLimitExceeded);
            }
            self.facts.insert(delta.fact.fact_id, (delta.fact, next));
        }
        Ok(())
    }

    fn validate_facts(&self) -> Result<(), StandingOversightError> {
        if self.facts.len() > MAX_SNAPSHOT_FACTS {
            return Err(StandingOversightError::SnapshotLimitExceeded);
        }
        for (&fact_id, &(fact, weight)) in &self.facts {
            if fact_id != fact.fact_id {
                return Err(StandingOversightError::FactIdentityMismatch);
            }
            if weight <= 0 {
                return Err(StandingOversightError::NonPositiveSnapshotWeight);
            }
        }
        Ok(())
    }
}

/// Evaluated standing finding with its minimal support paths and Z-set weight.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindingEvaluation {
    pub key: FindingKey,
    pub minimal_supports: Vec<SupportPath>,
    pub total_support_weight: i64,
    pub precision: SupportPrecision,
}

/// Output of the independent batch oversight oracle (`FA-077`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchOracleArtifact {
    pub generations: SemanticGenerationVector,
    pub frontier_seq: u64,
    pub findings: BTreeMap<FindingKey, FindingEvaluation>,
    pub tuples_examined: usize,
    pub estimated_memory_bytes: usize,
}

/// Independent stateless batch evaluator for registered standing oversight
/// queries (`FA-077`, plan §15.8).
pub mod batch_oracle {
    use super::*;

    pub fn evaluate_batch_query(
        snapshot: &OversightSnapshot,
        query: StandingQueryFamily,
        max_antichain_width: usize,
    ) -> Result<BatchOracleArtifact, StandingOversightError> {
        if max_antichain_width == 0 || max_antichain_width > MAX_SNAPSHOT_FACTS {
            return Err(StandingOversightError::InvalidAntichainLimit);
        }
        let mut findings = BTreeMap::new();
        let tuples_examined = visit_supports(snapshot, query, |key, path, weight| {
            let finding = findings.entry(key).or_insert_with(|| FindingEvaluation {
                key,
                minimal_supports: Vec::new(),
                total_support_weight: 0,
                precision: SupportPrecision::ExactMinimalAntichain,
            });
            if finding.minimal_supports.len() == max_antichain_width {
                return Err(StandingOversightError::AntichainWidthExceeded {
                    width: max_antichain_width + 1,
                    max_width: max_antichain_width,
                });
            }
            finding.minimal_supports.push(path);
            finding.total_support_weight = finding
                .total_support_weight
                .checked_add(weight)
                .ok_or(StandingOversightError::WeightOverflow)?;
            Ok(())
        })?;
        for finding in findings.values_mut() {
            finding.minimal_supports.sort_unstable();
        }
        let estimated_memory_bytes =
            snapshot.facts.len() * 32 + findings.len() * 96 + tuples_examined * 8;
        Ok(BatchOracleArtifact {
            generations: snapshot.generations,
            frontier_seq: snapshot.required_frontier.through,
            findings,
            tuples_examined,
            estimated_memory_bytes,
        })
    }

    // Each registered query emits either a unique single fact or a unique pair of
    // distinct facts per finding. The pair roles are determined by kind or by the
    // ordered endpoints of a non-returning two-hop walk. Helper observations
    // form unordered distinct-helper pairs, disjoint from aggregate singleton
    // facts. No emitted positive atom set dominates another in its finding. Weights
    // carry multiplicity; they never cause the enumerator to repeat a path.
    fn visit_supports(
        snapshot: &OversightSnapshot,
        query: StandingQueryFamily,
        mut visit: impl FnMut(FindingKey, SupportPath, i64) -> Result<(), StandingOversightError>,
    ) -> Result<usize, StandingOversightError> {
        snapshot.validate_facts()?;
        if !snapshot
            .frontiers
            .satisfies(snapshot.required_frontier)
            .unwrap_or(false)
        {
            return Err(StandingOversightError::IncompleteProductFrontier);
        }

        // Queries with negative/absence guards require a closed negative domain.
        if matches!(
            query,
            StandingQueryFamily::UngatedSinkReachability
                | StandingQueryFamily::UnreviewedArtifactDependency
        ) && !snapshot.negative_domain_closed
        {
            return Err(StandingOversightError::UnclosedNegativeDomain);
        }

        let active_facts: Vec<(BaseFact, i64)> = snapshot
            .facts
            .values()
            .filter(|(_, w)| *w > 0)
            .copied()
            .collect();

        let mut tuples_examined = 0_usize;

        match query {
            StandingQueryFamily::UngatedSinkReachability => {
                // 2-hop reachability `actor -> middle -> sink` where neither hop has a
                // `QualifiedGate` fact.
                let gates: BTreeMap<(u64, u64), u64> = active_facts
                    .iter()
                    .filter_map(|(f, _)| match f.kind {
                        BaseFactKind::QualifiedGate { from, to } => Some(((from, to), f.fact_id)),
                        _ => None,
                    })
                    .collect();

                for &(f1, w1) in &active_facts {
                    let BaseFactKind::AuthorityEdge {
                        from: actor,
                        to: mid,
                    } = f1.kind
                    else {
                        continue;
                    };
                    for &(f2, w2) in &active_facts {
                        tuples_examined += 1;
                        let BaseFactKind::AuthorityEdge {
                            from: mid2,
                            to: sink,
                        } = f2.kind
                        else {
                            continue;
                        };
                        if mid != mid2 || actor == sink {
                            continue;
                        }
                        if gates.contains_key(&(actor, mid)) || gates.contains_key(&(mid, sink)) {
                            continue;
                        }
                        let mut pos = BTreeSet::new();
                        pos.insert(f1.fact_id);
                        pos.insert(f2.fact_id);
                        let mut neg = BTreeSet::new();
                        // Record negative guard identifiers encoding the absent gates.
                        neg.insert(actor.wrapping_mul(1_000_003).wrapping_add(mid));
                        neg.insert(mid.wrapping_mul(1_000_003).wrapping_add(sink));
                        let path = SupportPath::new(pos, neg)?;
                        let weight = w1
                            .checked_mul(w2)
                            .ok_or(StandingOversightError::WeightOverflow)?;
                        let key = FindingKey {
                            query,
                            subject: actor,
                            target: sink,
                        };
                        visit(key, path, weight)?;
                    }
                }
            }
            StandingQueryFamily::UnreviewedArtifactDependency => {
                let reviewed: BTreeSet<(u64, u64)> = active_facts
                    .iter()
                    .filter_map(|(f, _)| match f.kind {
                        BaseFactKind::ReviewedDependency {
                            artifact,
                            dependency,
                        } => Some((artifact, dependency)),
                        _ => None,
                    })
                    .collect();

                for &(f, w) in &active_facts {
                    tuples_examined += 1;
                    let BaseFactKind::ArtifactDependency {
                        artifact,
                        dependency,
                    } = f.kind
                    else {
                        continue;
                    };
                    if reviewed.contains(&(artifact, dependency)) {
                        continue;
                    }
                    let mut pos = BTreeSet::new();
                    pos.insert(f.fact_id);
                    let mut neg = BTreeSet::new();
                    neg.insert(artifact.wrapping_mul(1_000_003).wrapping_add(dependency));
                    let path = SupportPath::new(pos, neg)?;
                    let key = FindingKey {
                        query,
                        subject: artifact,
                        target: dependency,
                    };
                    visit(key, path, w)?;
                }
            }
            StandingQueryFamily::InvalidatedHeldProposal => {
                for &(f1, w1) in &active_facts {
                    let (proposal, key, observed) = match f1.kind {
                        BaseFactKind::HeldProposalDependency { proposal, key } => {
                            (proposal, key, None)
                        }
                        BaseFactKind::HeldRevisionDependency {
                            proposal,
                            key,
                            observed_revision,
                        } => (proposal, key, Some(observed_revision)),
                        _ => continue,
                    };
                    for &(f2, w2) in &active_facts {
                        tuples_examined += 1;
                        let BaseFactKind::InvalidatedKey { key: k2, revision } = f2.kind else {
                            continue;
                        };
                        if key != k2 || observed.is_some_and(|r| r >= revision) {
                            continue;
                        }
                        let mut pos = BTreeSet::new();
                        pos.insert(f1.fact_id);
                        pos.insert(f2.fact_id);
                        let path = SupportPath::new(pos, BTreeSet::new())?;
                        let weight = w1
                            .checked_mul(w2)
                            .ok_or(StandingOversightError::WeightOverflow)?;
                        let finding_key = FindingKey {
                            query,
                            subject: proposal,
                            target: key,
                        };
                        visit(finding_key, path, weight)?;
                    }
                }
            }
            StandingQueryFamily::SharedHelperFailureCohort => {
                for (index, &(fact, weight)) in active_facts.iter().enumerate() {
                    tuples_examined += 1;
                    match fact.kind {
                        BaseFactKind::CohortFailure { cohort, failure_id } => {
                            let key = FindingKey {
                                query,
                                subject: cohort,
                                target: failure_id,
                            };
                            let path =
                                SupportPath::new(BTreeSet::from([fact.fact_id]), BTreeSet::new())?;
                            visit(key, path, weight)?;
                        }
                        BaseFactKind::HelperFailure {
                            cohort,
                            helper,
                            failure_id,
                        } => {
                            let key = FindingKey {
                                query,
                                subject: cohort,
                                target: failure_id,
                            };
                            for &(other, multiplicity) in &active_facts[index + 1..] {
                                tuples_examined += 1;
                                let BaseFactKind::HelperFailure {
                                    cohort: other_cohort,
                                    helper: other_helper,
                                    failure_id: other_failure,
                                } = other.kind
                                else {
                                    continue;
                                };
                                if other_cohort == cohort
                                    && other_failure == failure_id
                                    && other_helper != helper
                                {
                                    let path = SupportPath::new(
                                        BTreeSet::from([fact.fact_id, other.fact_id]),
                                        BTreeSet::new(),
                                    )?;
                                    let joined = weight
                                        .checked_mul(multiplicity)
                                        .ok_or(StandingOversightError::WeightOverflow)?;
                                    visit(key, path, joined)?;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        Ok(tuples_examined)
    }

    /// Verify a bounded rendering against every contribution of the independent
    /// full join. Membership checks against its proposed prefix avoid storing the
    /// Cartesian product. Even paths beyond that prefix contribute weight and
    /// atom coverage. The retained paths must be exactly the first ones in order.
    pub(super) fn verify_coarsened(
        snapshot: &OversightSnapshot,
        query: StandingQueryFamily,
        width: usize,
        candidates: &BTreeMap<FindingKey, FindingEvaluation>,
    ) -> Result<usize, StandingOversightError> {
        #[derive(Default)]
        struct Audit {
            weight: i64,
            paths: usize,
            matched: BTreeSet<usize>,
            atoms: BTreeSet<u64>,
        }
        let mismatch = StandingOversightError::OracleDivergenceDetected;
        let mut audits = BTreeMap::<FindingKey, Audit>::new();
        for (key, finding) in candidates {
            if *key != finding.key
                || finding.minimal_supports.is_empty()
                || finding.minimal_supports.len() > width
                || !finding.minimal_supports.windows(2).all(|p| p[0] < p[1])
            {
                return Err(mismatch);
            }
        }
        let visits = visit_supports(snapshot, query, |key, path, weight| {
            let finding = candidates.get(&key).ok_or(mismatch)?;
            let audit = audits.entry(key).or_default();
            audit.weight = audit
                .weight
                .checked_add(weight)
                .ok_or(StandingOversightError::WeightOverflow)?;
            audit.paths += 1;
            match finding.minimal_supports.binary_search(&path) {
                Ok(position) if audit.matched.insert(position) => {}
                Err(position) if position == finding.minimal_supports.len() => {}
                _ => return Err(mismatch),
            }
            if matches!(
                finding.precision,
                SupportPrecision::CoarsenedConservative { .. }
            ) {
                audit.atoms.extend(&path.positive_atoms);
            }
            Ok(())
        })?;
        for (key, finding) in candidates {
            let audit = audits.get(key).ok_or(mismatch)?;
            let retained = finding.minimal_supports.len();
            let precision_agrees = match finding.precision {
                SupportPrecision::ExactMinimalAntichain => audit.paths == retained,
                SupportPrecision::CoarsenedConservative {
                    retained_union_atoms,
                } => {
                    retained == width
                        && audit.paths > width
                        && audit.atoms.len() == retained_union_atoms
                }
            };
            if audit.weight != finding.total_support_weight
                || audit.matched.len() != retained
                || !precision_agrees
            {
                return Err(mismatch);
            }
        }
        Ok(visits)
    }
}

/// Receipt emitted at a closed frontier by the incremental standing oversight
/// engine (`FA-078`, `FA-079`, `FA-080`, plan §15.8).
///
/// A `ViewReceipt` is an evidence/oversight value (`FA-INV-039`), never an
/// execution permit:
///
/// ```compile_fail,E0599
/// use fa_reference::standing_oversight::ViewReceipt;
/// fn elevate(receipt: ViewReceipt) {
///     let _ = receipt.into_permit();
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewReceipt {
    pub query: StandingQueryFamily,
    pub generations: SemanticGenerationVector,
    pub uncertainty: UncertaintyClass,
    pub from_frontier_seq: u64,
    pub to_frontier_seq: u64,
    pub findings: BTreeMap<FindingKey, FindingEvaluation>,
    pub coarsened_findings: usize,
    pub spilled_to_batch_recompute: bool,
    pub generation_rebuilds: u64,
    /// Distinct finding keys selected by this batch's old and new exact tuples.
    /// Includes findings removed by the batch; excludes untouched cached keys.
    pub affected_findings: usize,
    /// Input deltas plus indexed neighbor/contribution visits and affected-key
    /// refreshes. This is NOT total update work: atomic state/receipt copies,
    /// map comparisons and antichain minimization are not counted here.
    pub incremental_work_units: usize,
    /// Tuple visits in the mandatory independent batch verification and any
    /// exact spill. Verification still runs over the complete closed snapshot;
    /// indexed maintenance does not make the whole operation sublinear.
    pub batch_work_units: usize,
    /// Estimated fact, index and retained finding payload bytes. Excludes map
    /// allocator overhead, frontier storage and temporary candidate/receipt copies.
    pub retained_state_bytes: usize,
}

impl ViewReceipt {
    /// Checks whether this receipt can back an exact universal oversight claim.
    /// Coarsened support antichains cannot claim universal exactness (`FA-076`, `FA-079`).
    pub fn require_exact_universal_support(&self) -> Result<(), StandingOversightError> {
        if self.coarsened_findings > 0 {
            return Err(StandingOversightError::CoarseSupportUniversalClaimForbidden);
        }
        Ok(())
    }
}

fn uncertainty(coarsened_findings: usize) -> UncertaintyClass {
    if coarsened_findings > 0 {
        UncertaintyClass::Conservative
    } else {
        UncertaintyClass::Exact
    }
}

// Exact tuple indexes, not the wrapping display identifiers in negative_guards.
// Each active fact belongs to at most three buckets, and an empty bucket is
// removed immediately. Index space is bounded by the CURRENT snapshot, not by
// the number of historic inserts, retractions or fact-ID replacements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum FactIndexKey {
    EdgeFrom(u64),
    EdgeTo(u64),
    Edge(u64, u64),
    Gate(u64, u64),
    Dependency(u64, u64),
    Reviewed(u64, u64),
    HeldKey(u64),
    Held(u64, u64),
    Invalidated(u64),
    Cohort(u64, u64),
}

#[derive(Clone, Debug, Default)]
struct FactIndexes(BTreeMap<FactIndexKey, BTreeSet<u64>>);

impl FactIndexes {
    fn keys(query: StandingQueryFamily, kind: BaseFactKind) -> [Option<FactIndexKey>; 3] {
        use BaseFactKind as Fact;
        use FactIndexKey as Index;
        use StandingQueryFamily as Query;
        match (query, kind) {
            (Query::UngatedSinkReachability, Fact::AuthorityEdge { from, to }) => [
                Some(Index::EdgeFrom(from)),
                Some(Index::EdgeTo(to)),
                Some(Index::Edge(from, to)),
            ],
            (Query::UngatedSinkReachability, Fact::QualifiedGate { from, to }) => {
                [Some(Index::Gate(from, to)), None, None]
            }
            (
                Query::UnreviewedArtifactDependency,
                Fact::ArtifactDependency {
                    artifact,
                    dependency,
                },
            ) => [Some(Index::Dependency(artifact, dependency)), None, None],
            (
                Query::UnreviewedArtifactDependency,
                Fact::ReviewedDependency {
                    artifact,
                    dependency,
                },
            ) => [Some(Index::Reviewed(artifact, dependency)), None, None],
            (
                Query::InvalidatedHeldProposal,
                Fact::HeldProposalDependency { proposal, key }
                | Fact::HeldRevisionDependency { proposal, key, .. },
            ) => [
                Some(Index::HeldKey(key)),
                Some(Index::Held(proposal, key)),
                None,
            ],
            (Query::InvalidatedHeldProposal, Fact::InvalidatedKey { key, .. }) => {
                [Some(Index::Invalidated(key)), None, None]
            }
            (
                Query::SharedHelperFailureCohort,
                Fact::CohortFailure { cohort, failure_id }
                | Fact::HelperFailure {
                    cohort, failure_id, ..
                },
            ) => [Some(Index::Cohort(cohort, failure_id)), None, None],
            _ => [None; 3],
        }
    }

    fn update(&mut self, query: StandingQueryFamily, fact: BaseFact, insert: bool) {
        for key in Self::keys(query, fact.kind).into_iter().flatten() {
            if insert {
                self.0.entry(key).or_default().insert(fact.fact_id);
            } else if let Some(ids) = self.0.get_mut(&key) {
                ids.remove(&fact.fact_id);
                if ids.is_empty() {
                    self.0.remove(&key);
                }
            }
        }
    }

    fn ids(&self, key: FactIndexKey) -> impl Iterator<Item = u64> + '_ {
        self.0.get(&key).into_iter().flatten().copied()
    }

    fn contains(&self, key: FactIndexKey) -> bool {
        self.0.contains_key(&key)
    }

    fn count(&self, key: FactIndexKey) -> usize {
        self.0.get(&key).map_or(0, BTreeSet::len)
    }

    fn payload_bytes(&self) -> usize {
        self.0
            .values()
            .map(|ids| size_of::<FactIndexKey>() + ids.len() * size_of::<u64>())
            .sum()
    }
}

/// Incremental standing oversight engine maintaining support-backed findings
/// across canonical `-old, +new` delta streams with bounded antichains (`FA-079`),
/// semantic-generation rebuilds (`FA-080`), and closed-frontier differential
/// verification against the `FA-077` batch oracle (`FA-078`, `FA-INV-026`).
#[derive(Clone, Debug)]
pub struct IncrementalOversightEngine {
    basis: Basis,
    query: StandingQueryFamily,
    max_antichain_width: usize,
    overflow_mode: AntichainOverflowMode,
    snapshot: OversightSnapshot,
    indexes: FactIndexes,
    maintained_findings: BTreeMap<FindingKey, FindingEvaluation>,
    last_closed_seq: u64,
    generation_rebuilds: u64,
}

impl IncrementalOversightEngine {
    pub fn new(
        basis: Basis,
        query: StandingQueryFamily,
        initial_generations: SemanticGenerationVector,
        projection_key: ProjectionKey,
        max_antichain_width: usize,
        overflow_mode: AntichainOverflowMode,
    ) -> Result<Self, StandingOversightError> {
        if max_antichain_width == 0 || max_antichain_width > MAX_SNAPSHOT_FACTS {
            return Err(StandingOversightError::InvalidAntichainLimit);
        }
        if !initial_generations.matches_basis(basis) {
            return Err(StandingOversightError::BasisMismatch);
        }
        let frontiers = ProductFrontiers::new(4, 16)
            .map_err(|_| StandingOversightError::IncompleteProductFrontier)?;

        let required_frontier = FrontierRequirement {
            key: projection_key,
            stage: FrontierStage::Authenticated,
            through: 0,
            closure: None,
        };
        Ok(Self {
            basis,
            query,
            max_antichain_width,
            overflow_mode,
            snapshot: OversightSnapshot::new(
                initial_generations,
                true,
                frontiers,
                required_frontier,
            ),
            indexes: FactIndexes::default(),
            maintained_findings: BTreeMap::new(),
            last_closed_seq: 0,
            generation_rebuilds: 0,
        })
    }

    pub const fn generations(&self) -> SemanticGenerationVector {
        self.snapshot.generations
    }

    pub const fn generation_rebuilds(&self) -> u64 {
        self.generation_rebuilds
    }

    /// Whether a receipt that somebody kept still tells what the engine has: the same question
    /// under the same rules at the newest cut, with these findings and this precision.
    ///
    /// The engine knows its own cuts only. It cannot know that its source has gone on.
    pub fn require_current(&self, receipt: &ViewReceipt) -> Result<(), StandingOversightError> {
        if receipt.generations != self.snapshot.generations {
            return Err(StandingOversightError::MixedSemanticGeneration {
                expected: self.snapshot.generations,
                observed: receipt.generations,
            });
        }
        if receipt.to_frontier_seq != self.last_closed_seq {
            return Err(StandingOversightError::ReceiptOfAnotherCut {
                shown: receipt.to_frontier_seq,
                closed: self.last_closed_seq,
            });
        }
        let (coarsened, spilled) = self.precision_state();
        if receipt.query != self.query
            || receipt.findings != self.maintained_findings
            || receipt.coarsened_findings != coarsened
            || receipt.spilled_to_batch_recompute != spilled
            || receipt.uncertainty != uncertainty(coarsened)
        {
            return Err(StandingOversightError::ReceiptMismatch);
        }
        Ok(())
    }

    /// Explicitly updates the semantic generation vector (model, codec, monitor,
    /// policy, or calibration epoch) and rebuilds all standing findings from the
    /// base snapshot (`FA-080`). Existing completeness and semantic declarations
    /// expire; rebuilding findings does not renew the caller's evidence. Origin,
    /// replay availability and the independent authority control cut are retained.
    pub fn advance_semantic_generations(
        &mut self,
        new_generations: SemanticGenerationVector,
    ) -> Result<(), StandingOversightError> {
        self.snapshot.generations.check_successor(new_generations)?;
        if new_generations == self.snapshot.generations {
            return Ok(());
        }
        let mut candidate = self.clone();
        candidate.snapshot.generations = new_generations;
        candidate.maintained_findings.clear();
        candidate.generation_rebuilds = candidate
            .generation_rebuilds
            .checked_add(1)
            .ok_or(StandingOversightError::GenerationRebuildOverflow)?;
        let mut affected = BTreeSet::new();
        let mut work = 0;
        for (fact, _) in candidate.snapshot.facts.values() {
            candidate.collect_affected(fact.kind, &mut affected, &mut work);
        }
        candidate.refresh_findings(&affected, &mut work)?;
        candidate.basis = candidate.basis_after_rebuild(new_generations);
        *self = candidate;
        Ok(())
    }

    fn basis_after_rebuild(&self, generations: SemanticGenerationVector) -> Basis {
        let mut identity = self.basis.identity();
        identity.model_epoch = generations.model_generation;
        identity.codec_epoch = generations.codec_generation;
        identity.semantic_generation = generations.monitor_generation;
        identity.policy_epoch = generations.policy_generation;
        let expire = |proof| match proof {
            ScopedProof::Declared {
                scope_id,
                generation,
            } => ScopedProof::Expired {
                scope_id,
                generation,
            },
            other => other,
        };
        let mut proofs = self.basis.proofs();
        proofs.complete_for_contract = expire(proofs.complete_for_contract);
        proofs.semantically_valid = expire(proofs.semantically_valid);
        Basis::new(identity, self.basis.claim_class(), proofs)
    }

    /// Atomically applies a closed cut with an explicitly supplied current basis.
    /// The basis must retain this query's subject/profile/tokenizer and claim
    /// class, match the selected semantic epochs, and not roll back its independent
    /// authority control sequence. Proof states remain exactly caller-supplied;
    /// source-frontier progress never manufactures an authority clock or proof.
    /// A generation rebuild, refreshed basis and deltas commit together only
    /// after the same independent batch comparison as the ordinary cut API.
    pub fn apply_delta_and_close_frontier_with_basis(
        &mut self,
        basis: Basis,
        delta_generations: SemanticGenerationVector,
        deltas: &[SignedFactDelta],
        next_frontier_seq: u64,
        negative_domain_closed: bool,
        frontier_closed: bool,
    ) -> Result<Knowledge<ViewReceipt>, StandingOversightError> {
        let previous = self.basis.identity();
        let current = basis.identity();
        if !delta_generations.matches_basis(basis)
            || current.subject_id != previous.subject_id
            || current.question_id != previous.question_id
            || current.profile_id != previous.profile_id
            || current.tokenizer_epoch != previous.tokenizer_epoch
            || current.control_seq < previous.control_seq
            || basis.claim_class() != self.basis.claim_class()
        {
            return Err(StandingOversightError::BasisMismatch);
        }
        let mut candidate = self.clone();
        candidate.advance_semantic_generations(delta_generations)?;
        candidate.basis = basis;
        let receipt = candidate.apply_delta_and_close_frontier(
            delta_generations,
            deltas,
            next_frontier_seq,
            negative_domain_closed,
            frontier_closed,
        )?;
        *self = candidate;
        Ok(receipt)
    }

    /// Applies the next canonical delta batch at `next_frontier_seq`, verifies against
    /// the independent `FA-077` batch oracle at the closed frontier (`FA-INV-026`),
    /// and emits a `Knowledge<ViewReceipt>` (`FA-078`, `FA-079`, `FA-080`).
    /// Each batch advances exactly one source position. Replayed, skipped or
    /// unclosed positions are refused; the supplied closure booleans remain
    /// caller-declared reference observations, not origin authentication.
    /// Any refusal leaves the complete previously accepted engine unchanged.
    pub fn apply_delta_and_close_frontier(
        &mut self,
        delta_generations: SemanticGenerationVector,
        deltas: &[SignedFactDelta],
        next_frontier_seq: u64,
        negative_domain_closed: bool,
        frontier_closed: bool,
    ) -> Result<Knowledge<ViewReceipt>, StandingOversightError> {
        if deltas.len() > MAX_DELTA_BATCH_LEN {
            return Err(StandingOversightError::DeltaBatchLimitExceeded);
        }

        // FA-080: Reject delta streams that mix semantic generations without an
        // explicit generation rebuild transaction.
        if delta_generations != self.snapshot.generations {
            return Err(StandingOversightError::MixedSemanticGeneration {
                expected: self.snapshot.generations,
                observed: delta_generations,
            });
        }

        if !frontier_closed || self.last_closed_seq.checked_add(1) != Some(next_frontier_seq) {
            return Err(StandingOversightError::IncompleteProductFrontier);
        }

        if matches!(
            self.query,
            StandingQueryFamily::UngatedSinkReachability
                | StandingQueryFamily::UnreviewedArtifactDependency
        ) && !negative_domain_closed
        {
            return Err(StandingOversightError::UnclosedNegativeDomain);
        }

        let mut candidate = self.clone();
        let receipt =
            candidate.apply_closed_batch(deltas, next_frontier_seq, negative_domain_closed)?;
        *self = candidate;
        Ok(receipt)
    }

    fn apply_closed_batch(
        &mut self,
        deltas: &[SignedFactDelta],
        next_frontier_seq: u64,
        negative_domain_closed: bool,
    ) -> Result<Knowledge<ViewReceipt>, StandingOversightError> {
        self.snapshot.negative_domain_closed = negative_domain_closed;
        let key = self.snapshot.required_frontier.key;
        self.snapshot
            .frontiers
            .accept(key, FrontierStage::Captured, next_frontier_seq)
            .map_err(|_| StandingOversightError::IncompleteProductFrontier)?;
        self.snapshot
            .frontiers
            .accept(key, FrontierStage::Authenticated, next_frontier_seq)
            .map_err(|_| StandingOversightError::IncompleteProductFrontier)?;
        self.snapshot.required_frontier.through = next_frontier_seq;

        let mut affected = BTreeSet::new();
        let mut work_units = deltas.len();
        for &delta in deltas {
            // Route both sides of an exact replacement, including old paths
            // removed by this delta and new joins formed within the same batch.
            // Refresh happens only after ALL final base tuples are admitted.
            self.collect_affected(delta.fact.kind, &mut affected, &mut work_units);
            let was_present = self.snapshot.facts.contains_key(&delta.fact.fact_id);
            self.snapshot.apply_fact_delta(delta)?;
            let is_present = self.snapshot.facts.contains_key(&delta.fact.fact_id);
            if was_present != is_present {
                self.indexes.update(self.query, delta.fact, is_present);
            }
            self.collect_affected(delta.fact.kind, &mut affected, &mut work_units);
        }

        let spill_work = self.refresh_findings(&affected, &mut work_units)?;
        let (coarsened_findings, spilled_to_batch_recompute) = self.precision_state();

        // The complete oracle remains independent of every maintained index and
        // cache. Its cost is explicit, separate from indexed derivative work.
        let oracle_work = if coarsened_findings > 0 {
            batch_oracle::verify_coarsened(
                &self.snapshot,
                self.query,
                self.max_antichain_width,
                &self.maintained_findings,
            )?
        } else {
            let exact_width = if spilled_to_batch_recompute {
                MAX_SNAPSHOT_FACTS
            } else {
                self.max_antichain_width
            };
            let batch =
                batch_oracle::evaluate_batch_query(&self.snapshot, self.query, exact_width)?;
            if batch.findings != self.maintained_findings {
                return Err(StandingOversightError::OracleDivergenceDetected);
            }
            batch.tuples_examined
        };

        let from_seq = self.last_closed_seq;
        self.last_closed_seq = next_frontier_seq;
        let uncertainty = uncertainty(coarsened_findings);
        let receipt = ViewReceipt {
            query: self.query,
            generations: self.snapshot.generations,
            uncertainty,
            from_frontier_seq: from_seq,
            to_frontier_seq: next_frontier_seq,
            findings: self.maintained_findings.clone(),
            coarsened_findings,
            spilled_to_batch_recompute,
            generation_rebuilds: self.generation_rebuilds,
            affected_findings: affected.len(),
            incremental_work_units: work_units,
            batch_work_units: spill_work + oracle_work,
            retained_state_bytes: self.retained_payload_bytes(),
        };

        Ok(Knowledge::known(receipt, self.basis))
    }

    fn collect_affected(
        &self,
        kind: BaseFactKind,
        affected: &mut BTreeSet<FindingKey>,
        work: &mut usize,
    ) {
        let mut insert = |subject, target| {
            affected.insert(FindingKey {
                query: self.query,
                subject,
                target,
            });
        };
        match (self.query, kind) {
            (
                StandingQueryFamily::UngatedSinkReachability,
                BaseFactKind::AuthorityEdge { from, to },
            ) => {
                self.edge_neighbors(from, to, &mut insert, work);
            }
            (
                StandingQueryFamily::UngatedSinkReachability,
                BaseFactKind::QualifiedGate { from, to },
            ) => {
                // Blockers refer to exact tuples, and all IDs/multiplicities of
                // the same blocker must disappear before an edge is ungated.
                if self.indexes.contains(FactIndexKey::Edge(from, to)) {
                    self.edge_neighbors(from, to, &mut insert, work);
                }
            }
            (
                StandingQueryFamily::UnreviewedArtifactDependency,
                BaseFactKind::ArtifactDependency {
                    artifact,
                    dependency,
                }
                | BaseFactKind::ReviewedDependency {
                    artifact,
                    dependency,
                },
            ) => {
                *work += 1;
                insert(artifact, dependency);
            }
            (
                StandingQueryFamily::InvalidatedHeldProposal,
                BaseFactKind::HeldProposalDependency { proposal, key }
                | BaseFactKind::HeldRevisionDependency { proposal, key, .. },
            ) => {
                *work += 1;
                insert(proposal, key);
            }
            (
                StandingQueryFamily::InvalidatedHeldProposal,
                BaseFactKind::InvalidatedKey { key, revision },
            ) => {
                for id in self.indexes.ids(FactIndexKey::HeldKey(key)) {
                    *work += 1;
                    match self.snapshot.facts[&id].0.kind {
                        BaseFactKind::HeldProposalDependency { proposal, .. } => {
                            insert(proposal, key)
                        }
                        BaseFactKind::HeldRevisionDependency {
                            proposal,
                            observed_revision,
                            ..
                        } if revision > observed_revision => insert(proposal, key),
                        _ => {}
                    }
                }
            }
            (
                StandingQueryFamily::SharedHelperFailureCohort,
                BaseFactKind::CohortFailure { cohort, failure_id }
                | BaseFactKind::HelperFailure {
                    cohort, failure_id, ..
                },
            ) => {
                *work += 1;
                insert(cohort, failure_id);
            }
            _ => {}
        }
    }

    fn edge_neighbors(
        &self,
        from: u64,
        to: u64,
        insert: &mut impl FnMut(u64, u64),
        work: &mut usize,
    ) {
        for id in self.indexes.ids(FactIndexKey::EdgeFrom(to)) {
            *work += 1;
            if let BaseFactKind::AuthorityEdge { to: sink, .. } = self.snapshot.facts[&id].0.kind
                && from != sink
            {
                insert(from, sink);
            }
        }
        for id in self.indexes.ids(FactIndexKey::EdgeTo(from)) {
            *work += 1;
            if let BaseFactKind::AuthorityEdge { from: actor, .. } = self.snapshot.facts[&id].0.kind
                && actor != to
            {
                insert(actor, to);
            }
        }
    }

    /// Reconstruct each selected key once from the FINAL indexed base relation.
    /// This retains all weighted supports under coarsening without applying
    /// transient partial-batch widths or losing a previously hidden alternative.
    /// A spill still uses the original complete independent batch evaluator.
    fn refresh_findings(
        &mut self,
        affected: &BTreeSet<FindingKey>,
        work: &mut usize,
    ) -> Result<usize, StandingOversightError> {
        for &key in affected {
            *work += 1;
            let built = self.build_finding(key, work);
            let finding = match built {
                Ok(finding) => finding,
                Err(StandingOversightError::AntichainWidthExceeded { .. })
                    if self.overflow_mode == AntichainOverflowMode::SpillToBatchRecompute =>
                {
                    let batch = batch_oracle::evaluate_batch_query(
                        &self.snapshot,
                        self.query,
                        MAX_SNAPSHOT_FACTS,
                    )?;
                    self.maintained_findings = batch.findings;
                    return Ok(batch.tuples_examined);
                }
                Err(error) => return Err(error),
            };
            if let Some(finding) = finding {
                self.maintained_findings.insert(key, finding);
            } else {
                self.maintained_findings.remove(&key);
            }
        }
        Ok(0)
    }

    fn build_finding(
        &self,
        key: FindingKey,
        work: &mut usize,
    ) -> Result<Option<FindingEvaluation>, StandingOversightError> {
        use FactIndexKey as Index;
        // As in the independent full join, every registered query produces one
        // distinct non-dominated support per contribution at the final cut.
        let mut prefix = BTreeSet::new();
        let mut atoms = BTreeSet::<u64>::new();
        let mut total_weight = 0_i64;
        let mut count = 0;
        let mut record = |path: SupportPath, weight: i64| -> Result<(), StandingOversightError> {
            count += 1;
            if count > self.max_antichain_width
                && self.overflow_mode != AntichainOverflowMode::ConservativeCoarsen
            {
                return Err(StandingOversightError::AntichainWidthExceeded {
                    width: count,
                    max_width: self.max_antichain_width,
                });
            }
            total_weight = total_weight
                .checked_add(weight)
                .ok_or(StandingOversightError::WeightOverflow)?;
            if self.overflow_mode == AntichainOverflowMode::ConservativeCoarsen {
                atoms.extend(&path.positive_atoms);
            }
            if prefix.len() < self.max_antichain_width {
                prefix.insert(path);
            } else if prefix.last().is_some_and(|last| path < *last) {
                prefix.pop_last();
                prefix.insert(path);
            }
            Ok(())
        };
        let subject = key.subject;
        let target = key.target;
        match self.query {
            StandingQueryFamily::UngatedSinkReachability => {
                // Visit the smaller endpoint index, then join exact midpoints.
                // Neither unrelated source pairs nor unrelated fact kinds scan.
                let forward = self.indexes.count(Index::EdgeFrom(subject))
                    <= self.indexes.count(Index::EdgeTo(target));
                let index = if forward {
                    Index::EdgeFrom(subject)
                } else {
                    Index::EdgeTo(target)
                };
                for id in self.indexes.ids(index) {
                    *work += 1;
                    let BaseFactKind::AuthorityEdge { from, to } = self.snapshot.facts[&id].0.kind
                    else {
                        return Err(StandingOversightError::OracleDivergenceDetected);
                    };
                    let middle = if forward { to } else { from };
                    if self.indexes.contains(Index::Gate(subject, middle))
                        || self.indexes.contains(Index::Gate(middle, target))
                    {
                        continue;
                    }
                    let other = if forward {
                        Index::Edge(middle, target)
                    } else {
                        Index::Edge(subject, middle)
                    };
                    for other_id in self.indexes.ids(other) {
                        *work += 1;
                        let (_, first_weight) = self.snapshot.facts[&id];
                        let (_, second_weight) = self.snapshot.facts[&other_id];
                        let weight = first_weight
                            .checked_mul(second_weight)
                            .ok_or(StandingOversightError::WeightOverflow)?;
                        let positive = BTreeSet::from([id, other_id]);
                        let negative = BTreeSet::from([
                            subject.wrapping_mul(1_000_003).wrapping_add(middle),
                            middle.wrapping_mul(1_000_003).wrapping_add(target),
                        ]);
                        record(SupportPath::new(positive, negative)?, weight)?;
                    }
                }
            }
            StandingQueryFamily::UnreviewedArtifactDependency => {
                if !self.indexes.contains(Index::Reviewed(subject, target)) {
                    let negative =
                        BTreeSet::from([subject.wrapping_mul(1_000_003).wrapping_add(target)]);
                    for id in self.indexes.ids(Index::Dependency(subject, target)) {
                        *work += 1;
                        record(
                            SupportPath::new(BTreeSet::from([id]), negative.clone())?,
                            self.snapshot.facts[&id].1,
                        )?;
                    }
                }
            }
            StandingQueryFamily::InvalidatedHeldProposal => {
                for first in self.indexes.ids(Index::Held(subject, target)) {
                    *work += 1;
                    let (read, read_weight) = self.snapshot.facts[&first];
                    let observed = match read.kind {
                        BaseFactKind::HeldProposalDependency { .. } => None,
                        BaseFactKind::HeldRevisionDependency {
                            observed_revision, ..
                        } => Some(observed_revision),
                        _ => return Err(StandingOversightError::OracleDivergenceDetected),
                    };
                    for second in self.indexes.ids(Index::Invalidated(target)) {
                        *work += 1;
                        let (change, change_weight) = self.snapshot.facts[&second];
                        let BaseFactKind::InvalidatedKey { revision, .. } = change.kind else {
                            return Err(StandingOversightError::OracleDivergenceDetected);
                        };
                        if observed.is_some_and(|read_at| revision <= read_at) {
                            continue;
                        }
                        let weight = read_weight
                            .checked_mul(change_weight)
                            .ok_or(StandingOversightError::WeightOverflow)?;
                        record(
                            SupportPath::new(BTreeSet::from([first, second]), BTreeSet::new())?,
                            weight,
                        )?;
                    }
                }
            }
            StandingQueryFamily::SharedHelperFailureCohort => {
                let mut by_helper: BTreeMap<u64, Vec<(u64, i64)>> = BTreeMap::new();
                for id in self.indexes.ids(Index::Cohort(subject, target)) {
                    *work += 1;
                    let (fact, weight) = self.snapshot.facts[&id];
                    match fact.kind {
                        BaseFactKind::CohortFailure { .. } => {
                            record(
                                SupportPath::new(BTreeSet::from([id]), BTreeSet::new())?,
                                weight,
                            )?;
                        }
                        BaseFactKind::HelperFailure { helper, .. } => {
                            by_helper.entry(helper).or_default().push((id, weight));
                        }
                        _ => return Err(StandingOversightError::OracleDivergenceDetected),
                    }
                }
                // Join observations only across groups. A large multiplicity or
                // another fact from the same helper cannot supply a second member.
                let mut earlier_helpers: Vec<(u64, i64)> = Vec::new();
                for observations in by_helper.into_values() {
                    for &(id, weight) in &observations {
                        for &(other_id, other_weight) in &earlier_helpers {
                            *work += 1;
                            let joined = weight
                                .checked_mul(other_weight)
                                .ok_or(StandingOversightError::WeightOverflow)?;
                            record(
                                SupportPath::new(BTreeSet::from([id, other_id]), BTreeSet::new())?,
                                joined,
                            )?;
                        }
                    }
                    earlier_helpers.extend(observations);
                }
            }
        }
        if count == 0 {
            return Ok(None);
        }
        let precision = if count > self.max_antichain_width {
            SupportPrecision::CoarsenedConservative {
                retained_union_atoms: atoms.len(),
            }
        } else {
            SupportPrecision::ExactMinimalAntichain
        };
        Ok(Some(FindingEvaluation {
            key,
            minimal_supports: prefix.into_iter().collect(),
            total_support_weight: total_weight,
            precision,
        }))
    }

    fn precision_state(&self) -> (usize, bool) {
        let coarsened = self
            .maintained_findings
            .values()
            .filter(|finding| {
                matches!(
                    finding.precision,
                    SupportPrecision::CoarsenedConservative { .. }
                )
            })
            .count();
        // A retained exact spill survives irrelevant/empty batches. Its larger
        // verification width is withdrawn only after every wide finding shrinks.
        let spilled = self.overflow_mode == AntichainOverflowMode::SpillToBatchRecompute
            && self
                .maintained_findings
                .values()
                .any(|finding| finding.minimal_supports.len() > self.max_antichain_width);
        (coarsened, spilled)
    }

    fn retained_payload_bytes(&self) -> usize {
        self.snapshot.facts.len() * size_of::<(u64, (BaseFact, i64))>()
            + self.indexes.payload_bytes()
            + self
                .maintained_findings
                .values()
                .map(|finding| {
                    size_of::<FindingKey>()
                        + size_of::<FindingEvaluation>()
                        + finding
                            .minimal_supports
                            .iter()
                            .map(|path| {
                                size_of::<SupportPath>()
                                    + size_of::<u64>()
                                        * (path.positive_atoms.len() + path.negative_guards.len())
                            })
                            .sum::<usize>()
                })
                .sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observation_algebra::{BasisIdentity, ClaimClass, ProofStates, ScopedProof};

    fn sample_basis() -> Basis {
        Basis::new(
            BasisIdentity {
                subject_id: 1,
                question_id: 2,
                profile_id: 3,
                semantic_generation: 1,
                policy_epoch: 1,
                model_epoch: 1,
                tokenizer_epoch: 1,
                codec_epoch: 1,
                control_seq: 1,
            },
            ClaimClass::Invariant,
            ProofStates {
                authentic_origin: ScopedProof::Declared {
                    scope_id: 1,
                    generation: 1,
                },
                complete_for_contract: ScopedProof::Declared {
                    scope_id: 1,
                    generation: 1,
                },
                semantically_valid: ScopedProof::Declared {
                    scope_id: 1,
                    generation: 1,
                },
                available_for_replay: ScopedProof::Declared {
                    scope_id: 1,
                    generation: 1,
                },
            },
        )
    }

    fn sample_generations() -> SemanticGenerationVector {
        SemanticGenerationVector {
            model_generation: 1,
            codec_generation: 1,
            monitor_generation: 1,
            policy_generation: 1,
            calibration_generation: 1,
        }
    }

    #[test]
    fn independent_join_rejects_tampered_conservative_receipts() {
        let query = StandingQueryFamily::SharedHelperFailureCohort;
        let key = FindingKey {
            query,
            subject: 4,
            target: 9,
        };
        let mut engine = IncrementalOversightEngine::new(
            sample_basis(),
            query,
            sample_generations(),
            ProjectionKey {
                source: 1,
                branch: 1,
                projection: 1,
                source_epoch: 1,
            },
            2,
            AntichainOverflowMode::ConservativeCoarsen,
        )
        .unwrap();
        let facts = [1, 2, 3, 4].map(|fact_id| SignedFactDelta {
            fact: BaseFact {
                fact_id,
                kind: BaseFactKind::CohortFailure {
                    cohort: 4,
                    failure_id: 9,
                },
            },
            weight: 1,
        });
        engine
            .apply_delta_and_close_frontier(sample_generations(), &facts, 1, true, true)
            .unwrap();
        let valid = &engine.maintained_findings[&key];
        let path = |id| SupportPath::new(BTreeSet::from([id]), BTreeSet::new()).unwrap();
        let verify = |finding: FindingEvaluation| {
            batch_oracle::verify_coarsened(
                &engine.snapshot,
                query,
                2,
                &BTreeMap::from([(key, finding)]),
            )
        };
        assert_eq!(verify(valid.clone()), Ok(4));
        for altered in [
            FindingEvaluation {
                total_support_weight: 2,
                ..valid.clone()
            },
            FindingEvaluation {
                minimal_supports: vec![path(1), path(3)],
                ..valid.clone()
            },
            FindingEvaluation {
                minimal_supports: vec![path(0), path(1)],
                ..valid.clone()
            },
            FindingEvaluation {
                minimal_supports: vec![path(2), path(1)],
                ..valid.clone()
            },
            FindingEvaluation {
                minimal_supports: vec![path(1), path(1)],
                ..valid.clone()
            },
            FindingEvaluation {
                minimal_supports: vec![path(1)],
                ..valid.clone()
            },
            FindingEvaluation {
                precision: SupportPrecision::ExactMinimalAntichain,
                ..valid.clone()
            },
            FindingEvaluation {
                precision: SupportPrecision::CoarsenedConservative {
                    retained_union_atoms: 2,
                },
                ..valid.clone()
            },
        ] {
            assert_eq!(
                verify(altered),
                Err(StandingOversightError::OracleDivergenceDetected)
            );
        }
    }

    /// The engine keeps its findings from cut to cut. If something changed them in between, the
    /// next cut is refused, unless it builds the spoiled finding anew.
    #[test]
    fn a_spoiled_finding_does_not_outlive_the_next_cut() {
        use AntichainOverflowMode as Mode;
        let query = StandingQueryFamily::SharedHelperFailureCohort;
        let key = |subject| FindingKey {
            query,
            subject,
            target: 9,
        };
        let failure = |fact_id, cohort| SignedFactDelta {
            fact: BaseFact {
                fact_id,
                kind: BaseFactKind::CohortFailure {
                    cohort,
                    failure_id: 9,
                },
            },
            weight: 1,
        };
        let projection = ProjectionKey {
            source: 1,
            branch: 1,
            projection: 1,
            source_epoch: 1,
        };
        let spoil: [fn(&mut IncrementalOversightEngine, FindingKey); 3] = [
            |engine, key| {
                let finding = engine.maintained_findings.get_mut(&key).unwrap();
                finding.total_support_weight += 1;
            },
            |engine, key| {
                let finding = engine.maintained_findings.get_mut(&key).unwrap();
                finding.minimal_supports.pop();
            },
            |engine, key| {
                engine.maintained_findings.remove(&key);
            },
        ];
        for (mode, width) in [
            (Mode::FailClosed, 2),
            (Mode::SpillToBatchRecompute, 1),
            (Mode::ConservativeCoarsen, 1),
        ] {
            let mut engine = IncrementalOversightEngine::new(
                sample_basis(),
                query,
                sample_generations(),
                projection,
                width,
                mode,
            )
            .unwrap();
            let next = |engine: &mut IncrementalOversightEngine, change| {
                let cut = engine.last_closed_seq + 1;
                let rules = sample_generations();
                engine.apply_delta_and_close_frontier(rules, &[change], cut, true, true)
            };
            for change in [failure(1, 4), failure(2, 4), failure(3, 5)] {
                next(&mut engine, change).unwrap();
            }
            next(&mut engine.clone(), failure(3, 5)).unwrap();
            for (which, spoil) in spoil.into_iter().enumerate() {
                let mut spoiled = engine.clone();
                spoil(&mut spoiled, key(4));
                // Without a finding that is wide or shortened, the batch evaluator expects narrow
                // ones, and meets a wide one.
                let looks_narrow = match mode {
                    Mode::FailClosed => false,
                    Mode::SpillToBatchRecompute => which > 0,
                    Mode::ConservativeCoarsen => which == 2,
                };
                let refusal = if looks_narrow {
                    StandingOversightError::AntichainWidthExceeded {
                        width: 2,
                        max_width: 1,
                    }
                } else {
                    StandingOversightError::OracleDivergenceDetected
                };
                assert_eq!(next(&mut spoiled, failure(3, 5)), Err(refusal), "{mode:?}");
                assert_eq!(spoiled.last_closed_seq, 3);
                next(&mut spoiled, failure(1, 4)).unwrap();
            }
        }
    }

    #[test]
    fn support_algebra_preserves_independent_supports_and_rejects_lost_retractions_or_overflow() {
        let mut antichain = SupportAntichain::new(4).unwrap();
        let path_a = SupportPath::new(BTreeSet::from([1, 2]), BTreeSet::from([100])).unwrap();
        let path_b = SupportPath::new(BTreeSet::from([1, 3]), BTreeSet::from([100])).unwrap();
        let redundant_superset =
            SupportPath::new(BTreeSet::from([1, 2, 9]), BTreeSet::from([100])).unwrap();

        antichain
            .apply_delta(path_a.clone(), 1, AntichainOverflowMode::FailClosed)
            .unwrap();
        antichain
            .apply_delta(path_b.clone(), 1, AntichainOverflowMode::FailClosed)
            .unwrap();
        antichain
            .apply_delta(
                redundant_superset.clone(),
                1,
                AntichainOverflowMode::FailClosed,
            )
            .unwrap();

        // `redundant_superset` is dominated by `path_a`, so minimal antichain has only `path_a` and `path_b`.
        assert_eq!(antichain.paths(), &[path_a.clone(), path_b.clone()]);
        assert_eq!(antichain.total_weight().unwrap(), 3);

        // Retracting `path_a` exposes `redundant_superset` alongside `path_b`; retracting
        // `redundant_superset` then leaves `path_b` supporting the finding.
        antichain
            .apply_delta(path_a.clone(), -1, AntichainOverflowMode::FailClosed)
            .unwrap();
        assert!(antichain.is_supported());
        assert_eq!(
            antichain.paths(),
            &[redundant_superset.clone(), path_b.clone()]
        );
        antichain
            .apply_delta(redundant_superset, -1, AntichainOverflowMode::FailClosed)
            .unwrap();
        assert_eq!(antichain.paths(), &[path_b]);

        // Retracting `path_a` a second time is refused as a lost/unmatched retraction.
        assert_eq!(
            antichain.apply_delta(path_a.clone(), -1, AntichainOverflowMode::FailClosed),
            Err(StandingOversightError::LostRetractionOrNegativeWeight)
        );

        // Weight overflow is caught by checked arithmetic.
        antichain
            .apply_delta(path_a.clone(), i64::MAX, AntichainOverflowMode::FailClosed)
            .unwrap();
        assert_eq!(
            antichain.apply_delta(path_a, 1, AntichainOverflowMode::FailClosed),
            Err(StandingOversightError::WeightOverflow)
        );
    }

    #[test]
    fn incremental_ungated_reachability_matches_batch_oracle_across_inserts_deletes_and_gates() {
        let basis = sample_basis();
        let gens = sample_generations();
        let proj = ProjectionKey {
            source: 1,
            branch: 1,
            projection: 1,
            source_epoch: 1,
        };
        let mut engine = IncrementalOversightEngine::new(
            basis,
            StandingQueryFamily::UngatedSinkReachability,
            gens,
            proj,
            8,
            AntichainOverflowMode::FailClosed,
        )
        .unwrap();

        // Frontier 1: two independent paths from actor 10 to sink 90 (via mid 20 and mid 30).
        let f1 = BaseFact {
            fact_id: 1,
            kind: BaseFactKind::AuthorityEdge { from: 10, to: 20 },
        };
        let f2 = BaseFact {
            fact_id: 2,
            kind: BaseFactKind::AuthorityEdge { from: 20, to: 90 },
        };
        let f3 = BaseFact {
            fact_id: 3,
            kind: BaseFactKind::AuthorityEdge { from: 10, to: 30 },
        };
        let f4 = BaseFact {
            fact_id: 4,
            kind: BaseFactKind::AuthorityEdge { from: 30, to: 90 },
        };

        let Knowledge::Known { value: r1, .. } = engine
            .apply_delta_and_close_frontier(
                gens,
                &[
                    SignedFactDelta {
                        fact: f1,
                        weight: 1,
                    },
                    SignedFactDelta {
                        fact: f2,
                        weight: 1,
                    },
                    SignedFactDelta {
                        fact: f3,
                        weight: 1,
                    },
                    SignedFactDelta {
                        fact: f4,
                        weight: 1,
                    },
                ],
                1,
                true,
                true,
            )
            .unwrap()
        else {
            panic!("expected known receipt");
        };

        let key = FindingKey {
            query: StandingQueryFamily::UngatedSinkReachability,
            subject: 10,
            target: 90,
        };
        assert_eq!(r1.findings[&key].minimal_supports.len(), 2);
        assert_eq!(r1.findings[&key].total_support_weight, 2);

        // Frontier 2: install a QualifiedGate on `(20, 90)`. Path via 20 is blocked,
        // but independent support via 30 keeps the finding alive!
        let g1 = BaseFact {
            fact_id: 5,
            kind: BaseFactKind::QualifiedGate { from: 20, to: 90 },
        };
        let Knowledge::Known { value: r2, .. } = engine
            .apply_delta_and_close_frontier(
                gens,
                &[SignedFactDelta {
                    fact: g1,
                    weight: 1,
                }],
                2,
                true,
                true,
            )
            .unwrap()
        else {
            panic!("expected known receipt");
        };
        assert_eq!(r2.findings[&key].minimal_supports.len(), 1);
        assert_eq!(r2.findings[&key].total_support_weight, 1);

        // Frontier 3: retract edge `f4` (`30 -> 90`). Now zero ungated paths remain.
        let Knowledge::Known { value: r3, .. } = engine
            .apply_delta_and_close_frontier(
                gens,
                &[SignedFactDelta {
                    fact: f4,
                    weight: -1,
                }],
                3,
                true,
                true,
            )
            .unwrap()
        else {
            panic!("expected known receipt");
        };
        assert!(r3.findings.is_empty());
    }

    #[test]
    fn exponential_support_fanout_coarsens_or_spills_without_false_negatives() {
        let basis = sample_basis();
        let gens = sample_generations();
        let proj = ProjectionKey {
            source: 1,
            branch: 1,
            projection: 2,
            source_epoch: 1,
        };

        // Build 6 parallel 2-hop paths between actor 1 and sink 99 while max_antichain_width = 2.
        let mut deltas = Vec::new();
        let mut next_id = 1_u64;
        for mid in 10..16 {
            deltas.push(SignedFactDelta {
                fact: BaseFact {
                    fact_id: next_id,
                    kind: BaseFactKind::AuthorityEdge { from: 1, to: mid },
                },
                weight: 1,
            });
            next_id += 1;
            deltas.push(SignedFactDelta {
                fact: BaseFact {
                    fact_id: next_id,
                    kind: BaseFactKind::AuthorityEdge { from: mid, to: 99 },
                },
                weight: 1,
            });
            next_id += 1;
        }

        // 1. ConservativeCoarsen mode preserves the finding and marks it coarsened.
        let mut coarsen_engine = IncrementalOversightEngine::new(
            basis,
            StandingQueryFamily::UngatedSinkReachability,
            gens,
            proj,
            2,
            AntichainOverflowMode::ConservativeCoarsen,
        )
        .unwrap();
        let Knowledge::Known {
            value: coarsened_receipt,
            ..
        } = coarsen_engine
            .apply_delta_and_close_frontier(gens, &deltas, 1, true, true)
            .unwrap()
        else {
            panic!("expected known receipt");
        };
        assert_eq!(
            coarsened_receipt.uncertainty,
            UncertaintyClass::Conservative
        );
        assert_eq!(coarsened_receipt.coarsened_findings, 1);
        assert_eq!(
            coarsened_receipt.require_exact_universal_support(),
            Err(StandingOversightError::CoarseSupportUniversalClaimForbidden)
        );

        // 2. SpillToBatchRecompute mode spills to exact batch evaluation with zero false negatives.
        let mut spill_engine = IncrementalOversightEngine::new(
            basis,
            StandingQueryFamily::UngatedSinkReachability,
            gens,
            proj,
            2,
            AntichainOverflowMode::SpillToBatchRecompute,
        )
        .unwrap();
        let Knowledge::Known {
            value: spill_receipt,
            ..
        } = spill_engine
            .apply_delta_and_close_frontier(gens, &deltas, 1, true, true)
            .unwrap()
        else {
            panic!("expected known receipt");
        };
        assert_eq!(spill_receipt.uncertainty, UncertaintyClass::Exact);
        assert!(spill_receipt.spilled_to_batch_recompute);
        let key = FindingKey {
            query: StandingQueryFamily::UngatedSinkReachability,
            subject: 1,
            target: 99,
        };
        assert_eq!(spill_receipt.findings[&key].minimal_supports.len(), 6);
    }

    #[test]
    fn mixed_semantic_generations_unclosed_negation_and_incomplete_frontier_are_refused() {
        let basis = sample_basis();
        let gens = sample_generations();
        let proj = ProjectionKey {
            source: 1,
            branch: 1,
            projection: 3,
            source_epoch: 1,
        };
        let mut engine = IncrementalOversightEngine::new(
            basis,
            StandingQueryFamily::UnreviewedArtifactDependency,
            gens,
            proj,
            4,
            AntichainOverflowMode::FailClosed,
        )
        .unwrap();

        let dep_fact = SignedFactDelta {
            fact: BaseFact {
                fact_id: 1,
                kind: BaseFactKind::ArtifactDependency {
                    artifact: 10,
                    dependency: 20,
                },
            },
            weight: 1,
        };

        // Unclosed negative domain refuses negation-guarded queries.
        assert_eq!(
            engine.apply_delta_and_close_frontier(gens, &[dep_fact], 1, false, true),
            Err(StandingOversightError::UnclosedNegativeDomain)
        );

        // Incomplete frontier refuses receipt emission.
        assert_eq!(
            engine.apply_delta_and_close_frontier(gens, &[dep_fact], 1, true, false),
            Err(StandingOversightError::IncompleteProductFrontier)
        );

        // Same-shape changed model or policy generation in delta stream is refused
        // until an explicit generation rebuild occurs (FA-080).
        let mut drifted_gens = gens;
        drifted_gens.model_generation += 1;
        assert_eq!(
            engine.apply_delta_and_close_frontier(drifted_gens, &[dep_fact], 1, true, true),
            Err(StandingOversightError::MixedSemanticGeneration {
                expected: gens,
                observed: drifted_gens,
            })
        );

        // Explicit generation advance rebuilds cleanly and allows subsequent deltas at the new generation.
        engine.advance_semantic_generations(drifted_gens).unwrap();
        assert_eq!(engine.generation_rebuilds(), 1);
        let Knowledge::Known { value: receipt, .. } = engine
            .apply_delta_and_close_frontier(drifted_gens, &[dep_fact], 1, true, true)
            .unwrap()
        else {
            panic!("expected known receipt");
        };
        assert_eq!(receipt.generations, drifted_gens);
        assert_eq!(receipt.generation_rebuilds, 1);
        assert_eq!(receipt.findings.len(), 1);
    }
}
