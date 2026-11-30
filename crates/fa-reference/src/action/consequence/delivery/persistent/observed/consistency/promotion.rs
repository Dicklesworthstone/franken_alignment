//! Paid control replay accepts only the predictor pinned by the ORIGINAL
//! learned recipe. No standalone lane, supplied capture or replacement predictor
//! can satisfy this custody check. Each operation retains its own eligibility.
use super::{FileOversight, JournalError};
use crate::Error;
use crate::action::consequence::oversight::learned_source::LearnedAvailability;

impl FileOversight {
    /// Check immutable replay custody without changing or judging the forecast's
    /// current outcome. Accounting can retain an unanswered, exhausted or lost
    /// forecast; this check supplies no observation, future job or effect right.
    pub(crate) fn check_recipe_forecast_replay(&self) -> Result<(), JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        let machine = &self.machine;
        let recipe = machine.learned_contract().ok_or(Error::Binding)?;
        match (
            recipe.required_pre_output_forecast(),
            recipe.required_owned_pre_output_forecast(),
        ) {
            (Some(raw), None)
                if raw.requires_pre_output_forecast()
                    && raw.hosted_residual_layer().is_some()
                    && machine.consistency.as_deref() == Some(raw)
                    && machine.learned_consistency.is_none()
                    && !machine.broker.owned_learned_consistency_required() => {}
            (None, Some(owned))
                if owned.requires_pre_output_forecast()
                    && owned.uses_owned_generation()
                    && machine.consistency.as_deref() == Some(owned.consistency())
                    && machine.learned_consistency.as_deref() == Some(owned)
                    && machine.broker.owned_learned_consistency_required() => {}
            _ => return Err(Error::Binding.into()),
        }
        Ok(())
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
