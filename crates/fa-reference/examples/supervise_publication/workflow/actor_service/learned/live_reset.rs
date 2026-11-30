//! Open the explicitly selected reset opportunity at a quiet original boundary.
//! This scheduler owns no numerical state, authority, store or replacement driver.
use super::{FileSupervisedDriver, GenerationStatus, debug, generation, operator};

pub(super) fn prepare(
    operator: &mut Option<operator::Service>,
    driver: &mut FileSupervisedDriver,
    numerical: &mut Option<generation::Session>,
    checkpoint_captured: bool,
) -> Result<(), String> {
    let Some(service) = operator.as_mut() else { return Ok(()); };
    let Some((checkpoint, sampled_draws)) = service.stream_reset_boundary() else {
        return Ok(());
    };
    let host = driver.supervisor().host().map_err(debug)?;
    let current = host.learned_generation_inspection().map_err(debug)?;
    if current.numerical.sampled_draws > sampled_draws
        || !current.numerical.status.is_active()
    {
        return Err("generation crossed the host-selected reset opportunity before it opened".into());
    }
    if !checkpoint_captured
        || current.paused
        || current.pending.is_some()
        || current.numerical.status != GenerationStatus::Generating
        || current.numerical.sampled_draws != sampled_draws
    {
        return Ok(());
    }
    // The selected capture has actually been acknowledged by this same owner;
    // no imported checkpoint, source read or inferred incident is substituted.
    host.learned_stream_checkpoint(checkpoint).map_err(debug)?;
    drop(host);
    // Discard only private transient preparation/carry. The live KV, sampler,
    // work counters, request history and all effect liabilities remain native.
    // None of this preparation may finish against the restored actor revision.
    drop(numerical.take());
    service.open_stream_reset(driver.supervisor_mut())
}
