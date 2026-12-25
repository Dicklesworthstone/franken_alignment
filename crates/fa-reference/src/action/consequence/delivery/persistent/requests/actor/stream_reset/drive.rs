//! The trusted host drives one original replay quantum at a time. Socket
//! dispatch cannot call the private reducer or finalizer through its reset port.
use super::super::{FileActorSupervisor, Owner};
use super::*;

impl FileActorSupervisor<FileOversight> {
    /// Advance only the selected live grant's active original reset. Every
    /// Ready phase returns to the caller BEFORE its next native finalizer, so
    /// the service can poll Stop between replay and Begin/audit acknowledgment.
    /// The request cut is exact at enqueue. Native work freezes that complete
    /// cut through its single completion; no intervening append is adopted.
    /// Each explicit LEARNED advance may adopt appended time/source history
    /// only while the selected actor, control,
    /// authority and numerical predecessor remain unchanged and the ORIGINAL
    /// reset admission still passes. It verifies the whole admitted tail before
    /// Ready; it never restarts an already verified prefix or changes selection.
    /// None means idle; Failed is a known refusal without completion. A lost
    /// custodian, faulted owner or previously unwound task returns an error and
    /// never masquerades as idle. No live host borrow survives this call.
    ///
    /// Historical quanta count ORIGINAL records, not CPU or wall-clock time.
    /// A history record and the final separately budgeted original audit,
    /// encoding and storage replacement remain synchronous.
    pub fn advance_stream_reset(
        &mut self,
        max_events: usize,
    ) -> Result<Option<FileStreamResetReceipt>, FileStreamResetError> {
        if max_events == 0 {
            return Err(FileStreamResetError::MalformedRequest);
        }
        if max_events > MAX_STREAM_RESET_REPLAY_EVENTS {
            return Err(FileStreamResetError::Capacity);
        }
        let mut owner = self
            .owner
            .try_borrow_mut()
            .map_err(|_| FileStreamResetError::Unavailable)?;
        let Owner {
            host,
            snapshot,
            stream_reset,
            ..
        } = &mut *owner;
        let Some(selected) = stream_reset.as_mut() else {
            return Ok(None);
        };
        let Some(grant) = selected.grant.upgrade() else {
            return Err(FileStreamResetError::Unavailable);
        };
        if host.storage_failure().is_some()
            || host.actor_explanation_scope() != selected.scope
            || !Weak::ptr_eq(&selected.issuer, &host.journal_tail_identity())
        {
            return Err(FileStreamResetError::Unavailable);
        }
        let Some(operation) = selected.entered else {
            return Ok(None);
        };
        let mut records = grant
            .records
            .try_borrow_mut()
            .map_err(|_| FileStreamResetError::Unavailable)?;
        let record = records
            .get_mut(&operation)
            .ok_or(FileStreamResetError::Unavailable)?;
        // A reducer unwind leaves a terminal cached failure and entered marker.
        // Losing a private task cannot restart history or resume generation.
        record.outcome = FileStreamResetOutcome::Failed;
        record.failure = Some(FileStreamResetError::Unavailable);
        record.after = None;
        record.completion = None;
        let mut active = selected
            .active
            .take()
            .ok_or(FileStreamResetError::Unavailable)?;
        *snapshot = None;
        let result = admission(host, &grant, selected, &active)
            .and_then(|()| advance(&mut active, host, max_events, grant.max_replay_events));
        match result {
            Ok(complete) => {
                *record = active.receipt.clone();
                if complete {
                    selected.entered = None;
                } else {
                    selected.active = Some(active);
                }
                Ok(Some(record.clone()))
            }
            Err(error) => {
                active.receipt.outcome = FileStreamResetOutcome::Failed;
                active.receipt.failure = Some(error);
                active.receipt.after = None;
                active.receipt.completion = None;
                *record = active.receipt.clone();
                // Native preparation has no durable Begin. A known healthy
                // refusal discards only its task; spent grant work is retained.
                // A learned Begin, possible write or unwind remains blocked.
                if !active.begun
                    && host.storage_failure().is_none()
                    && match active.receipt.request.selection.budget {
                        FileStreamResetBudget::Native(_) => true,
                        FileStreamResetBudget::Learned(_) => host
                            .pending_learned_reset()
                            .is_ok_and(|pending| pending.is_none()),
                    }
                {
                    selected.entered = None;
                }
                Ok(Some(record.clone()))
            }
        }
    }
}

fn admission(
    host: &FileOversight,
    grant: &Grant,
    selected: &Selection,
    active: &Active,
) -> Result<(), FileStreamResetError> {
    if !selected.opportunity {
        return Err(FileStreamResetError::Unsupported);
    }
    let state = host.inspect();
    if state.stop.is_some() || state.control.suspended {
        return Err(FileStreamResetError::Unsupported);
    }
    let current = port::basis(selected.scope, host).map_err(port::native_error)?;
    let expected = active.receipt.request.expected;
    if matches!(
        active.receipt.request.selection.budget,
        FileStreamResetBudget::Native(_)
    ) {
        if current != expected
            || port::numerical(host).map_err(port::native_error)?.1 != active.position
        {
            return Err(FileStreamResetError::StalePredecessor);
        }
        if usize::try_from(current.journal_revision)
            .ok()
            .is_none_or(|events| events > grant.max_replay_events)
        {
            return Err(FileStreamResetError::Capacity);
        }
        return Ok(());
    }
    if current.control_sequence != expected.control_sequence
        || current.actor_revision != expected.actor_revision
        || current.authority_epoch != expected.authority_epoch
    {
        return Err(FileStreamResetError::StalePredecessor);
    }
    if !active.begun
        && host
            .learned_generation_inspection()
            .map_err(port::native_error)?
            .numerical
            .position
            != active.position
    {
        return Err(FileStreamResetError::StalePredecessor);
    }
    let events =
        usize::try_from(current.journal_revision).map_err(|_| FileStreamResetError::Capacity)?;
    let needed = if active.begun {
        events
    } else {
        events
            .checked_add(1)
            .ok_or(FileStreamResetError::Capacity)?
    };
    if needed > grant.max_replay_events {
        return Err(FileStreamResetError::Capacity);
    }
    // The per-operation reservation already covers two complete bounded
    // prefixes, including every explicit catch-up tail. It is never refunded.
    Ok(())
}

fn advance(
    active: &mut Active,
    host: &mut FileOversight,
    max_events: usize,
    max_replay_events: usize,
) -> Result<bool, FileStreamResetError> {
    let stage = std::mem::replace(&mut active.stage, Stage::Entered);
    match stage {
        Stage::Queued => {
            let request = &active.receipt.request;
            match request.selection.budget {
                FileStreamResetBudget::Learned(budget) => {
                    let checkpoint = host
                        .learned_stream_checkpoint(request.selection.checkpoint)
                        .map_err(port::native_error)?;
                    let task = host
                        .prepare_learned_stream_reset_intent(
                            host.revision(),
                            &checkpoint,
                            request.control(),
                            budget,
                            request.selection.first_incident_sequence,
                        )
                        .map_err(port::native_error)?;
                    active.stage = Stage::Intent(task);
                    active.receipt.outcome = FileStreamResetOutcome::PreparingIntent;
                }
                FileStreamResetBudget::Native(budget) => {
                    let checkpoint = host
                        .decoder_stream_checkpoint(request.selection.checkpoint)
                        .map_err(port::native_error)?;
                    let task = host
                        .prepare_decoder_stream_reset(
                            host.revision(),
                            &checkpoint,
                            request.control(),
                            budget,
                            request.selection.first_incident_sequence,
                            max_replay_events,
                        )
                        .map_err(port::native_error)?;
                    active.stage = Stage::NativeCompletion(task);
                    active.receipt.outcome = FileStreamResetOutcome::PreparingCompletion;
                }
            }
            Ok(false)
        }
        Stage::Intent(task) => advance_intent(active, host, task, false, max_events),
        Stage::IntentReady(task) => advance_intent(active, host, task, true, max_events),
        Stage::Begun => {
            let task = host
                .prepare_learned_stream_reset_completion(
                    host.revision(),
                    active.receipt.request.operation,
                )
                .map_err(port::native_error)?;
            active.stage = Stage::Completion(task);
            active.receipt.outcome = FileStreamResetOutcome::PreparingCompletion;
            Ok(false)
        }
        Stage::Completion(task) => advance_completion(active, host, task, false, max_events),
        Stage::CompletionReady(task) => advance_completion(active, host, task, true, max_events),
        Stage::NativeCompletion(task) => {
            advance_native_completion(active, host, task, false, max_events)
        }
        Stage::NativeCompletionReady(task) => {
            advance_native_completion(active, host, task, true, max_events)
        }
        Stage::Entered => Err(FileStreamResetError::Unavailable),
    }
}

fn advance_native_completion(
    active: &mut Active,
    host: &mut FileOversight,
    mut task: FileDecoderStreamResetPreparation,
    may_finish: bool,
    max_events: usize,
) -> Result<bool, FileStreamResetError> {
    let before = task.progress();
    if may_finish && before.status == FileDecoderCheckpointPreparationStatus::Ready {
        active.receipt.replayed_events = before.replayed_events;
        // Native reset has one original transaction and no Begin event. This
        // separate call preserves a Stop opportunity after history is Ready.
        let result = task.finish(host).map_err(port::native_error)?;
        let after =
            port::basis(active.receipt.request.expected.scope, host).map_err(port::native_error)?;
        active.receipt.after = Some(after);
        active.receipt.completion = Some(result.map(|result| FileStreamResetCompletion {
            control: result.control,
            actor_revision: result.actor_revision,
            position: result.position,
        }));
        active.receipt.outcome = FileStreamResetOutcome::Completed;
        active.receipt.failure = None;
        return Ok(true);
    }
    let result = task.advance(host, before.replayed_events, max_events);
    active.receipt.replayed_events = task.progress().replayed_events;
    let progress = result.map_err(port::native_error)?;
    if progress.status == FileDecoderCheckpointPreparationStatus::Ready {
        active.stage = Stage::NativeCompletionReady(task);
        active.receipt.outcome = FileStreamResetOutcome::CompletionReady;
    } else {
        active.stage = Stage::NativeCompletion(task);
        active.receipt.outcome = FileStreamResetOutcome::PreparingCompletion;
    }
    Ok(false)
}

fn advance_intent(
    active: &mut Active,
    host: &mut FileOversight,
    mut task: FileLearnedStreamResetIntentPreparation,
    may_finish: bool,
    max_events: usize,
) -> Result<bool, FileStreamResetError> {
    let before = task.progress();
    if may_finish
        && before.status == FileLearnedStepPreparationStatus::Ready
        && before.journal_revision == host.revision()
    {
        active.intent_replayed = before.replayed_events;
        active.receipt.replayed_events = before.replayed_events;
        task.finish(host).map_err(port::native_error)?;
        active.begun = true;
        active.stage = Stage::Begun;
        active.receipt.outcome = FileStreamResetOutcome::Begun;
        return Ok(false);
    }
    let result = if before.journal_revision == host.revision() {
        task.advance(host, before.replayed_events, max_events)
    } else {
        task.catch_up(host, host.revision(), before.replayed_events, max_events)
    };
    active.receipt.replayed_events = task.progress().replayed_events;
    let progress = result.map_err(port::native_error)?;
    if progress.status == FileLearnedStepPreparationStatus::Ready {
        active.stage = Stage::IntentReady(task);
        active.receipt.outcome = FileStreamResetOutcome::IntentReady;
    } else {
        active.stage = Stage::Intent(task);
        active.receipt.outcome = FileStreamResetOutcome::PreparingIntent;
    }
    Ok(false)
}

fn advance_completion(
    active: &mut Active,
    host: &mut FileOversight,
    mut task: FileLearnedResetPreparation,
    may_finish: bool,
    max_events: usize,
) -> Result<bool, FileStreamResetError> {
    let before = task.progress();
    if may_finish
        && before.status == FileLearnedStepPreparationStatus::Ready
        && before.journal_revision == host.revision()
    {
        active.receipt.replayed_events = active
            .intent_replayed
            .checked_add(before.replayed_events)
            .ok_or(FileStreamResetError::Capacity)?;
        let result = task.finish(host).map_err(port::native_error)?;
        let after =
            port::basis(active.receipt.request.expected.scope, host).map_err(port::native_error)?;
        let completion = result.map(|result| FileStreamResetCompletion {
            control: result.control,
            actor_revision: result.actor_revision,
            position: result.position,
        });
        active.receipt.after = Some(after);
        active.receipt.completion = Some(completion);
        active.receipt.outcome = FileStreamResetOutcome::Completed;
        active.receipt.failure = None;
        return Ok(true);
    }
    let result = if before.journal_revision == host.revision() {
        task.advance(host, before.replayed_events, max_events)
    } else {
        task.catch_up(host, host.revision(), before.replayed_events, max_events)
    };
    active.receipt.replayed_events = active
        .intent_replayed
        .checked_add(task.progress().replayed_events)
        .ok_or(FileStreamResetError::Capacity)?;
    let progress = result.map_err(port::native_error)?;
    if progress.status == FileLearnedStepPreparationStatus::Ready {
        active.stage = Stage::CompletionReady(task);
        active.receipt.outcome = FileStreamResetOutcome::CompletionReady;
    } else {
        active.stage = Stage::Completion(task);
        active.receipt.outcome = FileStreamResetOutcome::PreparingCompletion;
    }
    Ok(false)
}
