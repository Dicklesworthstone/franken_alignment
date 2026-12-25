//! One explicitly selected reset before the first resident Message. Subsequent
//! entries keep the same control, finite grants and ordinary receipt handoffs.
use super::super::{
    Config, Control, Deadline, ElapsedTick, FileHumanReviewer, FileOversight,
    FileSupervisedDriver, continuation, debug, exact_precheck, live_reset, operator,
};
use super::{Entry, Mode, anchors};
use fa_reference::action::consequence::delivery::persistent::observed::decoder::checkpoint::stream::FileDecoderStreamCheckpoint;
use std::path::Path;

/// Check direct callers as strictly as the closed command grammar, before any
/// clock, listener or owner. A reset grant never silently changes another mode.
pub(super) fn check_selection(
    mode: Mode,
    selected: Option<&operator::Selection>,
    history: Option<&anchors::Selection>,
    has_topology: bool,
    has_governor: bool,
    has_requirements: bool,
    credibility: Option<&Path>,
) -> Result<(), String> {
    live_reset::check_selection(mode.reset(), None, selected, has_topology)?;
    if let Some(checkpoint) = mode.reset()
        && (checkpoint == 0
            || has_topology
            || has_governor
            || has_requirements
            || credibility.is_some()
            || history.and_then(anchors::Selection::input).is_none()
            || history.and_then(anchors::Selection::output_path).is_none())
    {
        return Err("native resident stream reset requires a nonzero checkpoint, independent input and new output history, and no topology, governance or fresh activation".into());
    }
    Ok(())
}

/// Reset has its own one-step authority transition. It cannot reuse the
/// pre-reset epoch or rewrite an independently selected expected successor.
pub(super) fn check_precheck(
    selected: Option<&exact_precheck::Selection>,
    host: &FileOversight,
) -> Result<(), String> {
    if let Some(selected) = selected {
        selected.check_before_stream_reset(host)?;
    }
    Ok(())
}

/// Use the original operator's one-shot acknowledgment immediately. The quiet
/// reset scheduler preserves Stop priority and defers evaluator writes until
/// the SAME driver has recorded the fresh post-reset text intent.
pub(super) fn start<F>(
    driver: &mut FileSupervisedDriver,
    config: &mut Config,
    entry: &Entry,
    saved: &FileDecoderStreamCheckpoint,
    controls: (&mut Control, &FileHumanReviewer, &Deadline),
    time: &mut F,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    let (control, reviewer, deadline) = controls;
    let Some(operation) = control.stream_reset_opportunity(
        driver,
        config,
        saved,
        reviewer,
        deadline,
        entry.actor.poll_ms,
        time,
    )?
    else {
        return Ok(false);
    };
    if let Some(selected) = &entry.precheck {
        let host = driver.supervisor().host().map_err(debug)?;
        super::super::super::precheck::check_owner_epoch(&selected.settings, &host)?;
    }
    continuation::start_after_reset(
        driver,
        config,
        &entry.inputs,
        saved,
        operation,
        (control, reviewer, deadline),
        time,
    )
}
