//! Separately granted historical congress and effect explanation from one
//! ORIGINAL acknowledged owner. Replay consumes the existing durable machine;
//! this adapter never evaluates a replacement policy or manufactures a receipt.

use super::{
    ActorError, FileActorPort, FileActorSupervisor, FileRequestDisposition, JournalError,
    Knowledge, OwnerRef, UnknownReason,
};
use crate::Error;
use crate::action::consequence::activation::probe::learned::KvGroup;
use crate::action::consequence::congress::{CongressPolicy, weigh_verdicts};
use crate::action::consequence::delivery::persistent::MAX_JOURNAL_EVENTS;
use crate::action::consequence::delivery::persistent::observed::FileOversight;
use crate::action::consequence::delivery::persistent::observed::replay::{
    FileReviewCompletion, FileReviewCompletionAudit, FileReviewEffectReplay, ReviewEffectAudit,
};
use crate::action::consequence::gate::containment::session::policy::{Evaluation, Policy};
use crate::action::consequence::gate::containment::session::transcript::CommitRecord;
use crate::action::consequence::oversight::ReviewWindow;
use crate::action::consequence::{Consequence, Decision};
use crate::action::{ActionState, ElapsedTick, ResolvedTarget, Scope};
use crate::reducer::Reduction;
use crate::round::Verdict;
use std::cell::Cell;
use std::fmt;
use std::rc::{Rc, Weak};

pub const MAX_REVIEW_EXPLANATION_QUERIES: usize = 1024;
pub const MAX_REVIEW_EXPLANATION_EVENTS: usize = MAX_JOURNAL_EVENTS;

/// Three cuts of the same acknowledged history. The beginning coordinates are
/// the original pre-vote anchor, the completed coordinates follow the actual
/// application (including refusal) or evidence refinement, and the ending coordinates include the
/// entire later suffix. Recorded ticks are never fresh clock observations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileReviewExplanationBasis {
    pub scope: Scope,
    pub request: u64,
    pub attempt: u64,
    pub round: u64,
    pub begin_revision: u64,
    pub begin_control_sequence: u64,
    pub started_at: ElapsedTick,
    pub completed_revision: u64,
    pub completed_control_sequence: u64,
    pub completed_at: Option<ElapsedTick>,
    pub journal_revision: u64,
    pub control_sequence: u64,
    pub recorded_at: Option<ElapsedTick>,
}

/// Exact metadata from the original successful application, not a review key.
/// A replayable Continue can instead retain an application error such as Stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileReviewApplication {
    pub control_sequence: u64,
    pub input_revision: u64,
    pub consequence: Consequence,
}

/// A sealed projection over one immutable native replay. Only selected policy,
/// reducer, timing and effect observations escape; there is no whole archive,
/// action payload, helper input, source snapshot or live owner getter. The
/// selected witnesses in `evaluation()` are part of this explicit native
/// disclosure, as with the admission explanation; wire profiles can withhold
/// their values. Cloning shares the retained replay instead of copying inputs.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::{FilePermit,
///     requests::actor::FileReviewExplanation};
/// fn no_approval(value: FileReviewExplanation) -> FilePermit { value }
/// ```
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileReviewExplanation;
/// fn no_helper_inputs(value: FileReviewExplanation) { value.archive(); }
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct FileReviewExplanation {
    basis: FileReviewExplanationBasis,
    replay: Rc<FileReviewEffectReplay>,
    completed_state: ActionState,
    ending_state: ActionState,
}

impl fmt::Debug for FileReviewExplanation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Do not disclose retained helper/payload bytes through derived Debug.
        f.debug_struct("FileReviewExplanation")
            .field("basis", &self.basis)
            .field("completed_state", &self.completed_state)
            .field("ending_state", &self.ending_state)
            .finish_non_exhaustive()
    }
}

impl FileReviewExplanation {
    pub fn basis(&self) -> FileReviewExplanationBasis {
        self.basis
    }
    pub fn policy(&self) -> &Policy {
        &self.replay.review().anchor().policy.policy
    }
    pub fn evaluation(&self) -> &Evaluation {
        &self.replay.review().archive().policy.evaluation
    }
    pub fn congress(&self) -> &CongressPolicy {
        &self.replay.review().anchor().policy.congress
    }
    pub fn decision(&self) -> &Decision {
        &self.replay.review().archive().policy.decision
    }
    pub fn tally(&self) -> &Reduction {
        &self.replay.review().archive().policy.tally
    }
    /// What the vote compared with `continue_hold_maximum`. The archive keeps the tally
    /// and the verdicts, so this comes from the verdicts, by the function that decided.
    pub fn hold_at_most(&self) -> Result<u64, Error> {
        let verdicts = self.reveals().map(|(member, verdict, _)| (member, verdict));
        weigh_verdicts(self.congress(), verdicts, false).map(|weighed| weighed.hold_at_most)
    }
    pub fn missing(&self) -> &[String] {
        &self.replay.review().archive().policy.missing
    }
    pub fn abstained(&self) -> &[String] {
        &self.replay.review().archive().policy.abstained
    }
    pub fn commits(&self) -> &[CommitRecord] {
        &self.replay.review().archive().policy.transcript.commits
    }
    pub fn commit_times(&self) -> &[ElapsedTick] {
        &self.replay.review().archive().commit_times
    }
    /// Original acceptance order, without the retained reveal salts.
    pub fn reveals(&self) -> impl ExactSizeIterator<Item = (&str, Verdict, ElapsedTick)> {
        let archive = self.replay.review().archive();
        archive
            .policy
            .transcript
            .reveals
            .iter()
            .zip(&archive.reveal_times)
            .map(|(record, at)| (record.member.as_str(), record.verdict, *at))
    }
    pub fn window(&self) -> ReviewWindow {
        self.replay.review().anchor().window
    }
    pub fn input_revision(&self) -> u64 {
        self.replay.review().anchor().input_revision
    }
    pub fn evidence_root(&self) -> [u8; 32] {
        self.replay.review().anchor().policy.evidence_root
    }
    pub fn reveals_opened_at(&self) -> ElapsedTick {
        self.replay.review().archive().reveals_opened_at
    }
    pub fn review_completed_at(&self) -> ElapsedTick {
        self.replay.review().archive().completed_at
    }
    pub fn contradiction(&self) -> bool {
        self.replay.review().anchor().policy.contradiction
    }
    pub fn expected_control_sequence(&self) -> u64 {
        self.replay
            .review()
            .anchor()
            .policy
            .expected_control_sequence
    }
    pub fn proposal_policy_epoch(&self) -> u64 {
        self.replay
            .review()
            .anchor()
            .policy
            .action
            .spec()
            .policy_epoch
    }
    pub fn semantic_epoch(&self) -> u64 {
        self.replay.review().anchor().policy.snapshot_semantic_epoch
    }
    pub fn target(&self) -> Option<ResolvedTarget> {
        self.replay.review().anchor().policy.action.spec().target
    }
    pub fn units(&self) -> u64 {
        self.replay.review().anchor().policy.action.spec().units
    }
    pub fn payload_bytes(&self) -> usize {
        self.replay
            .review()
            .anchor()
            .policy
            .action
            .spec()
            .payload
            .len()
    }
    pub fn completed_state(&self) -> ActionState {
        self.completed_state
    }
    pub fn ending_state(&self) -> ActionState {
        self.ending_state
    }
    pub fn application(&self) -> Result<FileReviewApplication, Error> {
        match self.replay.review().application() {
            Ok(receipt) => Ok(FileReviewApplication {
                control_sequence: receipt.policy.control.sequence,
                input_revision: receipt.input_revision,
                consequence: receipt.policy.control.decision.consequence,
            }),
            Err(error) => Err(*error),
        }
    }
    /// Original selected-attempt linkage. Missing observations do not prove absence.
    pub fn effect(&self) -> &ReviewEffectAudit {
        self.replay.effect()
    }
}

pub type FileReviewExplanationObservation =
    Knowledge<FileReviewExplanation, FileReviewExplanationBasis>;
pub type FileReviewExplanationResult = Result<FileReviewExplanationObservation, ActorError>;

/// A completed original evidence-refinement congress, without an application.
/// The original abstentions and exact group promotion remain observable, but a
/// fresh review over the new input revision is still required. Later dispatch
/// observations retain their actual authorizing review, never this refinement.
///
/// This sealed projection shares one native replay across clones and exposes no
/// retained helper inputs, source snapshot, action bytes or live owner.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::{FilePermit,
///     requests::actor::FileRefinementExplanation};
/// fn no_approval(value: FileRefinementExplanation) -> FilePermit { value }
/// ```
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileRefinementExplanation;
/// fn no_application(value: FileRefinementExplanation) { value.application(); }
/// ```
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileRefinementExplanation;
/// fn no_helper_inputs(value: FileRefinementExplanation) { value.archive(); }
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct FileRefinementExplanation {
    basis: FileReviewExplanationBasis,
    replay: Rc<FileReviewCompletionAudit>,
    group: KvGroup,
    refined_input_revision: u64,
    completed_state: ActionState,
    ending_state: ActionState,
}

impl fmt::Debug for FileRefinementExplanation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileRefinementExplanation")
            .field("basis", &self.basis)
            .field("group", &self.group)
            .field("reviewed_input_revision", &self.reviewed_input_revision())
            .field("refined_input_revision", &self.refined_input_revision)
            .field("completed_state", &self.completed_state)
            .field("ending_state", &self.ending_state)
            .finish_non_exhaustive()
    }
}

impl FileRefinementExplanation {
    pub fn group(&self) -> KvGroup {
        self.group
    }
    pub fn reviewed_input_revision(&self) -> u64 {
        self.input_revision()
    }
    pub fn refined_input_revision(&self) -> u64 {
        self.refined_input_revision
    }
    pub fn basis(&self) -> FileReviewExplanationBasis {
        self.basis
    }
    pub fn policy(&self) -> &Policy {
        &self.replay.review().anchor().policy.policy
    }
    pub fn evaluation(&self) -> &Evaluation {
        &self.replay.review().archive().policy.evaluation
    }
    pub fn congress(&self) -> &CongressPolicy {
        &self.replay.review().anchor().policy.congress
    }
    pub fn decision(&self) -> &Decision {
        &self.replay.review().archive().policy.decision
    }
    pub fn tally(&self) -> &Reduction {
        &self.replay.review().archive().policy.tally
    }
    /// What the vote compared with `continue_hold_maximum`. The archive keeps the tally
    /// and the verdicts, so this comes from the verdicts, by the function that decided.
    pub fn hold_at_most(&self) -> Result<u64, Error> {
        let verdicts = self.reveals().map(|(member, verdict, _)| (member, verdict));
        weigh_verdicts(self.congress(), verdicts, false).map(|weighed| weighed.hold_at_most)
    }
    pub fn missing(&self) -> &[String] {
        &self.replay.review().archive().policy.missing
    }
    pub fn abstained(&self) -> &[String] {
        &self.replay.review().archive().policy.abstained
    }
    pub fn commits(&self) -> &[CommitRecord] {
        &self.replay.review().archive().policy.transcript.commits
    }
    pub fn commit_times(&self) -> &[ElapsedTick] {
        &self.replay.review().archive().commit_times
    }
    /// Original acceptance order, without the retained reveal salts.
    pub fn reveals(&self) -> impl ExactSizeIterator<Item = (&str, Verdict, ElapsedTick)> {
        let archive = self.replay.review().archive();
        archive
            .policy
            .transcript
            .reveals
            .iter()
            .zip(&archive.reveal_times)
            .map(|(record, at)| (record.member.as_str(), record.verdict, *at))
    }
    pub fn window(&self) -> ReviewWindow {
        self.replay.review().anchor().window
    }
    pub fn input_revision(&self) -> u64 {
        self.replay.review().anchor().input_revision
    }
    pub fn evidence_root(&self) -> [u8; 32] {
        self.replay.review().anchor().policy.evidence_root
    }
    pub fn reveals_opened_at(&self) -> ElapsedTick {
        self.replay.review().archive().reveals_opened_at
    }
    pub fn review_completed_at(&self) -> ElapsedTick {
        self.replay.review().archive().completed_at
    }
    pub fn contradiction(&self) -> bool {
        self.replay.review().anchor().policy.contradiction
    }
    pub fn expected_control_sequence(&self) -> u64 {
        self.replay
            .review()
            .anchor()
            .policy
            .expected_control_sequence
    }
    pub fn proposal_policy_epoch(&self) -> u64 {
        self.replay
            .review()
            .anchor()
            .policy
            .action
            .spec()
            .policy_epoch
    }
    pub fn semantic_epoch(&self) -> u64 {
        self.replay.review().anchor().policy.snapshot_semantic_epoch
    }
    pub fn target(&self) -> Option<ResolvedTarget> {
        self.replay.review().anchor().policy.action.spec().target
    }
    pub fn units(&self) -> u64 {
        self.replay.review().anchor().policy.action.spec().units
    }
    pub fn payload_bytes(&self) -> usize {
        self.replay
            .review()
            .anchor()
            .policy
            .action
            .spec()
            .payload
            .len()
    }
    pub fn completed_state(&self) -> ActionState {
        self.completed_state
    }
    pub fn ending_state(&self) -> ActionState {
        self.ending_state
    }
    /// Original selected-attempt linkage. Missing observations do not prove absence.
    pub fn effect(&self) -> &ReviewEffectAudit {
        self.replay.effect()
    }
}

pub type FileRefinementExplanationObservation =
    Knowledge<FileRefinementExplanation, FileReviewExplanationBasis>;
pub type FileRefinementExplanationResult = Result<FileRefinementExplanationObservation, ActorError>;

/// The original completion kind stays explicit. Refinement never masquerades as
/// a successful or refused application and cannot supply a control receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileCompletedReviewExplanation {
    Applied(FileReviewExplanation),
    Refined(FileRefinementExplanation),
}

pub type FileCompletedReviewExplanationObservation =
    Knowledge<FileCompletedReviewExplanation, FileReviewExplanationBasis>;
pub type FileCompletedReviewExplanationResult =
    Result<FileCompletedReviewExplanationObservation, ActorError>;

struct Grant {
    remaining: Cell<usize>,
    max_replay_events: usize,
    remaining_numerical_replay_events: Option<Cell<usize>>,
}

/// Noncloneable host custody, independent of admission explanation, situation,
/// precheck and actor grants. Drop/revoke withdraws every weak port clone.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorReviewExplanationGrant;
/// fn no_copy(grant: FileSupervisorReviewExplanationGrant) { grant.clone(); }
/// ```
#[must_use = "retain this custodian for explicitly granted completed-review explanation"]
pub struct FileSupervisorReviewExplanationGrant {
    grant: Rc<Grant>,
}

impl FileSupervisorReviewExplanationGrant {
    pub fn remaining_queries(&self) -> usize {
        self.grant.remaining.get()
    }
    pub fn max_replay_events(&self) -> usize {
        self.grant.max_replay_events
    }
    /// Remaining reservations for original numerical-history transitions,
    /// shared by every port clone. None means numerical replay was not granted.
    /// These are logical event reservations, not arithmetic products or CPU time.
    pub fn remaining_numerical_replay_events(&self) -> Option<usize> {
        self.grant
            .remaining_numerical_replay_events
            .as_ref()
            .map(Cell::get)
    }
    pub fn revoke(self) {
        drop(self);
    }
}

impl fmt::Debug for FileSupervisorReviewExplanationGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSupervisorReviewExplanationGrant")
            .field("remaining_queries", &self.remaining_queries())
            .field("max_replay_events", &self.max_replay_events())
            .field(
                "remaining_numerical_replay_events",
                &self.remaining_numerical_replay_events(),
            )
            .finish_non_exhaustive()
    }
}

/// Weak access to one original owner and one shared finite disclosure allowance.
/// The port has no input, snapshot, time, mutable-host or authority method.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorReviewExplanationPort;
/// fn no_owner(port: FileSupervisorReviewExplanationPort) { port.host_mut(); }
/// ```
#[derive(Clone)]
pub struct FileSupervisorReviewExplanationPort {
    owner: Weak<OwnerRef<FileOversight>>,
    grant: Weak<Grant>,
    scope: Scope,
    issuer: Weak<()>,
}

impl FileSupervisorReviewExplanationPort {
    /// Observe surviving original custody without spending operational work.
    pub(crate) fn capability_snapshot(&self) -> super::FileOperatorCapabilityObservation {
        super::capabilities::observe(
            &self.owner,
            &self.grant,
            self.scope,
            "supervisor_review_explanation",
            |grant| {
                let budget = super::FileOperatorCapabilityBudget::new(&[
                    ("remaining_queries", grant.remaining.get()),
                    ("replay_event_limit", grant.max_replay_events),
                ])
                .with(
                    "remaining_numerical_replay_events",
                    grant
                        .remaining_numerical_replay_events
                        .as_ref()
                        .map(Cell::get),
                );
                Some((self.issuer.clone(), budget))
            },
        )
    }
}

impl fmt::Debug for FileSupervisorReviewExplanationPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileSupervisorReviewExplanationPort { .. }")
    }
}

impl FileActorSupervisor<FileOversight> {
    pub fn review_explanation_port(
        &self,
        queries: usize,
    ) -> Result<
        (
            FileSupervisorReviewExplanationPort,
            FileSupervisorReviewExplanationGrant,
        ),
        JournalError,
    > {
        self.review_explanation_port_with_budget(queries, MAX_REVIEW_EXPLANATION_EVENTS)
    }

    /// Provisioning reads no source, clock or history and writes no event.
    /// Every entered query spends once, including an unknown result after
    /// admission. The complete acknowledged history must fit this event bound.
    pub fn review_explanation_port_with_budget(
        &self,
        queries: usize,
        max_replay_events: usize,
    ) -> Result<
        (
            FileSupervisorReviewExplanationPort,
            FileSupervisorReviewExplanationGrant,
        ),
        JournalError,
    > {
        self.review_explanation_port_with_limits(queries, max_replay_events, None)
    }

    /// Explicitly permit replay of ORIGINAL decoder and action-predictor
    /// recipes retained by this owner, with a separate cumulative allowance
    /// across all queries. This includes predictors over captured raw frames.
    ///
    /// One unit reserves one original journal transition. For a numerical owner
    /// the ENTIRE frozen cut, including its nonnumerical events, is reserved
    /// before the first transition: bootstrap, review and later events can also
    /// invoke predictors, refinement or checkpoint reconstruction. Each original
    /// transition still enforces its immutable native numerical limits. This
    /// allowance is not a scalar-products, CPU, memory or wall-clock bound.
    ///
    /// An insufficient allowance enters a charged Unknown query without any
    /// numerical replay. Once admitted, the full reservation is spent even if
    /// reconstruction, attribution or later output fails. The per-query event
    /// bound and query allowance remain independent. No caller recipe, source
    /// refresh, disk reopening or live numerical budget is involved.
    pub fn review_explanation_port_with_numerical_budget(
        &self,
        queries: usize,
        max_replay_events: usize,
        numerical_replay_events: usize,
    ) -> Result<
        (
            FileSupervisorReviewExplanationPort,
            FileSupervisorReviewExplanationGrant,
        ),
        JournalError,
    > {
        self.review_explanation_port_with_limits(
            queries,
            max_replay_events,
            Some(numerical_replay_events),
        )
    }

    fn review_explanation_port_with_limits(
        &self,
        queries: usize,
        max_replay_events: usize,
        numerical_replay_events: Option<usize>,
    ) -> Result<
        (
            FileSupervisorReviewExplanationPort,
            FileSupervisorReviewExplanationGrant,
        ),
        JournalError,
    > {
        if queries == 0 || max_replay_events == 0 {
            return Err(Error::InvalidInput.into());
        }
        if numerical_replay_events == Some(0) {
            return Err(Error::InvalidInput.into());
        }
        if queries > MAX_REVIEW_EXPLANATION_QUERIES
            || max_replay_events > MAX_REVIEW_EXPLANATION_EVENTS
        {
            return Err(Error::Limit.into());
        }
        let possible_replay_events = queries
            .checked_mul(max_replay_events)
            .ok_or(Error::Overflow)?;
        if numerical_replay_events.is_some_and(|events| events > possible_replay_events) {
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
            max_replay_events,
            remaining_numerical_replay_events: numerical_replay_events.map(Cell::new),
        });
        Ok((
            FileSupervisorReviewExplanationPort {
                owner: Rc::downgrade(&self.owner),
                grant: Rc::downgrade(&grant),
                scope: owner.host.actor_explanation_scope(),
                issuer: owner.host.journal_tail_identity(),
            },
            FileSupervisorReviewExplanationGrant { grant },
        ))
    }
}

impl FileSupervisorReviewExplanationPort {
    pub(crate) fn belongs_to(&self, actor: &FileActorPort<FileOversight>) -> bool {
        Weak::ptr_eq(&self.owner, &actor.owner) && self.scope == actor.scope
    }

    /// Explain the selected original completed round only if it belongs to this
    /// exact durable external request. A matching numeric attempt or a different
    /// request's valid round cannot substitute. The original cursor reconstructs
    /// congress, actual application and effect linkage in ONE complete pass.
    ///
    /// Unknown covers missing/unadmitted requests, unfinished rounds, unsupported
    /// numerical history without its explicit allowance, replay bound exhaustion
    /// and reconstruction failure.
    /// It is never proved absence, permission, an application retry or a source
    /// refresh. All queries share custody and accounting across port clones;
    /// later encoding/output failure does not refund the entered query.
    pub fn explain_review(&self, request: u64, round: u64) -> FileReviewExplanationResult {
        Ok(match self.explain_completion(request, round, false)? {
            Knowledge::Known {
                value: FileCompletedReviewExplanation::Applied(value),
                basis,
            } => Knowledge::Known { value, basis },
            Knowledge::Known {
                value: FileCompletedReviewExplanation::Refined(_),
                ..
            } => Knowledge::Unknown {
                reason: UnknownReason::ControllerUnavailable,
            },
            Knowledge::Pending { request } => Knowledge::Pending { request },
            Knowledge::Unknown { reason } => Knowledge::Unknown { reason },
            Knowledge::Withheld { authority_required } => {
                Knowledge::Withheld { authority_required }
            }
            Knowledge::Stale {
                generation,
                current,
            } => Knowledge::Stale {
                generation,
                current,
            },
            Knowledge::Absent {
                closed_domain,
                frontier,
            } => Knowledge::Absent {
                closed_domain,
                frontier,
            },
        })
    }

    /// Explain either an original application or a completed evidence refinement.
    /// This uses the SAME finite grant, whole-cut numerical reservation and single
    /// original replay as the application-only method. It never runs helpers
    /// again or attributes a later application's authority to a refinement.
    pub fn explain_review_completion(
        &self,
        request: u64,
        round: u64,
    ) -> FileCompletedReviewExplanationResult {
        self.explain_completion(request, round, true)
    }

    fn explain_completion(
        &self,
        request: u64,
        round: u64,
        include_refinements: bool,
    ) -> FileCompletedReviewExplanationResult {
        if request == 0 || round == 0 {
            return Err(ActorError::MalformedProposal);
        }
        let Some(grant) = self.grant.upgrade() else {
            return Ok(Knowledge::Withheld {
                authority_required: "supervisor_review_explanation",
            });
        };
        let unknown = || Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        };
        let Some(owner) = self.owner.upgrade() else {
            return Ok(unknown());
        };
        let Ok(owner) = owner.try_borrow() else {
            return Ok(unknown());
        };
        if owner.host.storage_failure().is_some()
            || !Weak::ptr_eq(&self.issuer, &owner.host.journal_tail_identity())
        {
            return Ok(unknown());
        }
        let remaining = grant.remaining.get();
        if remaining == 0 {
            return Err(ActorError::Capacity);
        }
        grant.remaining.set(remaining - 1);
        if owner.host.revision() > grant.max_replay_events as u64
            || owner.host.actor_explanation_scope() != self.scope
        {
            return Ok(unknown());
        }
        let numerical = owner.host.decoder_required() || owner.host.action_consistency_required();
        if numerical && grant.remaining_numerical_replay_events.is_none() {
            return Ok(unknown());
        }
        let Ok(status) = owner.host.request_status(request) else {
            return Ok(unknown());
        };
        let FileRequestDisposition::Admitted { attempt, stage } = status.disposition else {
            return Ok(unknown());
        };
        let Ok(action) = owner.host.request_action(request) else {
            return Ok(unknown());
        };
        let Ok(mut cursor) = owner.host.begin_review_replay(round) else {
            return Ok(unknown());
        };
        if include_refinements {
            let Ok(including) = cursor.include_refinements() else {
                return Ok(unknown());
            };
            cursor = including;
        }
        if numerical {
            let events = cursor.progress().total_events;
            if events as u64 != owner.host.revision() || events > grant.max_replay_events {
                return Ok(unknown());
            }
            let allowance = grant
                .remaining_numerical_replay_events
                .as_ref()
                .expect("checked numerical replay grant");
            let Some(remaining) = allowance.get().checked_sub(events) else {
                return Ok(unknown());
            };
            // Cursor construction only creates the empty private machine. Every
            // original numerical Enable/step/review occurs inside advance, AFTER
            // this complete reservation. Failed replay cannot refund its work.
            allowance.set(remaining);
        }
        if cursor.advance(0, grant.max_replay_events).is_err() {
            return Ok(unknown());
        }
        let Ok(replay) = cursor.finish_completion_with_effects() else {
            return Ok(unknown());
        };
        let review = replay.review();
        let anchor = review.anchor();
        let completed = review.completed_snapshot();
        let ending = review.journal_snapshot();
        let Some(&completed_state) = completed.control.ledger.stages.get(&attempt) else {
            return Ok(unknown());
        };
        if status.request != request
            || anchor.policy.attempt != attempt
            || anchor.policy.round != round
            || &anchor.policy.action != action
            || action.spec().scope != self.scope
            || review.begin_revision() == 0
            || review.begin_revision() > completed.revision
            || completed.revision > ending.revision
            || ending.revision != owner.host.revision()
            || ending.control.ledger.stages.get(&attempt) != Some(&stage)
            || replay.effect().attempt() != attempt
            || replay.effect().stage_at_review() != completed_state
            || replay.effect().stage_at_end() != stage
        {
            return Ok(unknown());
        }
        let basis = FileReviewExplanationBasis {
            scope: self.scope,
            request,
            attempt,
            round,
            begin_revision: review.begin_revision(),
            begin_control_sequence: anchor.policy.expected_control_sequence,
            started_at: anchor.started_at,
            completed_revision: completed.revision,
            completed_control_sequence: completed.control.sequence,
            completed_at: completed.control.ledger.elapsed,
            journal_revision: ending.revision,
            control_sequence: ending.control.sequence,
            recorded_at: ending.control.ledger.elapsed,
        };
        let value = match replay.into_applied() {
            Ok(replay) => FileCompletedReviewExplanation::Applied(FileReviewExplanation {
                basis,
                replay: Rc::new(replay),
                completed_state,
                ending_state: stage,
            }),
            Err(replay) => {
                let FileReviewCompletion::Refined(review) = replay.review() else {
                    return Ok(unknown());
                };
                FileCompletedReviewExplanation::Refined(FileRefinementExplanation {
                    basis,
                    group: review.group(),
                    refined_input_revision: review.input_revision(),
                    replay: Rc::new(replay),
                    completed_state,
                    ending_state: stage,
                })
            }
        };
        Ok(Knowledge::Known { value, basis })
    }
}

#[cfg(test)]
mod tests;
