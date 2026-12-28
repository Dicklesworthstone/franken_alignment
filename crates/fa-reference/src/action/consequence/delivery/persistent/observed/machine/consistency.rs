//! Use the original predictor, sequential process and proposal authority.
mod pre_output;
use super::super::super::requests::MAX_FILE_REQUESTS;
use super::super::consistency::{ConsistencyEvent, FileConsistencySnapshot};
use super::super::{BaseEvent, Event};
use super::{Machine, Transition};
use crate::Error;

impl Machine {
    pub(in super::super) fn preflight_consistency(&self, event: &Event) -> Result<(), Error> {
        if let Event::TextMessage(request, snapshot) = event {
            let original = self.decoder_text_message_event(request, snapshot)?;
            return self.preflight_consistency(&original);
        }
        self.check_consistency_route(event)?;
        if let Event::Consistency(
            ConsistencyEvent::ForecastRequest(request, ..)
            | ConsistencyEvent::ForecastHostedRequest(request, ..)
            | ConsistencyEvent::ForecastLearnedRequest(request, ..)
            | ConsistencyEvent::ForecastOwnedLearnedRequest(request, ..),
        ) = event
        {
            self.preflight_forecast_request(*request)?;
        }
        if self.consistency.is_none() {
            return Ok(());
        }
        if matches!(
            event,
            Event::Consistency(
                ConsistencyEvent::Forecast(..)
                    | ConsistencyEvent::ForecastRequest(..)
                    | ConsistencyEvent::ForecastHosted(..)
                    | ConsistencyEvent::ForecastHostedRequest(..)
                    | ConsistencyEvent::ForecastLearned(..)
                    | ConsistencyEvent::ForecastLearnedRequest(..)
                    | ConsistencyEvent::ForecastOwnedLearned(..)
                    | ConsistencyEvent::ForecastOwnedLearnedRequest(..)
            ) | Event::Core(BaseEvent::Propose(..) | BaseEvent::SubmitRequest(..))
        ) {
            self.check_decoder_admission(event)?;
            if !self.clock_ready {
                return Err(Error::Incomplete);
            }
            if self.broker.stop_receipt().is_some() {
                return Err(Error::WrongState);
            }
        }
        if let Event::Core(BaseEvent::SubmitRequest(request, spec, _)) = event {
            // This is the original side-effect-free allocator preflight, before
            // poisoning for a NEW observed action. It does not reserve an ID.
            self.requests.prepare(
                *request,
                spec,
                self.scope,
                &self.broker.inspect(),
                self.broker.stop_receipt().is_some(),
            )?;
        }
        Ok(())
    }
    pub(super) fn apply_consistency(
        &mut self,
        event: &ConsistencyEvent,
    ) -> Result<Transition, Error> {
        match event {
            ConsistencyEvent::Enable(config) => {
                if self.consistency.is_some() {
                    return Err(Error::Duplicate);
                }
                if !self.actions.is_empty()
                    || self.requests.len() != 0
                    || !self.sessions.is_empty()
                    || self.broker.stop_receipt().is_some()
                    // See `enable_judge_memory`: the two cannot be combined.
                    || self.judge_memory().is_some()
                {
                    return Err(Error::WrongState);
                }
                let domain = config.policy_domain();
                if domain.is_some()
                    && self
                        .learned_contract()
                        .and_then(|recipe| recipe.required_pre_output_forecast())
                        != Some(config.as_ref())
                {
                    return Err(Error::Binding);
                }
                self.broker.enable_action_consistency(config.build()?)?;
                if let Some(domain) = domain {
                    self.broker.enable_consistency_policy_domain(domain)?;
                }
                if let Some(layer) = config.hosted_residual_layer() {
                    self.broker.require_hosted_action_consistency(layer)?;
                }
                if let Some(profile) = config.stream_message_profile() {
                    self.broker.require_stream_message_consistency(profile)?;
                }
                if let Some(policy) = config.terminal_stop_policy() {
                    self.broker.enable_consistency_stop(policy)?;
                }
                if !self.publication_guard {
                    self.enable_publication_guard()?;
                }
                self.consistency = Some(config.clone());
                Ok(Transition::Unit)
            }
            ConsistencyEvent::EnableLearned(binding) => {
                let config = binding.runtime()?;
                if self.consistency.is_some() {
                    return Err(Error::Duplicate);
                }
                if !self.actions.is_empty()
                    || self.requests.len() != 0
                    || !self.sessions.is_empty()
                    || self.broker.stop_receipt().is_some()
                {
                    return Err(Error::WrongState);
                }
                let domain = config.consistency().policy_domain();
                if domain.is_some()
                    && self
                        .learned_contract()
                        .and_then(|recipe| recipe.required_owned_pre_output_forecast())
                        != Some(config)
                {
                    return Err(Error::Binding);
                }
                if config.uses_owned_generation() {
                    self.broker
                        .enable_owned_learned_action_consistency_with_limits(
                            config.native()?,
                            config.lifetime_budget(),
                            config.max_retained_source_bytes(),
                        )?;
                } else {
                    self.broker.enable_learned_action_consistency_with_limits(
                        config.native()?,
                        config.lifetime_budget(),
                        config.max_retained_source_bytes(),
                    )?;
                }
                if let Some(domain) = domain {
                    self.broker.enable_consistency_policy_domain(domain)?;
                }
                if let Some(profile) = config.consistency().stream_message_profile() {
                    self.broker.require_stream_message_consistency(profile)?;
                }
                if let Some(policy) = config.consistency().terminal_stop_policy() {
                    self.broker.enable_consistency_stop(policy)?;
                }
                if !self.publication_guard {
                    self.enable_publication_guard()?;
                }
                self.consistency = Some(std::rc::Rc::new(config.consistency().clone()));
                self.learned_consistency = Some(std::rc::Rc::new(config.clone()));
                Ok(Transition::Unit)
            }
            ConsistencyEvent::ForecastLearned(attempt, revision, row, source) => {
                if !self.clock_ready || self.decoder_paused() {
                    return Err(Error::Incomplete);
                }
                if self.broker.stop_receipt().is_some() {
                    return Err(Error::WrongState);
                }
                let result = self.broker.forecast_learned_action(
                    *attempt,
                    *revision,
                    source.runtime()?,
                    *row,
                );
                source.verify_outcome(&result, &self.broker)?;
                Ok(Transition::LearnedConsistencyForecast(Box::new(result)))
            }
            ConsistencyEvent::ForecastLearnedRequest(request, revision, row, source) => {
                let attempt = self.preflight_forecast_request(*request)?;
                let result = self.broker.forecast_learned_action(
                    attempt,
                    *revision,
                    source.runtime()?,
                    *row,
                );
                // A completed numerical refusal is Ok(report), NOT a forecast.
                if result
                    .as_ref()
                    .is_ok_and(|report| report.prediction().is_ok())
                {
                    self.consistency_request = Some((*request, attempt));
                }
                source.verify_outcome(&result, &self.broker)?;
                Ok(Transition::LearnedConsistencyForecast(Box::new(result)))
            }
            ConsistencyEvent::ForecastOwnedLearned(attempt, revision, saved) => {
                if !self.clock_ready || self.decoder_paused() {
                    return Err(Error::Incomplete);
                }
                if self.broker.stop_receipt().is_some() {
                    return Err(Error::WrongState);
                }
                let result = self
                    .broker
                    .forecast_owned_learned_action(*attempt, *revision);
                super::super::consistency::learned::owned::verify_witness(
                    saved.as_deref(),
                    &result,
                    &self.broker,
                )?;
                Ok(Transition::LearnedConsistencyForecast(Box::new(result)))
            }
            ConsistencyEvent::ForecastOwnedLearnedRequest(request, revision, saved) => {
                let attempt = self.preflight_forecast_request(*request)?;
                let result = self
                    .broker
                    .forecast_owned_learned_action(attempt, *revision);
                if result
                    .as_ref()
                    .is_ok_and(|report| report.prediction().is_ok())
                {
                    self.consistency_request = Some((*request, attempt));
                }
                super::super::consistency::learned::owned::verify_witness(
                    saved.as_deref(),
                    &result,
                    &self.broker,
                )?;
                Ok(Transition::LearnedConsistencyForecast(Box::new(result)))
            }
            ConsistencyEvent::Forecast(attempt, revision, frame) => {
                if !self.clock_ready || self.decoder_paused() {
                    return Err(Error::Incomplete);
                }
                if self.broker.stop_receipt().is_some() {
                    return Err(Error::WrongState);
                }
                // A native Err can consume a prediction job or record coverage
                // loss. It is a committed outcome, not a discarded candidate.
                Ok(Transition::ConsistencyForecast(Box::new(
                    self.broker.forecast_action(*attempt, *revision, frame),
                )))
            }
            ConsistencyEvent::ForecastRequest(request, revision, frame) => {
                let attempt = self.preflight_forecast_request(*request)?;
                let result = self.broker.forecast_action(attempt, *revision, frame);
                if result.is_ok() {
                    self.consistency_request = Some((*request, attempt));
                }
                Ok(Transition::ConsistencyForecast(Box::new(result)))
            }
            ConsistencyEvent::ForecastHosted(attempt, revision) => {
                if !self.clock_ready || self.decoder_paused() {
                    return Err(Error::Incomplete);
                }
                if self.broker.stop_receipt().is_some() {
                    return Err(Error::WrongState);
                }
                Ok(Transition::ConsistencyForecast(Box::new(
                    self.broker.forecast_hosted_action(*attempt, *revision),
                )))
            }
            ConsistencyEvent::ForecastHostedRequest(request, revision) => {
                let attempt = self.preflight_forecast_request(*request)?;
                let result = self.broker.forecast_hosted_action(attempt, *revision);
                if result.is_ok() {
                    self.consistency_request = Some((*request, attempt));
                }
                Ok(Transition::ConsistencyForecast(Box::new(result)))
            }
            ConsistencyEvent::Expire(deadline, at) => {
                // Early/obsolete input timers cannot change historical time or
                // censor a different forecast, including during semantic replay.
                if !self.broker.check_consistency_deadline(*deadline, *at)? {
                    return Err(Error::Stale);
                }
                self.observe(*at)?;
                // A native stop failure still leaves lost coverage. Commit that
                // result separately from an unacknowledged storage failure.
                Ok(Transition::ConsistencyExpired(
                    self.broker.expire_consistency_deadline(*deadline),
                ))
            }
            ConsistencyEvent::Unavailable => {
                self.broker.consistency_unavailable()?;
                Ok(Transition::Unit)
            }
        }
    }

    pub(in super::super) fn consistency_snapshot(
        &self,
        revision: u64,
    ) -> Result<FileConsistencySnapshot, Error> {
        Ok(FileConsistencySnapshot {
            journal_revision: revision,
            evidence: self.broker.consistency_evidence()?.clone(),
            pending_attempt: self.broker.pending_forecast()?,
            coverage_lost: self.broker.consistency_coverage_lost()?,
        })
    }

    /// Route binding is checked before any action observation and on replay.
    /// No unrelated request or trusted raw proposal may consume a keyed forecast.
    pub(super) fn check_consistency_route(&self, event: &Event) -> Result<(), Error> {
        self.check_pre_output_route(event)?;
        // An owned archive cannot acquire a stand-in capture through any legacy
        // event. Conversely, owned events cannot relabel a supplied-source lane.
        let owned = self.broker.owned_learned_consistency_required();
        if owned
            && matches!(
                event,
                Event::Consistency(
                    ConsistencyEvent::Forecast(..)
                        | ConsistencyEvent::ForecastRequest(..)
                        | ConsistencyEvent::ForecastHosted(..)
                        | ConsistencyEvent::ForecastHostedRequest(..)
                        | ConsistencyEvent::ForecastLearned(..)
                        | ConsistencyEvent::ForecastLearnedRequest(..)
                )
            )
        {
            return Err(Error::Binding);
        }
        if !owned
            && matches!(
                event,
                Event::Consistency(
                    ConsistencyEvent::ForecastOwnedLearned(..)
                        | ConsistencyEvent::ForecastOwnedLearnedRequest(..)
                )
            )
        {
            return Err(Error::Binding);
        }
        let Some((request, attempt)) = self.consistency_request else {
            return Ok(());
        };
        match event {
            Event::Core(BaseEvent::Propose(..)) => Err(Error::Binding),
            Event::Core(BaseEvent::SubmitRequest(key, ..)) => {
                if *key != request || self.requests.next_attempt(&self.broker.inspect())? != attempt
                {
                    return Err(Error::Binding);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn preflight_forecast_request(&self, request: u64) -> Result<u64, Error> {
        if self.consistency.is_none() || !self.clock_ready || self.decoder_paused() {
            return Err(Error::Incomplete);
        }
        if request == 0 {
            return Err(Error::InvalidInput);
        }
        match self.requests.status(request) {
            Ok(_) => return Err(Error::Duplicate),
            Err(Error::Missing) => {}
            Err(error) => return Err(error),
        }
        if self.consistency_request.is_some() || self.broker.pending_forecast()?.is_some() {
            return Err(Error::WrongState);
        }
        let control = self.broker.inspect();
        if control.suspended || self.broker.stop_receipt().is_some() {
            return Err(Error::WrongState);
        }
        if self.requests.len() >= MAX_FILE_REQUESTS {
            return Err(Error::Limit);
        }
        self.requests.next_attempt(&control)
    }

    pub(super) fn finish_consistency_request(
        &mut self,
        request: u64,
        attempt: u64,
    ) -> Result<(), Error> {
        if self.consistency_request != Some((request, attempt)) {
            return Ok(());
        }
        match self.broker.pending_forecast()? {
            None => self.consistency_request = None,
            Some(id) if id == attempt => {
                // The original request is now terminal NotAdmitted without a
                // usable observation (e.g. expiry). Its pending outcome cannot
                // be recycled under another key or retried into a new sample.
                self.broker.consistency_unavailable()?;
            }
            Some(_) => return Err(Error::Binding),
        }
        Ok(())
    }

    pub(super) fn recover_consistency(&mut self) -> Result<(), Error> {
        // An outstanding forecast has an unknown outcome. Losing it must not
        // select a convenient subsequence or mint a fresh lifetime error budget.
        // Preserve the native pending record and its permanent coverage-loss
        // latch. A fully observed quiet history needs only fresh future forecasts.
        if self.consistency.is_some() && self.broker.pending_forecast()?.is_some() {
            self.broker.consistency_unavailable()?;
        }
        Ok(())
    }
}
