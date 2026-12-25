//! Exact native numerical, evaluation, Andon and topology recovery together.
//! One original replay and finalizer; no summaries, replacement owner or grants.
use super::{
    ByteBpe, Error, EvaluationProtocol, FileAdmissionStoppedHistory, FileAndonRecoveryRequirements,
    FileDecoderConfig, FileGeneratedSourceRecovery, FileGeneratedSourceRecoveryProgress,
    FileGeneratedSourceRecoveryStatus, FileHistoryAnchor, FileOversight, FileOversightProfile,
    FileOversightRoles, GeneratedSourceProfile, GeneratedSourcePublication, JournalError,
    MAX_JOURNAL_EVENTS, Path, StopRequest, TextGenerationRequest, fmt,
};
use crate::action::consequence::delivery::persistent::RecoveryReserve;
use crate::action::consequence::delivery::persistent::observed::{
    BaseEvent, Event,
    consistency::ConsistencyEvent,
    guarded::mediated::{
        FileMediatedRoles, FileTopologyRequirement,
        generated::{
            FileGeneratedReceiptTopologyRecovery, check_campaigns, check_publication, receipt,
        },
    },
    stream::generated::checked::source::FileReconciledGeneratedReceipt,
};
use crate::action::consequence::delivery::persistent::{
    abandonment::FileAbandonRequest,
    observed::{
        driver::topology::checkpoint::TopologyCheckpoint, guarded::recovery::FileAbandonedHistory,
    },
};
use crate::action::consequence::{
    delivery::persistent::FileDeliverySnapshot,
    gate::containment::session::policy::Policy,
    policy_campaign::{PolicyReplayReport, ReplayLimits},
};

/// Sealed original generated-source reconstruction with independently selected
/// full Andon, optional joint credibility and exact topology requirements.
/// Missing contracts require absence; no observer or evaluator exists before
/// the complete history passes and the original Fence is acknowledged.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::generated::FileMediatedAndonGeneratedSourceRecovery;
/// fn bypass(run: FileMediatedAndonGeneratedSourceRecovery) { run.into_inner().finish(); }
/// ```
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::generated::FileMediatedAndonGeneratedSourceRecovery;
/// fn premature(run: &FileMediatedAndonGeneratedSourceRecovery) { run.evaluator(); }
/// ```
#[must_use = "finish complete original recovery or drop it without issuing roles"]
pub struct FileMediatedAndonGeneratedSourceRecovery {
    inner: FileGeneratedSourceRecovery,
    expected: FileAndonRecoveryRequirements,
    topology: FileTopologyRequirement,
    protocol: EvaluationProtocol,
    failure: Option<Error>,
}

impl fmt::Debug for FileMediatedAndonGeneratedSourceRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileMediatedAndonGeneratedSourceRecovery")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Pin original source, numerical recipe, publication, reserve, complete
    /// evaluation/window inventory and exact original/current topology to the
    /// SAME independently anchored canonical image before numerical event zero.
    /// Source expenditure remains separately held topology-checkpoint custody;
    /// a graph match cannot renew its allowance or certify a current source.
    pub fn begin_open_mediated_andon_guarded_generated_text_stream_from_source_anchored(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        topology: &FileTopologyRequirement,
        decoder: &FileDecoderConfig,
        tokenizer: &ByteBpe,
        selected: GeneratedSourceProfile,
        protocol: &EvaluationProtocol,
        anchor: &FileHistoryAnchor,
    ) -> Result<FileMediatedAndonGeneratedSourceRecovery, JournalError> {
        expected.base().guards.validate()?;
        check_publication(selected)?;
        let (stream, publication) = match selected.publication {
            GeneratedSourcePublication::Stream { stream, .. } => (stream, None),
            GeneratedSourcePublication::Checked(publication) => {
                (publication.stream, Some(publication.limits))
            }
            GeneratedSourcePublication::Joint { .. } => return Err(Error::Binding.into()),
        };
        let guards = &expected.base().guards;
        if guards.decoder.as_ref() != Some(decoder)
            || guards.stream != Some(stream)
            || guards.source != Some(selected.source)
            || expected.publication() != publication
            || guards.decoder_stop.is_some()
            || guards.identity.is_some()
            || guards.credential.is_some()
            || expected.base().credential_epoch.is_some()
        {
            return Err(Error::Binding.into());
        }
        let inner = Self::begin_open_generated_text_stream_from_source_anchored(
            directory, profile, decoder, tokenizer, selected, anchor,
        )?;
        let (_, events, _) = inner.guarded_history();
        if events.iter().any(|event| {
            matches!(
                event,
                Event::Consistency(ConsistencyEvent::EnableLearned(_))
                    | Event::Identity(_)
                    | Event::CredentialGuard(_)
            )
        }) {
            return Err(Error::Binding.into());
        }
        check_campaigns(events, guards.campaigns)?;
        expected.preflight_evaluated_with_topology(events, protocol, None, Some(topology))?;
        Ok(FileMediatedAndonGeneratedSourceRecovery {
            inner,
            expected: expected.clone(),
            topology: topology.clone(),
            protocol: protocol.clone(),
            failure: None,
        })
    }

    /// Complete the same cooperative cursor and original sole finalizer.
    /// This convenience supplies no wall-time bound or live source refresh.
    pub fn open_mediated_andon_guarded_generated_text_stream_from_source_anchored(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        topology: &FileTopologyRequirement,
        decoder: &FileDecoderConfig,
        tokenizer: &ByteBpe,
        selected: GeneratedSourceProfile,
        protocol: &EvaluationProtocol,
        anchor: &FileHistoryAnchor,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        let mut run =
            Self::begin_open_mediated_andon_guarded_generated_text_stream_from_source_anchored(
                directory, profile, expected, topology, decoder, tokenizer, selected, protocol,
                anchor,
            )?;
        while run.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
            run.advance(run.progress().replayed_events, MAX_JOURNAL_EVENTS)?;
        }
        run.finish()
    }
}

impl FileMediatedAndonGeneratedSourceRecovery {
    pub fn require_recovery_reserve(self, expected: RecoveryReserve) -> Result<Self, JournalError> {
        let progress = self.progress();
        if progress.replayed_events != 0
            || progress.status != FileGeneratedSourceRecoveryStatus::Replaying
        {
            return Err(Error::WrongState.into());
        }
        let mut reserves = self
            .inner
            .guarded_history()
            .1
            .iter()
            .filter_map(|event| match event {
                Event::Core(BaseEvent::ReserveRecovery(actual)) => Some(*actual),
                _ => None,
            });
        if reserves.next() != Some(expected) || reserves.next().is_some() {
            return Err(Error::Binding.into());
        }
        Ok(self)
    }

    pub fn progress(&self) -> FileGeneratedSourceRecoveryProgress {
        let mut progress = self.inner.progress();
        if let Some(error) = self.failure {
            progress.status = FileGeneratedSourceRecoveryStatus::Failed(error);
        }
        progress
    }

    /// At most max_events original events from the exact predecessor. Complete
    /// accounting and topology checks precede Ready and a mismatch stays failed.
    pub fn advance(
        &mut self,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileGeneratedSourceRecoveryProgress, JournalError> {
        if let Some(error) = self.failure {
            return Err(error.into());
        }
        self.inner.advance(expected_events, max_events)?;
        if self.inner.progress().status == FileGeneratedSourceRecoveryStatus::Ready {
            let (profile, events, _) = self.inner.guarded_history();
            if let Err(error) = self.expected.check_replayed_with_topology(
                profile,
                self.inner.verified_guarded_machine()?,
                events,
                &self.protocol,
                None,
                Some(&self.topology),
            ) {
                self.failure = Some(error);
                return Err(error.into());
            }
        }
        Ok(self.progress())
    }

    pub fn cancel(self) -> FileGeneratedSourceRecoveryProgress {
        let mut progress = self.progress();
        if matches!(
            progress.status,
            FileGeneratedSourceRecoveryStatus::Replaying | FileGeneratedSourceRecoveryStatus::Ready
        ) {
            progress.status = FileGeneratedSourceRecoveryStatus::Cancelled;
        }
        progress
    }

    fn check_ready(&self) -> Result<(), JournalError> {
        if let Some(error) = self.failure {
            return Err(error.into());
        }
        let (profile, events, _) = self.inner.guarded_history();
        self.expected.check_replayed_with_topology(
            profile,
            self.inner.verified_guarded_machine()?,
            events,
            &self.protocol,
            None,
            Some(&self.topology),
        )?;
        Ok(())
    }

    /// Record an explicit Unknown disposition on the original verified native
    /// history. The exact saved topology cut or its single matching retry is
    /// required. No Fence, live roles, numerical resume or endpoint send occurs.
    /// The returned receipt retains the charged units and acknowledged anchor.
    pub fn finish_abandoned_with_checkpoint(
        self,
        request: FileAbandonRequest,
        saved: &TopologyCheckpoint,
    ) -> Result<FileAbandonedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_topology_abandonment(request, saved)
    }

    /// Preserve the complete original Andon/window, evaluator, policy, native
    /// and topology contract through one receipt-only Fence/Time/Sweep. Exact
    /// request and source custody pass before clock or mutation. No live role,
    /// source refresh, numerical resume, effect send or replenished budget escapes.
    pub fn finish_reconciled_receipt_with_checkpoint<F>(
        self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
        saved: &TopologyCheckpoint,
        clock: F,
    ) -> Result<FileReconciledGeneratedReceipt, JournalError>
    where
        F: FnOnce() -> crate::action::ElapsedTick,
    {
        self.check_ready()?;
        self.inner.finish_reconciled_receipt_with_checkpoint(
            request,
            generation,
            expected,
            finish_after,
            saved,
            clock,
        )
    }

    /// Restrict the unreplayed accounted owner to one original source cut or
    /// its exact Fence/Time/Sweep successor. Only this consumed receipt wrapper
    /// adjusts availability; independent floors and every accounting guard stay
    /// enforced. No live evaluator, governor or topology role can be recovered.
    pub fn require_receipt_checkpoint(
        mut self,
        saved: &TopologyCheckpoint,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
    ) -> Result<FileGeneratedReceiptTopologyRecovery, JournalError> {
        self = self.require_recovery_reserve(RecoveryReserve::terminal())?;
        let progress = self.progress();
        let reconciled = receipt::prepare(
            &self.inner,
            progress,
            &mut self.topology,
            &mut self.expected.base.minimum,
            saved,
        )?;
        Ok(FileGeneratedReceiptTopologyRecovery::accounted(
            self,
            saved,
            request,
            generation,
            expected,
            finish_after,
            reconciled,
        ))
    }

    pub(in crate::action::consequence::delivery::persistent::observed::guarded) fn confirm_reconciled_receipt_with_checkpoint(
        self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
        saved: &TopologyCheckpoint,
    ) -> Result<FileReconciledGeneratedReceipt, JournalError> {
        self.check_ready()?;
        self.inner.confirm_reconciled_receipt_with_checkpoint(
            request,
            generation,
            expected,
            finish_after,
            saved,
        )
    }

    /// Compare the entire retained current-policy corpus after the selected
    /// topology and all accounting requirements pass. The original numerical
    /// cursor rechecks the canonical bytes and releases its lock without a
    /// recovery Fence, staging cleanup, or live roles.
    pub fn finish_policy_replay(
        self,
        candidate: Policy,
        limits: ReplayLimits,
    ) -> Result<(FileDeliverySnapshot, PolicyReplayReport), JournalError> {
        self.check_ready()?;
        self.inner.finish_policy_replay(candidate, limits)
    }

    pub fn recorded_message(
        &self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
    ) -> Result<(), JournalError> {
        self.check_ready()?;
        self.inner.recorded_message(request, generation, expected)
    }

    pub fn recorded_finish(
        &self,
        after_request: u64,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
    ) -> Result<(), JournalError> {
        self.check_ready()?;
        self.inner
            .recorded_finish(after_request, request, generation, expected)
    }

    /// Acknowledge only the original recovery Fence before releasing separate
    /// human, evaluator and topology custody. Numerical work remains paused,
    /// old graph/time/source eligibility is withdrawn and liabilities survive.
    pub fn finish(self) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        self.check_ready()?;
        let (host, human) = self.inner.finish()?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles = FileMediatedRoles::provision(&host, oversight, false, true);
        Ok((host, roles))
    }

    pub fn stop_request(&self, operation: u64) -> Result<StopRequest, JournalError> {
        self.check_ready()?;
        self.inner.stop_request(operation)
    }

    pub fn finish_admission_stop(
        self,
        request: StopRequest,
    ) -> Result<FileAdmissionStoppedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_admission_stop(request)
    }

    #[cfg(target_os = "linux")]
    pub fn into_recovery_stop(self, operation: u64)
        -> Result<crate::action::consequence::delivery::persistent::observed::reviewer::peer::control::FileRecoveryStop, JournalError>
{
        self.check_ready()?;
        self.inner.into_recovery_stop(operation)
    }

    #[cfg(test)]
    pub(in crate::action::consequence::delivery::persistent::observed) fn fail_storage_once(
        &self,
        barrier: crate::action::consequence::delivery::persistent::JournalIo,
    ) {
        self.inner.fail_storage_once(barrier);
    }
}
