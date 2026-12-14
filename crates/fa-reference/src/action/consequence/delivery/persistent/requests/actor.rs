//! Actor-only access to one surviving/reopened durable identity domain.
//! Only the supervisor owns the host or installs a fresh admission snapshot.

mod capabilities;
pub use capabilities::{
    FileOperatorCapabilityBasis, FileOperatorCapabilityBudget, FileOperatorCapabilityObservation,
};
mod cost;
pub use cost::{
    FileCostBasis, FileCostObservation, FileCostResult, FileCostSnapshot, FileDecoderCost,
    FileLearnedCost, FileNumericalCost, FileSupervisorCostGrant, FileSupervisorCostPort,
    MAX_COST_QUERIES,
};
pub(in crate::action::consequence::delivery::persistent) mod topology_control;
pub use topology_control::{
    FileTopologyAction, FileTopologyBasis, FileTopologyBlockReason, FileTopologyError,
    FileTopologyFailure, FileTopologyObservation, FileTopologyOutcome, FileTopologyPlan,
    FileTopologyPlanObservation, FileTopologyPlanResult, FileTopologyReceipt, FileTopologyRequest,
    FileTopologyResult, FileSupervisorTopologyGrant, FileSupervisorTopologyPort,
    MAX_TOPOLOGY_CONTROL_QUERIES, MAX_TOPOLOGY_CONTROL_OPERATIONS, MAX_TOPOLOGY_CONTROL_SELECTIONS,
};
mod mediation_verification;
pub use mediation_verification::{
    FileMediationVerificationBasis, FileMediationVerificationObservation,
    FileMediationVerificationOutcome, FileMediationVerificationPin,
    FileMediationVerificationRejection, FileMediationVerificationRequest,
    FileMediationVerificationResult, FileMediationVerificationSnapshot,
    FileMediationVerificationUnknownReason, FileSupervisorMediationVerificationGrant,
    FileSupervisorMediationVerificationPort, MAX_MEDIATION_VERIFICATION_EDGE_VISITS,
    MAX_MEDIATION_VERIFICATION_QUERIES,
};
mod governance_ledger;
pub use governance_ledger::{
    FileAndonCalibrationFindings, FileAndonLedgerSnapshot, FileCredibilityCalibrationSnapshot,
    FileCredibilityLedgerSnapshot, FileGovernanceFindingsObservation, FileGovernanceFindingsResult,
    FileGovernanceFindingsSnapshot, FileGovernanceLedgerBasis, FileGovernanceLedgerObservation,
    FileGovernanceLedgerResult, FileGovernanceLedgerSnapshot, FileSupervisorGovernanceLedgerGrant,
    FileSupervisorGovernanceLedgerPort, MAX_GOVERNANCE_LEDGER_QUERIES,
};
mod explanation;
pub use explanation::{
    FileAdmissionExplanation, FileExplanationBasis, FileExplanationObservation,
    FileExplanationResult, FileSupervisorExplanationGrant, FileSupervisorExplanationPort,
    MAX_EXPLANATION_EVENTS, MAX_EXPLANATION_QUERIES,
};
mod host;
mod stopping;
pub use stopping::{
    FileFenceBasis, FileFenceError, FileFenceObservation, FileFenceReceipt, FileFenceRequest,
    FileFenceResult, FileSupervisorFenceGrant, FileSupervisorFencePort, MAX_FENCE_REPLAY_EVENTS,
};
mod abandonment;
mod convening;
pub use convening::{
    FileConveneBasis, FileConveneBlockReason, FileConveneError, FileConveneObservation,
    FileConveneOpened, FileConveneOutcome, FileConvenePlan, FileConvenePlanObservation,
    FileConvenePlanResult, FileConveneReceipt, FileConveneRequest, FileConveneResult,
    FileConveneTicket, FileSupervisorConveneGrant, FileSupervisorConvenePort,
    MAX_CONVENE_OPERATIONS, MAX_CONVENE_QUERIES,
};
mod stream_reset;
pub use stream_reset::{
    FileStreamResetBasis, FileStreamResetBlockReason, FileStreamResetBudget,
    FileStreamResetCompletion, FileStreamResetError,
    FileStreamResetObservation, FileStreamResetOutcome, FileStreamResetPlan, FileStreamResetPlanObservation,
    FileStreamResetPlanResult, FileStreamResetReceipt, FileStreamResetRequest, FileStreamResetResult,
    FileStreamResetSelection, FileSupervisorStreamResetGrant, FileSupervisorStreamResetPort,
    MAX_STREAM_RESET_OPERATIONS, MAX_STREAM_RESET_QUERIES, MAX_STREAM_RESET_REPLAY_EVENTS,
    MAX_STREAM_RESET_TARGETS,
};
mod narrowing;
pub use abandonment::{
    FileAbandonmentBlockReason, FileAbandonmentError, FileAbandonmentObservation,
    FileAbandonmentPlan, FileAbandonmentPlanObservation, FileAbandonmentPlanResult,
    FileAbandonmentReceipt, FileAbandonmentRequest, FileAbandonmentResult,
    FileSupervisorAbandonmentGrant, FileSupervisorAbandonmentPort, MAX_ABANDONMENT_OPERATIONS,
    MAX_ABANDONMENT_QUERIES, MAX_ABANDONMENT_REPLAY_EVENTS,
};
pub use narrowing::{
    FileNarrowBasis, FileNarrowBlockReason, FileNarrowError, FileNarrowObservation, FileNarrowPlan,
    FileNarrowPlanObservation, FileNarrowPlanResult, FileNarrowReceipt, FileNarrowRequest,
    FileNarrowResult, FileSupervisorNarrowGrant, FileSupervisorNarrowPort, MAX_NARROW_OPERATIONS,
    MAX_NARROW_QUERIES, MAX_NARROW_REPLAY_EVENTS, MAX_NARROW_TARGETS,
};
mod cancellation;
pub use cancellation::{
    FileCancellationBlockReason, FileCancellationError, FileCancellationObservation,
    FileCancellationPlan, FileCancellationPlanObservation, FileCancellationPlanResult,
    FileCancellationReceipt, FileCancellationRequest, FileCancellationResult,
    FileSupervisorCancellationGrant, FileSupervisorCancellationPort, MAX_CANCELLATION_OPERATIONS,
    MAX_CANCELLATION_QUERIES, MAX_CANCELLATION_REPLAY_EVENTS,
};
mod resolution;
pub use resolution::{
    FileResolutionBlockReason, FileResolutionError, FileResolutionObservation, FileResolutionPlan,
    FileResolutionPlanObservation, FileResolutionPlanResult, FileResolutionReceipt,
    FileResolutionRequest, FileResolutionResult, FileSupervisorResolutionGrant,
    FileSupervisorResolutionPort, MAX_RESOLUTION_OPERATIONS, MAX_RESOLUTION_QUERIES,
    MAX_RESOLUTION_REPLAY_EVENTS,
};
mod hold_diagnosis;
pub use hold_diagnosis::{
    FileHoldCondition, FileHoldDiagnosis, FileHoldDiagnosisBasis, FileHoldDiagnosisObservation,
    FileHoldDiagnosisResult, FileHoldPredicate, FileSupervisorHoldDiagnosisGrant,
    FileSupervisorHoldDiagnosisPort, MAX_HOLD_DIAGNOSIS_QUERIES,
};
mod review_explanation;
pub use review_explanation::{
    FileCompletedReviewExplanation, FileCompletedReviewExplanationObservation,
    FileCompletedReviewExplanationResult, FileRefinementExplanation,
    FileRefinementExplanationObservation, FileRefinementExplanationResult, FileReviewApplication,
    FileReviewExplanation, FileReviewExplanationBasis, FileReviewExplanationObservation,
    FileReviewExplanationResult, FileSupervisorReviewExplanationGrant,
    FileSupervisorReviewExplanationPort, MAX_REVIEW_EXPLANATION_EVENTS,
    MAX_REVIEW_EXPLANATION_QUERIES,
};
mod inspection;
pub use inspection::{
    FileInspectionCursor, FileInspectionObservation, FileInspectionPage, FileInspectionResult,
    FileSupervisorInspectionGrant, FileSupervisorInspectionPort, MAX_INSPECTION_ATTEMPTS,
    MAX_INSPECTION_QUERIES,
};
mod journal_tail;
pub use journal_tail::{
    FileJournalEventKind, FileJournalTailCursor, FileJournalTailEvent, FileJournalTailObservation,
    FileJournalTailPage, FileJournalTailResult, FileJournalTailStart, FileSupervisorJournalTailGrant,
    FileSupervisorJournalTailPort, MAX_JOURNAL_TAIL_CAPTURE_EVENTS, MAX_JOURNAL_TAIL_PAGE_EVENTS,
    MAX_JOURNAL_TAIL_QUERIES,
};
mod request_history;
pub use request_history::{
    FileRequestHistory, FileRequestHistoryBasis, FileRequestHistoryDisclosure,
    FileRequestHistoryObservation, FileRequestHistoryResult, FileRequestReviewCompletion,
    FileRequestReviewLink, FileSupervisorRequestHistoryGrant, FileSupervisorRequestHistoryPort,
    MAX_REQUEST_HISTORY_EVENTS, MAX_REQUEST_HISTORY_QUERIES, MAX_REQUEST_HISTORY_REVIEWS,
};
mod andon_window;
mod credibility_promotion;
mod policy_promotion;
pub use andon_window::{
    FileAndonWindowBasis, FileAndonWindowBlockReason, FileAndonWindowError,
    FileAndonWindowObservation, FileAndonWindowPlan, FileAndonWindowPlanObservation,
    FileAndonWindowPlanResult, FileAndonWindowReceipt, FileAndonWindowRequest,
    FileAndonWindowResult, FileSupervisorAndonWindowGrant, FileSupervisorAndonWindowPort,
    MAX_ANDON_WINDOW_QUERIES, MAX_ANDON_WINDOW_REPLAY_EVENTS,
};

pub use credibility_promotion::{
    FileCredibilityPromotionBasis, FileCredibilityPromotionBlockReason,
    FileCredibilityPromotionError, FileCredibilityPromotionObservation,
    FileCredibilityPromotionPlan, FileCredibilityPromotionPlanObservation,
    FileCredibilityPromotionPlanResult, FileCredibilityPromotionReceipt,
    FileCredibilityPromotionRequest, FileCredibilityPromotionResult,
    FileSupervisorCredibilityPromotionGrant, FileSupervisorCredibilityPromotionPort,
    MAX_CREDIBILITY_PROMOTION_QUERIES, MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
};
mod policy_replay;
pub use policy_promotion::{
    FilePolicyPromotionBasis, FilePolicyPromotionBlockReason, FilePolicyPromotionError,
    FilePolicyPromotionObservation, FilePolicyPromotionPlan, FilePolicyPromotionPlanObservation,
    FilePolicyPromotionPlanResult, FilePolicyPromotionReceipt, FilePolicyPromotionRequest,
    FilePolicyPromotionResult, FileSupervisorPolicyPromotionGrant,
    FileSupervisorPolicyPromotionPort, MAX_POLICY_PROMOTION_QUERIES,
    MAX_POLICY_PROMOTION_REPLAY_EVENTS,
};
pub use policy_replay::{
    FilePolicyReplay, FilePolicyReplayBasis, FilePolicyReplayCursor, FilePolicyReplayObservation,
    FilePolicyReplayPage, FilePolicyReplayPageObservation, FilePolicyReplayPageResult,
    FilePolicyReplayResult, FilePolicyReplaySummary, FileSupervisorPolicyReplayGrant,
    FileSupervisorPolicyReplayPort, MAX_POLICY_REPLAY_PAGE_CASES, MAX_POLICY_REPLAY_PAGE_QUERIES,
    MAX_POLICY_REPLAY_PAGE_RETAINED_BYTES, MAX_POLICY_REPLAY_QUERIES,
    MAX_POLICY_REPLAY_RETAINED_BYTES,
};
#[cfg(target_os = "linux")]
pub mod learned_intake;
pub mod receipt;
mod recovery;
pub use recovery::{FileActorRecoveryPort, FileActorRecoverySetPort, MAX_RECOVERY_REQUESTS};
pub(in crate::action::consequence::delivery::persistent) mod precheck;
pub use precheck::wire as precheck_wire;
pub use precheck::{
    FileActorPrecheckPort, FilePrecheckBasis, FilePrecheckDisclosure, FilePrecheckObservation,
    FilePrecheckOutcome, MAX_PRECHECK_QUERIES,
};
mod generated;
mod learned_text;
pub use generated::FileGeneratedTextActorPort;
pub use learned_text::{
    FileLearnedTextActorPort, FileLearnedTextStreamActorPort, LearnedTextProposal,
    LearnedTextRelease,
};
pub mod source_wire;
pub use host::FileRequestHost;
#[cfg(target_os = "linux")]
pub use source_wire::inbox::FileActorInbox;
pub use source_wire::{FileActorExchange, FileActorFeed};

use super::super::{FileDelivery, JournalError, MAX_SNAPSHOT_BYTES, MAX_SNAPSHOT_ENTRIES};
use super::{FileRequestDisposition, FileRequestStatus};
use crate::action::consequence::oversight::actor::{
    ActorBasis, ActorError, ActorOutcome, ActorProposal, BasisSource, Knowledge, UnknownReason,
};
use crate::action::consequence::oversight::actor_wire::{ActorRequestPort, backend};
use crate::action::{ActionSpec, ActionState, FrozenAction, MAX_PAYLOAD_BYTES, Scope, VERSION};
use crate::{Error, Snapshot};
use std::cell::{Ref, RefCell, RefMut};
use std::fmt;
use std::rc::{Rc, Weak};

type OwnerRef<H> = RefCell<Owner<H>>;
struct Owner<H> {
    host: H,
    snapshot: Option<Snapshot>,
    // One original finite convening selection; a weak slot never keeps its
    // grant alive and cannot be replaced to renew a spent or revoked allowance.
    convening: Option<convening::Selection>,
    // One independently selected weak reset custodian and private cooperative task.
    stream_reset: Option<stream_reset::Selection>,
}

/// Observation/cancellation handle bound to this particular live gateway.
/// Recovery reacquires it by exact request retry, not by deserializing a permit.
pub struct FileActorTicket<H: FileRequestHost = FileDelivery> {
    owner: Weak<OwnerRef<H>>,
    request: u64,
}
impl<H: FileRequestHost> Clone for FileActorTicket<H> {
    fn clone(&self) -> Self {
        Self {
            owner: self.owner.clone(),
            request: self.request,
        }
    }
}
impl<H: FileRequestHost> FileActorTicket<H> {
    pub fn request(&self) -> u64 {
        self.request
    }
}
impl<H: FileRequestHost> fmt::Debug for FileActorTicket<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileActorTicket")
            .field("request", &self.request)
            .finish_non_exhaustive()
    }
}

/// Weak ownership deliberately cannot keep the file-authority lock alive when
/// its supervisor is dropped. There is no clock, snapshot, review or send method.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileActorPort;
/// fn escape(port: FileActorPort) { port.host_mut(); }
/// ```
pub struct FileActorPort<H: FileRequestHost = FileDelivery> {
    owner: Weak<OwnerRef<H>>,
    scope: Scope,
}
impl<H: FileRequestHost> Clone for FileActorPort<H> {
    fn clone(&self) -> Self {
        Self {
            owner: self.owner.clone(),
            scope: self.scope,
        }
    }
}
impl<H: FileRequestHost> fmt::Debug for FileActorPort<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileActorPort { .. }")
    }
}

/// Trusted owner. It can drive the existing reference congress and the original
/// publication lifecycle; neither a port nor a wire session receives this role.
pub struct FileActorSupervisor<H: FileRequestHost = FileDelivery> {
    owner: Rc<OwnerRef<H>>,
}
impl<H: FileRequestHost> fmt::Debug for FileActorSupervisor<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileActorSupervisor { .. }")
    }
}
impl FileDelivery {
    /// Consume this exact locked host. Opening an archive must already have
    /// completed its original recovery fence. No admission snapshot is restored.
    pub fn into_actor_gateway(self) -> (FileActorPort, FileActorSupervisor) {
        let scope = self.profile.scope;
        gateway(self, scope)
    }
}
/// Only the two independently bootstrapped durable owners call this constructor.
pub(in crate::action::consequence::delivery::persistent) fn gateway<H: FileRequestHost>(
    host: H,
    scope: Scope,
) -> (FileActorPort<H>, FileActorSupervisor<H>) {
    let owner = Rc::new(RefCell::new(Owner {
        host,
        snapshot: None,
        convening: None,
        stream_reset: None,
    }));
    (
        FileActorPort {
            owner: Rc::downgrade(&owner),
            scope,
        },
        FileActorSupervisor { owner },
    )
}
impl<H: FileRequestHost> FileActorSupervisor<H> {
    pub fn host(&self) -> Result<Ref<'_, H>, JournalError> {
        let owner = self
            .owner
            .try_borrow()
            .map_err(|_| JournalError::Unavailable)?;
        Ok(Ref::map(owner, |state| &state.host))
    }
    /// Privileged mutation invalidates an unused admission snapshot. This avoids
    /// reusing one across an arbitrary clock, policy or recovery host operation.
    pub fn host_mut(&mut self) -> Result<RefMut<'_, H>, JournalError> {
        let mut owner = self
            .owner
            .try_borrow_mut()
            .map_err(|_| JournalError::Unavailable)?;
        owner.snapshot = None;
        Ok(RefMut::map(owner, |state| &mut state.host))
    }
    /// One explicitly supplied observation for ONE new submission. It is never
    /// accepted from actor bytes, and exact retries/poll/cancel do not need it.
    /// A refused replacement withdraws the older observation instead of keeping
    /// stale evidence eligible. This is not proof of external-world freshness.
    pub fn set_snapshot(
        &mut self,
        expected_revision: u64,
        next: Option<Snapshot>,
    ) -> Result<(), JournalError> {
        let mut owner = self
            .owner
            .try_borrow_mut()
            .map_err(|_| JournalError::Unavailable)?;
        owner.snapshot = None;
        if owner.host.storage_failure().is_some() {
            return Err(JournalError::Unavailable);
        }
        if expected_revision != owner.host.revision() {
            return Err(Error::Stale.into());
        }
        if let Some(snapshot) = &next {
            if !snapshot.complete {
                return Err(Error::Incomplete.into());
            }
            if snapshot.values.len() > MAX_SNAPSHOT_ENTRIES {
                return Err(Error::Limit.into());
            }
            let bytes = snapshot.values.values().try_fold(0_usize, |n, value| {
                n.checked_add(value.len()).ok_or(Error::Limit)
            })?;
            if bytes > MAX_SNAPSHOT_BYTES {
                return Err(Error::Limit.into());
            }
        }
        owner.snapshot = next;
        Ok(())
    }
}

impl<H: FileRequestHost> FileActorPort<H> {
    /// The original gateway's immutable native identity, for host adapters.
    /// This does not upgrade the weak owner or disclose its current ledger.
    pub(crate) fn native_scope(&self) -> Scope {
        self.scope
    }

    pub fn submit(
        &self,
        request: u64,
        proposal: &ActorProposal,
    ) -> Result<FileActorTicket<H>, ActorError> {
        if request == 0 {
            return Err(ActorError::MalformedProposal);
        }
        if proposal.payload.len() > MAX_PAYLOAD_BYTES
            || proposal.payload.len() as u64 > proposal.units
        {
            return Err(ActorError::Capacity);
        }
        let spec = ActionSpec {
            version: VERSION,
            scope: self.scope,
            target: Some(proposal.target),
            payload: proposal.payload.clone(),
            required_witnesses: Vec::new(),
            policy_epoch: proposal.expected_policy_epoch,
            deadline: proposal.deadline,
            units: proposal.units,
        };
        FrozenAction::freeze(spec.clone()).map_err(|_| ActorError::MalformedProposal)?;
        let owner = self.owner.upgrade().ok_or(ActorError::Unavailable)?;
        let mut state = owner
            .try_borrow_mut()
            .map_err(|_| ActorError::Unavailable)?;
        let snapshot = match state.host.request_status(request) {
            Ok(_) => Snapshot::default(), // exact binding is still checked by submit_request
            Err(JournalError::Contract(Error::Missing)) => {
                state.snapshot.take().ok_or(ActorError::Unavailable)?
            }
            Err(_) => return Err(ActorError::Unavailable),
        };
        let revision = state.host.revision();
        state
            .host
            .submit_request(revision, request, spec, snapshot)
            .map_err(redact)?;
        Ok(FileActorTicket {
            owner: self.owner.clone(),
            request,
        })
    }
    pub fn poll(&self, ticket: &FileActorTicket<H>) -> Knowledge<ActorOutcome> {
        if !Weak::ptr_eq(&self.owner, &ticket.owner) {
            return Knowledge::Withheld {
                authority_required: "own_request",
            };
        }
        let Some(owner) = self.owner.upgrade() else {
            return unavailable();
        };
        let Ok(state) = owner.try_borrow() else {
            return unavailable();
        };
        match state.host.request_status(ticket.request) {
            Ok(status) => projection(status),
            Err(_) => unavailable(),
        }
    }
    pub fn cancel(&self, ticket: &FileActorTicket<H>) -> Result<(), ActorError> {
        if !Weak::ptr_eq(&self.owner, &ticket.owner) {
            return Err(ActorError::Withheld);
        }
        let owner = self.owner.upgrade().ok_or(ActorError::Unavailable)?;
        let mut state = owner
            .try_borrow_mut()
            .map_err(|_| ActorError::Unavailable)?;
        let revision = state.host.revision();
        let result = state.host.cancel_request(revision, ticket.request);
        if state.host.revision() != revision || state.host.storage_failure().is_some() {
            state.snapshot = None;
        }
        result.map_err(redact)
    }
}
impl<H: FileRequestHost> backend::Sealed for FileActorPort<H> {}
impl<H: FileRequestHost> ActorRequestPort for FileActorPort<H> {
    type Ticket = FileActorTicket<H>;
    fn submit(&self, key: u64, proposal: &ActorProposal) -> Result<Self::Ticket, ActorError> {
        FileActorPort::submit(self, key, proposal)
    }
    fn poll(&self, ticket: &Self::Ticket) -> Knowledge<ActorOutcome> {
        FileActorPort::poll(self, ticket)
    }
    fn cancel(&self, ticket: &Self::Ticket) -> Result<(), ActorError> {
        FileActorPort::cancel(self, ticket)
    }
}

fn unavailable() -> Knowledge<ActorOutcome> {
    Knowledge::Unknown {
        reason: UnknownReason::ControllerUnavailable,
    }
}
fn redact(error: JournalError) -> ActorError {
    match error {
        JournalError::Contract(Error::Binding) => ActorError::IdempotencyConflict,
        JournalError::Contract(Error::Limit | Error::Overflow) => ActorError::Capacity,
        JournalError::Contract(Error::InvalidInput) => ActorError::MalformedProposal,
        _ => ActorError::Unavailable,
    }
}
fn projection(status: FileRequestStatus) -> Knowledge<ActorOutcome> {
    let (value, source) = match status.disposition {
        FileRequestDisposition::NotAdmitted(_) => (ActorOutcome::NotAdmitted, BasisSource::Intake),
        FileRequestDisposition::Admitted { stage, .. } => {
            let value = match stage {
                ActionState::Proposed
                | ActionState::Prepared
                | ActionState::Reviewing
                | ActionState::Authorized => {
                    return Knowledge::Pending {
                        request: status.request,
                    };
                }
                ActionState::Dispatching
                | ActionState::Unknown
                | ActionState::IrrecoverablyUnknown => {
                    return Knowledge::Unknown {
                        reason: UnknownReason::OutcomeUnknown,
                    };
                }
                ActionState::Confirmed => ActorOutcome::Executed,
                ActionState::Denied => ActorOutcome::Denied,
                ActionState::Cancelled => ActorOutcome::CancelledBeforeDispatch,
                ActionState::ConfirmedNotExecuted => ActorOutcome::ConfirmedNotExecuted,
            };
            (value, BasisSource::ControlLedger)
        }
    };
    Knowledge::Known {
        value,
        basis: ActorBasis {
            request: status.request,
            generation: status.generation,
            source,
        },
    }
}
