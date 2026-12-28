//! Forecast before proposal; count the observed action before exact admission.
//!
//! This owns one lifetime process, not a resettable score per action. Missing
//! forecasts, unresolved forecasts and a crossed process cannot grant effects.
//! Host capture, clock and the registered calibration remain trusted inputs.

mod deadline;
mod event;
mod hosted;
mod learned;
mod policy;
mod reset;
mod stopping;
pub use deadline::ConsistencyDeadline;
pub use event::ConsistencyEventDomain;
use learned::{ForecastEvidence, ForecastRecord, LearnedLane};
pub use learned::{LearnedConsistencyConfig, LearnedConsistencyObservation};
pub use policy::{ConsistencyPolicyDomain, MAX_CONSISTENCY_POLICIES};
pub use stopping::{ConsistencyStopCause, ConsistencyStopIncident, ConsistencyStopPolicy};

use super::OversightBroker;
use crate::Error;
use crate::action::consequence::activation::consistency::{
    ErrorBudget, ForecastModel, LikelihoodEvidence, LikelihoodFactor, MAX_SAMPLES, Prediction,
};
use crate::action::consequence::activation::{FrameIdentity, SourceFrame};
use crate::action::{ActionSpec, ElapsedTick, FrozenAction, MAX_PAYLOAD_BYTES};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug)]
pub struct ConsistencyConfig {
    pub model: ForecastModel,
    pub alpha: ErrorBudget,
    pub stream: u64,
    pub max_predictions: usize,
    pub max_prediction_age_ticks: u64,
}

#[derive(Clone, Debug)]
struct PendingForecast {
    attempt: u64,
    actor_revision: u64,
    epoch: u64,
    created_at: ElapsedTick,
    valid_until: ElapsedTick,
    prediction: ForecastEvidence,
}

#[derive(Clone, Copy)]
struct ForecastContext {
    epoch: u64,
    created_at: ElapsedTick,
    valid_until: ElapsedTick,
}

/// An observed proposed category, including proposals later refused or denied.
/// This is NOT a record that the action dispatched or even entered the ledger.
///
/// It keeps what the owner knew at that moment: which forecast was made and by
/// which registered monitor (`prediction`), when, and the whole accumulated
/// evidence including this event, its error budget and so its alarm threshold
/// (`evidence`). A crossing holds the run's effects. It is never a reason to
/// call an action or a helper disqualified, and quiet evidence permits nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsistencyObservation<P = Prediction> {
    attempt: u64,
    forecast_actor_revision: u64,
    observed_actor_revision: u64,
    epoch: u64,
    forecast_at: ElapsedTick,
    observed_at: ElapsedTick,
    prediction: P,
    event: bool,
    event_domain: ConsistencyEventDomain,
    factor: LikelihoodFactor,
    evidence: Arc<LikelihoodEvidence>,
}

impl<P> ConsistencyObservation<P> {
    pub fn attempt(&self) -> u64 {
        self.attempt
    }
    pub fn prediction(&self) -> &P {
        &self.prediction
    }
    pub fn event(&self) -> bool {
        self.event
    }
    pub fn event_domain(&self) -> ConsistencyEventDomain {
        self.event_domain
    }
    pub fn factor(&self) -> LikelihoodFactor {
        self.factor
    }
    /// The exact evidence up to and including this event. It does not change when
    /// later events are observed.
    pub fn evidence(&self) -> &LikelihoodEvidence {
        &self.evidence
    }
    pub fn sample(&self) -> usize {
        self.evidence.samples()
    }
    pub fn crossed(&self) -> bool {
        self.evidence.crossed()
    }
    pub fn policy_epoch(&self) -> u64 {
        self.epoch
    }
    pub fn forecast_actor_revision(&self) -> u64 {
        self.forecast_actor_revision
    }
    pub fn observed_actor_revision(&self) -> u64 {
        self.observed_actor_revision
    }
    pub fn forecast_at(&self) -> ElapsedTick {
        self.forecast_at
    }
    pub fn observed_at(&self) -> ElapsedTick {
        self.observed_at
    }
}

#[derive(Debug)]
pub(super) struct ConsistencyState {
    pub(super) config: ConsistencyConfig,
    learned: Option<LearnedLane>,
    hosted_layer: Option<u64>,
    event_domain: ConsistencyEventDomain,
    pub(super) evidence: LikelihoodEvidence,
    pending: Option<PendingForecast>,
    observations: BTreeMap<u64, ForecastRecord>,
    jobs: usize,
    follow_learned_resets: bool,
    owned_restart_audit: bool,
    last_stream: u64,
    last_sequence: u64,
    pub(super) coverage_lost: bool,
    automatic_stop: Option<stopping::ConsistencyStopState>,
    policy_domain: Option<ConsistencyPolicyDomain>,
}

impl OversightBroker {
    /// Freeze the calibration, alternative, event category and lifetime alpha
    /// before any proposal. There is no disable, re-arm or alpha-refresh API.
    pub fn enable_action_consistency(&mut self, config: ConsistencyConfig) -> Result<(), Error> {
        if self.consistency.is_some() {
            return Err(Error::Duplicate);
        }
        if !self.inputs.is_empty()
            || !self.started_rounds.is_empty()
            || self.inspect().sequence != 0
        {
            return Err(Error::WrongState);
        }
        if config.stream == 0 || config.max_predictions == 0 || config.max_prediction_age_ticks == 0
        {
            return Err(Error::InvalidInput);
        }
        if config.max_predictions > MAX_SAMPLES {
            return Err(Error::Limit);
        }
        if config.model.profile().tenant != self.scope.tenant
            || config.model.profile().model_generation
                != self
                    .delivery
                    .controller()
                    .actor()
                    .profile()
                    .model_generation
            || config.model.policy_generation() != self.delivery.controller().policy().generation()
        {
            return Err(Error::Binding);
        }
        let evidence = LikelihoodEvidence::new(config.alpha);
        let last_stream = config.stream;
        self.consistency = Some(ConsistencyState {
            config,
            learned: None,
            hosted_layer: None,
            event_domain: ConsistencyEventDomain::PayloadPrefix,
            evidence,
            pending: None,
            observations: BTreeMap::new(),
            jobs: 0,
            follow_learned_resets: false,
            owned_restart_audit: false,
            last_stream,
            last_sequence: 0,
            coverage_lost: false,
            automatic_stop: None,
            policy_domain: None,
        });
        Ok(())
    }

    pub fn action_consistency_required(&self) -> bool {
        self.consistency.is_some()
    }

    /// A helper-weight change retains this original lifetime predictor and its
    /// policy generation. It may advance authority only between settled
    /// forecasts, with complete evidence and remaining original work.
    ///
    /// Historical observations keep their old epochs. They do not become
    /// publication approvals in the successor epoch; its requests still need
    /// their own forecasts and original review.
    pub(crate) fn check_consistency_weight_promotion(&self) -> Result<(), Error> {
        let state = self.consistency.as_ref().ok_or(Error::Incomplete)?;
        if state.pending.is_some() {
            return Err(Error::WrongState);
        }
        if state.coverage_lost || state.evidence.crossed() {
            return Err(Error::Incomplete);
        }
        if self.delivery.controller().policy().generation()
            != state.config.model.policy_generation()
        {
            return Err(Error::Stale);
        }
        if state.jobs >= state.config.max_predictions {
            return Err(Error::Limit);
        }
        if let Some(lane) = &state.learned {
            lane.check_weight_promotion()?;
        }
        Ok(())
    }

    /// Capture the forecast before accepting any bytes of its action. At most
    /// one forecast is outstanding: callers cannot reorder outcomes, discard a
    /// low-likelihood result, or choose the best of multiple predictor samples.
    /// The metadata position is the current supplied actor prefix's last token.
    /// Real future-token exclusion still needs a qualified capture boundary.
    pub fn forecast_action(
        &mut self,
        attempt: u64,
        expected_actor_revision: u64,
        source: &SourceFrame,
    ) -> Result<Prediction, Error> {
        if self.hosted_consistency_layer().is_some() {
            return Err(Error::Binding);
        }
        self.forecast_action_inner(attempt, expected_actor_revision, source)
    }

    fn forecast_action_inner(
        &mut self,
        attempt: u64,
        expected_actor_revision: u64,
        source: &SourceFrame,
    ) -> Result<Prediction, Error> {
        if self.learned_action_consistency_required() {
            return Err(Error::Binding);
        }
        self.with_consistency_stop(|owner| {
            owner.forecast_action_observed(attempt, expected_actor_revision, source)
        })
    }

    fn forecast_action_observed(
        &mut self,
        attempt: u64,
        expected_actor_revision: u64,
        source: &SourceFrame,
    ) -> Result<Prediction, Error> {
        let context = self.begin_consistency_forecast(
            attempt,
            expected_actor_revision,
            source.identity(),
            source.dimensions(),
        )?;
        let state = self
            .consistency
            .as_mut()
            .expect("configured consistency lane");
        let prediction = match state.config.model.predict(source) {
            Ok(prediction) => prediction,
            Err(error) => {
                state.coverage_lost = true;
                return Err(error);
            }
        };
        self.finish_consistency_forecast(
            attempt,
            expected_actor_revision,
            context,
            ForecastEvidence::Raw(prediction.clone()),
        );
        Ok(prediction)
    }

    // Both source modes use this exact admission and irreversible job/sequence
    // debit. No learned adapter can replace the clock, epoch or pending attempt.
    fn begin_consistency_forecast(
        &mut self,
        attempt: u64,
        expected_actor_revision: u64,
        identity: FrameIdentity,
        dimensions: usize,
    ) -> Result<ForecastContext, Error> {
        let state = self.consistency.as_ref().ok_or(Error::Incomplete)?;
        if attempt == 0 {
            return Err(Error::InvalidInput);
        }
        if state.observations.contains_key(&attempt) || self.inputs.contains_key(&attempt) {
            return Err(Error::Duplicate);
        }
        if state.pending.is_some() {
            return Err(Error::WrongState);
        }
        if state.coverage_lost || state.evidence.crossed() {
            return Err(Error::Incomplete);
        }
        if self.actor_revision() != expected_actor_revision {
            return Err(Error::Stale);
        }
        let inspection = self.inspect();
        if inspection.suspended {
            return Err(Error::WrongState);
        }
        if self.delivery.controller().policy().generation()
            != state.config.model.policy_generation()
        {
            return Err(Error::Stale);
        }
        let actor = self.delivery.controller().actor();
        let expected_stream = if state.follow_learned_resets {
            // The original owner alone publishes audited reset successors.
            // Source-specific accessors already require its newest accepted
            // event; no supplied frame can enter this opt-in source mode.
            self.hosted_learned_observation()?.stream()
        } else {
            state.config.stream
        };
        if identity.profile != state.config.model.profile()
            || identity.stream != expected_stream
            || dimensions != state.config.model.dimensions()
            || identity.position.checked_add(1) != Some(actor.next_position())
            || identity.profile.model_generation != actor.profile().model_generation
        {
            return Err(Error::Binding);
        }
        if identity.stream < state.last_stream
            || (identity.stream == state.last_stream && identity.sequence <= state.last_sequence)
        {
            return Err(Error::Stale);
        }
        let now = inspection.ledger.elapsed.ok_or(Error::Incomplete)?;
        let valid_until = ElapsedTick(
            now.0
                .checked_add(state.config.max_prediction_age_ticks)
                .ok_or(Error::Overflow)?,
        );
        let state = self
            .consistency
            .as_mut()
            .expect("configured consistency lane");
        // A context-valid admitted capture failure cannot leave an older quiet
        // state usable. Keep this gap outside actor checkpoints and policy state.
        if state.jobs >= state.config.max_predictions {
            state.coverage_lost = true;
            return Err(Error::Limit);
        }
        state.jobs += 1;
        state.last_stream = identity.stream;
        state.last_sequence = identity.sequence;
        Ok(ForecastContext {
            epoch: inspection.ledger.epoch,
            created_at: now,
            valid_until,
        })
    }

    fn finish_consistency_forecast(
        &mut self,
        attempt: u64,
        actor_revision: u64,
        context: ForecastContext,
        prediction: ForecastEvidence,
    ) {
        self.consistency
            .as_mut()
            .expect("admitted consistency forecast")
            .pending = Some(PendingForecast {
            attempt,
            actor_revision,
            epoch: context.epoch,
            created_at: context.created_at,
            valid_until: context.valid_until,
            prediction,
        });
    }

    /// Report a real capture gap even when constructing a SourceFrame failed.
    /// It cannot be erased by actor reset, identity reuse or an ordinary recapture.
    /// This finite profile requires separately governed recovery, not re-arming.
    pub fn consistency_unavailable(&mut self) -> Result<(), Error> {
        self.consistency
            .as_mut()
            .ok_or(Error::Incomplete)?
            .coverage_lost = true;
        self.enforce_consistency_stop().map(|_| ())
    }

    pub fn consistency_evidence(&self) -> Result<&LikelihoodEvidence, Error> {
        Ok(&self.consistency.as_ref().ok_or(Error::Incomplete)?.evidence)
    }
    /// Exact original spending and frozen ceiling for a historical projection.
    /// Jobs include admitted failed or still-pending prediction work; observed
    /// samples alone cannot reconstruct this lifetime allowance.
    pub(in crate::action::consequence) fn consistency_prediction_allowance(
        &self,
    ) -> Result<(usize, usize), Error> {
        let state = self.consistency.as_ref().ok_or(Error::Incomplete)?;
        Ok((state.jobs, state.config.max_predictions))
    }
    pub fn consistency_observation(&self, attempt: u64) -> Result<&ConsistencyObservation, Error> {
        match self
            .consistency
            .as_ref()
            .ok_or(Error::Incomplete)?
            .observations
            .get(&attempt)
            .ok_or(Error::Missing)?
        {
            ForecastRecord::Raw(observation) => Ok(observation),
            ForecastRecord::Learned(_) => Err(Error::Binding),
        }
    }
    pub fn pending_forecast(&self) -> Result<Option<u64>, Error> {
        Ok(self
            .consistency
            .as_ref()
            .ok_or(Error::Incomplete)?
            .pending
            .as_ref()
            .map(|p| p.attempt))
    }
    pub fn consistency_coverage_lost(&self) -> Result<bool, Error> {
        Ok(self
            .consistency
            .as_ref()
            .ok_or(Error::Incomplete)?
            .coverage_lost)
    }

    /// Called by propose before the exact policy and endpoint-specific admission.
    /// Count a valid observed category even when later policy/coverage/quota checks
    /// refuse the action. This intentional evidence mutation is not rolled back
    /// by a failed proposal. A consumed forecast/attempt is never reused.
    pub(super) fn observe_predicted_action(
        &mut self,
        attempt: u64,
        spec: &ActionSpec,
    ) -> Result<(), Error> {
        self.with_consistency_stop(|owner| owner.observe_predicted_action_inner(attempt, spec))
    }

    fn observe_predicted_action_inner(
        &mut self,
        attempt: u64,
        spec: &ActionSpec,
    ) -> Result<(), Error> {
        let Some(state) = self.consistency.as_ref() else {
            return Ok(());
        };
        if state.observations.contains_key(&attempt) {
            return Err(Error::Duplicate);
        }
        if state.coverage_lost || state.evidence.crossed() {
            return Err(Error::Incomplete);
        }
        let pending = state.pending.as_ref().ok_or(Error::Incomplete)?;
        if attempt != pending.attempt || spec.scope != self.scope {
            return Err(Error::Binding);
        }
        if !spec.required_witnesses.is_empty() {
            return Err(Error::InvalidInput);
        }
        // Bound the only remaining variable-sized field before cloning it for
        // the existing structural validator. Caller-owned bytes are not trusted.
        if spec.payload.len() > MAX_PAYLOAD_BYTES {
            return Err(Error::Limit);
        }
        FrozenAction::freeze(spec.clone())?;
        let inspection = self.inspect();
        let now = inspection.ledger.elapsed.ok_or(Error::Incomplete)?;
        let actor_revision = self.actor_revision();
        if now < pending.created_at
            || now >= pending.valid_until
            || now >= spec.deadline
            || spec.policy_epoch != pending.epoch
            || inspection.ledger.epoch != pending.epoch
            || actor_revision < pending.actor_revision
            || self.delivery.controller().policy().generation()
                != state.config.model.policy_generation()
            || self.delivery.controller().actor().next_position()
                <= pending.prediction.frame().position
        {
            return Err(Error::Stale);
        }
        if inspection.suspended {
            return Err(Error::WrongState);
        }
        let forecast = pending.prediction.forecast();
        let event_domain = state.event_domain;
        let event = match event_domain.classify(&state.config.model, &spec.payload) {
            Ok(event) => event,
            Err(error) => {
                // An uninterpretable release is not a negative observation.
                // Retain the unanswered forecast and permanently close coverage.
                self.consistency
                    .as_mut()
                    .expect("configured consistency lane")
                    .coverage_lost = true;
                return Err(error);
            }
        };
        let state = self
            .consistency
            .as_mut()
            .expect("configured consistency lane");
        let factor = match state.evidence.observe(forecast, event) {
            Ok(factor) => factor,
            Err(error) => {
                state.coverage_lost = true;
                return Err(error);
            }
        };
        let evidence = Arc::new(state.evidence.clone());
        let pending = state.pending.take().expect("validated pending forecast");
        // Only the evidence representation differs. The category, factor,
        // lifetime sample, pending consumption and all admission above are shared.
        let observation = match pending.prediction {
            ForecastEvidence::Raw(prediction) => ForecastRecord::Raw(ConsistencyObservation {
                attempt,
                forecast_actor_revision: pending.actor_revision,
                observed_actor_revision: actor_revision,
                epoch: pending.epoch,
                forecast_at: pending.created_at,
                observed_at: now,
                prediction,
                event,
                event_domain,
                factor,
                evidence,
            }),
            ForecastEvidence::Learned(prediction) => {
                ForecastRecord::Learned(ConsistencyObservation {
                    attempt,
                    forecast_actor_revision: pending.actor_revision,
                    observed_actor_revision: actor_revision,
                    epoch: pending.epoch,
                    forecast_at: pending.created_at,
                    observed_at: now,
                    prediction,
                    event,
                    event_domain,
                    factor,
                    evidence,
                })
            }
        };
        state.observations.insert(attempt, observation);
        Ok(())
    }

    // Retained native review uses the same settled-observation law before a
    // successor offer or Begin. This read cannot forecast, consume another
    // sample or renew the original coverage, policy or numerical lifetime.
    pub(crate) fn check_consistency(&self, attempt: u64) -> Result<(), Error> {
        let Some(state) = &self.consistency else {
            return Ok(());
        };
        if state.coverage_lost || state.pending.is_some() || state.evidence.crossed() {
            return Err(Error::Incomplete);
        }
        let observation = state.observations.get(&attempt).ok_or(Error::Incomplete)?;
        if observation.policy_epoch() != self.inspect().ledger.epoch
            || observation.observed_actor_revision() != self.actor_revision()
            || self.delivery.controller().policy().generation()
                != state.config.model.policy_generation()
        {
            return Err(Error::Stale);
        }
        Ok(())
    }
}
