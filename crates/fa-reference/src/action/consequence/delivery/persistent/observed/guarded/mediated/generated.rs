//! Native source-bound generation with the original independently held topology.
//! One first image, one anchored numerical replay and one original recovery fence.
pub(in crate::action::consequence::delivery::persistent::observed::guarded) mod receipt;
use super::super::{FileCampaignRequirement, anchored::FileHistoryAnchor};
use super::{
    AuthorityGraph, FileMediatedRequirements, FileMediatedRoles, FileOversight,
    FileOversightProfile, FileOversightRoles, JournalError,
};
use crate::Error;
use crate::action::consequence::activation::monitor::decoder::sampled::generation::{
    text::TextGenerationRequest, tokenizer::ByteBpe,
};
use crate::action::consequence::delivery::StopRequest;
use crate::action::consequence::delivery::persistent::observed::{
    BaseEvent, Event,
    consistency::ConsistencyEvent,
    credibility::CredibilityEvent,
    decoder::FileDecoderConfig,
    governance::campaigns::CampaignEvent,
    shutdown::recovery::FileAdmissionStoppedHistory,
    stream::generated::checked::source::{
        self, FileGeneratedSourceRecovery, FileGeneratedSourceRecoveryProgress,
        FileGeneratedSourceRecoveryStatus, FileReconciledGeneratedReceipt, GeneratedSourceProfile,
        GeneratedSourcePublication, evaluation::FileGeneratedEvaluationConfig,
    },
};
use crate::action::consequence::delivery::persistent::{MAX_JOURNAL_EVENTS, RecoveryReserve};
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
pub use receipt::FileGeneratedReceiptTopologyRecovery;
use std::{fmt, path::Path};

/// Seals the ORIGINAL source/native reconstruction with the independently
/// selected complete guard and topology contract. No second decoder, replay,
/// source capture or writer is created. An exact retained prefix is mandatory.
///
/// Ready means every selected contract passed; it supplies no owner, observer,
/// permit or source freshness. All roles remain private until the original
/// final canonical replacement is acknowledged. A failed check stays failed.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::mediated::generated::FileMediatedGeneratedSourceRecovery;
/// fn bypass(run: FileMediatedGeneratedSourceRecovery) { run.into_inner().finish(); }
/// ```
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::mediated::generated::FileMediatedGeneratedSourceRecovery;
/// fn premature(run: &FileMediatedGeneratedSourceRecovery) { run.roles(); }
/// ```
#[must_use = "finish the exact mediated recovery or drop it without changing storage"]
pub struct FileMediatedGeneratedSourceRecovery {
    inner: FileGeneratedSourceRecovery,
    expected: FileMediatedRequirements,
    failure: Option<Error>,
}

impl fmt::Debug for FileMediatedGeneratedSourceRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileMediatedGeneratedSourceRecovery")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Atomically publish the original native provenance, exact decoder and
    /// tokenizer, required source, selected stream/witnesses, optional reserve
    /// and an UNCERTIFIED topology in one first image. Every native validation
    /// and the complete path-bound capacity check precede storage creation.
    ///
    /// Neither role is issued before acknowledgment. Creation performs no
    /// inference or live capture and obtains no cut or human approval. Actual
    /// generated Messages and Finish still traverse the original publication
    /// law, including its dispatch-time topology revalidation.
    ///
    /// This profile retains the complete selected publication contract, including
    /// producer feeds, exact-snapshot fallback and held-out joint baseline guards.
    /// Installing a joint guard does not fabricate held-out qualification.
    /// Prediction, evaluation/Andon, identity, credential and policy-campaign
    /// contracts require their own complete composed bootstrap;
    /// this entry point cannot silently drop any of those guards.
    pub fn create_mediated_generated_text_stream_from_source(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        decoder: FileDecoderConfig,
        tokenizer: ByteBpe,
        selected: GeneratedSourceProfile,
        topology: AuthorityGraph,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        let (host, human) = source::create_mediated_source(
            directory.as_ref(),
            profile,
            decoder,
            &tokenizer,
            selected,
            topology,
        )?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles = FileMediatedRoles::provision(&host, oversight, false, false);
        Ok((host, roles))
    }

    /// Atomically compose native source-bound generation, the exact policy
    /// campaign contract and an UNCERTIFIED topology. The original campaign
    /// reducer and its independently held governor are selected in the same
    /// first image; no owner or role exists before its acknowledgment.
    ///
    /// Campaign approval supplies no publication authority. Promotion still
    /// invalidates old approvals and topology coverage, and every Message and
    /// Finish must satisfy the original full-input publication checks.
    pub fn create_mediated_generated_text_stream_from_source_governed(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        decoder: FileDecoderConfig,
        tokenizer: ByteBpe,
        selected: GeneratedSourceProfile,
        campaigns: FileCampaignRequirement,
        topology: AuthorityGraph,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        let (host, human) = source::create_mediated_source_governed(
            directory.as_ref(),
            profile,
            decoder,
            &tokenizer,
            selected,
            campaigns,
            topology,
        )?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles = FileMediatedRoles::provision(&host, oversight, false, false);
        Ok((host, roles))
    }

    /// Atomically compose original native generation, independently held
    /// evaluation, optional marginal/joint Andon accounting and UNCERTIFIED
    /// topology. The complete first image and original terminal reserve pass
    /// native capacity admission before any role or storage can be returned.
    ///
    /// A marginal evaluator may be selected without Andon. Joint evaluation
    /// requires explicit Andon custody in this composition. An explicitly
    /// selected campaign contract also provisions its independent governor.
    /// Checked publication retains the complete producer feed, freshness and
    /// exact-snapshot fallback contract. Held-out qualification remains a
    /// separate lane and cannot be combined with the live evaluator.
    /// Prediction, identity and credential guards use their separate complete
    /// profiles; this entry point does not silently omit a selected guard.
    pub fn create_mediated_generated_text_stream_from_source_evaluated(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        decoder: FileDecoderConfig,
        tokenizer: ByteBpe,
        selected: GeneratedSourceProfile,
        evaluation: FileGeneratedEvaluationConfig,
        topology: AuthorityGraph,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        check_publication(selected)?;
        if evaluation.joint_policy().is_some() && evaluation.andon().is_none() {
            return Err(Error::Binding.into());
        }
        let (host, human) = source::evaluation::create_mediated_source_evaluated(
            directory.as_ref(),
            profile,
            decoder,
            &tokenizer,
            selected,
            evaluation,
            topology,
        )?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles = FileMediatedRoles::provision(&host, oversight, false, true);
        Ok((host, roles))
    }

    /// Freeze the original source/model/tokenizer/publication selection, every
    /// guard, current policy, credential epoch, exact initial/current topology
    /// and independent floors against the SAME anchored canonical image before
    /// numerical replay. A missing optional contract means required absence.
    ///
    /// The cursor preserves native numerical/RNG work and pending generations.
    /// Its sole finalizer withdraws old source/time eligibility, graph coverage
    /// and approvals without refunding charged or unknown external effects.
    pub fn begin_open_mediated_generated_text_stream_from_source_anchored(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileMediatedRequirements,
        decoder: &FileDecoderConfig,
        tokenizer: &ByteBpe,
        selected: GeneratedSourceProfile,
        anchor: &FileHistoryAnchor,
    ) -> Result<FileMediatedGeneratedSourceRecovery, JournalError> {
        expected.oversight.guards.validate()?;
        // The original evaluator lane remains distinct from held-out
        // qualification. The original source cursor pins the complete checked
        // publication contract, including producer feeds and snapshot fallback.
        if expected.evaluation.is_some() {
            check_publication(selected)?;
        }
        let stream = match selected.publication {
            GeneratedSourcePublication::Stream { stream, .. } => stream,
            GeneratedSourcePublication::Checked(publication)
            | GeneratedSourcePublication::Joint { publication, .. } => publication.stream,
        };
        let guards = &expected.oversight.guards;
        if guards.decoder.as_ref() != Some(decoder)
            || guards.stream != Some(stream)
            || guards.source != Some(selected.source)
            || expected.prediction.is_some()
            || guards.decoder_stop.is_some()
            || guards.identity.is_some()
            || guards.credential.is_some()
            || expected.oversight.credential_epoch.is_some()
        {
            return Err(Error::Binding.into());
        }
        let inner = Self::begin_open_generated_text_stream_from_source_anchored(
            directory, profile, decoder, tokenizer, selected, anchor,
        )?;
        let (_, events, _) = inner.guarded_history();
        // The exact optional marginal evaluator is checked below. Owned-round
        // joint/Andon owners require the distinct accounting/topology cursor.
        // The original source cursor already pins the complete held-out joint
        // and publication-feed selection, including required absence; no
        // unselected qualification guard can pass this wrapper.
        if events.iter().any(|event| {
            matches!(
                event,
                Event::Credibility(
                    CredibilityEvent::EnableJoint(..) | CredibilityEvent::EnableAndon(_)
                ) | Event::Consistency(ConsistencyEvent::EnableLearned(_))
                    | Event::Identity(_)
                    | Event::CredentialGuard(_)
            )
        }) {
            return Err(Error::Binding.into());
        }
        check_campaigns(events, guards.campaigns)?;
        super::check_history(events, expected)?;
        Ok(FileMediatedGeneratedSourceRecovery {
            inner,
            expected: expected.clone(),
            failure: None,
        })
    }

    /// Synchronous convenience over the same cooperative cursor and finalizer.
    /// Fresh source/time, explicit native resume, a newer observed topology and
    /// an independently verified original cut remain necessary for new publication.
    pub fn open_mediated_generated_text_stream_from_source_anchored(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileMediatedRequirements,
        decoder: &FileDecoderConfig,
        tokenizer: &ByteBpe,
        selected: GeneratedSourceProfile,
        anchor: &FileHistoryAnchor,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        let mut run = Self::begin_open_mediated_generated_text_stream_from_source_anchored(
            directory, profile, expected, decoder, tokenizer, selected, anchor,
        )?;
        while run.progress().status == FileGeneratedSourceRecoveryStatus::Replaying {
            run.advance(run.progress().replayed_events, MAX_JOURNAL_EVENTS)?;
        }
        run.finish()
    }
}

// Live evaluation and held-out qualification have distinct native provenance.
// The same original source cursor pins complete checked publication contracts
// for marginal, Andon and jointly accounted evaluation, including feed/fallback.
pub(in super::super) fn check_publication(selected: GeneratedSourceProfile) -> Result<(), Error> {
    if matches!(
        selected.publication,
        GeneratedSourcePublication::Joint { .. }
    ) {
        return Err(Error::Binding);
    }
    Ok(())
}

// Pin the exact original campaign activation before numerical replay. This is
// only an inventory check: the original reducer still validates every campaign,
// approval, promotion and effective policy before Ready or any finalizer.
pub(in super::super) fn check_campaigns(
    events: &[Event],
    expected: Option<FileCampaignRequirement>,
) -> Result<(), Error> {
    let mut configured = events.iter().filter_map(|event| match event {
        Event::Campaign(CampaignEvent::Enable(limits, max_campaigns)) => {
            Some(FileCampaignRequirement {
                limits: *limits,
                max_campaigns: *max_campaigns,
            })
        }
        _ => None,
    });
    if configured.next() != expected || configured.next().is_some() {
        return Err(Error::Binding);
    }
    Ok(())
}

impl FileMediatedGeneratedSourceRecovery {
    /// Check the independently selected original reserve before any replay.
    /// This never installs capacity or replenishes a consumed terminal tail.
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

    /// At most max_events original reducer calls from the exact predecessor.
    /// Complete native and independent requirements must pass before Ready;
    /// a mismatch latches and cannot be cleared by another poll.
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
            if let Err(error) = super::check_machine(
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

    /// Preserve canonical and staging bytes while discarding only private replay.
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
        super::check_machine(
            profile,
            self.inner.verified_guarded_machine()?,
            events,
            &self.expected,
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

    /// Settle only original endpoint receipts after complete selected native and
    /// topology replay. The exact request recipe and source cut pass before the
    /// single clock, cleanup and original Fence/Time/Sweep replacement. Return
    /// immutable paired custody, never live roles or another effect send.
    /// Missing or expired receipts remain unknown and charged. This requires
    /// ordinary three-event capacity; terminal reserve cannot fund settlement.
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

    /// Consume an unreplayed original cursor into receipt-only source custody.
    /// Only the exact saved cut or its one Fence/Time/Sweep suffix is admitted.
    /// The restricted result can confirm an already visible settlement without
    /// another clock or append, but cannot finalize into live authority.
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
            &mut self.expected.topology,
            &mut self.expected.oversight.minimum,
            saved,
        )?;
        Ok(FileGeneratedReceiptTopologyRecovery::mediated(
            self,
            saved,
            request,
            generation,
            expected,
            finish_after,
            reconciled,
        ))
    }

    // Only the restricted receipt cursor calls this; it cannot release a live
    // owner after adapting availability for an already acknowledged suffix.
    fn confirm_reconciled_receipt_with_checkpoint(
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

    /// Bind an original Message's raw recipe without exposing text or authority.
    pub fn recorded_message(
        &self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
    ) -> Result<(), JournalError> {
        self.check_ready()?;
        self.inner.recorded_message(request, generation, expected)
    }

    /// Bind Finish to the explicitly selected original Message and its receipt.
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

    /// Acknowledge the ONE original Fence before issuing separate human,
    /// topology and explicitly selected governor/evaluator roles. Numerical work
    /// is never rerun by finalization, and old cuts and keys stay withdrawn.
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

    pub fn stop_request(&self, operation: u64) -> Result<StopRequest, JournalError> {
        self.check_ready()?;
        self.inner.stop_request(operation)
    }

    /// Consume the same reconstruction into the original no-clock Stop/Fence
    /// transaction, without an ordinary Fence or live owner first.
    pub fn finish_admission_stop(
        self,
        request: StopRequest,
    ) -> Result<FileAdmissionStoppedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_admission_stop(request)
    }

    /// Preserve the complete contract through authenticated recovery Stop.
    #[cfg(target_os = "linux")]
    pub fn into_recovery_stop(
        self, operation: u64,
    ) -> Result<
        crate::action::consequence::delivery::persistent::observed::reviewer::peer::control::FileRecoveryStop,
        JournalError,
    >{
        self.check_ready()?;
        self.inner.into_recovery_stop(operation)
    }

    #[cfg(test)]
    fn fail_storage_once(
        &self,
        barrier: crate::action::consequence::delivery::persistent::JournalIo,
    ) {
        self.inner.fail_storage_once(barrier);
    }
}

#[cfg(test)]
mod tests;
