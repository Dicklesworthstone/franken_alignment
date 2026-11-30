//! Keep one selected numerical boundary quiet while the original source changes.
//! The existing driver retains source paths, work, original observer and owner.
use super::{FileSupervisedDriver, GenerationStatus, debug, generation, operator};

pub(super) fn prepare(
    operator: &mut Option<operator::Service>,
    driver: &mut FileSupervisedDriver,
    numerical: &mut Option<generation::Session>,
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
    // This service mode is explicitly nonpredictive. Native selected source
    // custody must still be present; no profile can install it after startup.
    if driver.topology().is_none() {
        return Err("live topology control lost its original selected source".into());
    }
    drop(host);
    drop(numerical.take());
    service.open_topology_control(driver)
}
