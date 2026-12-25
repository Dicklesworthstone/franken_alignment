//! Required prediction, independent accounting and topology on one learned owner.
//! The exact recipe, original graph, evaluator and accounting contracts share one
//! first image and one sealed numerical recovery. No role substitutes for another.
use super::{
    Error, EvaluationProtocol, FileAndonRecoveryRequirements, FileHistoryAnchor, FileLearnedConfig,
    FileLearnedRecovery, FileLearnedRecoveryProgress, FileLearnedRecoveryStatus,
    FileLearnedResetIntent, FileOversight, FileOversightProfile, FileOversightRoles,
    FileStreamProposal, JournalError, PublicationLimits, RecoveryReserve, StopRequest,
    check_recovery_reserve,
    predictive::{FileAndonPredictor, check_configuration, check_history},
};
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::persistent::observed::{
    Event, Machine,
    credibility::andon::FileAndonConfig,
    guarded::{
        FileCredentialRegistration, FileGuardSet,
        learned::prepare_reserved,
        mediated::{FileMediatedRoles, FileTopologyRequirement},
    },
    shutdown::recovery::{FileAdmissionStoppedHistory, FileStoppedHistory, FileStoppedRecovery},
};
use crate::action::consequence::{
    mediation::AuthorityGraph, oversight::joint_credibility::JointPromotionPolicy,
};
use std::{fmt, path::Path};

/// One locked numerical cursor, sealed until the original raw/owned predictor,
/// complete Andon and optional joint/publication policy, original/current graphs,
/// topology availability, guard inventory and independent floors all pass.
///
/// Source checkpoints remain independently retained inputs to the caller's
/// topology-source recovery. A matching graph neither restores a source budget
/// nor certifies a current cut. Ready exposes no owner, observer or evaluator.
///
/// Finalization acknowledges the original recovery Fence before returning separate
/// topology, consistency, evaluation and human custody. No weaker cursor escapes.
///
/// Compile-fail checks ensure the complete wrapper cannot be bypassed:
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::learned::FilePredictiveMediatedAndonLearnedRecovery;
/// fn bypass(run: FilePredictiveMediatedAndonLearnedRecovery) { run.into_inner().finish(); }
/// ```
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::learned::FilePredictiveMediatedAndonLearnedRecovery;
/// fn premature(run: &FilePredictiveMediatedAndonLearnedRecovery) { run.roles(); }
/// ```
#[must_use = "finish complete original recovery, or drop it without releasing live roles"]
pub struct FilePredictiveMediatedAndonLearnedRecovery {
    inner: FileLearnedRecovery,
    expected: FileAndonRecoveryRequirements,
    topology: FileTopologyRequirement,
    protocol: EvaluationProtocol,
    prediction: FileAndonPredictor,
    recipe_publication: Option<PublicationLimits>,
    failure: Option<Error>,
}

impl fmt::Debug for FilePredictiveMediatedAndonLearnedRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilePredictiveMediatedAndonLearnedRecovery")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Install the exact recipe-owned predictor, independent marginal or joint
    /// evaluator, Andon windows, uncertified topology, guards and terminal reserve
    /// in the SAME first acknowledged image. Complete native configuration and
    /// ordinary event-capacity admission precede storage creation.
    ///
    /// Both consistency_observer and evaluator are present in the original
    /// FileMediatedRoles; neither they nor topology custody grant publication.
    pub fn create_predictive_mediated_andon_guarded_with_learned_generation_reserved(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        topology: AuthorityGraph,
        prediction: FileAndonPredictor,
        protocol: EvaluationProtocol,
        joint: Option<JointPromotionPolicy>,
        accounting: &FileAndonConfig,
        config: FileLearnedConfig,
        reserve: RecoveryReserve,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        check_configuration(guards, &prediction, &config)?;
        let prepared = prepare_reserved(profile, guards, registration, config, reserve)?;
        let prepared = match joint {
            Some(policy) => prepared.jointly_evaluated(protocol.clone(), policy)?,
            None => prepared.evaluated(protocol.clone())?,
        };
        let prepared = prepared
            .with_andon(accounting)?
            .mediated(topology.clone())?
            .checked_predictive_mediated(guards, Some(&protocol), &prediction, &topology)?
            .checked_event_capacity()?;
        let (host, oversight) = prepared.create(directory.as_ref())?;
        let roles = FileMediatedRoles::provision(&host, oversight, true, true);
        Ok((host, roles))
    }

    /// Bind one original canonical history to the complete recipe, independent
    /// raw/owned predictor, accounting/windows, optional joint/publication policy,
    /// original/current topology and retained anchor before numerical event zero.
    /// Full guard, availability and floor checks precede Ready, cleanup or Fence.
    ///
    /// Missing prediction/accounting/source custody has no ordinary fallback.
    /// The same original learned cursor reconstructs every numerical witness once.
    pub fn begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        topology: &FileTopologyRequirement,
        protocol: &EvaluationProtocol,
        prediction: &FileAndonPredictor,
        config: &FileLearnedConfig,
        anchor: &FileHistoryAnchor,
    ) -> Result<FilePredictiveMediatedAndonLearnedRecovery, JournalError> {
        check_configuration(&expected.base().guards, prediction, config)?;
        let mut inner = Self::begin_open_with_learned_generation(directory, profile, config)?;
        if let FileAndonPredictor::Owned(prediction) = prediction {
            inner = inner.bind_owned_prediction(prediction)?;
        }
        let (profile, events, identity) = inner.guarded_history();
        anchor.check(profile, identity, events)?;
        let recipe_publication = config
            .required_publication_validation()
            .map(|profile| profile.limits);
        expected.preflight_evaluated_with_topology(
            events,
            protocol,
            recipe_publication,
            Some(topology),
        )?;
        check_history(events, prediction)?;
        Ok(FilePredictiveMediatedAndonLearnedRecovery {
            inner,
            expected: expected.clone(),
            topology: topology.clone(),
            protocol: protocol.clone(),
            prediction: prediction.clone(),
            recipe_publication,
            failure: None,
        })
    }
}

fn check_machine(
    profile: &FileOversightProfile,
    machine: &Machine,
    events: &[Event],
    expected: &FileAndonRecoveryRequirements,
    topology: &FileTopologyRequirement,
    protocol: &EvaluationProtocol,
    prediction: &FileAndonPredictor,
    recipe_publication: Option<PublicationLimits>,
) -> Result<(), Error> {
    prediction.check_machine(machine)?;
    expected.base().check_mediated(
        profile,
        machine,
        events,
        Some(protocol),
        Some(prediction.consistency()),
        Some(&topology.initial),
    )?;
    expected.check_accounting(machine, events, recipe_publication)?;
    let actual = machine.mediation_snapshot(events.len() as u64)?;
    if actual.graph != topology.current || actual.available != topology.available {
        return Err(Error::Binding);
    }
    Ok(())
}

impl FilePredictiveMediatedAndonLearnedRecovery {
    /// Require the exact already installed reserve before replay. Recovery never
    /// installs, enlarges or refills it; native framing owns capacity admission.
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

    /// Apply at most max_events original transitions at the exact predecessor.
    /// A complete-contract mismatch latches failure instead of exposing the
    /// inner cursor's Ready state. The original work counters remain cumulative.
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
                &self.topology,
                &self.protocol,
                &self.prediction,
                self.recipe_publication,
            ) {
                self.failure = Some(error);
                return Err(error.into());
            }
        }
        Ok(self.progress())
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
            &self.topology,
            &self.protocol,
            &self.prediction,
            self.recipe_publication,
        )?;
        Ok(())
    }

    /// Select only the original completed Message after all independent
    /// contracts pass, without Fence, source refresh or new forecast custody.
    pub fn learned_text_stream_message_request(
        &self,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner.learned_text_stream_message_request(request)
    }

    /// Bind the exact retained Finish and confirmed Message predecessor before
    /// any recovery mutation. Equal text does not replace the original request.
    pub fn learned_text_stream_finish_request(
        &self,
        after_request: u64,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner
            .learned_text_stream_finish_request(after_request, request)
    }

    /// Acknowledge one original Fence before releasing separate topology,
    /// consistency, evaluator and human custody. Old source cuts and keys remain
    /// withdrawn; pending forecasts retain their native coverage-loss semantics.
    /// Numerical work, accounting costs and unknown liabilities are not refunded.
    pub fn finish(self) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        self.check_ready()?;
        let (host, human) = self.inner.finish()?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles = FileMediatedRoles::provision(&host, oversight, true, true);
        Ok((host, roles))
    }

    /// Complete only the independently matched pending numerical reset, with
    /// every original prediction/topology/accounting guard checked on both sides
    /// of preparation. Completion and Fence retain one canonical replacement.
    pub fn finish_pending_reset(
        mut self,
        intent: &FileLearnedResetIntent,
    ) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        self.check_ready()?;
        self.inner = self.inner.prepare_pending_reset(intent)?;
        self.finish()
    }

    /// Preserve the exact native stream-reset kind and incident declaration.
    /// The guarded original reset preparation cannot create a source certificate,
    /// erase spent prediction work or replace the independent source checkpoint.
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

    /// Obtain only the original terminal predecessor after full verification.
    /// This read grants no live role, cleanup, clock observation or effect key.
    pub fn stop_request(&self, operation: u64) -> Result<StopRequest, JournalError> {
        self.check_ready()?;
        self.inner.stop_request(operation)
    }

    /// Use the original clock-free Stop/Fence without recovering a live owner.
    /// The matching topology/accounting history and unknown charges stay intact.
    pub fn finish_admission_stop(
        self,
        request: StopRequest,
    ) -> Result<FileAdmissionStoppedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_admission_stop(request)
    }

    /// Drain only the acknowledged native stop. Failure to obtain time preserves
    /// that stop; an exact completed retry does no further clock or journal work.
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

    /// The fallible-clock form of the same combined terminal transaction.
    /// Guard and canonical-cut failures precede all clock access and mutation.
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

    /// Apply the original combined Stop/Fence/drain with no ordinary Fence or
    /// live roles first. Exact retries and the terminal reserve remain native.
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

    /// Return the acknowledged original terminal history for independent
    /// retention without exposing source, evaluator or forecast authority.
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

    /// Retain the same fully checked original cursor in nonce-bound Stop-only
    /// custody. Its terminal reserve must already exist; none is replenished.
    #[cfg(target_os = "linux")]
    pub fn into_recovery_stop(
        self,
        operation: u64,
    ) -> Result<
        crate::action::consequence::delivery::persistent::observed::reviewer::peer::control::FileRecoveryStop,
        JournalError,
    >{
        self.check_ready()?;
        self.inner.into_recovery_stop(operation)
    }
}
