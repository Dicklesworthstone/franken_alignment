//! Separately granted logical work from the ORIGINAL acknowledged numerical owner.
//!
//! Reads never run inference, reconstruct history, capture a source or change
//! effect authority. These counters are neither elapsed time nor a price, and
//! cannot establish a complete control-overhead ratio. In particular, unknown
//! helper, I/O and physical costs do not become zero because they are unmeasured.

use super::{
    ActorError, FileActorPort, FileActorSupervisor, JournalError, Knowledge, OwnerRef,
    UnknownReason,
};
use crate::Error;
use crate::action::consequence::activation::monitor::decoder::MonitoringWork;
use crate::action::consequence::activation::tensor::kv::decoder::DecoderWork;
use crate::action::consequence::activation::tensor::kv::decoder::sampling::monitored::{
    GenerationTelemetryWork, GenerationWork,
};
use crate::action::consequence::delivery::persistent::observed::FileOversight;
use crate::action::consequence::oversight::decoder_host::HostedDecoderInspection;
use crate::action::consequence::oversight::learned_host::HostedLearnedInspection;
use crate::action::{ElapsedTick, Scope};
use std::cell::Cell;
use std::fmt;
use std::rc::{Rc, Weak};

pub const MAX_COST_QUERIES: usize = 1024;

/// Coordinates of one original acknowledged cut. Recorded elapsed time is a
/// historical clock observation, not time spent computing or current freshness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileCostBasis {
    pub scope: Scope,
    pub journal_revision: u64,
    pub control_sequence: u64,
    pub authority_epoch: u64,
    pub recorded_at: Option<ElapsedTick>,
}

/// Original native decoder accounting. Recorded numerical work and completed
/// monitoring reports remain cumulative across abandoned continuations and
/// checkpoint replay. Held computations remain counted. Position and sampler
/// draws describe the active timeline and may rewind; they are not cumulative
/// costs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDecoderCost {
    actor_revision: u64,
    position: u64,
    sampled_draws: u64,
    numerical: DecoderWork,
    monitoring: MonitoringWork,
    cache_bytes: usize,
    sampler_bytes: usize,
}

impl FileDecoderCost {
    pub fn actor_revision(&self) -> u64 {
        self.actor_revision
    }
    pub fn position(&self) -> u64 {
        self.position
    }
    pub fn sampled_draws(&self) -> u64 {
        self.sampled_draws
    }
    pub fn numerical(&self) -> DecoderWork {
        self.numerical
    }
    pub fn monitoring(&self) -> MonitoringWork {
        self.monitoring
    }
    /// Current logical actor-cache bytes; not peak retention or allocator RSS.
    pub fn cache_bytes(&self) -> usize {
        self.cache_bytes
    }
    pub fn sampler_bytes(&self) -> usize {
        self.sampler_bytes
    }

    fn from_native(value: HostedDecoderInspection) -> Self {
        Self {
            actor_revision: value.actor_revision,
            position: value.position,
            sampled_draws: value.sampled_draws,
            numerical: value.numerical,
            monitoring: value.monitoring,
            cache_bytes: value.cache_bytes,
            sampler_bytes: value.sampler_bytes,
        }
    }
}

/// Original learned decoder accounting. Active work/telemetry can rewind with
/// a checkpoint; cumulative counters retain abandoned work and restart audits.
/// Reservations and completed work keep their original different meanings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileLearnedCost {
    actor_revision: u64,
    position: u64,
    sampled_draws: u64,
    work: GenerationWork,
    telemetry: GenerationTelemetryWork,
    cumulative_work: GenerationWork,
    cumulative_telemetry: GenerationTelemetryWork,
    cache_bytes: usize,
    sampler_bytes: usize,
}

impl FileLearnedCost {
    pub fn actor_revision(&self) -> u64 {
        self.actor_revision
    }
    pub fn position(&self) -> u64 {
        self.position
    }
    pub fn sampled_draws(&self) -> u64 {
        self.sampled_draws
    }
    pub fn work(&self) -> GenerationWork {
        self.work
    }
    pub fn telemetry(&self) -> GenerationTelemetryWork {
        self.telemetry
    }
    pub fn cumulative_work(&self) -> GenerationWork {
        self.cumulative_work
    }
    pub fn cumulative_telemetry(&self) -> GenerationTelemetryWork {
        self.cumulative_telemetry
    }
    /// Current logical actor-cache bytes; not peak retention or allocator RSS.
    pub fn cache_bytes(&self) -> usize {
        self.cache_bytes
    }
    pub fn sampler_bytes(&self) -> usize {
        self.sampler_bytes
    }

    fn from_native(value: HostedLearnedInspection) -> Self {
        Self {
            actor_revision: value.actor_revision,
            position: value.position,
            sampled_draws: value.sampled_draws,
            work: value.work,
            telemetry: value.telemetry,
            cumulative_work: value.cumulative_work,
            cumulative_telemetry: value.cumulative_telemetry,
            cache_bytes: value.cache_bytes,
            sampler_bytes: value.sampler_bytes,
        }
    }
}

/// The installed original numerical profile, not an inferred common cost unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileNumericalCost {
    Decoder(FileDecoderCost),
    Learned(FileLearnedCost),
}

/// Sealed original-owner observations. None means no numerical source was
/// installed in this owner at this cut, NEVER that numerical cost was zero.
/// The snapshot excludes payloads, token IDs, cache contents, random words,
/// monitor verdicts and all unmeasured physical or external cost categories.
///
/// ```compile_fail,E0451
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileCostSnapshot;
/// fn forge(original: &FileCostSnapshot) -> FileCostSnapshot {
///     FileCostSnapshot { basis: original.basis(), numerical: None }
/// }
/// ```
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::{
///     FilePermit, requests::actor::FileCostSnapshot,
/// };
/// fn no_authority(cost: FileCostSnapshot) -> FilePermit { cost }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileCostSnapshot {
    basis: FileCostBasis,
    numerical: Option<FileNumericalCost>,
}

impl FileCostSnapshot {
    pub fn basis(&self) -> FileCostBasis {
        self.basis
    }
    pub fn numerical(&self) -> Option<&FileNumericalCost> {
        self.numerical.as_ref()
    }
}

pub type FileCostObservation = Knowledge<FileCostSnapshot, FileCostBasis>;
pub type FileCostResult = Result<FileCostObservation, ActorError>;

struct Grant {
    remaining: Cell<usize>,
}

/// Explicit finite custody. Dropping it revokes all weak port clones without
/// retaining the original journal owner or its authority lock.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorCostGrant;
/// fn no_copy(grant: FileSupervisorCostGrant) { grant.clone(); }
/// ```
#[must_use = "retain custody for the explicitly granted logical-cost disclosure"]
pub struct FileSupervisorCostGrant {
    grant: Rc<Grant>,
}

impl FileSupervisorCostGrant {
    pub fn remaining_queries(&self) -> usize {
        self.grant.remaining.get()
    }
    pub fn revoke(self) {
        drop(self);
    }
}

impl fmt::Debug for FileSupervisorCostGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSupervisorCostGrant")
            .field("remaining_queries", &self.remaining_queries())
            .finish_non_exhaustive()
    }
}

/// Weak original-owner observation, separately granted from actor intake,
/// situation, governance, precheck and numerical execution.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::{
///     observed::FileOversight, requests::actor::FileActorPort,
/// };
/// fn no_actor_query(actor: FileActorPort<FileOversight>) { actor.cost_port(1); }
/// ```
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorCostPort;
/// fn no_owner(port: FileSupervisorCostPort) { port.host_mut(); }
/// ```
#[derive(Clone)]
pub struct FileSupervisorCostPort {
    owner: Weak<OwnerRef<FileOversight>>,
    issuer: Weak<()>,
    scope: Scope,
    grant: Weak<Grant>,
}

impl fmt::Debug for FileSupervisorCostPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileSupervisorCostPort { .. }")
    }
}

impl FileActorSupervisor<FileOversight> {
    /// Provision a separate allowance without advancing or inspecting numerical
    /// work, consuming an admission snapshot, observing time or writing history.
    pub fn cost_port(
        &self,
        queries: usize,
    ) -> Result<(FileSupervisorCostPort, FileSupervisorCostGrant), JournalError> {
        if queries == 0 {
            return Err(Error::InvalidInput.into());
        }
        if queries > MAX_COST_QUERIES {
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
        });
        Ok((
            FileSupervisorCostPort {
                owner: Rc::downgrade(&self.owner),
                issuer: owner.host.journal_tail_identity(),
                scope: owner.host.actor_explanation_scope(),
                grant: Rc::downgrade(&grant),
            },
            FileSupervisorCostGrant { grant },
        ))
    }
}

impl FileSupervisorCostPort {
    pub(crate) fn belongs_to(&self, actor: &FileActorPort<FileOversight>) -> bool {
        Weak::ptr_eq(&self.owner, &actor.owner) && self.scope == actor.scope
    }

    pub(crate) fn capability_snapshot(&self) -> super::FileOperatorCapabilityObservation {
        super::capabilities::observe(
            &self.owner,
            &self.grant,
            self.scope,
            "supervisor_cost",
            |grant| {
                let budget = super::FileOperatorCapabilityBudget::new(&[(
                    "remaining_queries",
                    grant.remaining.get(),
                )]);
                Some((self.issuer.clone(), budget))
            },
        )
    }

    /// Observe one complete acknowledged numerical cut. Every accepted query
    /// spends once before fallible native reads, including absent-source
    /// observations and native-read failures. Invalid or unavailable custody is
    /// rejected before spending. Clones share spending; no retry or output
    /// failure refunds it, and failed custody has no cached fallback.
    pub fn cost(&self) -> FileCostResult {
        let Some(grant) = self.grant.upgrade() else {
            return Ok(Knowledge::Withheld {
                authority_required: "supervisor_cost",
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

        // Every read below retains this SAME immutable owner borrow. None runs
        // callbacks, filesystem reads, numerical replay or generation work.
        let snapshot = host.inspect();
        if snapshot.revision != host.revision() {
            return unknown();
        }
        let basis = FileCostBasis {
            scope: self.scope,
            journal_revision: snapshot.revision,
            control_sequence: snapshot.control.sequence,
            authority_epoch: snapshot.control.ledger.epoch,
            recorded_at: snapshot.control.ledger.elapsed,
        };
        let numerical = if host.learned_generation_required() {
            let Ok(value) = host.learned_generation_inspection() else {
                return unknown();
            };
            if value.journal_revision != basis.journal_revision {
                return unknown();
            }
            Some(FileNumericalCost::Learned(FileLearnedCost::from_native(
                value.numerical,
            )))
        } else if host.decoder_required() {
            let Ok(value) = host.decoder_inspection() else {
                return unknown();
            };
            if value.journal_revision != basis.journal_revision {
                return unknown();
            }
            Some(FileNumericalCost::Decoder(FileDecoderCost::from_native(
                value.numerical,
            )))
        } else {
            None
        };
        Ok(Knowledge::Known {
            value: FileCostSnapshot { basis, numerical },
            basis,
        })
    }
}
