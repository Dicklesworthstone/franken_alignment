//! Keep one selected numerical boundary quiet while the original source changes.
//! The existing driver retains source paths, work, original observer and owner.
use super::{
    FileOversight, FileSupervisedDriver, GenerationStatus, GenerationStop, LearnedTextRelease,
    MessageContinuation, debug, generation, operator, prediction,
};

/// A governed recovery selects its first quiet Message boundary explicitly.
/// The original anchored replay and source rebind have already acknowledged;
/// failure is retained by the caller's paired startup-custody capture. This
/// read-only check precedes operator/governor startup, source refresh and new
/// numerical work. It neither grants authority nor resets a source allowance.
///
/// This service profile opens at the recovered cumulative draw count, rather
/// than promising a future boundary that a retained stop token might preclude.
/// After-message admission requires the SAME sealed continuation produced by
/// original request preflight; the later native begin makes that exact finished
/// state Generating without changing the frontier or minting another budget.
pub(super) fn check_recovered_boundary(
    selected: Option<&operator::Selection>,
    host: &FileOversight,
    release: LearnedTextRelease,
    continuation: Option<&MessageContinuation>,
) -> Result<(), String> {
    let Some(settings) = selected.and_then(|selected| selected.settings.topology_control.as_ref())
    else {
        return Ok(());
    };
    if release != LearnedTextRelease::Message {
        return Err("governed recovered topology control requires a remaining Message, not a singleton Finish".into());
    }
    let current = host.learned_generation_inspection().map_err(debug)?;
    if current.pending.is_some()
        || current.numerical.sampled_draws != settings.pause_after_sampled_draws
        || continuation.is_some_and(|command| {
            command.actor_revision() != current.numerical.actor_revision
                || command.position() != current.numerical.position
        })
    {
        return Err("governed recovered topology control requires the exact original quiet sampled-draw frontier".into());
    }
    check_predictive_frontier(
        host,
        current.numerical.sampled_draws,
        current.numerical.cumulative_work.sampling_attempts,
    )?;
    match (continuation, current.numerical.status) {
        (None, GenerationStatus::Generating)
        | (Some(_), GenerationStatus::Finished(GenerationStop::StopToken(_))) => Ok(()),
        _ => Err("governed recovered topology control requires an interrupted original Message or its exact confirmed-message continuation".into()),
    }
}

/// A replacement observer issued by guarded recovery has no transient message.
/// Check the original durable evidence and work before offering source control.
fn check_predictive_frontier(
    host: &FileOversight,
    draws: u64,
    attempts: u64,
) -> Result<(), String> {
    if !host.action_consistency_required() {
        return Ok(());
    }
    let forecast = host.action_consistency_snapshot().map_err(debug)?;
    if draws != 0
        || attempts != 0
        || forecast.evidence.samples() != 0
        || forecast.coverage_lost
        || forecast.evidence.crossed()
        || forecast.pending_attempt.is_some()
        || host.pending_forecast_request().map_err(debug)?.is_some()
    {
        return Err("predictive topology control requires the original unsampled prompt before any forecast or sampled work".into());
    }
    if host.owned_learned_action_consistency_required() {
        let learned = host.learned_action_consistency_snapshot().map_err(debug)?;
        if learned.has_unreported_work
            || learned.retained_source_bytes != 0
            || learned.work != Default::default()
        {
            return Err(
                "predictive topology control requires the original unspent owned forecast".into(),
            );
        }
    }
    Ok(())
}

pub(super) fn prepare(
    operator: &mut Option<operator::Service>,
    driver: &mut FileSupervisedDriver,
    numerical: &mut Option<generation::Session>,
    predictor: Option<&prediction::Session>,
) -> Result<(), String> {
    let Some(service) = operator.as_mut() else {
        return Ok(());
    };
    let Some(sampled_draws) = service.topology_control_boundary() else {
        return Ok(());
    };
    let host = driver.supervisor().host().map_err(debug)?;
    let current = host.learned_generation_inspection().map_err(debug)?;
    if current.numerical.sampled_draws > sampled_draws || !current.numerical.status.is_active() {
        return Err("generation crossed its selected topology opportunity before it opened".into());
    }
    if current.paused
        || current.pending.is_some()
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
    check_predictive_frontier(
        &host,
        current.numerical.sampled_draws,
        current.numerical.cumulative_work.sampling_attempts,
    )?;
    if predictor.is_some_and(prediction::Session::has_message) {
        return Err("predictive topology control cannot interrupt an acquired forecast".into());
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
