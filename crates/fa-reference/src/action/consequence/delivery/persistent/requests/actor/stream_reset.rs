//! Finite supervisor custody for cooperative ORIGINAL numerical-stream resets.
//! A socket may queue only; the trusted owner advances separate replay quanta.
mod budget;
mod drive;
mod port;
use super::{Knowledge, OwnerRef};
use crate::Error;
use crate::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, monitoring::restart::KvRestartBudget,
};
use crate::action::consequence::delivery::persistent::observed::{
    containment::FileResetRequest,
    decoder::checkpoint::{
        FileDecoderCheckpointPreparationStatus, stream::FileDecoderStreamResetPreparation,
    },
    decoder::learned::{
        FileLearnedStepPreparationStatus, FileLearnedStreamResetIntentPreparation,
        checkpoint::FileLearnedResetPreparation,
    },
};
use crate::action::consequence::delivery::persistent::{
    MAX_JOURNAL_EVENTS, observed::FileOversight,
};
use crate::action::consequence::gate::{ReviewBinding, TargetCeiling, containment::ResetReceipt};
use crate::action::{ElapsedTick, MAX_ATTEMPTS, ResolvedTarget, Scope};
pub use budget::FileStreamResetBudget;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::{Rc, Weak};

pub const MAX_STREAM_RESET_QUERIES: usize = 1024;
pub const MAX_STREAM_RESET_OPERATIONS: usize = 128;
pub const MAX_STREAM_RESET_REPLAY_EVENTS: usize = MAX_JOURNAL_EVENTS;
pub const MAX_STREAM_RESET_TARGETS: usize = MAX_ATTEMPTS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStreamResetError {
    MalformedRequest,
    IdempotencyConflict,
    StalePredecessor,
    Capacity,
    Unsupported,
    Unavailable,
}
impl fmt::Display for FileStreamResetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for FileStreamResetError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStreamResetBlockReason {
    OutsideOpportunity,
    Stopped,
    Suspended,
    UnsupportedHistory,
    MissingCheckpoint,
    StaleCheckpoint,
    InvalidIncidentFrontier,
    PendingOperation,
    ReplayLimit,
    NumericalReplayLimit,
    ResetBudgetLimit,
    OperationLimit,
    OperationAlreadyUsed,
}

/// The caller must name the complete acknowledged original-owner cut. Recorded
/// time is provenance only; querying a plan never samples time or pauses work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileStreamResetBasis {
    pub scope: Scope,
    pub journal_revision: u64,
    pub control_sequence: u64,
    pub actor_revision: u64,
    pub authority_epoch: u64,
    pub recorded_at: Option<ElapsedTick>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStreamResetSelection {
    checkpoint: u64,
    first_incident_sequence: u64,
    binding: ReviewBinding,
    retained_targets: Vec<ResolvedTarget>,
    budget: FileStreamResetBudget,
}
impl FileStreamResetSelection {
    pub fn new(
        checkpoint: u64,
        first_incident_sequence: u64,
        binding: ReviewBinding,
        retained_targets: Vec<ResolvedTarget>,
        budget: impl Into<FileStreamResetBudget>,
    ) -> Result<Self, FileStreamResetError> {
        if checkpoint == 0
            || first_incident_sequence == 0
            || binding.round == 0
            || binding.reducer_generation == 0
            || binding.evidence_root == [0; 32]
        {
            return Err(FileStreamResetError::MalformedRequest);
        }
        let budget = budget.into();
        budget
            .validate()
            .map_err(|_| FileStreamResetError::Capacity)?;
        let retained_targets = TargetCeiling::new(&retained_targets)
            .map_err(|error| match error {
                Error::Limit | Error::Overflow => FileStreamResetError::Capacity,
                _ => FileStreamResetError::MalformedRequest,
            })?
            .targets();
        Ok(Self {
            checkpoint,
            first_incident_sequence,
            binding,
            retained_targets,
            budget,
        })
    }
    pub fn checkpoint(&self) -> u64 {
        self.checkpoint
    }
    pub fn first_incident_sequence(&self) -> u64 {
        self.first_incident_sequence
    }
    pub fn binding(&self) -> ReviewBinding {
        self.binding
    }
    pub fn retained_targets(&self) -> &[ResolvedTarget] {
        &self.retained_targets
    }
    pub fn budget(&self) -> FileStreamResetBudget {
        self.budget
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStreamResetRequest {
    operation: u64,
    expected: FileStreamResetBasis,
    selection: FileStreamResetSelection,
}
impl FileStreamResetRequest {
    pub fn new(
        operation: u64,
        expected: FileStreamResetBasis,
        selection: FileStreamResetSelection,
    ) -> Result<Self, FileStreamResetError> {
        if operation == 0 {
            return Err(FileStreamResetError::MalformedRequest);
        }
        Ok(Self {
            operation,
            expected,
            selection,
        })
    }
    pub fn operation(&self) -> u64 {
        self.operation
    }
    pub fn expected(&self) -> FileStreamResetBasis {
        self.expected
    }
    pub fn selection(&self) -> &FileStreamResetSelection {
        &self.selection
    }
    fn control(&self) -> FileResetRequest {
        FileResetRequest {
            operation: self.operation,
            expected_control_sequence: self.expected.control_sequence,
            expected_actor_revision: self.expected.actor_revision,
            expected_authority_epoch: self.expected.authority_epoch,
            binding: self.selection.binding,
            retained_targets: self.selection.retained_targets.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStreamResetPlan {
    basis: FileStreamResetBasis,
    operation: u64,
    selection: FileStreamResetSelection,
    block_reason: Option<FileStreamResetBlockReason>,
}
impl FileStreamResetPlan {
    pub fn basis(&self) -> FileStreamResetBasis {
        self.basis
    }
    pub fn operation(&self) -> u64 {
        self.operation
    }
    pub fn selection(&self) -> &FileStreamResetSelection {
        &self.selection
    }
    pub fn block_reason(&self) -> Option<FileStreamResetBlockReason> {
        self.block_reason
    }
    pub fn can_reset(&self) -> bool {
        self.block_reason.is_none()
    }
    pub fn request(&self) -> Option<FileStreamResetRequest> {
        self.can_reset().then(|| FileStreamResetRequest {
            operation: self.operation,
            expected: self.basis,
            selection: self.selection.clone(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStreamResetOutcome {
    Pending,
    PreparingIntent,
    IntentReady,
    Begun,
    PreparingCompletion,
    CompletionReady,
    Completed,
    Failed,
}

/// Projection of the ORIGINAL acknowledged outcome. No numerical tensor,
/// original owner or restored publication key is exported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStreamResetCompletion {
    control: ResetReceipt,
    actor_revision: u64,
    position: u64,
}
impl FileStreamResetCompletion {
    pub fn control(&self) -> &ResetReceipt {
        &self.control
    }
    pub fn actor_revision(&self) -> u64 {
        self.actor_revision
    }
    pub fn position(&self) -> u64 {
        self.position
    }
}

/// Pending/Ready are progress only. Completed includes either the original
/// restore receipt OR an acknowledged native refusal. Failed acknowledges no
/// completion. Only Completed carries a post-write basis. Verified history is
/// separate from the conservative grant reservation, which is never refunded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStreamResetReceipt {
    request: FileStreamResetRequest,
    outcome: FileStreamResetOutcome,
    replayed_events: usize,
    after: Option<FileStreamResetBasis>,
    completion: Option<Result<FileStreamResetCompletion, Error>>,
    failure: Option<FileStreamResetError>,
}
impl FileStreamResetReceipt {
    pub fn request(&self) -> &FileStreamResetRequest {
        &self.request
    }
    pub fn outcome(&self) -> FileStreamResetOutcome {
        self.outcome
    }
    /// Successfully verified original records across the selected backend's
    /// preparation stages (one for native, two for learned).
    /// Interrupted work may have entered another reducer before returning.
    pub fn replayed_events(&self) -> usize {
        self.replayed_events
    }
    pub fn after(&self) -> Option<FileStreamResetBasis> {
        self.after
    }
    pub fn completion(&self) -> Option<&Result<FileStreamResetCompletion, Error>> {
        self.completion.as_ref()
    }
    pub fn failure(&self) -> Option<FileStreamResetError> {
        self.failure
    }
}
pub type FileStreamResetPlanObservation = Knowledge<FileStreamResetPlan, FileStreamResetBasis>;
pub type FileStreamResetPlanResult = Result<FileStreamResetPlanObservation, FileStreamResetError>;
pub type FileStreamResetObservation = Knowledge<FileStreamResetReceipt, FileStreamResetBasis>;
pub type FileStreamResetResult = Result<FileStreamResetObservation, FileStreamResetError>;

struct Grant {
    queries: Cell<usize>,
    operations: Cell<usize>,
    max_replay_events: usize,
    remaining_numerical_replay_events: Cell<usize>,
    max_reset_budget: FileStreamResetBudget,
    records: RefCell<BTreeMap<u64, FileStreamResetReceipt>>,
}

/// Original nonclone custody. Weak port copies, reconnects and task storage
/// cannot keep it alive, refill it or replace the gateway's selected grant.
/// Dropping custody stops future quanta, including after durable Begin; the
/// original unresolved intent remains pending for explicit original recovery.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorStreamResetGrant;
/// fn duplicate(grant: FileSupervisorStreamResetGrant) { grant.clone(); }
/// ```
#[must_use = "retain custody for this independently granted stream reset opportunity"]
pub struct FileSupervisorStreamResetGrant {
    grant: Rc<Grant>,
}
impl FileSupervisorStreamResetGrant {
    pub fn remaining_queries(&self) -> usize {
        self.grant.queries.get()
    }
    pub fn remaining_operations(&self) -> usize {
        self.grant.operations.get()
    }
    pub fn max_replay_events(&self) -> usize {
        self.grant.max_replay_events
    }
    pub fn remaining_numerical_replay_events(&self) -> usize {
        self.grant.remaining_numerical_replay_events.get()
    }
    pub fn max_reset_budget(&self) -> FileStreamResetBudget {
        self.grant.max_reset_budget
    }
    pub fn revoke(self) {
        drop(self);
    }
}
impl fmt::Debug for FileSupervisorStreamResetGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSupervisorStreamResetGrant")
            .field("remaining_queries", &self.remaining_queries())
            .field("remaining_operations", &self.remaining_operations())
            .field(
                "remaining_numerical_replay_events",
                &self.remaining_numerical_replay_events(),
            )
            .finish_non_exhaustive()
    }
}

/// Separately scoped supervisor ingress. Queueing cannot execute an audit,
/// obtain the owner, provide actor bytes, refresh a source or release publication.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorStreamResetPort;
/// fn escape(port: FileSupervisorStreamResetPort) { port.host_mut(); }
/// ```
#[derive(Clone)]
pub struct FileSupervisorStreamResetPort {
    owner: Weak<OwnerRef<FileOversight>>,
    grant: Weak<Grant>,
    scope: Scope,
    issuer: Weak<()>,
}
impl fmt::Debug for FileSupervisorStreamResetPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileSupervisorStreamResetPort { .. }")
    }
}
impl FileSupervisorStreamResetPort {
    pub(crate) fn capability_snapshot(&self) -> super::FileOperatorCapabilityObservation {
        super::capabilities::observe(
            &self.owner,
            &self.grant,
            self.scope,
            "supervisor_stream_reset",
            |grant| {
                Some((
                    self.issuer.clone(),
                    super::FileOperatorCapabilityBudget::new(&[
                        ("remaining_queries", grant.queries.get()),
                        ("remaining_operations", grant.operations.get()),
                        ("replay_event_limit", grant.max_replay_events),
                        (
                            "remaining_numerical_replay_events",
                            grant.remaining_numerical_replay_events.get(),
                        ),
                    ]),
                ))
            },
        )
    }
}

// This owner slot is selected once and holds only WEAK grant custody. Entered
// remains set while a task is borrowed by the driver, so unwinding cannot make
// a lost task look like an idle generation loop. No automatic cold retry exists.
pub(super) struct Selection {
    grant: Weak<Grant>,
    scope: Scope,
    issuer: Weak<()>,
    opportunity: bool,
    entered: Option<u64>,
    active: Option<Active>,
}
struct Active {
    receipt: FileStreamResetReceipt,
    position: u64,
    intent_replayed: usize,
    begun: bool,
    stage: Stage,
}
enum Stage {
    Queued,
    Intent(FileLearnedStreamResetIntentPreparation),
    IntentReady(FileLearnedStreamResetIntentPreparation),
    Begun,
    Completion(FileLearnedResetPreparation),
    CompletionReady(FileLearnedResetPreparation),
    NativeCompletion(FileDecoderStreamResetPreparation),
    NativeCompletionReady(FileDecoderStreamResetPreparation),
    Entered,
}
