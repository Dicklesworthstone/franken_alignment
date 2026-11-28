//! Conditional mediation-cut evidence from the ORIGINAL acknowledged owner.
//!
//! Verification proposes an untrusted partition and invokes the independent
//! checker on the same immutable graph. It never certifies the live mediation
//! gate, obtains an observer, appends history, captures sources or grants an
//! effect. Completeness and functioning enforcers remain declared assumptions.

use super::{
    ActorError, FileActorPort, FileActorSupervisor, JournalError, Knowledge, OwnerRef,
    UnknownReason,
};
use crate::Error;
use crate::action::consequence::delivery::persistent::observed::FileOversight;
use crate::action::consequence::mediation::{
    AuthorityGraph, CutCheck, MAX_CHECK_EDGE_VISITS, MAX_CUT_NODES, PathWitness, VerifiedCut,
};
use crate::action::{ElapsedTick, Scope};
use std::cell::Cell;
use std::fmt;
use std::rc::{Rc, Weak};

pub const MAX_MEDIATION_VERIFICATION_QUERIES: usize = 1024;
pub const MAX_MEDIATION_VERIFICATION_EDGE_VISITS: usize = MAX_CHECK_EDGE_VISITS;

/// Independently selected graph and authority coordinates. This plain data
/// carries no authority; the bounded request constructor validates it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileMediationVerificationPin {
    pub graph_generation: u64,
    pub inventory_generation: u64,
    pub authority_epoch: u64,
}

/// A canonical explicit set of registered enforcer IDs. Callers cannot choose
/// a convenient subset of the original graph's actor roots or protected sinks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMediationVerificationRequest {
    expected: FileMediationVerificationPin,
    gates: Vec<u64>,
}

impl FileMediationVerificationRequest {
    pub fn new(
        graph_generation: u64,
        inventory_generation: u64,
        authority_epoch: u64,
        gates: Vec<u64>,
    ) -> Result<Self, Error> {
        if gates.len() > MAX_CUT_NODES {
            return Err(Error::Limit);
        }
        if graph_generation == 0
            || inventory_generation == 0
            || gates.is_empty()
            || gates.contains(&0)
            || gates.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            expected: FileMediationVerificationPin {
                graph_generation,
                inventory_generation,
                authority_epoch,
            },
            gates,
        })
    }

    pub fn expected(&self) -> FileMediationVerificationPin {
        self.expected
    }
    pub fn graph_generation(&self) -> u64 {
        self.expected.graph_generation
    }
    pub fn inventory_generation(&self) -> u64 {
        self.expected.inventory_generation
    }
    pub fn authority_epoch(&self) -> u64 {
        self.expected.authority_epoch
    }
    pub fn gates(&self) -> &[u64] {
        &self.gates
    }
}

/// One original acknowledged cut. Graph coordinates are absent only when this
/// owner has no installed mediation source. Recorded time is historical and
/// cannot establish current source freshness or computation latency.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileMediationVerificationBasis {
    pub scope: Scope,
    pub journal_revision: u64,
    pub control_sequence: u64,
    pub authority_epoch: u64,
    pub recorded_at: Option<ElapsedTick>,
    pub graph_generation: Option<u64>,
    pub inventory_generation: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMediationVerificationUnknownReason {
    SourceNotInstalled,
    SourceWithdrawn,
    IncompleteInventory,
    StaleInventory,
    /// The declared inventory or candidate partition did not meet the
    /// independent checker's binding contract. No coverage conclusion follows.
    UnqualifiedInventory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileMediationVerificationRejection {
    UnregisteredGates,
    CheckerBudgetExhausted,
}

/// A known observation may contain an unknown, stale or rejected verification.
/// Only Verified is conditional coverage evidence, and even that cannot supply
/// a live accepted cut or establish that an enforcer works outside this graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileMediationVerificationOutcome {
    Verified(VerifiedCut),
    Bypass(PathWitness),
    Unreachable {
        sinks: Vec<u64>,
    },
    Unknown {
        reason: FileMediationVerificationUnknownReason,
    },
    /// Compare the request's expected tuple with the snapshot's actual basis.
    /// Graph generation, inventory generation and authority epoch stay distinct.
    Stale,
    Rejected {
        reason: FileMediationVerificationRejection,
    },
}

/// Sealed evidence bound to its exact request and acknowledged original graph.
/// The graph is retained for independent inspection, not a newly authenticated
/// inventory. Public ports never accept this observation as an authority input.
///
/// ```compile_fail,E0451
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::{
///     FileMediationVerificationSnapshot,
/// };
/// fn forge(original: &FileMediationVerificationSnapshot) -> FileMediationVerificationSnapshot {
///     FileMediationVerificationSnapshot {
///         basis: original.basis(),
///         request: original.request().clone(),
///         graph: original.graph().cloned(),
///         available: original.available(),
///         checker_edge_budget: original.checker_edge_budget(),
///         outcome: original.outcome().clone(),
///     }
/// }
/// ```
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::{
///     FilePermit, requests::actor::FileMediationVerificationSnapshot,
/// };
/// fn no_authority(value: FileMediationVerificationSnapshot) -> FilePermit { value }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileMediationVerificationSnapshot {
    basis: FileMediationVerificationBasis,
    request: FileMediationVerificationRequest,
    graph: Option<AuthorityGraph>,
    available: Option<bool>,
    checker_edge_budget: usize,
    outcome: FileMediationVerificationOutcome,
}

impl FileMediationVerificationSnapshot {
    pub fn basis(&self) -> FileMediationVerificationBasis {
        self.basis
    }
    pub fn request(&self) -> &FileMediationVerificationRequest {
        &self.request
    }
    pub fn graph(&self) -> Option<&AuthorityGraph> {
        self.graph.as_ref()
    }
    pub fn available(&self) -> Option<bool> {
        self.available
    }
    /// A fixed checking ceiling, not measured work. Only a VerifiedCut's
    /// edge_visits getter reports actual successful checker examinations.
    pub fn checker_edge_budget(&self) -> usize {
        self.checker_edge_budget
    }
    pub fn outcome(&self) -> &FileMediationVerificationOutcome {
        &self.outcome
    }
}

pub type FileMediationVerificationObservation =
    Knowledge<FileMediationVerificationSnapshot, FileMediationVerificationBasis>;
pub type FileMediationVerificationResult = Result<FileMediationVerificationObservation, ActorError>;

struct Grant {
    remaining: Cell<usize>,
    checker_edge_budget: usize,
}

/// Retain this separate finite disclosure custody. Dropping it revokes all
/// weak port clones without keeping the owner or its journal lock alive.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::{
///     FileSupervisorMediationVerificationGrant,
/// };
/// fn no_copy(grant: FileSupervisorMediationVerificationGrant) { grant.clone(); }
/// ```
#[must_use = "retain custody for the explicitly granted mediation verification"]
pub struct FileSupervisorMediationVerificationGrant {
    grant: Rc<Grant>,
}

impl FileSupervisorMediationVerificationGrant {
    pub fn remaining_queries(&self) -> usize {
        self.grant.remaining.get()
    }
    pub fn checker_edge_budget(&self) -> usize {
        self.grant.checker_edge_budget
    }
    pub fn revoke(self) {
        drop(self);
    }
}

impl fmt::Debug for FileSupervisorMediationVerificationGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSupervisorMediationVerificationGrant")
            .field("remaining_queries", &self.remaining_queries())
            .field("checker_edge_budget", &self.checker_edge_budget())
            .finish_non_exhaustive()
    }
}

/// Weak original-owner read custody, independent from the actor, topology
/// observer, policy governor, precheck and every effect-bearing interface.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::{
///     observed::FileOversight, requests::actor::FileActorPort,
/// };
/// fn no_actor_grant(actor: FileActorPort<FileOversight>) {
///     actor.mediation_verification_port(1, 64);
/// }
/// ```
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::{
///     FileSupervisorMediationVerificationPort,
/// };
/// fn no_owner(port: FileSupervisorMediationVerificationPort) { port.host_mut(); }
/// ```
#[derive(Clone)]
pub struct FileSupervisorMediationVerificationPort {
    owner: Weak<OwnerRef<FileOversight>>,
    issuer: Weak<()>,
    scope: Scope,
    grant: Weak<Grant>,
}

impl fmt::Debug for FileSupervisorMediationVerificationPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileSupervisorMediationVerificationPort { .. }")
    }
}

impl FileActorSupervisor<FileOversight> {
    /// Provision bounded read custody without acquiring an observer, checking
    /// a graph, spending an admission snapshot or advancing the original owner.
    pub fn mediation_verification_port(
        &self,
        queries: usize,
        checker_edge_budget: usize,
    ) -> Result<
        (
            FileSupervisorMediationVerificationPort,
            FileSupervisorMediationVerificationGrant,
        ),
        JournalError,
    > {
        if queries == 0 || checker_edge_budget == 0 {
            return Err(Error::InvalidInput.into());
        }
        if queries > MAX_MEDIATION_VERIFICATION_QUERIES
            || checker_edge_budget > MAX_MEDIATION_VERIFICATION_EDGE_VISITS
        {
            return Err(Error::Limit.into());
        }
        let owner = self
            .owner
            .try_borrow()
            .map_err(|_| JournalError::Unavailable)?;
        if owner.host.storage_failure().is_some() {
            return Err(JournalError::Unavailable);
        }
        let grant = Rc::new(Grant {
            remaining: Cell::new(queries),
            checker_edge_budget,
        });
        Ok((
            FileSupervisorMediationVerificationPort {
                owner: Rc::downgrade(&self.owner),
                issuer: owner.host.journal_tail_identity(),
                scope: owner.host.actor_explanation_scope(),
                grant: Rc::downgrade(&grant),
            },
            FileSupervisorMediationVerificationGrant { grant },
        ))
    }
}

impl FileSupervisorMediationVerificationPort {
    pub(crate) fn belongs_to(&self, actor: &FileActorPort<FileOversight>) -> bool {
        Weak::ptr_eq(&self.owner, &actor.owner) && self.scope == actor.scope
    }

    pub(crate) fn capability_snapshot(&self) -> super::FileOperatorCapabilityObservation {
        super::capabilities::observe(
            &self.owner,
            &self.grant,
            self.scope,
            "supervisor_mediation_verification",
            |grant| {
                let budget = super::FileOperatorCapabilityBudget::new(&[
                    ("remaining_queries", grant.remaining.get()),
                    ("checker_edge_budget", grant.checker_edge_budget),
                ]);
                Some((self.issuer.clone(), budget))
            },
        )
    }

    /// Every accepted query reserves once before fallible source/checker work.
    /// All clones share that finite allowance; failed checking, stale selection
    /// and output failure cannot refund it. Invalid or unavailable custody is
    /// rejected before spending. No read uses a cached graph or disk fallback.
    pub fn verify(
        &self,
        request: &FileMediationVerificationRequest,
    ) -> FileMediationVerificationResult {
        let Some(grant) = self.grant.upgrade() else {
            return Ok(Knowledge::Withheld {
                authority_required: "supervisor_mediation_verification",
            });
        };
        let unknown = || {
            Ok(Knowledge::Unknown {
                reason: UnknownReason::ControllerUnavailable,
            })
        };
        let Some(owner) = self.owner.upgrade() else {
            return unknown();
        };
        let Ok(owner) = owner.try_borrow() else {
            return unknown();
        };
        let host = &owner.host;
        if host.storage_failure().is_some()
            || host.actor_explanation_scope() != self.scope
            || !Weak::ptr_eq(&self.issuer, &host.journal_tail_identity())
        {
            return unknown();
        }
        let remaining = grant.remaining.get();
        if remaining == 0 {
            return Err(ActorError::Capacity);
        }
        grant.remaining.set(remaining - 1);

        // Keep this SAME immutable owner borrow through graph capture, proposal
        // and independent checking. No callbacks, clock, replay or source reads.
        let publication = host.inspect();
        if publication.revision != host.revision() {
            return unknown();
        }
        let mut basis = FileMediationVerificationBasis {
            scope: self.scope,
            journal_revision: publication.revision,
            control_sequence: publication.control.sequence,
            authority_epoch: publication.control.ledger.epoch,
            recorded_at: publication.control.ledger.elapsed,
            graph_generation: None,
            inventory_generation: None,
        };
        let (graph, available, outcome) = match host.mediation_snapshot() {
            Ok(topology) => {
                if topology.journal_revision != basis.journal_revision
                    || !topology.graph.binds(self.scope, publication.target)
                {
                    return unknown();
                }
                let spec = topology.graph.spec();
                basis.graph_generation = Some(spec.generation);
                basis.inventory_generation = Some(spec.inventory_generation);
                let outcome = if !topology.available {
                    FileMediationVerificationOutcome::Unknown {
                        reason: FileMediationVerificationUnknownReason::SourceWithdrawn,
                    }
                } else if request.expected()
                    != (FileMediationVerificationPin {
                        graph_generation: spec.generation,
                        inventory_generation: spec.inventory_generation,
                        authority_epoch: basis.authority_epoch,
                    })
                {
                    FileMediationVerificationOutcome::Stale
                } else {
                    match check(&topology.graph, request.gates(), grant.checker_edge_budget) {
                        Ok(outcome) => outcome,
                        Err(()) => return unknown(),
                    }
                };
                (Some(topology.graph), Some(topology.available), outcome)
            }
            Err(JournalError::Contract(Error::Incomplete)) => (
                None,
                None,
                FileMediationVerificationOutcome::Unknown {
                    reason: FileMediationVerificationUnknownReason::SourceNotInstalled,
                },
            ),
            Err(_) => return unknown(),
        };
        Ok(Knowledge::Known {
            value: FileMediationVerificationSnapshot {
                basis,
                request: request.clone(),
                graph,
                available,
                checker_edge_budget: grant.checker_edge_budget,
                outcome,
            },
            basis,
        })
    }
}

fn check(
    graph: &AuthorityGraph,
    gates: &[u64],
    edge_budget: usize,
) -> Result<FileMediationVerificationOutcome, ()> {
    let proposal = match graph.propose_cut(gates) {
        Ok(proposal) => proposal,
        Err(Error::Binding) => {
            return Ok(FileMediationVerificationOutcome::Rejected {
                reason: FileMediationVerificationRejection::UnregisteredGates,
            });
        }
        Err(_) => return Err(()),
    };
    Ok(match graph.verify_cut(&proposal, edge_budget) {
        Ok(CutCheck::Verified(cut)) => FileMediationVerificationOutcome::Verified(cut),
        Ok(CutCheck::Bypass(path)) => FileMediationVerificationOutcome::Bypass(path),
        Ok(CutCheck::Unreachable { sinks }) => {
            FileMediationVerificationOutcome::Unreachable { sinks }
        }
        Err(Error::Incomplete) => FileMediationVerificationOutcome::Unknown {
            reason: FileMediationVerificationUnknownReason::IncompleteInventory,
        },
        Err(Error::Stale) => FileMediationVerificationOutcome::Unknown {
            reason: FileMediationVerificationUnknownReason::StaleInventory,
        },
        Err(Error::Binding) => FileMediationVerificationOutcome::Unknown {
            reason: FileMediationVerificationUnknownReason::UnqualifiedInventory,
        },
        Err(Error::Limit) => FileMediationVerificationOutcome::Rejected {
            reason: FileMediationVerificationRejection::CheckerBudgetExhausted,
        },
        Err(_) => return Err(()),
    })
}
