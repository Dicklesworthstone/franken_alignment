//! Original guarded recovery with an independently pinned OWNED K/V predictor.
//! No supplied capture map, imported fidelity bounds or second replay engine.
mod inspection;
mod stream_control;
use super::super::super::consistency::learned::FileLearnedConsistencyConfig;
use super::super::super::credibility::CredibilityEvent;
use super::super::super::decoder::learned::{
    FileLearnedConfig, FileLearnedRecovery, FileLearnedRecoveryProgress, FileLearnedRecoveryStatus,
    checkpoint::FileLearnedResetIntent,
};
use super::super::super::shutdown::recovery::{
    FileAdmissionStoppedHistory, FileStoppedHistory, FileStoppedRecovery,
};
use super::super::super::stream::FileStreamProposal;
use super::super::super::{Event, FileOversight, FileOversightProfile, JournalError, Machine};
use super::super::{
    FileOversightRoles, anchored::FileHistoryAnchor, learned::check_profile,
    learned_recovery::check_recovery_reserve,
};
use super::{EvaluationProtocol, FilePredictiveRoles, FileRecoveryRequirements};
use crate::Error;
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::StopRequest;
use crate::action::consequence::delivery::credential_broker::{
    CredentialChangeReceipt, CredentialRevocationRequest, CredentialRotationRequest,
};
use crate::action::consequence::delivery::persistent::RecoveryReserve;
use crate::action::consequence::delivery::persistent::observed::credential::FileCredentialStatus;
use crate::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
pub use inspection::FileOwnedPredictiveSnapshot;
use std::fmt;
use std::path::Path;

/// Independent recovery inputs. None in the original guard/evaluation inventory
/// requires absence. The learned prediction includes source mode, timing policy,
/// per-job/lifetime work and inventory limits, not just its raw probability table.
/// Keep these inputs outside the rollbackable journal being recovered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileOwnedPredictiveRequirements {
    pub oversight: FileRecoveryRequirements,
    pub prediction: FileLearnedConsistencyConfig,
    pub evaluation: Option<EvaluationProtocol>,
}

/// The SAME exclusive numerical recovery, with mandatory final guard checks.
/// Readiness includes exact guard, policy, credential and counter agreement.
/// Neither a partially reconstructed machine nor an unchecked role can escape.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::predictive::owned::FileOwnedPredictiveRecovery;
/// fn bypass(run: FileOwnedPredictiveRecovery) { run.into_inner().finish(); }
/// ```
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::predictive::owned::FileOwnedPredictiveRecovery;
/// fn premature(run: &FileOwnedPredictiveRecovery) { run.roles(); }
/// ```
#[must_use = "finish the original guarded recovery or drop it without changing storage"]
pub struct FileOwnedPredictiveRecovery {
    inner: FileLearnedRecovery,
    expected: FileOwnedPredictiveRequirements,
    failure: Option<Error>,
}
impl fmt::Debug for FileOwnedPredictiveRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileOwnedPredictiveRecovery")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Bind both independent configurations before the first original numerical
    /// replay. The complete guard inventory, effective policy, credential epoch
    /// and counter floors must agree before any cleanup, fence or role issuance.
    /// Raw-predictive recovery and supplied-capture hydration are not fallbacks.
    pub fn begin_open_predictive_guarded_with_owned_learned_consistency(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileOwnedPredictiveRequirements,
        generation: &FileLearnedConfig,
    ) -> Result<FileOwnedPredictiveRecovery, JournalError> {
        begin(directory.as_ref(), profile, expected, generation, None)
    }

    /// Additionally require the original exact externally retained history
    /// prefix, checked against the SAME locked image before replay. Counter
    /// floors alone cannot distinguish equal-counter forks or a stale anchor.
    pub fn begin_open_predictive_guarded_anchored_with_owned_learned_consistency(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileOwnedPredictiveRequirements,
        generation: &FileLearnedConfig,
        anchor: &FileHistoryAnchor,
    ) -> Result<FileOwnedPredictiveRecovery, JournalError> {
        begin(
            directory.as_ref(),
            profile,
            expected,
            generation,
            Some(anchor),
        )
    }

    /// Synchronous consumer of the SAME cooperative replay and single original
    /// fence. Returned roles are new custody, not restored approval, fresh source
    /// evidence or a refill of spent numerical/statistical allowances.
    pub fn open_predictive_guarded_with_owned_learned_consistency(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileOwnedPredictiveRequirements,
        generation: &FileLearnedConfig,
    ) -> Result<(Self, FilePredictiveRoles), JournalError> {
        let mut recovery = Self::begin_open_predictive_guarded_with_owned_learned_consistency(
            directory, profile, expected, generation,
        )?;
        while recovery.progress().status == FileLearnedRecoveryStatus::Replaying {
            recovery.advance(recovery.progress().replayed_events, 1)?;
        }
        recovery.finish()
    }
}

fn begin(
    directory: &Path,
    profile: FileOversightProfile,
    expected: &FileOwnedPredictiveRequirements,
    generation: &FileLearnedConfig,
    anchor: Option<&FileHistoryAnchor>,
) -> Result<FileOwnedPredictiveRecovery, JournalError> {
    check_configuration(expected, generation)?;
    let inner = FileOversight::begin_open_with_learned_generation(directory, profile, generation)?
        .bind_owned_prediction(&expected.prediction)?;
    let (profile, events, identity) = inner.guarded_history();
    if let Some(anchor) = anchor {
        anchor.check(profile, identity, events)?;
    }
    check_history(events, expected)?;
    Ok(FileOwnedPredictiveRecovery {
        inner,
        expected: expected.clone(),
        failure: None,
    })
}

fn check_configuration(
    expected: &FileOwnedPredictiveRequirements,
    generation: &FileLearnedConfig,
) -> Result<(), Error> {
    check_profile(&expected.oversight.guards)?;
    if !expected.prediction.uses_owned_generation()
        || generation.required_pre_output_forecast().is_some()
    {
        // An owned-code predictor is not the recipe's separately pinned raw
        // residual predictor. Never strip the latter to admit a second mode.
        return Err(Error::Binding);
    }
    Ok(())
}

fn check_history(
    events: &[Event],
    expected: &FileOwnedPredictiveRequirements,
) -> Result<(), Error> {
    // The original binder has already matched the sole learned configuration
    // and rejected all supplied captures. Reject additional raw/decoder/topology
    // bootstrap here, before executing any of the independently bound numerics.
    expected.oversight.guards.check_decoder_config(events)?;
    let mut protocols = events.iter().filter_map(|event| match event {
        Event::Credibility(CredibilityEvent::Enable(protocol)) => Some(protocol),
        _ => None,
    });
    if protocols.next() != expected.evaluation.as_ref() || protocols.next().is_some() {
        return Err(Error::Binding);
    }
    Ok(())
}

fn check_machine(
    profile: &FileOversightProfile,
    machine: &Machine,
    events: &[Event],
    expected: &FileOwnedPredictiveRequirements,
) -> Result<(), Error> {
    if machine.learned_consistency.as_deref() != Some(&expected.prediction)
        || !machine.broker.owned_learned_consistency_required()
    {
        return Err(Error::Binding);
    }
    // Original guard/policy/counter validator, in addition to the complete
    // learned representation check above. No raw evidence is manufactured.
    expected.oversight.check_predictive(
        profile,
        machine,
        events,
        expected.evaluation.as_ref(),
        Some(expected.prediction.consistency()),
    )
}

impl FileOwnedPredictiveRecovery {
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

    /// Inspect only the fully replayed, independently guarded credential state.
    /// This grants no owner, permit, observer or authority and publishes no fence.
    pub fn credential_status(&self) -> Result<Option<FileCredentialStatus>, JournalError> {
        self.check_ready()?;
        Ok(self.inner.verified_guarded_machine()?.credential_status())
    }

    /// Validate the original rotation, including exact retained-operation retry,
    /// before cleanup or the recovery fence. Some is the HISTORICAL receipt;
    /// current generation remains available separately through credential_status.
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

    /// Apply the same original revocation preflight without issuing live roles
    /// or changing canonical/staging bytes. Terminal exact retries remain reads.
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

    /// Complete this independently guarded numerical history with the original
    /// single-replacement Fence/Time/Sweep, then return only the selected actor
    /// outcome. Guard failures and bad selection precede clock and mutation.
    /// Ordinary capacity, exact canonical checks and unknown liability rules
    /// remain unchanged; no observer, reviewer or live owner escapes.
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

    /// Return only the original historical actor observation after all of this
    /// wrapper's independent guards pass. None selects a message; Some selects
    /// a finish's exact confirmed predecessor. The inner finalizer rechecks the
    /// locked canonical cut without cleanup, fencing, reconciliation or roles.
    /// No reserve is consumed; pending/unknown liabilities remain unresolved.
    pub fn finish_receipt(
        self,
        request: u64,
        finish_after: Option<u64>,
    ) -> Result<Knowledge<ActorOutcome>, JournalError> {
        self.check_ready()?;
        self.inner.finish_receipt(request, finish_after)
    }

    /// Select an original message only after the complete independent guard,
    /// policy, recipe and floor checks pass. Read-only; no fence or role issuance.
    pub fn learned_text_stream_message_request(
        &self,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner.learned_text_stream_message_request(request)
    }

    /// Select the exact retained finish and confirmed predecessor under the
    /// SAME full guard contract. A failed selection changes no stored bytes.
    pub fn learned_text_stream_finish_request(
        &self,
        after_request: u64,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner
            .learned_text_stream_finish_request(after_request, request)
    }

    /// Require the exact independently selected original terminal reserve before
    /// replay. This shares ordinary/raw guarded admission on the same locked
    /// history and neither adds a reserve nor changes K/V forecast lifetime work.
    /// Full owned-source, guard and policy/floor checks remain mandatory at finish.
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

    /// At most max_events original reductions. All numerical/outcome witnesses
    /// are checked by their original implementations. A failed final inventory
    /// check is sticky and never exposes Ready. An event is not a time bound.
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

    /// Recheck the original guards, commit exactly the original recovery fence,
    /// THEN provision the separate human/identity/governance/evaluation/forecast
    /// roles. Numerical history is not replayed a second time at this boundary.
    /// Unanswered forecasts stay lost coverage; unknown effects remain charged;
    /// resumed generation still requires original requalification and fresh time.
    pub fn finish(self) -> Result<(FileOversight, FilePredictiveRoles), JournalError> {
        self.check_ready()?;
        let (host, human) = self.inner.finish()?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles =
            FilePredictiveRoles::provision(&host, oversight, self.expected.evaluation.is_some());
        Ok((host, roles))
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

    /// Select the original stop predecessor after both independent learned
    /// recipes and the complete original ownership/guard/floor contract pass.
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

    /// Consume the verified owned-predictor replay directly into original
    /// stopped recovery. No ordinary fence, predictor role or live owner is
    /// returned, and no original numerical history is evaluated a second time.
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

    /// Retain the exact stopped history after the SAME owned-source, predictor,
    /// evaluator and floor checks. No observer, live owner, replacement forecast
    /// or extra numerical replay is introduced by private anchor capture.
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

    fn check_ready(&self) -> Result<(), JournalError> {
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

    /// Complete only the independently selected original pending reset, keeping
    /// the owned source mode, pre-output timing, numerical/lifetime ceilings and
    /// optional evaluator fixed. The full contract is checked around the SAME
    /// private reset, then its completion and fence are published atomically.
    /// No role escapes an unacknowledged write, and an exact completed retry
    /// cannot reset, audit or count an incident again. Pending forecast loss and
    /// spent learned work are retained by the original fence, never re-armed.
    pub fn finish_pending_reset(
        mut self,
        intent: &FileLearnedResetIntent,
    ) -> Result<(FileOversight, FilePredictiveRoles), JournalError> {
        self.check_ready()?;
        self.inner = self.inner.prepare_pending_reset(intent)?;
        self.finish()
    }

    /// Complete the exact original stream reset without dropping the owned
    /// predictor, independent guards, effective policy, reserve or recovery
    /// floors. The original stream protocol verifies the unchanged audience and
    /// selected incident frontier; its explicit fresh-audit recipe additionally
    /// refuses all historical sampling and unresolved prediction obligations.
    /// Completion and the ordinary recovery fence remain one canonical write.
    /// An exact completed retry returns its historical result without new work.
    pub fn finish_pending_stream_reset(
        mut self,
        intent: &FileLearnedResetIntent,
        first_incident_sequence: u64,
    ) -> Result<(FileOversight, FilePredictiveRoles), JournalError> {
        self.check_ready()?;
        self.inner = self
            .inner
            .prepare_pending_stream_reset(intent, first_incident_sequence)?;
        self.finish()
    }
}

#[cfg(test)]
mod tests;
