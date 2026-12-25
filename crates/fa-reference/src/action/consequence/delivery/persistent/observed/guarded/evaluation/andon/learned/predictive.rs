//! Native pre-output prediction and independent evaluation/Andon in one owner.
//! The original learned cursor owns replay; separate observer and evaluator
//! custody is returned only after the complete contract and one acknowledgment.
use super::{
    Error, EvaluationProtocol, FileAdmissionStoppedHistory, FileAndonRecoveryRequirements,
    FileHistoryAnchor, FileLearnedConfig, FileLearnedRecovery, FileLearnedRecoveryProgress,
    FileLearnedRecoveryStatus, FileLearnedResetIntent, FileOversight, FileOversightProfile,
    FileOversightRoles, FileStoppedHistory, FileStoppedRecovery, FileStreamProposal, JournalError,
    MAX_JOURNAL_EVENTS, PublicationLimits, RecoveryReserve, StopRequest, check_profile,
    check_recovery_reserve,
};
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::persistent::observed::{
    Event, Machine,
    consistency::ConsistencyEvent,
    credibility::{CredibilityEvent, andon::FileAndonConfig},
    guarded::{
        FileCredentialRegistration, FileGuardSet, learned::prepare_reserved,
        predictive::FilePredictiveRoles,
    },
};
use crate::action::consequence::oversight::joint_credibility::JointPromotionPolicy;
use std::{fmt, path::Path};

/// The same independently retained raw/owned prediction contract used by
/// guarded numerical recovery. Source mode and all lifetime ceilings are exact.
pub use crate::action::consequence::delivery::persistent::observed::guarded::mediated::predictive::FileMediatedPredictor as FileAndonPredictor;

/// One sealed numerical recovery with exact prediction, independent evaluation,
/// accounting, optional joint/publication policies and all original guards.
/// Its independently retained history anchor is mandatory. Ready grants no
/// observer or evaluator; dropping even a Ready cursor leaves storage unchanged.
///
/// No supplied capture, weaker predictor, reconstructed accounting summary or
/// second numerical replay can replace the original fully bound history.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::learned::predictive::FilePredictiveAndonLearnedRecovery;
/// fn bypass(run: FilePredictiveAndonLearnedRecovery) { run.into_inner().finish(); }
/// ```
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::learned::predictive::FilePredictiveAndonLearnedRecovery;
/// fn premature(run: &FilePredictiveAndonLearnedRecovery) { run.roles(); }
/// ```
#[must_use = "finish complete original recovery, or drop it without returning live roles"]
pub struct FilePredictiveAndonLearnedRecovery {
    inner: FileLearnedRecovery,
    expected: FileAndonRecoveryRequirements,
    protocol: EvaluationProtocol,
    prediction: FileAndonPredictor,
    recipe_publication: Option<PublicationLimits>,
    failure: Option<Error>,
}

impl fmt::Debug for FilePredictiveAndonLearnedRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilePredictiveAndonLearnedRecovery")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Install the recipe-owned raw or owned predictor, independent marginal or
    /// joint evaluator, native Andon accounting, all guards and terminal reserve
    /// in the original first acknowledged image. Full configuration and event
    /// capacity checks precede storage. No forecast, label or approval is made.
    ///
    /// The returned consistency observer and present evaluator are distinct
    /// original roles. Neither is an authorization to publish an effect.
    pub fn create_predictive_andon_guarded_with_learned_generation_reserved(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        prediction: FileAndonPredictor,
        protocol: EvaluationProtocol,
        joint: Option<JointPromotionPolicy>,
        accounting: &FileAndonConfig,
        config: FileLearnedConfig,
        reserve: RecoveryReserve,
    ) -> Result<(Self, FilePredictiveRoles), JournalError> {
        check_configuration(guards, &prediction, &config)?;
        let prepared = prepare_reserved(profile, guards, registration, config, reserve)?;
        let prepared = match joint {
            Some(policy) => prepared.jointly_evaluated(protocol.clone(), policy)?,
            None => prepared.evaluated(protocol.clone())?,
        };
        let prepared = prepared
            .with_andon(accounting)?
            .checked_predictive(guards, Some(&protocol), &prediction)?
            .checked_event_capacity()?;
        let (host, oversight) = prepared.create(directory.as_ref())?;
        let roles = FilePredictiveRoles::provision(&host, oversight, true);
        Ok((host, roles))
    }

    /// Bind the exact original recipe and complete raw/owned predictor, retained
    /// history anchor, independent evaluator, accounting windows and optional
    /// joint/publication policy before event zero. Full floors, effective policy
    /// and current guards must pass before Ready, cleanup, Fence or live roles.
    ///
    /// This is the same original locked learned cursor used by ordinary
    /// numerical recovery. It does not replay twice or mint missing observations.
    pub fn begin_open_predictive_andon_guarded_anchored_with_learned_generation(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        protocol: &EvaluationProtocol,
        prediction: &FileAndonPredictor,
        config: &FileLearnedConfig,
        anchor: &FileHistoryAnchor,
    ) -> Result<FilePredictiveAndonLearnedRecovery, JournalError> {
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
        expected.preflight_evaluated_with_publication(events, protocol, recipe_publication)?;
        check_history(events, prediction)?;
        Ok(FilePredictiveAndonLearnedRecovery {
            inner,
            expected: expected.clone(),
            protocol: protocol.clone(),
            prediction: prediction.clone(),
            recipe_publication,
            failure: None,
        })
    }

    /// Synchronously drive the same original cooperative replay and sole Fence.
    /// Use begin/advance when Stop or a deadline must arbitrate between events.
    /// The present evaluator and consistency observer preserve separate custody.
    pub fn open_predictive_andon_guarded_anchored_with_learned_generation(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        protocol: &EvaluationProtocol,
        prediction: &FileAndonPredictor,
        config: &FileLearnedConfig,
        anchor: &FileHistoryAnchor,
    ) -> Result<(Self, FilePredictiveRoles), JournalError> {
        let mut run = Self::begin_open_predictive_andon_guarded_anchored_with_learned_generation(
            directory, profile, expected, protocol, prediction, config, anchor,
        )?;
        while run.progress().status == FileLearnedRecoveryStatus::Replaying {
            run.advance(run.progress().replayed_events, MAX_JOURNAL_EVENTS)?;
        }
        run.finish()
    }
}

pub(super) fn check_configuration(
    guards: &FileGuardSet,
    prediction: &FileAndonPredictor,
    config: &FileLearnedConfig,
) -> Result<(), Error> {
    check_profile(guards)?;
    prediction.check_recipe(config)?;
    // Held-out joint prediction has its own qualification and custody contract.
    if config.required_held_out_joint().is_some() {
        return Err(Error::Binding);
    }
    Ok(())
}

pub(super) fn check_history(
    events: &[Event],
    prediction: &FileAndonPredictor,
) -> Result<(), Error> {
    for event in events {
        match event {
            Event::Credibility(CredibilityEvent::EnableHeldOutJoint(_)) => {
                return Err(Error::Binding);
            }
            Event::Consistency(event) => match (event, prediction) {
                (
                    ConsistencyEvent::ForecastHosted(..)
                    | ConsistencyEvent::ForecastHostedRequest(..),
                    FileAndonPredictor::Raw(_),
                )
                | (
                    ConsistencyEvent::ForecastOwnedLearned(..)
                    | ConsistencyEvent::ForecastOwnedLearnedRequest(..),
                    FileAndonPredictor::Owned(_),
                )
                | (ConsistencyEvent::Unavailable | ConsistencyEvent::Expire(..), _) => {}
                // The bound original learned Enable alone installs prediction.
                // Alternate modes, supplied captures and separate enables refuse.
                _ => return Err(Error::Binding),
            },
            _ => {}
        }
    }
    Ok(())
}

fn check_machine(
    profile: &FileOversightProfile,
    machine: &Machine,
    events: &[Event],
    expected: &FileAndonRecoveryRequirements,
    protocol: &EvaluationProtocol,
    prediction: &FileAndonPredictor,
    recipe_publication: Option<PublicationLimits>,
) -> Result<(), Error> {
    prediction.check_machine(machine)?;
    expected.base().check_predictive(
        profile,
        machine,
        events,
        Some(protocol),
        Some(prediction.consistency()),
    )?;
    expected.check_accounting(machine, events, recipe_publication)
}

impl FilePredictiveAndonLearnedRecovery {
    /// Pin the exact original terminal reserve before the first replay event.
    /// Recovery cannot install, enlarge or refill that reserve. The native
    /// framing and final encoder retain their original event/byte capacity law.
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

    /// Apply at most max_events ORIGINAL transitions at the exact predecessor.
    /// Full accounting, evaluation and guard mismatches latch failure instead of
    /// exposing the inner cursor's otherwise valid Ready state. Native numerical
    /// failures, interrupted candidates and cumulative work remain unchanged.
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
        let machine = self.inner.verified_guarded_machine()?;
        let (profile, events, _) = self.inner.guarded_history();
        check_machine(
            profile,
            machine,
            events,
            &self.expected,
            &self.protocol,
            &self.prediction,
            self.recipe_publication,
        )?;
        Ok(())
    }

    /// Bind an already recorded Message from the same complete original replay.
    /// Accounting, evaluation and guard checks precede the historical selector;
    /// no Fence, source refresh, numerical resume or live role is produced.
    pub fn learned_text_stream_message_request(
        &self,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner.learned_text_stream_message_request(request)
    }

    /// Bind an already recorded Finish and its exact accepted Message receipt
    /// before any recovery Fence. Equal text or an unconfirmed predecessor does
    /// not substitute for that original request's native historical binding.
    pub fn learned_text_stream_finish_request(
        &self,
        after_request: u64,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        self.check_ready()?;
        self.inner
            .learned_text_stream_finish_request(after_request, request)
    }

    /// Publish the original recovery Fence, then issue fresh separate human,
    /// identity/governance, forecast and evaluator custody. Numerical state stays paused;
    /// old roles, approval keys, clock and source eligibility stay withdrawn.
    /// Pending/censored labels, costs, incidents and unresolved effects survive.
    /// A failed or uncertain replacement returns no owner or role bundle.
    pub fn finish(self) -> Result<(FileOversight, FilePredictiveRoles), JournalError> {
        self.check_ready()?;
        let (host, human) = self.inner.finish()?;
        let oversight = FileOversightRoles::provision(&host, human);
        let roles = FilePredictiveRoles::provision(&host, oversight, true);
        Ok((host, roles))
    }

    /// Complete only the independently matched original pending reset. Check
    /// ALL accounting and guard requirements before and after native preparation,
    /// then acknowledge completion and Fence in the same original replacement.
    /// Native refusals, interrupted work and exact retry semantics are unchanged.
    pub fn finish_pending_reset(
        mut self,
        intent: &FileLearnedResetIntent,
    ) -> Result<(FileOversight, FilePredictiveRoles), JournalError> {
        self.check_ready()?;
        self.inner = self.inner.prepare_pending_reset(intent)?;
        self.finish()
    }

    /// Retain the original stream reset's exact kind and incident declaration.
    /// The same complete independent contract is checked before and after its
    /// private native transition; an old reset cannot be rebound to a new epoch.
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

    /// Return only the native terminal predecessor after complete verification.
    /// This performs no cleanup, Fence, clock observation or role provisioning.
    pub fn stop_request(&self, operation: u64) -> Result<StopRequest, JournalError> {
        self.check_ready()?;
        self.inner.stop_request(operation)
    }

    /// Use the original clock-free Stop/Fence directly, without an ordinary
    /// recovery Fence or live evaluator first. Unknown liabilities stay charged.
    pub fn finish_admission_stop(
        self,
        request: StopRequest,
    ) -> Result<FileAdmissionStoppedHistory, JournalError> {
        self.check_ready()?;
        self.inner.finish_admission_stop(request)
    }

    /// Drain only the same already acknowledged stop. A failed clock preserves
    /// that stop; an exact completed retry requires no clock or additional event.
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

    /// The fallible-clock form retains the original combined terminal write.
    /// Contract and canonical-custody failures precede clock acquisition; a late
    /// or unavailable clock cannot return a candidate receipt or history anchor.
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

    /// Apply the native Stop/Fence/drain as one acknowledged transaction. No
    /// numerical work repeats, no live roles escape, and exact drained retries
    /// preserve the original no-clock/no-write semantics even at capacity.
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

    /// Preserve the exact acknowledged terminal cut for independent retention
    /// without issuing a mutable owner, evaluator, human or publication role.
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

    /// Carry the same fully checked numerical/accounting history into the
    /// authenticated nonce-bound Stop-only exchange. The original terminal
    /// reserve is mandatory and neither installed nor renewed by this handoff.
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
