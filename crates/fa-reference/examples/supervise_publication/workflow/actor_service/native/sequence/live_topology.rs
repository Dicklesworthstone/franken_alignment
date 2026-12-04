//! One original-source opportunity before the first selected native Message.
//! Admission and the live owner are checked separately; no source or work is replaced.
use super::{Entry, FileOversight, FileSupervisedDriver, Mode, Release, operator, debug};
use fa_reference::action::consequence::activation::monitor::decoder::MonitoringStatus;
use fa_reference::action::consequence::delivery::persistent::observed::driver::FileDriverPhase;

pub(super) fn check_selection(
    mode: Mode, first: Release, has_topology: bool,
    selected: Option<&operator::Selection>, has_governor: bool,
) -> Result<(), String> {
    let Some(operator) = selected else { return Ok(()); };
    let Some(control) = &operator.settings.topology_control else {
        return if operator.is_topology_control() {
            Err("native topology selection lost its explicit original-source grant".into())
        } else { Ok(()) };
    };
    if !operator.is_topology_control() || !operator.is_governed() || !has_governor
        || !has_topology || first != Release::Message
        || matches!(mode, Mode::ContinueGeneration | Mode::AfterMessage(0))
        || (mode == Mode::Create && control.pause_after_sampled_draws != 0)
    {
        return Err("native topology control requires the first governed Message with original topology custody, either creation at draw zero or explicit confirmed-Message recovery at its exact retained draw boundary".into());
    }
    Ok(())
}

/// After the original recovery Fence, validate the exact confirmed Message
/// before any next-source read, operator/governor startup or numerical operation. The existing
/// continuation constructor binds the receipt, stream and numerical predecessor;
/// a draw count alone is not evidence of a lawful continuation boundary.
pub(super) fn check_recovered_boundary(
    selected: Option<&operator::Selection>, host: &FileOversight,
    first: &Entry, mode: Mode,
) -> Result<(), String> {
    let Some(control) = selected.and_then(|operator| operator.settings.topology_control.as_ref())
        else { return Ok(()); };
    if !mode.is_recovery() { return Ok(()); }
    let Mode::AfterMessage(after) = mode else {
        return Err("native recovered topology control requires an explicit confirmed Message".into());
    };
    if first.release != Release::Message || after == 0 {
        return Err("native recovered topology control requires a new Message after its confirmed predecessor".into());
    }
    super::super::continuation::prepare(host, first.actor.request, &first.inputs, after)?;
    check_decoder_boundary(host, control.pause_after_sampled_draws, true)
}

/// The driver has not accepted the next actor request. Creation retains an
/// unspent Ready decoder; anchored recovery retains its paused Ready decoder
/// and all earlier work. Neither may have a pending generation or reservation.
pub(in super::super) fn check_owner(
    driver: &FileSupervisedDriver, sampled_draws: u64, mode: Mode,
) -> Result<(), String> {
    if matches!(mode, Mode::ContinueGeneration | Mode::AfterMessage(0))
        || driver.topology().is_none() || driver.phase() != FileDriverPhase::Idle
    {
        return Err("native topology opportunity requires the original idle driver and source custody".into());
    }
    let host = driver.supervisor().host().map_err(debug)?;
    check_decoder_boundary(&host, sampled_draws, mode.is_recovery())
}

fn check_decoder_boundary(host: &FileOversight, sampled_draws: u64, recovered: bool)
    -> Result<(), String>
{
    let decoder = host.decoder_inspection().map_err(debug)?;
    let publication = host.inspect();
    if decoder.paused != recovered || decoder.numerical.status != MonitoringStatus::Ready
        || decoder.numerical.sampled_draws != sampled_draws
        || host.pending_decoder_generation().map_err(debug)?.is_some()
        || publication.control.ledger.reserved != 0
    {
        return Err("native topology opportunity requires the exact original quiet sampled-draw boundary".into());
    }
    if recovered {
        let stream = host.stream_snapshot().map_err(debug)?;
        if publication.executions == 0 || stream.confirmed.message_count() == 0
            || stream.confirmed.finished() || stream.confirmed != stream.published
            || stream.pending.is_some()
        {
            return Err("native recovered topology opportunity requires the original confirmed open stream without an unresolved release".into());
        }
    } else if sampled_draws != 0 || decoder.numerical.position != 0
        || decoder.numerical.numerical != Default::default()
        || decoder.numerical.monitoring != Default::default()
        || publication.executions != 0
    {
        return Err("native creation topology opportunity requires its original unsampled decoder".into());
    }
    Ok(())
}
