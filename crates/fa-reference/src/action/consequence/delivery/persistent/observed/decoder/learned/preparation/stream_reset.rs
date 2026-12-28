//! Cooperative admission for the original stream-kind write-ahead reset.
//! Neither construction nor history replay acknowledges an intent or restore.
use super::super::super::super::containment::FileResetRequest;
use super::super::{
    checkpoint::{CheckpointEvent, FileLearnedResetIntent, FileLearnedStreamCheckpoint},
    journal,
};
use super::{
    DecoderEvent, Error, Event, FileLearnedResetPreparationProgress, FileLearnedStepPreparation,
    FileLearnedStepPreparationStatus, FileOversight, JournalError, LearnedEvent, LearnedStepIntent,
    Machine, Operation, Rc, fmt,
};
use crate::action::consequence::activation::tensor::kv::decoder::monitoring::restart::KvRestartBudget;

/// Private historical reconstruction for one exact original reset instruction.
/// Dropping this task before finish leaves no new durable intent. After finish,
/// the separate stream completion preparation must verify Begin before auditing.
/// No checkpoint image, original owner, tensor, permit or approval is exposed.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::FileLearnedStreamResetIntentPreparation;
/// fn duplicate(task: FileLearnedStreamResetIntentPreparation) { task.clone(); }
/// ```
#[must_use = "finish the stream reset intent preparation or drop it without an intent"]
pub struct FileLearnedStreamResetIntentPreparation {
    replay: FileLearnedStepPreparation,
}
impl fmt::Debug for FileLearnedStreamResetIntentPreparation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileLearnedStreamResetIntentPreparation")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Select the original branded stream checkpoint, full control predecessor,
    /// incident frontier and audit allowance before any historical replay. Both
    /// ordinary event slots must be available. Completed/pending retries use the
    /// original reset APIs; this constructor creates only a fresh intent task.
    pub fn prepare_learned_stream_reset_intent(
        &self,
        revision: u64,
        checkpoint: &FileLearnedStreamCheckpoint,
        control: FileResetRequest,
        budget: KvRestartBudget,
        first_incident_sequence: u64,
    ) -> Result<FileLearnedStreamResetIntentPreparation, JournalError> {
        self.check_learned_stream_checkpoint(checkpoint)?;
        let intent = Rc::new(FileLearnedResetIntent {
            checkpoint: checkpoint.id(),
            control,
            budget,
        });
        let numerical = self.learned_generation_inspection()?.numerical;
        let predecessor = LearnedStepIntent {
            actor_revision: numerical.actor_revision,
            position: numerical.position,
        };
        self.check_learned_stream_reset_intent_preparation(
            revision,
            &intent,
            first_incident_sequence,
            predecessor,
        )?;
        Ok(FileLearnedStreamResetIntentPreparation {
            replay: FileLearnedStepPreparation {
                issuer: Rc::clone(&self.issuer),
                revision,
                intent: predecessor,
                total: self.events.len(),
                replayed: 0,
                status: FileLearnedStepPreparationStatus::Replaying,
                candidate: Machine::new(&self.profile)?,
                operation: Operation::StreamResetIntent {
                    intent,
                    first_incident_sequence,
                },
            },
        })
    }

    pub(super) fn check_learned_stream_reset_intent_preparation(
        &self,
        revision: u64,
        intent: &FileLearnedResetIntent,
        first_incident_sequence: u64,
        predecessor: LearnedStepIntent,
    ) -> Result<(), JournalError> {
        intent.validate()?;
        self.check_learned_event_capacity(revision, 2)?;
        let numerical = self.learned_generation_inspection()?.numerical;
        if numerical.actor_revision != predecessor.actor_revision
            || numerical.position != predecessor.position
        {
            return Err(Error::Stale.into());
        }
        // Match synchronous Begin's retry/kind gate before admitting a fresh
        // task. A completed checkpoint-narrow or legacy-reset operation cannot
        // acquire a stream reset intent merely by reusing its numeric key.
        self.machine
            .check_learned_reset_kind(intent.control().operation, true)?;
        self.machine
            .check_learned_stream_reset_intent(intent, first_incident_sequence)?;
        let event = Event::Decoder(DecoderEvent::Learned(intent_shape(
            Rc::new(intent.clone()),
            first_incident_sequence,
        )));
        self.machine.check_generated_text_origin(&event)?;
        self.check_source_admission(&event)?;
        Ok(())
    }
}

pub(super) fn intent_shape(
    intent: Rc<FileLearnedResetIntent>,
    first_incident_sequence: u64,
) -> LearnedEvent {
    LearnedEvent::Checkpoint(CheckpointEvent::BeginStreamReset {
        intent,
        first_incident_sequence,
    })
}
pub(super) fn completion_shape(operation: u64) -> LearnedEvent {
    LearnedEvent::Checkpoint(CheckpointEvent::StreamReset {
        operation,
        witness: Rc::from(&b""[..]),
    })
}

impl FileLearnedStreamResetIntentPreparation {
    fn selection(&self) -> (&Rc<FileLearnedResetIntent>, u64) {
        match &self.replay.operation {
            Operation::StreamResetIntent {
                intent,
                first_incident_sequence,
            } => (intent, *first_incident_sequence),
            _ => unreachable!("private stream reset intent preparation"),
        }
    }

    pub fn progress(&self) -> FileLearnedResetPreparationProgress {
        let (intent, _) = self.selection();
        let progress = self.replay.progress();
        FileLearnedResetPreparationProgress {
            journal_revision: progress.journal_revision,
            operation: intent.control().operation,
            checkpoint: intent.checkpoint(),
            replayed_events: progress.replayed_events,
            total_events: progress.total_events,
            status: progress.status,
        }
    }

    /// Strict same-owner/cut/cursor admission and at most max_events ORIGINAL
    /// reductions. No Begin, audit, restore, new source or output occurs here.
    pub fn advance(
        &mut self,
        host: &FileOversight,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileLearnedResetPreparationProgress, JournalError> {
        self.replay.advance(host, expected_events, max_events)?;
        Ok(self.progress())
    }

    /// Adopt an explicitly observed appended tail without restarting verified
    /// history. The complete fixed instruction and numerical predecessor must
    /// remain admissible. A new actor/control/authority cut cannot be substituted.
    pub fn catch_up(
        &mut self,
        host: &FileOversight,
        expected_revision: u64,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileLearnedResetPreparationProgress, JournalError> {
        self.replay
            .catch_up(host, expected_revision, expected_events, max_events)?;
        Ok(self.progress())
    }

    /// Acknowledge ONLY the original BeginStreamReset after all history passes.
    /// No second history replay or reset audit is hidden here. The original
    /// event encoding, reducer, storage poison and acknowledgment laws remain.
    /// Finishing leaves a durable unresolved reset; completion is another stage.
    pub fn finish(self, host: &mut FileOversight) -> Result<(), JournalError> {
        let replay = self.replay;
        replay.check_status()?;
        replay.check_owner_cut(host)?;
        if replay.status != FileLearnedStepPreparationStatus::Ready {
            return Err(Error::Incomplete.into());
        }
        let (intent, first_incident_sequence) = match &replay.operation {
            Operation::StreamResetIntent {
                intent,
                first_incident_sequence,
            } => (Rc::clone(intent), *first_incident_sequence),
            _ => return Err(Error::Binding.into()),
        };
        host.check_learned_stream_reset_intent_preparation(
            replay.revision,
            &intent,
            first_incident_sequence,
            replay.intent,
        )?;
        let event = Event::Decoder(DecoderEvent::Learned(intent_shape(
            intent,
            first_incident_sequence,
        )));
        let bytes = journal::encode_next(
            &host.profile,
            host.store.identity(),
            &host.events,
            &event,
            &host.image,
        )?;
        let mut candidate = replay.candidate;
        candidate.preflight_consistency(&event)?;
        let result = candidate.apply(&event)?;
        let retain_replay = host.learned_replay.is_some();
        host.persist_control_candidate(event, bytes, candidate, result, retain_replay)?;
        Ok(())
    }
}
