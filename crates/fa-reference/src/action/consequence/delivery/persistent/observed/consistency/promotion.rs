//! Paid control replay accepts only the predictor pinned by the ORIGINAL
//! learned recipe. No standalone lane, supplied capture or replacement predictor
//! can satisfy this custody check. Each operation retains its own eligibility.
use super::{FileOversight, JournalError};
use crate::Error;
use crate::action::consequence::oversight::learned_source::LearnedAvailability;
use crate::action::consequence::gate::containment::session::policy::Policy;
use super::super::Machine;

impl FileOversight {
    /// Check immutable replay custody without changing or judging the forecast's
    /// current outcome. Accounting can retain an unanswered, exhausted or lost
    /// forecast; this check supplies no observation, future job or effect right.
    pub(crate) fn check_recipe_forecast_replay(&self) -> Result<(), JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(self.machine.check_recipe_forecast_replay()?)
    }

    pub(crate) fn policy_forecast_domain_configured(&self) -> bool {
        self.machine.broker.consistency_policy_domain().is_some()
    }

    pub(crate) fn check_policy_forecast_replay(&self, candidate: &Policy) -> Result<(), JournalError> {
        if self.fault.is_some() { return Err(JournalError::Unavailable); }
        Ok(self.machine.check_policy_forecast_replay(candidate)?)
    }

    pub(crate) fn check_credibility_forecast_replay(&self) -> Result<(), JournalError> {
        self.check_recipe_forecast_replay()?;
        let machine = &self.machine;
        if machine.learned_paused() || machine.pending_learned_step().is_some() {
            return Err(Error::Incomplete.into());
        }
        let numerical = machine.broker.hosted_learned_generation()?;
        if numerical.host_failure.is_some() || numerical.availability != LearnedAvailability::Ready {
            return Err(Error::Incomplete.into());
        }
        machine.broker.check_consistency_weight_promotion()?;
        Ok(())
    }
}

impl Machine {
    fn check_recipe_forecast_replay(&self) -> Result<(), Error> {
        let recipe = self.learned_contract().ok_or(Error::Binding)?;
        match (
            recipe.required_pre_output_forecast(),
            recipe.required_owned_pre_output_forecast(),
        ) {
            (Some(raw), None)
                if raw.requires_pre_output_forecast()
                    && raw.hosted_residual_layer().is_some()
                    && self.consistency.as_deref() == Some(raw)
                    && self.learned_consistency.is_none()
                    && !self.broker.owned_learned_consistency_required() => {}
            (None, Some(owned))
                if owned.requires_pre_output_forecast()
                    && owned.uses_owned_generation()
                    && self.consistency.as_deref() == Some(owned.consistency())
                    && self.learned_consistency.as_deref() == Some(owned)
                    && self.broker.owned_learned_consistency_required() => {}
            _ => return Err(Error::Binding),
        }
        Ok(())
    }

    pub(in super::super) fn check_policy_forecast_replay(&self, candidate: &Policy) -> Result<(), Error> {
        // Legacy direct promotion records must keep their original semantics:
        // the old predictor stays stale. Only an explicit domain opts into the
        // stronger settled/custody law and active model rebinding.
        if self.broker.consistency_policy_domain().is_none() { return Ok(()); }
        self.check_recipe_forecast_replay()?;
        if self.learned_paused() || self.pending_learned_step().is_some()
            || self.pending_learned_reset().is_some()
        {
            return Err(Error::Incomplete);
        }
        let numerical = self.broker.hosted_learned_generation()?;
        if numerical.host_failure.is_some() || numerical.availability != LearnedAvailability::Ready {
            return Err(Error::Incomplete);
        }
        self.broker.check_consistency_policy_promotion(candidate)
    }
}
