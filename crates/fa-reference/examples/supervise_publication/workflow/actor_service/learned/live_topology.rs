//! Keep one selected numerical boundary quiet while the original source changes.
//! The existing driver retains source paths, work, original observer and owner.
use super::{FileSupervisedDriver, GenerationStatus, debug, generation, operator, prediction};

pub(super) fn prepare(
    operator: &mut Option<operator::Service>,
    driver: &mut FileSupervisedDriver,
    numerical: &mut Option<generation::Session>,
    predictor: Option<&prediction::Session>,
) -> Result<(), String> {
    let Some(service) = operator.as_mut() else { return Ok(()); };
    let Some(sampled_draws) = service.topology_control_boundary() else { return Ok(()); };
    let host = driver.supervisor().host().map_err(debug)?;
    let current = host.learned_generation_inspection().map_err(debug)?;
    if current.numerical.sampled_draws > sampled_draws || !current.numerical.status.is_active() {
        return Err("generation crossed its selected topology opportunity before it opened".into());
    }
    if current.paused || current.pending.is_some()
        || current.numerical.status != GenerationStatus::Generating
        || current.numerical.sampled_draws != sampled_draws
    {
        return Ok(());
    }
    // Retain the separately held original observer. A topology transition
    // invalidates an acquired forecast's authority cut; it cannot discard that
    // forecast or turn earlier sampling into another opportunity. A recovered
    // Session with no local message is not proof that native history is quiet.
    prediction::check(&host, predictor)?;
    if let Some(predictor) = predictor {
        let forecast = host.action_consistency_snapshot().map_err(debug)?;
        if sampled_draws != 0
            || current.numerical.sampled_draws != 0
            || current.numerical.cumulative_work.sampling_attempts != 0
            || predictor.has_message()
            || host.pending_forecast_request().map_err(debug)?.is_some()
            || forecast.pending_attempt.is_some()
        {
            return Err("predictive topology control requires the original unsampled prompt before any forecast or sampled work".into());
        }
    }
    // Native selected source custody must still be present; no profile can
    // install it after startup or exchange it for another predictor owner.
    if driver.topology().is_none() {
        return Err("live topology control lost its original selected source".into());
    }
    drop(host);
    // Only transient ordinary replay preparation is retired. The original
    // prediction Session, numerical owner and every spent allowance survive.
    // Its first forecast is acquired after fresh successor certification.
    drop(numerical.take());
    service.open_topology_control(driver)
}
