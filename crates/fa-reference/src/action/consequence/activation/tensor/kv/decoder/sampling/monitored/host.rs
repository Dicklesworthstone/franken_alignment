//! Private conservation at the broker's paired containment reset. Historical
//! counters describe the restored original timeline; its remaining allowance
//! must also account for work spent on the continuation being abandoned.
use super::{GenerationBudget, GenerationTelemetryBudget, LearnedGeneration};
use crate::Error;
use std::rc::Rc;

impl LearnedGeneration {
    /// Private continuation of one already admitted finite sampled run. The
    /// owning stream must first establish its receipt-confirmed message cut.
    /// No prompt, sampler, token ceiling, numerical or telemetry budget changes.
    pub(crate) fn check_host_message_continuation(&self) -> Result<(), Error> {
        let super::GenerationStatus::Finished(super::GenerationStop::StopToken(token)) =
            self.status
        else {
            return Err(Error::WrongState);
        };
        if !self.spec.stop_tokens().contains(&token)
            || self.samples.last().map(|sample| sample.token) != Some(token)
        {
            return Err(Error::Binding);
        }
        if self.samples.len() >= self.spec.max_new_tokens()
            || self.work.admitted_tokens >= self.estimate.audited_positions as u64
        {
            return Err(Error::Limit);
        }
        let next = self.model.estimate(self.position() as usize, 1)?;
        let products = self
            .work
            .reserved_decoder_products
            .checked_add(next.scalar_products()?)
            .ok_or(Error::Overflow)?;
        let scores = self
            .work
            .reserved_vocabulary_scores
            .checked_add(self.spec.sampling().policy.vocabulary() as u64)
            .ok_or(Error::Overflow)?;
        if products > self.budget.decoder_products || scores > self.budget.vocabulary_scores {
            return Err(Error::Limit);
        }
        self.telemetry_budget
            .allowance(self.telemetry_work, self.guard.policy())?;
        Ok(())
    }

    pub(crate) fn continue_host_message(&mut self) -> Result<(), Error> {
        self.check_host_message_continuation()?;
        self.status = super::GenerationStatus::Generating;
        Ok(())
    }

    /// True from that continuation until the next token: the run is active, and
    /// its last event is still the stop that ended the message before.
    pub(super) fn at_continued_message_start(&self) -> bool {
        self.status == super::GenerationStatus::Generating
            && self.last_event.as_ref().is_some_and(|event| {
                matches!(
                    event.status(),
                    super::GenerationStatus::Finished(super::GenerationStop::StopToken(_))
                )
            })
    }

    /// Check the predictor's residual contract against THIS immutable model.
    /// This exposes neither parameters nor a mutable numerical owner and does
    /// no inference. The supervising broker separately binds stream and lifetime.
    pub(crate) fn check_host_forecast_residual(
        &self,
        layer: u64,
        profile: crate::action::consequence::activation::CaptureProfile,
        dimensions: usize,
    ) -> Result<(), Error> {
        let contract = self.model.residual_contract(layer)?;
        if contract.profile() != profile || contract.dimensions() != dimensions {
            return Err(Error::Binding);
        }
        Ok(())
    }

    /// Inspect immutable parameters from THIS original generation. The existing
    /// identity engine owns fresh anchor sessions, never this live KV or sampler.
    /// Only the crate's supervised owner can select this source; no model getter
    /// or untrusted archive-to-probe constructor is introduced here.
    pub(crate) fn host_identity_probe(
        &self,
        passport: &crate::action::consequence::activation::identity::ModelPassport,
        measurement_sequence: u64,
        budget: crate::action::consequence::activation::tensor::kv::decoder::DecoderBudget,
    ) -> Result<
        crate::action::consequence::activation::identity::decoder::DecoderIdentityProbe,
        Error,
    > {
        crate::action::consequence::activation::identity::decoder::DecoderIdentityProbe::new(
            self.model.clone(),
            passport,
            measurement_sequence,
            budget,
        )
    }

    /// Only a sealed, freshly audited restart reaches this seam. Restrict every
    /// remaining ceiling before the original authority transition. Repeating a
    /// rewind, including to an older checkpoint, never restores spent allowance.
    pub(crate) fn conserve_host_continuation_budget(&mut self, live: &Self) -> Result<(), Error> {
        if !Rc::ptr_eq(&self.model.data, &live.model.data)
            || self.evaluation_origin() != live.evaluation_origin()
            || self.spec.prompt() != live.spec.prompt()
            || self.spec.max_new_tokens() != live.spec.max_new_tokens()
            || self.spec.stop_tokens() != live.spec.stop_tokens()
            || self.spec.sampling().policy != live.spec.sampling().policy
            || self.spec.sampling().stream != live.spec.sampling().stream
            || self.spec.sampling().seed != live.spec.sampling().seed
        {
            return Err(Error::Binding);
        }
        let budget = GenerationBudget {
            decoder_products: conserve(
                self.work.reserved_decoder_products,
                self.budget.decoder_products,
                live.work.reserved_decoder_products,
                live.budget.decoder_products,
            )?,
            vocabulary_scores: conserve(
                self.work.reserved_vocabulary_scores,
                self.budget.vocabulary_scores,
                live.work.reserved_vocabulary_scores,
                live.budget.vocabulary_scores,
            )?,
        };
        let saved = self.telemetry_work;
        let spent = live.telemetry_work;
        let ceiling = self.telemetry_budget;
        let current = live.telemetry_budget;
        macro_rules! remaining {
            ($field:ident) => {
                conserve(saved.$field, ceiling.$field, spent.$field, current.$field)?
            };
        }
        let telemetry = GenerationTelemetryBudget {
            compression_source_values: remaining!(compression_source_values),
            compression_encoded_bytes: remaining!(compression_encoded_bytes),
            compression_work_units: remaining!(compression_work_units),
            source_check_values: remaining!(source_check_values),
            source_check_encoded_bytes: remaining!(source_check_encoded_bytes),
            source_check_reconstruction_products: remaining!(source_check_reconstruction_products),
            monitor_encoded_bytes: remaining!(monitor_encoded_bytes),
            monitor_probe_coordinates: remaining!(monitor_probe_coordinates),
            monitor_reconstruction_products: remaining!(monitor_reconstruction_products),
            monitor_materialized_values: remaining!(monitor_materialized_values),
            monitor_refinements: remaining!(monitor_refinements),
        };
        // Do not replace historical work with lifetime totals: the checkpoint's
        // token/sample/cache invariants require the exact original prefix work.
        self.budget = budget;
        self.telemetry_budget = telemetry;
        Ok(())
    }
}

fn conserve(
    saved_spend: u64,
    saved_ceiling: u64,
    live_spend: u64,
    live_ceiling: u64,
) -> Result<u64, Error> {
    if saved_spend > live_spend {
        return Err(Error::Binding);
    }
    let saved_remaining = saved_ceiling
        .checked_sub(saved_spend)
        .ok_or(Error::Binding)?;
    let live_remaining = live_ceiling.checked_sub(live_spend).ok_or(Error::Binding)?;
    saved_spend
        .checked_add(saved_remaining.min(live_remaining))
        .ok_or(Error::Overflow)
}
