//! Check the original mediated numerical cursor one event at a time.
//! The same authenticated Stop owns every replay step and the Ready boundary.
use super::{AcknowledgedOutput, Config, Control, Deadline, ElapsedTick, FileOversight,
    FileMediatedRequirements, GeneratedSourceProfile, History, Inputs, anchors, debug};
use fa_reference::action::consequence::delivery::persistent::{
    RecoveryReserve, observed::{guarded::mediated::FileMediatedRoles,
        stream::generated::checked::source::FileGeneratedSourceRecoveryStatus},
};

pub(super) fn open<F>(config: &Config, inputs: &Inputs, selected: GeneratedSourceProfile,
    expected: &FileMediatedRequirements, source: &History, history: &anchors::Selection,
    output: &AcknowledgedOutput, control: &mut Control, deadline: &Deadline, time: &mut F)
    -> Result<(FileOversight, FileMediatedRoles), String>
where F: FnMut() -> ElapsedTick {
    deadline.check(time())?;
    let anchor = history.input().ok_or("native topology recovery requires an independent history anchor")?;
    let saved = source.checkpoint().ok_or("native topology recovery requires an exact source checkpoint")?;
    let identity = std::fs::canonicalize(&config.store).map_err(debug)?;
    let mut recovery = FileOversight::begin_open_mediated_generated_text_stream_from_source_anchored(
        &config.store, config.profile.clone(), expected, &inputs.decoder,
        &inputs.tokenizer, selected, anchor,
    ).and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal())).map_err(debug)?;
    let total = recovery.progress().total_events;
    // A genuine later journal may include more source work. The retained pair
    // must describe its COMPLETE cut before either numerical replay or Fence.
    source.check_extent(total)?;
    let mut pending = false;
    loop {
        let progress = recovery.progress();
        if progress.total_events != total || progress.replayed_events > total
            || (progress.status == FileGeneratedSourceRecoveryStatus::Ready && progress.replayed_events != total)
        {
            return Err("invalid original mediated native recovery progress".into());
        }
        match progress.status {
            FileGeneratedSourceRecoveryStatus::Failed(error) => return Err(debug(error)),
            FileGeneratedSourceRecoveryStatus::Interrupted | FileGeneratedSourceRecoveryStatus::Cancelled => {
                return Err("mediated native recovery interrupted before live custody".into());
            }
            FileGeneratedSourceRecoveryStatus::Replaying | FileGeneratedSourceRecoveryStatus::Ready => {}
        }
        deadline.check(time())?;
        pending |= control.recovery_pending_peer()?;
        if progress.status == FileGeneratedSourceRecoveryStatus::Ready {
            if pending {
                let target = recovery.into_recovery_stop(control.recovery_operation()?).map_err(debug)?;
                let message = control.stop_recovery_retaining(target, deadline, time, |stopped| {
                    let source = saved.after_admission_stop(&config.profile, &identity, stopped)
                        .map_err(debug).and_then(|checkpoint| output.retain(&checkpoint));
                    let history = history.finish_capture(Ok(Some(stopped.history_anchor().clone())), Ok(()));
                    crate::workflow::continuation::checkpoint::combine(history, source)
                })?;
                return Err(message);
            }
            return recovery.finish().map_err(debug);
        }
        let next = recovery.advance(progress.replayed_events, 1).map_err(debug)?;
        if next != recovery.progress() || next.total_events != total
            || next.replayed_events < progress.replayed_events
            || next.replayed_events > progress.replayed_events.saturating_add(1)
            || (next.replayed_events == progress.replayed_events
                && next.status == FileGeneratedSourceRecoveryStatus::Replaying)
        {
            return Err("mediated native recovery exceeded its original one-event quantum".into());
        }
    }
}
