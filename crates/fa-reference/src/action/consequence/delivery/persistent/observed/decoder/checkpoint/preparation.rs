//! Bounded reconstruction for original native checkpoint transactions.
//! Ready verifies history only; the original finalizer alone captures or resets.
use super::super::super::super::MAX_JOURNAL_EVENTS;
use super::{
    CheckpointRequest, DecoderBudget, Error, FileDecoderCheckpoint, FileOversight,
    FileResetRequest, HostedResetReceipt, JournalError, Machine, Rc,
    stream::FileDecoderStreamCheckpoint,
};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDecoderCheckpointPreparationStatus {
    Replaying,
    /// History is verified. No new capture, numerical reset or write has run.
    Ready,
    /// An original reducer did not return. This candidate cannot be reused.
    Interrupted,
    Failed(Error),
}

/// Original journal records, not CPU, numerical work, wall time or cancellation
/// latency. One historical record and the final operation remain synchronous.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileDecoderCheckpointPreparationProgress {
    pub journal_revision: u64,
    pub checkpoint: u64,
    pub operation: Option<u64>,
    pub replayed_events: usize,
    pub total_events: usize,
    pub status: FileDecoderCheckpointPreparationStatus,
}

/// Private, frozen reconstruction for exactly one original request. It neither
/// borrows the live owner nor keeps its store lock alive. No caller can replace
/// the request, install the candidate or reset the verified prefix cursor.
struct Preparation {
    issuer: Rc<()>,
    revision: u64,
    request: CheckpointRequest,
    replayed: usize,
    total: usize,
    status: FileDecoderCheckpointPreparationStatus,
    candidate: Machine,
}

impl Preparation {
    fn new(
        host: &FileOversight,
        revision: u64,
        request: CheckpointRequest,
        max_replay_events: usize,
    ) -> Result<Self, JournalError> {
        if max_replay_events == 0 {
            return Err(Error::InvalidInput.into());
        }
        if max_replay_events > MAX_JOURNAL_EVENTS || host.events.len() > max_replay_events {
            return Err(Error::Limit.into());
        }
        host.check_decoder_checkpoint_transaction(revision, &request)?;
        // Fresh work only. Exact historical retries remain on the existing
        // synchronous APIs and never construct another replay candidate.
        host.machine.check_decoder_checkpoint_request(&request)?;
        Ok(Self {
            issuer: Rc::clone(&host.issuer),
            revision,
            request,
            replayed: 0,
            total: host.events.len(),
            status: FileDecoderCheckpointPreparationStatus::Replaying,
            candidate: Machine::new(&host.profile)?,
        })
    }

    fn checkpoint(&self) -> u64 {
        match &self.request {
            CheckpointRequest::Capture { checkpoint, .. }
            | CheckpointRequest::StreamCapture { checkpoint, .. }
            | CheckpointRequest::Reset { checkpoint, .. }
            | CheckpointRequest::StreamReset { checkpoint, .. } => *checkpoint,
        }
    }

    fn operation(&self) -> Option<u64> {
        match &self.request {
            CheckpointRequest::Reset { control, .. }
            | CheckpointRequest::StreamReset { control, .. } => Some(control.operation),
            _ => None,
        }
    }

    fn progress(&self) -> FileDecoderCheckpointPreparationProgress {
        FileDecoderCheckpointPreparationProgress {
            journal_revision: self.revision,
            checkpoint: self.checkpoint(),
            operation: self.operation(),
            replayed_events: self.replayed,
            total_events: self.total,
            status: self.status,
        }
    }

    fn check_status(&self) -> Result<(), JournalError> {
        match self.status {
            FileDecoderCheckpointPreparationStatus::Interrupted => Err(JournalError::Unavailable),
            FileDecoderCheckpointPreparationStatus::Failed(error) => Err(error.into()),
            _ => Ok(()),
        }
    }

    fn check_owner_cut(&self, host: &FileOversight) -> Result<(), JournalError> {
        if !Rc::ptr_eq(&self.issuer, &host.issuer) {
            return Err(Error::Binding.into());
        }
        // This also rechecks the original source-interruption latch and the
        // operation's existing admission law, even for an already Ready task.
        host.check_decoder_checkpoint_transaction(self.revision, &self.request)?;
        if host.events.len() != self.total {
            return Err(Error::Stale.into());
        }
        Ok(())
    }

    fn advance(
        &mut self,
        host: &FileOversight,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.check_status()?;
        if expected_events != self.replayed {
            return Err(Error::Stale.into());
        }
        if max_events == 0 {
            return Err(Error::InvalidInput.into());
        }
        if max_events > MAX_JOURNAL_EVENTS {
            return Err(Error::Limit.into());
        }
        self.check_owner_cut(host)?;
        if self.status == FileDecoderCheckpointPreparationStatus::Ready {
            return Ok(self.progress());
        }
        let end = self.replayed.saturating_add(max_events).min(self.total);
        while self.replayed < end {
            self.status = FileDecoderCheckpointPreparationStatus::Interrupted;
            if let Err(error) = self.candidate.apply(&host.events[self.replayed]) {
                self.status = FileDecoderCheckpointPreparationStatus::Failed(error);
                return Err(error.into());
            }
            self.replayed += 1;
            self.status = FileDecoderCheckpointPreparationStatus::Replaying;
        }
        if self.replayed == self.total {
            self.status = FileDecoderCheckpointPreparationStatus::Ready;
        }
        Ok(self.progress())
    }

    fn finish(self, host: &mut FileOversight) -> Result<(), JournalError> {
        self.check_status()?;
        self.check_owner_cut(host)?;
        if self.status != FileDecoderCheckpointPreparationStatus::Ready {
            return Err(Error::Incomplete.into());
        }
        // The same finalizer as the original synchronous path. It rechecks the
        // request, poisons before entering reset, and acknowledges only the
        // original persisted event. It never replays this verified prefix.
        host.persist_prepared_decoder_checkpoint(self.revision, self.request, self.candidate)
    }
}

/// Sealed preparation of one fresh ordinary native checkpoint. Dropping it
/// changes no live state and creates no checkpoint, incident or journal entry.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::decoder::checkpoint::FileDecoderCheckpointPreparation;
/// fn duplicate(task: FileDecoderCheckpointPreparation) { task.clone(); }
/// ```
#[must_use = "finish the original capture or drop the preparation without capturing"]
pub struct FileDecoderCheckpointPreparation {
    replay: Preparation,
}

/// Sealed preparation of one fresh native reset operation. No reset, incident,
/// refund or effect-key withdrawal occurs while its history is being replayed.
#[must_use = "finish the original reset or drop the preparation without resetting"]
pub struct FileDecoderResetPreparation {
    replay: Preparation,
}

/// Distinct preparation of the original receipt-confirmed stream checkpoint.
/// It cannot capture an ordinary checkpoint or return an effect permit.
#[must_use = "finish the original stream capture or drop the preparation without capturing"]
pub struct FileDecoderStreamCheckpointPreparation {
    replay: Preparation,
}

/// Distinct preparation of one original reset within a confirmed Message cut.
/// The selected audience, incident declaration, budgets and request never change.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::observed::decoder::checkpoint::{
///     FileDecoderResetPreparation, stream::FileDecoderStreamResetPreparation};
/// fn downgrade(task: FileDecoderStreamResetPreparation) -> FileDecoderResetPreparation { task }
/// ```
#[must_use = "finish the original stream reset or drop the preparation without resetting"]
pub struct FileDecoderStreamResetPreparation {
    replay: Preparation,
}

impl FileOversight {
    /// Prepare a fresh quiet native checkpoint, retaining the exact live journal
    /// cut. The explicit total history bound is checked before reconstruction.
    /// For an existing ID, use decoder_checkpoint or the original exact-retry
    /// capture API. Preparation alone creates no retained checkpoint or authority.
    pub fn prepare_decoder_checkpoint(
        &self,
        revision: u64,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
        max_replay_events: usize,
    ) -> Result<FileDecoderCheckpointPreparation, JournalError> {
        Ok(FileDecoderCheckpointPreparation {
            replay: Preparation::new(
                self,
                revision,
                CheckpointRequest::Capture {
                    checkpoint,
                    actor_revision,
                    epoch: authority_epoch,
                },
                max_replay_events,
            )?,
        })
    }

    /// Prepare a fresh capture at the original receipt-confirmed Message.
    /// Full audience/source/numerical identity must already satisfy the same
    /// stream capture law. No source, clock or numerical work is refreshed.
    pub fn prepare_decoder_stream_checkpoint(
        &self,
        revision: u64,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
        after_request: u64,
        max_replay_events: usize,
    ) -> Result<FileDecoderStreamCheckpointPreparation, JournalError> {
        Ok(FileDecoderStreamCheckpointPreparation {
            replay: Preparation::new(
                self,
                revision,
                CheckpointRequest::StreamCapture {
                    checkpoint,
                    actor_revision,
                    epoch: authority_epoch,
                    after_request,
                },
                max_replay_events,
            )?,
        })
    }

    /// Prepare one fresh original native reset against this owner's branded
    /// historical checkpoint. The actual reset and its numerical replay budget
    /// are still evaluated only by the existing finalizer. For an already
    /// recorded operation, use the original synchronous exact-retry API.
    pub fn prepare_decoder_reset(
        &self,
        revision: u64,
        checkpoint: &FileDecoderCheckpoint,
        control: FileResetRequest,
        budget: DecoderBudget,
        max_replay_events: usize,
    ) -> Result<FileDecoderResetPreparation, JournalError> {
        self.check_decoder_checkpoint(checkpoint)?;
        Ok(FileDecoderResetPreparation {
            replay: Preparation::new(
                self,
                revision,
                CheckpointRequest::Reset {
                    checkpoint: checkpoint.id(),
                    control,
                    budget,
                },
                max_replay_events,
            )?,
        })
    }

    /// Prepare one fresh typed stream reset, with the same original audience
    /// and supervisor-declared incident frontier. Pending/sent/Unknown effects,
    /// changed audience, recovery pause and original reset accounting retain
    /// their existing laws. Ready is not a restoration acknowledgment.
    pub fn prepare_decoder_stream_reset(
        &self,
        revision: u64,
        checkpoint: &FileDecoderStreamCheckpoint,
        control: FileResetRequest,
        budget: DecoderBudget,
        first_incident_sequence: u64,
        max_replay_events: usize,
    ) -> Result<FileDecoderStreamResetPreparation, JournalError> {
        self.check_decoder_stream_checkpoint(checkpoint)?;
        Ok(FileDecoderStreamResetPreparation {
            replay: Preparation::new(
                self,
                revision,
                CheckpointRequest::StreamReset {
                    checkpoint: checkpoint.id(),
                    control,
                    budget,
                    first_incident_sequence,
                },
                max_replay_events,
            )?,
        })
    }
}

impl FileDecoderCheckpointPreparation {
    pub fn progress(&self) -> FileDecoderCheckpointPreparationProgress {
        self.replay.progress()
    }

    /// Replay at most max_events original records at the exact frozen cut.
    /// The caller may service independent Stop before the next turn or finish.
    /// Every intervening journal change refuses; there is no implicit catch-up.
    pub fn advance(
        &mut self,
        host: &FileOversight,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.replay.advance(host, expected_events, max_events)
    }

    /// Capture through the original acknowledgment boundary, without a second
    /// historical replay. Capture, encoding and storage remain synchronous.
    pub fn finish(self, host: &mut FileOversight) -> Result<FileDecoderCheckpoint, JournalError> {
        let checkpoint = self.replay.checkpoint();
        self.replay.finish(host)?;
        host.decoder_checkpoint(checkpoint)
    }
}

impl FileDecoderResetPreparation {
    pub fn progress(&self) -> FileDecoderCheckpointPreparationProgress {
        self.replay.progress()
    }

    /// Replay bounded original history only. Ready returns control before the
    /// original reset so independent Stop can invalidate the selected cut.
    pub fn advance(
        &mut self,
        host: &FileOversight,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.replay.advance(host, expected_events, max_events)
    }

    /// Execute the original reset and preserve its nested acknowledgment law:
    /// outer Err is unacknowledged; inner Err is the original retained refusal.
    /// Numerical reset, witness encoding and canonical replacement are synchronous.
    pub fn finish(
        self,
        host: &mut FileOversight,
    ) -> Result<Result<HostedResetReceipt, Error>, JournalError> {
        let operation = self
            .replay
            .operation()
            .expect("sealed native reset preparation");
        self.replay.finish(host)?;
        host.decoder_reset_result(operation)
    }
}

impl FileDecoderStreamCheckpointPreparation {
    pub fn progress(&self) -> FileDecoderCheckpointPreparationProgress {
        self.replay.progress()
    }

    /// Verify bounded original history without capturing the stream or changing
    /// its current audience, source, numerical state or publication authority.
    pub fn advance(
        &mut self,
        host: &FileOversight,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.replay.advance(host, expected_events, max_events)
    }

    /// Capture the same complete confirmed Message and original numerical pair.
    /// Only the original successful durable write returns a branded handle.
    pub fn finish(
        self,
        host: &mut FileOversight,
    ) -> Result<FileDecoderStreamCheckpoint, JournalError> {
        let checkpoint = self.replay.checkpoint();
        self.replay.finish(host)?;
        host.decoder_stream_checkpoint(checkpoint)
    }
}

impl FileDecoderStreamResetPreparation {
    pub fn progress(&self) -> FileDecoderCheckpointPreparationProgress {
        self.replay.progress()
    }

    /// Verify a bounded prefix at the frozen original owner/cut. No reset,
    /// refund, incident increment, key retirement or new text intent occurs.
    pub fn advance(
        &mut self,
        host: &FileOversight,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.replay.advance(host, expected_events, max_events)
    }

    /// Apply the existing typed stream reset and return only its acknowledged
    /// result. Audience history, spent work, effects, floors and recovery pause
    /// are retained by the original implementation. This grants no publication.
    pub fn finish(
        self,
        host: &mut FileOversight,
    ) -> Result<Result<HostedResetReceipt, Error>, JournalError> {
        let operation = self
            .replay
            .operation()
            .expect("sealed native stream reset preparation");
        self.replay.finish(host)?;
        host.decoder_reset_result(operation)
    }
}

impl fmt::Debug for FileDecoderCheckpointPreparation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileDecoderCheckpointPreparation")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for FileDecoderResetPreparation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileDecoderResetPreparation")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for FileDecoderStreamCheckpointPreparation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileDecoderStreamCheckpointPreparation")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for FileDecoderStreamResetPreparation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileDecoderStreamResetPreparation")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}
