//! Check the original mediated numerical cursor one event at a time.
//! The same authenticated Stop owns every replay step and the Ready boundary.
use super::{
    AcknowledgedOutput, Config, Control, Deadline, ElapsedTick, FileOversight,
    GeneratedSourceProfile, History, Inputs, anchors, debug, evaluation,
};
use fa_reference::action::consequence::delivery::persistent::{
    JournalError, RecoveryReserve,
    observed::{
        guarded::{
            FileGuardSet, FileRecoveryRequirements,
            evaluation::andon::generated::FileMediatedAndonGeneratedSourceRecovery,
            mediated::{
                FileMediatedRequirements, FileMediatedRoles,
                generated::FileMediatedGeneratedSourceRecovery,
            },
        },
        reviewer::peer::control::FileRecoveryStop,
        stream::generated::checked::source::{
            FileGeneratedSourceRecoveryProgress, FileGeneratedSourceRecoveryStatus,
        },
    },
};

/// Both sealed cursors use the same one-event driver and terminal retention.
/// Each invocation owns one reconstruction and writer.
enum Cursor {
    Original(FileMediatedGeneratedSourceRecovery),
    Evaluated(FileMediatedAndonGeneratedSourceRecovery),
}

impl Cursor {
    fn progress(&self) -> FileGeneratedSourceRecoveryProgress {
        match self {
            Self::Original(run) => run.progress(),
            Self::Evaluated(run) => run.progress(),
        }
    }

    fn advance_one(
        &mut self,
        predecessor: usize,
    ) -> Result<FileGeneratedSourceRecoveryProgress, JournalError> {
        match self {
            Self::Original(run) => run.advance(predecessor, 1),
            Self::Evaluated(run) => run.advance(predecessor, 1),
        }
    }

    fn into_recovery_stop(self, operation: u64) -> Result<FileRecoveryStop, JournalError> {
        match self {
            Self::Original(run) => run.into_recovery_stop(operation),
            Self::Evaluated(run) => run.into_recovery_stop(operation),
        }
    }

    fn finish(self) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        match self {
            Self::Original(run) => run.finish(),
            Self::Evaluated(run) => run.finish(),
        }
    }
}

/// The live and terminal paths select identical plain mediated contracts.
pub(in super::super) fn begin_original(
    config: &Config,
    inputs: &Inputs,
    selected: GeneratedSourceProfile,
    source: &History,
    anchor: &fa_reference::action::consequence::delivery::persistent::observed::guarded::anchored::FileHistoryAnchor,
) -> Result<FileMediatedGeneratedSourceRecovery, String> {
    begin_original_with_inventory(config, inputs, selected, source, anchor, None)
}

/// The independent inventory pins the exact effective policy, campaigns and
/// rollback floors. The original sealed cursor checks every guard; ungoverned
/// selection continues to require the absence of campaigns.
pub(in super::super) fn begin_original_with_inventory(
    config: &Config,
    inputs: &Inputs,
    selected: GeneratedSourceProfile,
    source: &History,
    anchor: &fa_reference::action::consequence::delivery::persistent::observed::guarded::anchored::FileHistoryAnchor,
    inventory: Option<FileRecoveryRequirements>,
) -> Result<FileMediatedGeneratedSourceRecovery, String> {
    let saved = source
        .checkpoint()
        .ok_or("missing native topology checkpoint")?;
    let mut oversight = inventory.unwrap_or_else(|| FileRecoveryRequirements {
        guards: FileGuardSet {
            stream: Some(inputs.stream),
            decoder: Some(inputs.decoder.clone()),
            decoder_stop: None,
            source: Some(config.source_policy),
            identity: None,
            campaigns: None,
            credential: None,
        },
        effective_policy: config.profile.delivery.policy.clone(),
        credential_epoch: None,
        minimum: saved.minimum(),
    });
    oversight.minimum = source.minimum(anchor, oversight.minimum)?;
    let expected = FileMediatedRequirements {
        oversight,
        topology: source.requirement.clone(),
        prediction: None,
        evaluation: None,
    };
    FileOversight::begin_open_mediated_generated_text_stream_from_source_anchored(
        &config.store,
        config.profile.clone(),
        &expected,
        &inputs.decoder,
        &inputs.tokenizer,
        selected,
        anchor,
    )
    .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
    .map_err(debug)
}

pub(super) fn open_selected<F>(
    config: &Config,
    inputs: &Inputs,
    selected: GeneratedSourceProfile,
    evaluation: Option<&evaluation::Selection>,
    inventory: Option<&FileRecoveryRequirements>,
    recorded: Option<(u64, Option<u64>)>,
    source: &History,
    history: &anchors::Selection,
    output: &AcknowledgedOutput,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(FileOversight, FileMediatedRoles), String>
where
    F: FnMut() -> ElapsedTick,
{
    deadline.check(time())?;
    let anchor = history
        .input()
        .ok_or("native topology recovery requires an independent history anchor")?;
    let saved = source
        .checkpoint()
        .ok_or("native topology recovery requires an exact source checkpoint")?;
    let identity = std::fs::canonicalize(&config.store).map_err(debug)?;
    let mut recovery = match evaluation {
        Some(evaluation) => Cursor::Evaluated(match inventory {
            Some(inventory) => evaluation.begin_mediated_selected(
                config,
                inputs,
                selected,
                source,
                anchor,
                Some(inventory),
            )?,
            None => evaluation.begin_mediated(config, inputs, selected, source, anchor)?,
        }),
        None => Cursor::Original(begin_original_with_inventory(
            config,
            inputs,
            selected,
            source,
            anchor,
            inventory.cloned(),
        )?),
    };
    let total = recovery.progress().total_events;
    // A genuine later journal may include more source work. The retained pair
    // must describe its COMPLETE cut before either numerical replay or Fence.
    source.check_extent(total)?;
    let mut pending = false;
    loop {
        let progress = recovery.progress();
        if progress.total_events != total
            || progress.replayed_events > total
            || (progress.status == FileGeneratedSourceRecoveryStatus::Ready
                && progress.replayed_events != total)
        {
            return Err("invalid original mediated native recovery progress".into());
        }
        match progress.status {
            FileGeneratedSourceRecoveryStatus::Failed(error) => return Err(debug(error)),
            FileGeneratedSourceRecoveryStatus::Interrupted
            | FileGeneratedSourceRecoveryStatus::Cancelled => {
                return Err("mediated native recovery interrupted before live custody".into());
            }
            FileGeneratedSourceRecoveryStatus::Replaying
            | FileGeneratedSourceRecoveryStatus::Ready => {}
        }
        deadline.check(time())?;
        pending |= control.recovery_pending_peer()?;
        if progress.status == FileGeneratedSourceRecoveryStatus::Ready {
            if !pending && let Some((request, previous)) = recorded {
                let Cursor::Evaluated(run) = &recovery else {
                    return Err(
                        "historical selection requires the original evaluated cursor".into(),
                    );
                };
                match previous {
                    Some(previous) => {
                        run.recorded_finish(previous, request, inputs.generation, &inputs.request)
                    }
                    None => run.recorded_message(request, inputs.generation, &inputs.request),
                }
                .map_err(debug)?;
                deadline.check(time())?;
                pending = control.recovery_pending_peer()?;
            }
            if pending {
                let target = recovery
                    .into_recovery_stop(control.recovery_operation()?)
                    .map_err(debug)?;
                let message =
                    control.stop_recovery_retaining(target, deadline, time, |stopped| {
                        let source = saved
                            .after_admission_stop(&config.profile, &identity, stopped)
                            .map_err(debug)
                            .and_then(|checkpoint| output.retain(&checkpoint));
                        let history = history
                            .finish_capture(Ok(Some(stopped.history_anchor().clone())), Ok(()));
                        crate::workflow::continuation::checkpoint::combine(history, source)
                    })?;
                return Err(message);
            }
            return recovery.finish().map_err(debug);
        }
        let next = recovery
            .advance_one(progress.replayed_events)
            .map_err(debug)?;
        if next != recovery.progress()
            || next.total_events != total
            || next.replayed_events < progress.replayed_events
            || next.replayed_events > progress.replayed_events.saturating_add(1)
            || (next.replayed_events == progress.replayed_events
                && next.status == FileGeneratedSourceRecoveryStatus::Replaying)
        {
            return Err("mediated native recovery exceeded its original one-event quantum".into());
        }
    }
}
