//! Keep original topology-observer custody across learned numerical recovery.
//! One locked history, original reset, and original recovery-fence transaction.
mod policy_promotion;
pub use policy_promotion::{
    FileMediatedPolicyPromotionHistory, FileMediatedPolicyPromotionRecovery,
};

use super::super::super::consistency::ConsistencyEvent;
use super::super::super::decoder::learned::{
    FileLearnedConfig, FileLearnedRecovery, FileLearnedRecoveryProgress, FileLearnedRecoveryStatus,
    checkpoint::FileLearnedResetIntent,
};
use super::super::super::shutdown::recovery::{
    FileAdmissionStoppedHistory, FileStoppedHistory, FileStoppedRecovery,
};
use super::super::super::stream::FileStreamProposal;
use super::super::{
    anchored::FileHistoryAnchor, learned::check_profile, learned_recovery::check_recovery_reserve,
};
use super::predictive::{FileMediatedStreamControlRecovery, FileMediatedStreamControlRequest};
use super::{
    AuthorityGraph, CredibilityEvent, EvaluationProtocol, Event, FileCredentialRegistration,
    FileGuardSet, FileMediatedRequirements, FileMediatedRoles, FileOversight, FileOversightProfile,
    FileOversightRoles, JournalError, Machine, MediationEvent, PreparedGuardedBootstrap,
};
use crate::Error;
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::credential_broker::{
    CredentialChangeReceipt, CredentialRevocationRequest, CredentialRotationRequest,
};
use crate::action::consequence::delivery::persistent::observed::credential::FileCredentialStatus;
use crate::action::consequence::delivery::{StopRequest, persistent::RecoveryReserve};
use crate::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use std::fmt;
use std::path::Path;

/// The original exclusive learned recovery with an independently frozen graph,
/// guard and optional marginal-evaluation contract. Ready exposes only progress;
/// topology, human and evaluator custody are released after acknowledgment.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::mediated::learned::FileMediatedLearnedRecovery;
/// fn bypass(recovery: FileMediatedLearnedRecovery) { recovery.into_inner().finish(); }
/// ```
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::mediated::learned::FileMediatedLearnedRecovery;
/// fn premature(recovery: &FileMediatedLearnedRecovery) { recovery.roles(); }
/// ```
#[must_use = "finish the original mediated recovery or drop it without changing storage"]
pub struct FileMediatedLearnedRecovery {
    // Shared sealed stream control preserves this wrapper while preparing the
    // native candidate. This custody remains private to the mediation module.
    pub(super) inner: FileLearnedRecovery,
    expected: FileMediatedRequirements,
    failure: Option<Error>,
}

impl fmt::Debug for FileMediatedLearnedRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileMediatedLearnedRecovery")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Validate every native guard, the exact learned recipe, optional evaluator
    /// and initially uncertified topology before creating storage. Publish them
    /// in one first canonical image before returning any owner or separate role.
    /// A recipe-owned policy source must match the independent guard declaration
    /// exactly and is installed once by the original learned Enable.
    ///
    /// Predictor-pinned recipes belong to their distinct custody profile and
    /// are refused here. No inference, fresh identity, cut or key is invented.
    pub fn create_mediated_guarded_with_learned_generation(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        topology: AuthorityGraph,
        evaluation: Option<EvaluationProtocol>,
        config: FileLearnedConfig,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        create(
            directory.as_ref(),
            profile,
            guards,
            registration,
            topology,
            evaluation,
            config,
            None,
        )
    }

    /// Reserve the original terminal recovery tail before any learned or guard
    /// work in the same first canonical image. All independent guards, topology
    /// and numerical configuration are admitted before creating storage; no
    /// intermediate unreserved owner or observer can escape.
    pub fn create_mediated_guarded_with_learned_generation_reserved(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        topology: AuthorityGraph,
        evaluation: Option<EvaluationProtocol>,
        config: FileLearnedConfig,
        reserve: RecoveryReserve,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        create(
            directory.as_ref(),
            profile,
            guards,
            registration,
            topology,
            evaluation,
            config,
            Some(reserve),
        )
    }

    /// Bind the exact original recipe, topology inventory and evaluator before
    /// numerical replay. Current availability, all guards, policy, credential
    /// epoch and independent floors must match before Ready or a recovery write.
    pub fn begin_open_mediated_guarded_with_learned_generation(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileMediatedRequirements,
        config: &FileLearnedConfig,
    ) -> Result<FileMediatedLearnedRecovery, JournalError> {
        begin(directory.as_ref(), profile, expected, config, None)
    }

    /// Additionally compare the independently retained exact original prefix
    /// against the SAME locked canonical image before any numerical replay.
    /// Counter floors alone do not distinguish equal-counter forks.
    pub fn begin_open_mediated_guarded_anchored_with_learned_generation(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileMediatedRequirements,
        config: &FileLearnedConfig,
        anchor: &FileHistoryAnchor,
    ) -> Result<FileMediatedLearnedRecovery, JournalError> {
        begin(directory.as_ref(), profile, expected, config, Some(anchor))
    }

    /// Synchronous consumer of the same cooperative recovery. The single native
    /// fence withdraws topology availability and old approvals, pauses numerical
    /// work and preserves unknown effects. A new observer is custody, not a cut.
    pub fn open_mediated_guarded_with_learned_generation(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileMediatedRequirements,
        config: &FileLearnedConfig,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        let mut recovery = Self::begin_open_mediated_guarded_with_learned_generation(
            directory, profile, expected, config,
        )?;
        while recovery.progress().status == FileLearnedRecoveryStatus::Replaying {
            recovery.advance(recovery.progress().replayed_events, 1)?;
        }
        recovery.finish()
    }
}

fn create(
    directory: &Path,
    profile: FileOversightProfile,
    guards: &FileGuardSet,
    registration: Option<FileCredentialRegistration<'_>>,
    topology: AuthorityGraph,
    evaluation: Option<EvaluationProtocol>,
    config: FileLearnedConfig,
    reserve: Option<RecoveryReserve>,
) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
    check_profile(guards)?;
    check_recipe(&config)?;
    let mut prepared_guards = guards.clone();
    if let Some(policy) = config.required_policy_source() {
        if guards.source != Some(policy) {
            return Err(Error::Binding.into());
        }
        prepared_guards.source = None;
    }
    let prepared = match reserve {
        Some(reserve) => PreparedGuardedBootstrap::prepare_reserved(
            profile,
            &prepared_guards,
            registration,
            reserve,
        )?,
        None => PreparedGuardedBootstrap::prepare(profile, &prepared_guards, registration)?,
    };
    let mut prepared = prepared.learned(config)?;
    if let Some(protocol) = &evaluation {
        prepared = prepared.evaluated(protocol.clone())?;
    }
    let prepared = prepared.mediated(topology.clone())?.checked_mediated(
        guards,
        evaluation.as_ref(),
        &topology,
    )?;
    let (host, oversight) = prepared.create(directory)?;
    let roles = FileMediatedRoles::provision(&host, oversight, false, evaluation.is_some());
    Ok((host, roles))
}

fn check_recipe(config: &FileLearnedConfig) -> Result<(), Error> {
    if config.required_pre_output_forecast().is_some()
        || config.required_owned_pre_output_forecast().is_some()
    {
        return Err(Error::Binding);
    }
    Ok(())
}

fn begin(
    directory: &Path,
    profile: FileOversightProfile,
    expected: &FileMediatedRequirements,
    config: &FileLearnedConfig,
    anchor: Option<&FileHistoryAnchor>,
) -> Result<FileMediatedLearnedRecovery, JournalError> {
    check_profile(&expected.oversight.guards)?;
    check_recipe(config)?;
    if expected.prediction.is_some() {
        return Err(Error::Binding.into());
    }
    let inner = FileOversight::begin_open_with_learned_generation(directory, profile, config)?;
    let (profile, events, identity) = inner.guarded_history();
    if let Some(anchor) = anchor {
        anchor.check(profile, identity, events)?;
    }
    expected.oversight.guards.check_mediated_replay_config(
        events,
        None,
        Some(&expected.topology.initial),
    )?;
    // This profile deliberately admits only the exact optional marginal
    // evaluator and no raw or learned predictor, including standalone enables.
    if events.iter().any(|event| {
        matches!(
            event,
            Event::Credibility(CredibilityEvent::EnableJoint(_, _))
                | Event::Credibility(CredibilityEvent::EnableHeldOutJoint(_))
                | Event::Consistency(ConsistencyEvent::EnableLearned(_))
        )
    }) {
        return Err(Error::Binding.into());
    }
    let mut protocols = events.iter().filter_map(|event| match event {
        Event::Credibility(CredibilityEvent::Enable(protocol)) => Some(protocol),
        _ => None,
    });
    if protocols.next() != expected.evaluation.as_ref() || protocols.next().is_some() {
        return Err(Error::Binding.into());
    }
    // Compare the final supplied graph before expensive execution, while full
    // original replay still verifies every intervening update and cut result.
    let current = events.iter().rev().find_map(|event| match event {
        Event::Mediation(MediationEvent::Update(update)) => update.next.as_ref(),
        Event::Mediation(MediationEvent::Enable(graph)) => Some(graph),
        _ => None,
    });
    if current != Some(&expected.topology.current) {
        return Err(Error::Binding.into());
    }
    Ok(FileMediatedLearnedRecovery {
        inner,
        expected: expected.clone(),
        failure: None,
    })
}

fn check_machine(
    profile: &FileOversightProfile,
    machine: &Machine,
    events: &[Event],
    expected: &FileMediatedRequirements,
) -> Result<(), Error> {
    expected.oversight.check_mediated(
        profile,
        machine,
        events,
        expected.evaluation.as_ref(),
        None,
        Some(&expected.topology.initial),
    )?;
    let actual = machine.mediation_snapshot(events.len() as u64)?;
    if actual.graph != expected.topology.current || actual.available != expected.topology.available
    {
        return Err(Error::Binding);
    }
    Ok(())
}

impl FileMediatedLearnedRecovery {
    // Sealed fleet composition: framing is inspected before event zero, while
    // extraction requires this wrapper's COMPLETE independent Ready checks.
    pub(in crate::action::consequence::delivery::persistent::observed) fn shutdown_history(
        &self,
    ) -> (&FileOversightProfile, &[Event], &Path, usize) {
        self.inner.shutdown_history()
    }

    pub(in crate::action::consequence::delivery::persistent::observed)
    fn into_shutdown_terminal(self)
        -> Result<crate::action::consequence::delivery::persistent::observed::shutdown::recovery::FileStopRecovery, JournalError>
{
        self.check_ready()?;
        self.inner.into_terminal()
    }

    /// Select one original external request for offline historical policy
    /// diagnosis before any replay. The same exclusive recovery lock, numerical
    /// recipe and independent guard requirements remain held; no new admission
    /// or fictional proposal is created for a request that was not admitted.
    pub fn require_request_proposal_investigation(
        mut self,
        request: u64,
        scope: crate::action::consequence::experiment::InterventionScope,
    ) -> Result<Self, JournalError> {
        self.inner = self
            .inner
            .require_request_proposal_investigation(request, scope)?;
        Ok(self)
    }

    /// Return only the selected historical policy experiment after the whole
    /// numerical history and every independent guard qualify. The original
    /// finalizer rechecks the canonical bytes and releases the lock without
    /// cleanup, clock, fence, effect or live owner.
    pub fn finish_proposal_investigation(self)
        -> Result<crate::action::consequence::delivery::persistent::observed::guarded::investigation::FileProposalInvestigation, JournalError>
{
        self.check_ready()?;
        self.inner.finish_proposal_investigation()
    }

    /// Compare the complete retained current-policy corpus after the original
    /// numerical history and EVERY independently selected requirement qualify.
    /// The inner finalizer rechecks the canonical bytes under the same lock.
    /// No live owner, campaign key, fence, cleanup or journal mutation escapes.
    pub fn finish_policy_replay(
        self,
        candidate: crate::action::consequence::gate::containment::session::policy::Policy,
        limits: crate::action::consequence::policy_campaign::ReplayLimits,
    ) -> Result<
        (
            crate::action::consequence::delivery::persistent::FileDeliverySnapshot,
            crate::action::consequence::policy_campaign::PolicyReplayReport,
        ),
        JournalError,
    > {
        self.check_ready()?;
        self.inner.finish_policy_replay(candidate, limits)
    }

    /// Complete only the selected Unknown -> IrrecoverablyUnknown disposition
    /// after this cursor's full original guard, numerical, policy, credential
    /// and floor checks. No recovery Fence, clock, live owner or role escapes.
    /// Exact retries retain the original receipt without another event; charges
    /// and blocked stream successors remain unchanged.
    pub fn finish_abandoned_with_anchor(
        self,
        request: crate::action::consequence::delivery::persistent::abandonment::FileAbandonRequest,
    ) -> Result<super::super::recovery::FileAbandonedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_abandoned_with_anchor(request)
    }

    /// Preserve independently selected source custody through only this exact
    /// native abandonment. The saved cut or its one matching event is checked
    /// before cleanup or mutation, retaining every original wrapper requirement.
    pub fn finish_abandoned_with_checkpoint(
        self,
        request: crate::action::consequence::delivery::persistent::abandonment::FileAbandonRequest,
        saved: &crate::action::consequence::delivery::persistent::observed::driver::topology::checkpoint::TopologyCheckpoint,
    ) -> Result<super::super::recovery::FileAbandonedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_abandoned_with_checkpoint(request, saved)
    }

    /// Restrict this original cursor to repairing source custody across either
    /// the exact retained cut or one complete Fence/Time/Sweep successor. Full
    /// independent replay remains mandatory; no live recovery owner can escape.
    /// The selected historical request need not have triggered the old sweep.
    pub fn require_receipt_checkpoint(
        mut self,
        saved: &super::super::super::driver::topology::checkpoint::TopologyCheckpoint,
        request: u64,
        finish_after: Option<u64>,
    ) -> Result<super::receipt::FileReceiptTopologyRecovery, JournalError> {
        let progress = self.progress();
        let reconciled = super::receipt::prepare(
            &self.inner,
            progress,
            &mut self.expected.topology,
            &mut self.expected.oversight.minimum,
            saved,
        )?;
        Ok(super::receipt::FileReceiptTopologyRecovery::mediated(
            self,
            saved,
            request,
            finish_after,
            reconciled,
        ))
    }

    // Only the restricted checkpoint wrapper can confirm an already replayed
    // settlement. The original full requirements are repeated before cleanup.
    pub(super) fn confirm_reconciled_receipt_with_history(self, request: u64,
        finish_after: Option<u64>,
        saved: &super::super::super::driver::topology::checkpoint::TopologyCheckpoint)
        -> Result<crate::action::consequence::delivery::persistent::observed::decoder::learned::FileReconciledLearnedReceipt, JournalError>
{
        self.check_ready()?;
        self.inner
            .confirm_reconciled_receipt_with_history(request, finish_after, saved)
    }

    /// Restrict the still-unreplayed original cursor to one exact credential
    /// maintenance operation after retained source-checkpoint admission.
    /// Only its Fence/Rotate/Revoke suffix may explain an unexported cut.
    /// No live roles, observer, generation control or alternate operation escape.
    pub fn require_credential_checkpoint(
        mut self,
        saved: &super::super::super::driver::topology::checkpoint::TopologyCheckpoint,
        request: super::credential::FileCredentialMaintenanceRequest,
    ) -> Result<super::credential::FileCredentialTopologyRecovery, JournalError> {
        let progress = self.progress();
        super::credential::prepare(
            &self.inner,
            progress,
            &mut self.expected.topology,
            &mut self.expected.oversight.minimum,
            saved,
            request,
        )?;
        Ok(super::credential::FileCredentialTopologyRecovery::mediated(
            self, saved, request,
        ))
    }

    /// Seal this original ordinary cursor to one exact stream capture, narrow
    /// or reset-intent operation and its independently retained source cut.
    /// All original guards, policy, topology, floors and terminal reserve remain
    /// required. No predictor, source work, numerical step or live role is added;
    /// only the selected event can explain a lost paired checkpoint export.
    pub fn require_stream_control_checkpoint(
        mut self,
        saved: &super::super::super::driver::topology::checkpoint::TopologyCheckpoint,
        request: FileMediatedStreamControlRequest,
    ) -> Result<FileMediatedStreamControlRecovery, JournalError> {
        let progress = self.progress();
        if progress.replayed_events != 0 || progress.status != FileLearnedRecoveryStatus::Replaying
        {
            return Err(Error::WrongState.into());
        }
        self.inner.check_plain_stream_control_recipe()?;
        FileMediatedStreamControlRecovery::prepare(
            &self.inner,
            progress,
            &mut self.expected.topology,
            &mut self.expected.oversight.minimum,
            saved,
            &request,
        )?;
        Ok(FileMediatedStreamControlRecovery::mediated(
            self, saved, request,
        ))
    }

    /// Seal this unreplayed cursor to the exact stream-reset command already
    /// retained with the source checkpoint. Only its completion and recovery
    /// Fence may explain an unexported successor; no source work is refreshed.
    pub fn require_stream_reset_checkpoint(
        mut self,
        saved: &super::super::super::driver::topology::checkpoint::TopologyCheckpoint,
        intent: &FileLearnedResetIntent,
        first_incident_sequence: u64,
    ) -> Result<super::stream_reset::FileStreamResetTopologyRecovery, JournalError> {
        let progress = self.progress();
        super::stream_reset::prepare(
            &self.inner,
            progress,
            &mut self.expected.topology,
            &mut self.expected.oversight.minimum,
            saved,
            intent,
            first_incident_sequence,
        )?;
        Ok(super::stream_reset::FileStreamResetTopologyRecovery::new(
            self,
            intent,
            first_incident_sequence,
        ))
    }

    /// Restrict this unreplayed cursor to confirming one ALREADY recorded Stop
    /// after the independently selected stream reset. The original source cut
    /// may precede its exact completion/Fence and matching Stop/Fence suffix.
    /// No new reset, first Stop, recovery Fence, clock or live owner can escape.
    /// Full original policy, guard, credential, topology and floor checks remain
    /// mandatory; missing Stop or unrelated source/numerical work refuses.
    pub fn require_stopped_stream_reset_checkpoint(
        mut self,
        saved: &super::super::super::driver::topology::checkpoint::TopologyCheckpoint,
        intent: &FileLearnedResetIntent,
        first_incident_sequence: u64,
        operation: u64,
    ) -> Result<super::stream_reset::FileStoppedStreamResetRecovery, JournalError> {
        let progress = self.progress();
        let selection = super::stream_reset::StoppedStreamResetSelection {
            intent,
            first_incident_sequence,
            operation,
        };
        super::stream_reset::prepare_stopped(
            &self.inner,
            progress,
            &mut self.expected.topology,
            &mut self.expected.oversight.minimum,
            saved,
            selection,
        )?;
        Ok(super::stream_reset::FileStoppedStreamResetRecovery::new(
            self, operation,
        ))
    }

    /// Inspect credential state only after the original numerical replay and
    /// every independent topology, predictor, guard and floor check succeeds.
    /// No cleanup, fence, source observation or live role is produced.
    pub fn credential_status(&self) -> Result<Option<FileCredentialStatus>, JournalError> {
        self.check_ready()?;
        Ok(self.inner.verified_guarded_machine()?.credential_status())
    }

    /// Check a rotation before the recovery Fence or staging cleanup. An exact
    /// retry returns its original receipt, independently of today's generation.
    pub fn check_credential_rotation(
        &self,
        request: CredentialRotationRequest,
    ) -> Result<Option<CredentialChangeReceipt>, JournalError> {
        self.check_ready()?;
        Ok(self
            .inner
            .verified_guarded_machine()?
            .check_credential_rotation(request)?)
    }

    /// Check the original revocation and retained-operation identity without
    /// mutating the journal or granting an observer or publication capability.
    pub fn check_credential_revocation(
        &self,
        request: CredentialRevocationRequest,
    ) -> Result<Option<CredentialChangeReceipt>, JournalError> {
        self.check_ready()?;
        Ok(self
            .inner
            .verified_guarded_machine()?
            .check_credential_revocation(request)?)
    }

    /// Restrict this still-unreplayed cursor to one native terminal operation.
    /// The retained source cut must match the independent topology requirement;
    /// only that operation's terminal suffix may follow it. Exact-cut initial
    /// stops are allowed, but stale-cut repair requires an existing matching
    /// Stop. Original floors and terminal reserve remain mandatory. The returned
    /// type cannot recover a live owner, observer or receipt-only consumer.
    pub fn require_terminal_checkpoint(
        mut self,
        saved: &super::super::super::driver::topology::checkpoint::TopologyCheckpoint,
        operation: u64,
    ) -> Result<super::terminal::FileTerminalTopologyRecovery, JournalError> {
        let progress = self.progress();
        super::terminal::prepare(
            &self.inner,
            progress,
            &mut self.expected.topology,
            &mut self.expected.oversight.minimum,
            saved,
            operation,
        )?;
        Ok(super::terminal::FileTerminalTopologyRecovery::mediated(
            self, operation,
        ))
    }

    /// Require the exact original terminal reserve on the same locked history
    /// before replay. Missing, changed or late requirements refuse without a
    /// cleanup, replacement or role. Recovery never installs or enlarges it.
    pub fn require_recovery_reserve(self, expected: RecoveryReserve) -> Result<Self, JournalError> {
        check_recovery_reserve(&self.inner, expected)?;
        Ok(self)
    }

    pub fn progress(&self) -> FileLearnedRecoveryProgress {
        let mut progress = self.inner.progress();
        if let Some(error) = self.failure {
            progress.status = FileLearnedRecoveryStatus::Failed(error);
        }
        progress
    }

    /// Apply a bounded number of original reducer events and all their numerical
    /// witnesses. A final topology/guard mismatch is sticky and never reports
    /// Ready. An event is a work unit, not a bound on wall time or filesystem I/O.
    pub fn advance(
        &mut self,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileLearnedRecoveryProgress, JournalError> {
        if let Some(error) = self.failure {
            return Err(error.into());
        }
        self.inner.advance(expected_events, max_events)?;
        if self.inner.progress().status == FileLearnedRecoveryStatus::Ready {
            let (profile, events, _) = self.inner.guarded_history();
            if let Err(error) = check_machine(
                profile,
                self.inner.verified_guarded_machine()?,
                events,
                &self.expected,
            ) {
                self.failure = Some(error);
                return Err(error.into());
            }
        }
        Ok(self.progress())
    }

    pub(super) fn check_ready(&self) -> Result<(), JournalError> {
        if let Some(error) = self.failure {
            return Err(error.into());
        }
        let (profile, events, _) = self.inner.guarded_history();
        check_machine(
            profile,
            self.inner.verified_guarded_machine()?,
            events,
            &self.expected,
        )?;
        Ok(())
    }

    /// Select the retained original message only after every independent guard,
    /// exact topology, availability, policy and floor requirement passes.
    /// No observer, fence or live owner is returned by this read-only operation.
    pub fn learned_text_stream_message_request(
        &self,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner.learned_text_stream_message_request(request)
    }

    /// Select the exact original finish and confirmed predecessor under this
    /// same mediated guard contract. Failed selection changes no stored bytes.
    pub fn learned_text_stream_finish_request(
        &self,
        after_request: u64,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner
            .learned_text_stream_finish_request(after_request, request)
    }

    /// Return only the original actor observation after complete mediated
    /// validation and the original canonical-cut check. No cleanup, clock,
    /// fence or role is needed; unknown liabilities remain unresolved.
    pub fn finish_receipt(
        self,
        request: u64,
        finish_after: Option<u64>,
    ) -> Result<Knowledge<ActorOutcome>, JournalError> {
        self.check_ready()?;
        self.inner.finish_receipt(request, finish_after)
    }

    /// Complete the same validated history through the original single-image
    /// Fence/Time/Sweep and expose only its selected actor observation. Failed
    /// guards and selection precede clock and mutation; no topology role escapes.
    pub fn finish_reconciled_receipt<F>(
        self,
        request: u64,
        finish_after: Option<u64>,
        clock: F,
    ) -> Result<Knowledge<ActorOutcome>, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        self.check_ready()?;
        self.inner
            .finish_reconciled_receipt(request, finish_after, clock)
    }

    /// Retain the same original acknowledged reconciliation cut without a live
    /// owner. Every independent wrapper guard is checked before the clock.
    pub fn finish_reconciled_receipt_with_history<F>(self, request: u64,
        finish_after: Option<u64>, clock: F)
        -> Result<crate::action::consequence::delivery::persistent::observed::decoder::learned::FileReconciledLearnedReceipt, JournalError>
    where F: FnOnce() -> ElapsedTick{
        self.check_ready()?;
        self.inner
            .finish_reconciled_receipt_with_history(request, finish_after, clock)
    }

    /// Admit the exact independently retained source checkpoint on the SAME
    /// fully guarded cursor before any reconciliation clock or mutation.
    pub fn finish_reconciled_receipt_with_checkpoint<F>(self, request: u64,
        finish_after: Option<u64>, saved: &crate::action::consequence::delivery::persistent::observed::driver::topology::checkpoint::TopologyCheckpoint,
        clock: F)
        -> Result<crate::action::consequence::delivery::persistent::observed::decoder::learned::FileReconciledLearnedReceipt, JournalError>
    where F: FnOnce() -> ElapsedTick{
        self.check_ready()?;
        self.inner
            .finish_reconciled_receipt_with_checkpoint(request, finish_after, saved, clock)
    }

    /// Transfer only a fixed Stop target after rechecking this wrapper's
    /// COMPLETE original recipe, guards, policy, credentials and history floors.
    /// The original private replay and exclusive lock survive; no weaker cursor,
    /// live owner or role is released before or after the nonce-bound exchange.
    #[cfg(target_os = "linux")]
    pub fn into_recovery_stop(self, operation: u64)
        -> Result<crate::action::consequence::delivery::persistent::observed::reviewer::peer::control::FileRecoveryStop, JournalError>
{
        self.check_ready()?;
        self.inner.into_recovery_stop(operation)
    }

    /// Select the original stop predecessor only after the same complete
    /// mediated graph, guard, effective-policy and independent-floor checks.
    pub fn stop_request(&self, operation: u64) -> Result<StopRequest, JournalError> {
        self.check_ready()?;
        self.inner.stop_request(operation)
    }

    /// Withdraw admission through the original Stop/Fence without acquiring
    /// settlement time. Complete independent requirements, the retained reserve
    /// and canonical custody still apply; no live role or drain receipt escapes.
    pub fn finish_admission_stop(
        self,
        request: StopRequest,
    ) -> Result<FileAdmissionStoppedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_admission_stop(request)
    }

    /// Drain only the matching acknowledged stop through the original terminal
    /// event. A failed clock preserves that stop and its charged liabilities.
    /// An already-drained retry does not acquire time or append another event.
    pub fn finish_stopped_drain<F>(
        self,
        request: StopRequest,
        clock: F,
    ) -> Result<FileStoppedHistory, JournalError>
    where
        F: FnOnce() -> Result<ElapsedTick, JournalError>,
    {
        self.check_ready()?;
        self.inner.finish_stopped_drain(request, clock)
    }

    /// Retain the same fully guarded combined terminal transaction while
    /// allowing the caller to refuse unavailable or late settlement time.
    /// Refusal returns neither a candidate receipt nor a history anchor.
    pub fn try_finish_stopped_with_anchor<F>(
        self,
        request: StopRequest,
        clock: F,
    ) -> Result<FileStoppedHistory, JournalError>
    where
        F: FnOnce() -> Result<ElapsedTick, JournalError>,
    {
        self.check_ready()?;
        self.inner.try_finish_stopped_with_anchor(request, clock)
    }

    /// Consume the original guarded numerical replay directly into its native
    /// Stop/Fence/StopProgress transaction. No ordinary recovery fence or live
    /// observer precedes stopping; executed and unknown charges stay retained.
    pub fn finish_stopped<F>(
        self,
        request: StopRequest,
        clock: F,
    ) -> Result<FileStoppedRecovery, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        self.check_ready()?;
        self.inner.finish_stopped(request, clock)
    }

    /// Capture the exact acknowledged stopped history through the same native
    /// transaction, with every mediated requirement and original lock retained.
    /// The private history anchor grants no role and adds no replay or fence.
    pub fn finish_stopped_with_anchor<F>(
        self,
        request: StopRequest,
        clock: F,
    ) -> Result<FileStoppedHistory, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        self.check_ready()?;
        self.inner.finish_stopped_with_anchor(request, clock)
    }

    /// Recheck all independent requirements, then acknowledge the one original
    /// fence before provisioning separate topology, human, identity, governance
    /// and optional evaluator custody. The original fence withdraws the old cut;
    /// renewed permitting needs a newer graph/inventory and native certification.
    pub fn finish(self) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        self.check_ready()?;
        let (host, human) = self.inner.finish()?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles = FileMediatedRoles::provision(
            &host,
            oversight,
            false,
            self.expected.evaluation.is_some(),
        );
        Ok((host, roles))
    }

    /// Complete only the exact independently retained pending original reset.
    /// Check topology and every guard before and after the SAME native reset;
    /// publish its completion and the original fence in one replacement. Exact
    /// completed retries add only a fence, never another audit or incident.
    pub fn finish_pending_reset(
        mut self,
        intent: &FileLearnedResetIntent,
    ) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        self.check_ready()?;
        self.inner = self.inner.prepare_pending_reset(intent)?;
        self.finish()
    }

    /// Complete the exact retained stream reset at its declared incident
    /// frontier before fencing. Topology and every independent guard are checked
    /// before and after the same native reset. Only the original atomic
    /// completion-plus-fence replacement provisions the paused owner and fresh
    /// mediated roles; exact completed retries do not repeat an audit or incident.
    pub fn finish_pending_stream_reset(
        mut self,
        intent: &FileLearnedResetIntent,
        first_incident_sequence: u64,
    ) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        self.check_ready()?;
        self.inner = self
            .inner
            .prepare_pending_stream_reset(intent, first_incident_sequence)?;
        self.finish()
    }
}
