//! Explicit native stream capture and SAME-owner reset-to-new-Message lifecycle.
//! Quiet replay never observes a new source, stamps time or runs a sidecar writer.
use super::{
    Deadline, ElapsedTick, Error, FileHumanReviewer, FileOversight, FileSupervisedDriver, Inputs,
    JournalError, Profile, debug, operator,
};
use crate::workflow::actor_service::operator::Service;
use crate::workflow::control::Control as StopControl;
use fa_reference::action::ActionState;
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::delivery::persistent::{
    MAX_JOURNAL_EVENTS,
    observed::{
        decoder::checkpoint::{
            FileDecoderCheckpointPreparationStatus, stream::FileDecoderStreamCheckpoint,
        },
        driver::FileDriverPhase,
    },
};

const QUANTUM: usize = 32;
const FLAGS: [&str; 3] = [
    "--after-stream-reset",
    "--capture-stream-checkpoint",
    "--checkpoint-replay-events",
];

#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    pub(super) checkpoint: u64,
    pub(super) max_replay_events: usize,
}

#[derive(Default)]
pub(super) struct Options {
    pub(super) after_reset: Option<u64>,
    pub(super) capture: Option<Capture>,
}

/// Parse the complete selection before another parser removes conflicting modes.
/// Capture has its own prepaid history ceiling, separate from a live reset grant.
pub(super) fn take_options(args: &[String]) -> Result<(Vec<String>, Options), String> {
    if !args.iter().any(|arg| FLAGS.contains(&arg.as_str())) {
        return Ok((args.to_vec(), Options::default()));
    }
    let open = match args.first().map(String::as_str) {
        Some("serve-create" | "serve-create-checked") => false,
        Some("serve-open" | "serve-open-checked") => true,
        _ => {
            return Err("native stream checkpoint options require a native Message service".into());
        }
    };
    if !args.iter().any(|arg| arg == "--native-text")
        || args
            .iter()
            .any(|arg| matches!(arg.as_str(), "--finish-after-message" | "--evaluate-only"))
    {
        return Err("native stream checkpoint options require a Message, not a Finish or historical evaluation".into());
    }
    let mut remaining = Vec::new();
    let mut values = [None; 3];
    let mut index = 0;
    while index < args.len() {
        if let Some(slot) = FLAGS.iter().position(|flag| args[index] == *flag) {
            if values[slot].is_some() {
                return Err("native stream checkpoint option is duplicated".into());
            }
            let value = args
                .get(index + 1)
                .ok_or("native stream checkpoint option is missing its value")?;
            if value.is_empty()
                || value.len() > 20
                || value.starts_with('0')
                || !value.bytes().all(|byte| byte.is_ascii_digit())
            {
                return Err(
                    "native stream checkpoint options require nonzero canonical decimal integers"
                        .into(),
                );
            }
            values[slot] = Some(
                value
                    .parse::<u64>()
                    .map_err(|_| "native stream checkpoint value exceeds u64")?,
            );
            index += 2;
        } else {
            remaining.push(args[index].clone());
            index += 1;
        }
    }
    if values[0].is_some()
        && (!open
            || args.iter().any(|arg| arg == "--after-message")
            || !args.iter().any(|arg| arg == "--operator-profile")
            || !args.iter().any(|arg| arg == "--tower-generation"))
    {
        return Err("--after-stream-reset requires native open, its explicit operator selection and no ordinary continuation".into());
    }
    let capture = match (values[1], values[2]) {
        (None, None) => None,
        (Some(checkpoint), Some(events)) => {
            let max_replay_events =
                usize::try_from(events).map_err(|_| "checkpoint replay limit exceeds usize")?;
            if max_replay_events > MAX_JOURNAL_EVENTS || values[0] == Some(checkpoint) {
                return Err("checkpoint capture requires a fresh ID and a bounded independent history allowance".into());
            }
            Some(Capture {
                checkpoint,
                max_replay_events,
            })
        }
        _ => return Err(
            "--capture-stream-checkpoint and --checkpoint-replay-events must be selected together"
                .into(),
        ),
    };
    Ok((
        remaining,
        Options {
            after_reset: values[0],
            capture,
        },
    ))
}

pub(super) fn check_selection(
    checkpoint: Option<u64>,
    capture: Option<&Capture>,
    selected: Option<&operator::Selection>,
    topology: bool,
) -> Result<(), String> {
    if (checkpoint.is_some() || capture.is_some()) && topology {
        return Err("native stream reset/capture requires the single plain or witness-checked Message lifecycle".into());
    }
    match (checkpoint, selected) {
        (Some(checkpoint), Some(selected)) if selected.is_stream_reset() => {
            let settings = selected.settings.stream_reset.as_ref()
                .ok_or("native reset lifecycle lost its selected grant")?;
            if settings.checkpoint != checkpoint {
                return Err("--after-stream-reset must name the operator profile's original checkpoint".into());
            }
        }
        (Some(_), _) => return Err("native reset continuation requires its explicitly selected native stream-reset operator".into()),
        (None, Some(selected)) if selected.is_stream_reset() => {
            return Err("native stream-reset authority requires --after-stream-reset".into());
        }
        _ => {}
    }
    Ok(())
}

/// Admission to fresh work only. An existing actor request or generation uses
/// its ordinary recovery path; an old reset acknowledgment is never adopted.
pub(super) fn prepare(
    host: &FileOversight,
    actor: &Profile,
    inputs: &Inputs,
    checkpoint: u64,
) -> Result<FileDecoderStreamCheckpoint, String> {
    let saved = host.decoder_stream_checkpoint(checkpoint).map_err(debug)?;
    if actor.request == saved.after_request() {
        return Err("post-reset Message requires a new actor request ID".into());
    }
    match host.request_status(actor.request) {
        Err(JournalError::Contract(Error::Missing)) => {}
        Ok(_) => {
            return Err(
                "actor request already exists; recover without --after-stream-reset".into(),
            );
        }
        Err(error) => return Err(debug(error)),
    }
    match host.decoder_generation_progress(inputs.generation) {
        Err(JournalError::Contract(Error::Missing)) => {}
        Ok(_) => return Err(
            "generation already exists; recover its original intent without --after-stream-reset"
                .into(),
        ),
        Err(error) => return Err(debug(error)),
    }
    if host.pending_decoder_generation().map_err(debug)?.is_some() {
        return Err(
            "native stream reset requires an explicitly completed or cancelled generation".into(),
        );
    }
    Ok(saved)
}

pub(super) fn check_boundary(
    driver: &FileSupervisedDriver,
    checkpoint: &FileDecoderStreamCheckpoint,
    sampled_draws: u64,
) -> Result<(), String> {
    if driver.phase() != FileDriverPhase::Idle {
        return Err(
            "native stream reset requires the original idle driver before a new Message".into(),
        );
    }
    let host = driver.supervisor().host().map_err(debug)?;
    let original = host
        .decoder_stream_checkpoint(checkpoint.id())
        .map_err(debug)?;
    let numerical = host.decoder_inspection().map_err(debug)?.numerical;
    let stream = host.stream_snapshot().map_err(debug)?;
    if original.info() != checkpoint.info()
        || original.after_request() != checkpoint.after_request()
        || numerical.sampled_draws != sampled_draws
        || host.pending_decoder_generation().map_err(debug)?.is_some()
        || stream.pending.is_some()
        || stream.confirmed != stream.published
        || stream.confirmed.message_count() == 0
        || stream.confirmed.finished()
    {
        return Err("native stream reset requires its exact quiet generation and confirmed audience boundary".into());
    }
    // The original reset constructor replays the complete saved audience and
    // incident declaration. No current Ready status is invented for a held actor.
    Ok(())
}

impl Capture {
    pub(super) fn check_available(&self, host: &FileOversight) -> Result<(), String> {
        match host.decoder_stream_checkpoint(self.checkpoint) {
            Err(JournalError::Contract(Error::Missing)) => Ok(()),
            Ok(_) => Err("native stream capture requires a fresh checkpoint ID".into()),
            Err(error) => Err(debug(error)),
        }
    }

    /// A known unfulfilled capture is still a command error. It cannot consume
    /// the independently selected evaluator's remaining opportunity to label a
    /// completed review. Only these read-only preflight refusals may be deferred;
    /// unknown effects and any entered preparation keep the original failure path.
    pub(super) fn deferred_evaluation_refusal(
        &self,
        host: &FileOversight,
        request: u64,
    ) -> Result<Option<String>, String> {
        if host.storage_failure().is_some() {
            return Err(debug(JournalError::Unavailable));
        }
        // An original Stop retains precedence over both capture and evaluation.
        if host.inspect().stop.is_some() {
            return Ok(None);
        }
        let disposition = host.request_status(request).map_err(debug)?.disposition;
        if matches!(
            disposition,
            FileRequestDisposition::NotAdmitted(_)
                | FileRequestDisposition::Admitted {
                    stage: ActionState::Denied
                        | ActionState::Cancelled
                        | ActionState::ConfirmedNotExecuted,
                    ..
                }
        ) {
            return Ok(Some(format!(
                "native stream checkpoint {} not captured: Message {request} was not confirmed",
                self.checkpoint,
            )));
        }
        if matches!(
            disposition,
            FileRequestDisposition::Admitted {
                stage: ActionState::Confirmed,
                ..
            }
        ) && (1..=MAX_JOURNAL_EVENTS).contains(&self.max_replay_events)
            && host.revision() > self.max_replay_events as u64
        {
            // Prove actual native Message provenance and an accepted Executed
            // receipt. The preparation constructor rejects this same full-prefix
            // ceiling before allocating its replay candidate or changing state.
            host.decoder_text_message_request(request).map_err(debug)?;
            if matches!(
                host.request_resolution(request).map_err(debug)?,
                Some(EndpointOutcome::Executed { .. })
            ) {
                return Ok(Some(format!(
                    "native stream checkpoint {} not captured: confirmed Message {request} exceeds its selected history replay ceiling (Limit)",
                    self.checkpoint,
                )));
            }
        }
        Ok(None)
    }

    /// The Message has already passed the ORIGINAL helper/key/publication path.
    /// Native capture checks its accepted receipt, full audience and exact cache.
    /// Ready yields to original Stop before the one durable capture finalizer.
    pub(super) fn finish<F>(
        &self,
        driver: &mut FileSupervisedDriver,
        request: u64,
        reviewer: &FileHumanReviewer,
        deadline: &Deadline,
        stop: &mut StopControl,
        mut operator: Option<&mut Service>,
        time: &mut F,
        poll_ms: u64,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        if quiet_capture_checkpoint(
            driver,
            reviewer,
            deadline,
            stop,
            operator.as_deref_mut(),
            time,
        )? {
            return Ok(false);
        }
        let (actor_revision, authority_epoch) = {
            let host = driver.supervisor().host().map_err(debug)?;
            (
                host.decoder_inspection()
                    .map_err(debug)?
                    .numerical
                    .actor_revision,
                host.inspect().control.ledger.epoch,
            )
        };
        let mut task = driver
            .prepare_decoder_stream_checkpoint(
                self.checkpoint,
                actor_revision,
                authority_epoch,
                request,
                self.max_replay_events,
            )
            .map_err(debug)?;
        loop {
            if quiet_capture_checkpoint(
                driver,
                reviewer,
                deadline,
                stop,
                operator.as_deref_mut(),
                time,
            )? {
                return Ok(false);
            }
            let progress = task.progress();
            if progress.status == FileDecoderCheckpointPreparationStatus::Ready {
                let saved = driver
                    .finish_decoder_stream_checkpoint_preparation(task)
                    .map_err(debug)?;
                if saved.id() != self.checkpoint || saved.after_request() != request {
                    return Err(
                        "native capture acknowledgment does not match its original Message".into(),
                    );
                }
                return Ok(true);
            }
            driver
                .advance_decoder_stream_checkpoint_preparation(
                    &mut task,
                    progress.replayed_events,
                    QUANTUM,
                )
                .map_err(debug)?;
            crate::workflow::pause(poll_ms.clamp(1, 50));
        }
    }
}

fn quiet_capture_checkpoint<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    deadline: &Deadline,
    stop: &mut StopControl,
    operator: Option<&mut Service>,
    time: &mut F,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    deadline.check(time())?;
    if stop.checkpoint(driver, reviewer, deadline, time)? {
        return Ok(true);
    }
    if let Some(operator) = operator {
        operator.checkpoint();
    }
    stop.native_stop(driver, time)
}

#[cfg(test)]
#[path = "live_reset/admission.rs"]
mod admission;
