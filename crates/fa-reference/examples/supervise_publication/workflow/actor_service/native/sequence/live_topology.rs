//! One original-source opportunity before the first created native Message.
//! Admission and the live owner are checked separately; no source or work is replaced.
use super::{FileSupervisedDriver, Mode, Release, operator, debug};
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
        || !has_topology || mode != Mode::Create || first != Release::Message
        || control.pause_after_sampled_draws != 0
    {
        return Err("native topology control requires the first newly created governed Message, its original topology custody and pause_after_sampled_draws=0".into());
    }
    Ok(())
}

/// Creation owns a Ready decoder, not a learned Generating session. No intent,
/// numerical/monitor work, publication reservation or driver job may precede this window.
pub(in super::super) fn check_owner(driver: &FileSupervisedDriver) -> Result<(), String> {
    let host = driver.supervisor().host().map_err(debug)?;
    let decoder = host.decoder_inspection().map_err(debug)?;
    let publication = host.inspect();
    if driver.topology().is_none() || driver.phase() != FileDriverPhase::Idle
        || decoder.paused || decoder.numerical.status != MonitoringStatus::Ready
        || decoder.numerical.position != 0 || decoder.numerical.sampled_draws != 0
        || decoder.numerical.numerical != Default::default()
        || decoder.numerical.monitoring != Default::default()
        || host.pending_decoder_generation().map_err(debug)?.is_some()
        || publication.executions != 0 || publication.control.ledger.reserved != 0
    {
        return Err("native topology opportunity requires the original idle unsampled decoder before its first generation".into());
    }
    Ok(())
}
