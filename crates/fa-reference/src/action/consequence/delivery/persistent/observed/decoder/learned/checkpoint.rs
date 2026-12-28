//! Durable handles for original paired learned numerical/authority checkpoints.
//! Recovery reconstructs the pair from original execution, never imported state.
use super::{
    DecoderEvent, Event, FileOversight, JournalError, LearnedEvent, MAX_WITNESS_BYTES, Machine,
    Reader, Transition, Writer, journal,
};
use crate::Error;
use crate::action::consequence::oversight::learned_host::checkpoint::HostedLearnedRecoveryUsage;
use std::rc::Rc;

mod inspection;
mod narrow;
mod reset;
mod stream;
pub use super::preparation::{
    FileLearnedCheckpointPreparation, FileLearnedCheckpointPreparationProgress,
    FileLearnedResetPreparation, FileLearnedResetPreparationProgress,
    FileLearnedStreamResetIntentPreparation,
};
pub(in super::super::super) use narrow::check_retry_event as check_stream_narrow_retry_event;
pub(in super::super::super) use narrow::write_narrow_request;
pub use narrow::{FileLearnedStreamNarrowControl, FileLearnedStreamNarrowRequest};
pub use stream::FileLearnedStreamCheckpoint;
#[cfg(test)]
#[path = "checkpoint/cooperative_reset_tests.rs"]
mod cooperative_reset_tests;
#[cfg(test)]
#[path = "checkpoint/cooperative_tests.rs"]
mod cooperative_tests;
pub use inspection::{FileLearnedResetRecord, FileLearnedResetSnapshot};
#[cfg(test)]
#[path = "tests/fixture.rs"]
mod read_fixture;
#[cfg(test)]
#[path = "checkpoint/inspection/tests.rs"]
mod read_tests;
pub(in super::super::super) use reset::write_intent;
pub use reset::{FileLearnedResetIntent, PendingLearnedReset};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileLearnedCheckpointInfo {
    pub checkpoint: u64,
    pub actor_revision: u64,
    pub authority_epoch: u64,
    pub control_sequence: u64,
    pub stream: u64,
    pub position: u64,
    pub sampled_draws: u64,
}

/// Reacquire from the recovered owner. This contains no cache, sampler or rights.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::FilePermit;
/// use fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::checkpoint::FileLearnedCheckpoint;
/// fn grant(saved: FileLearnedCheckpoint) -> FilePermit { saved }
/// ```
#[derive(Clone, Debug)]
pub struct FileLearnedCheckpoint {
    issuer: Rc<()>,
    info: FileLearnedCheckpointInfo,
}
impl FileLearnedCheckpoint {
    pub fn id(&self) -> u64 {
        self.info.checkpoint
    }
    pub fn info(&self) -> &FileLearnedCheckpointInfo {
        &self.info
    }
}

#[derive(Clone)]
pub(in super::super::super) enum CheckpointEvent {
    BeginReset(Rc<FileLearnedResetIntent>),
    Reset {
        operation: u64,
        witness: Rc<[u8]>,
    },
    Capture {
        checkpoint: u64,
        actor_revision: u64,
        epoch: u64,
        witness: Rc<[u8]>,
    },
    StreamCapture {
        checkpoint: u64,
        actor_revision: u64,
        epoch: u64,
        witness: Rc<[u8]>,
    },
    BeginStreamReset {
        intent: Rc<FileLearnedResetIntent>,
        first_incident_sequence: u64,
    },
    StreamReset {
        operation: u64,
        witness: Rc<[u8]>,
    },
    StreamNarrow {
        request: Rc<FileLearnedStreamNarrowRequest>,
        witness: Rc<[u8]>,
    },
}

impl FileOversight {
    /// Capture the actual original quiet prefix and authority together. Exact
    /// retries acknowledge that historical cut; they never capture a later one.
    pub fn capture_learned_checkpoint(
        &mut self,
        revision: u64,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
    ) -> Result<FileLearnedCheckpoint, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        match self.machine.learned_checkpoint_info(checkpoint) {
            Ok(info) => {
                if info.actor_revision != actor_revision || info.authority_epoch != authority_epoch
                {
                    return Err(Error::Binding.into());
                }
                return self.learned_checkpoint(checkpoint);
            }
            Err(Error::Missing) => {}
            Err(error) => return Err(error.into()),
        }
        if revision != self.revision() {
            return Err(Error::Stale.into());
        }
        self.machine
            .check_learned_capture(checkpoint, actor_revision, authority_epoch)?;
        let shape = Event::Decoder(DecoderEvent::Learned(LearnedEvent::Checkpoint(
            CheckpointEvent::Capture {
                checkpoint,
                actor_revision,
                epoch: authority_epoch,
                witness: Rc::from(&b""[..]),
            },
        )));
        self.check_source_admission(&shape)?;
        if self.events.len() >= self.profile.delivery.limits.events {
            return Err(Error::Limit.into());
        }
        self.events.try_reserve(1).map_err(|_| Error::Limit)?;
        let mut candidate = Machine::replay(&self.profile, &self.events)?;
        let event =
            candidate.prepare_learned_capture(checkpoint, actor_revision, authority_epoch)?;
        let event = Event::Decoder(DecoderEvent::Learned(LearnedEvent::Checkpoint(event)));
        let bytes = journal::encode_next(
            &self.profile,
            self.store.identity(),
            &self.events,
            &event,
            &self.image,
        )?;
        self.persist_candidate(event, bytes, candidate, Transition::Unit)?;
        self.learned_checkpoint(checkpoint)
    }

    /// Historical identity only. No current observation or approval is revived.
    pub fn learned_checkpoint(
        &self,
        checkpoint: u64,
    ) -> Result<FileLearnedCheckpoint, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(FileLearnedCheckpoint {
            issuer: Rc::clone(&self.issuer),
            info: self.machine.learned_checkpoint_info(checkpoint)?,
        })
    }

    /// Check this historical handle's owner and original capture, not present
    /// effect eligibility. A pre-recovery or foreign handle must be reacquired.
    pub fn check_learned_checkpoint(
        &self,
        checkpoint: &FileLearnedCheckpoint,
    ) -> Result<(), JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if !Rc::ptr_eq(&self.issuer, &checkpoint.issuer)
            || self.machine.learned_checkpoint_info(checkpoint.id())? != checkpoint.info
        {
            return Err(Error::Binding.into());
        }
        Ok(())
    }

    pub fn learned_recovery_usage(&self) -> Result<HostedLearnedRecoveryUsage, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(self.machine.broker.hosted_learned_recovery_usage()?)
    }
}

pub(in super::super::super) fn write(w: &mut Writer, event: &CheckpointEvent) -> Result<(), Error> {
    match event {
        CheckpointEvent::StreamNarrow { request, witness } => {
            check_witness(witness)?;
            w.u8(6)?;
            narrow::write_narrow_request(w, request)?;
            w.blob(witness)?;
        }
        CheckpointEvent::BeginReset(intent) => {
            w.u8(1)?;
            reset::write_intent(w, intent)?;
        }
        CheckpointEvent::BeginStreamReset {
            intent,
            first_incident_sequence,
        } => {
            if *first_incident_sequence == 0 {
                return Err(Error::InvalidInput);
            }
            w.u8(4)?;
            reset::write_intent(w, intent)?;
            w.u64(*first_incident_sequence)?;
        }
        CheckpointEvent::StreamReset { operation, witness } => {
            if *operation == 0 {
                return Err(Error::InvalidInput);
            }
            check_witness(witness)?;
            w.u8(5)?;
            w.u64(*operation)?;
            w.blob(witness)?;
        }
        CheckpointEvent::StreamCapture {
            checkpoint,
            actor_revision,
            epoch,
            witness,
        } => {
            if *checkpoint == 0 {
                return Err(Error::InvalidInput);
            }
            check_witness(witness)?;
            w.u8(3)?;
            w.u64(*checkpoint)?;
            w.u64(*actor_revision)?;
            w.u64(*epoch)?;
            w.blob(witness)?;
        }
        CheckpointEvent::Reset { operation, witness } => {
            if *operation == 0 {
                return Err(Error::InvalidInput);
            }
            check_witness(witness)?;
            w.u8(2)?;
            w.u64(*operation)?;
            w.blob(witness)?;
        }
        CheckpointEvent::Capture {
            checkpoint,
            actor_revision,
            epoch,
            witness,
        } => {
            if *checkpoint == 0 {
                return Err(Error::InvalidInput);
            }
            check_witness(witness)?;
            w.u8(0)?;
            w.u64(*checkpoint)?;
            w.u64(*actor_revision)?;
            w.u64(*epoch)?;
            w.blob(witness)?;
        }
    }
    Ok(())
}
pub(in super::super::super) fn read(r: &mut Reader<'_>) -> Result<CheckpointEvent, Error> {
    match r.u8()? {
        6 => {
            let request = Rc::new(narrow::read_narrow_request(r)?);
            let witness = r.blob(MAX_WITNESS_BYTES)?;
            check_witness(witness)?;
            Ok(CheckpointEvent::StreamNarrow {
                request,
                witness: Rc::from(witness),
            })
        }
        1 => Ok(CheckpointEvent::BeginReset(Rc::new(reset::read_intent(r)?))),
        4 => {
            let intent = Rc::new(reset::read_intent(r)?);
            let first_incident_sequence = r.u64()?;
            if first_incident_sequence == 0 {
                return Err(Error::InvalidInput);
            }
            Ok(CheckpointEvent::BeginStreamReset {
                intent,
                first_incident_sequence,
            })
        }
        5 => {
            let operation = r.u64()?;
            if operation == 0 {
                return Err(Error::InvalidInput);
            }
            let witness = r.blob(MAX_WITNESS_BYTES)?;
            check_witness(witness)?;
            Ok(CheckpointEvent::StreamReset {
                operation,
                witness: Rc::from(witness),
            })
        }
        3 => {
            let checkpoint = r.u64()?;
            let actor_revision = r.u64()?;
            let epoch = r.u64()?;
            if checkpoint == 0 {
                return Err(Error::InvalidInput);
            }
            let witness = r.blob(MAX_WITNESS_BYTES)?;
            check_witness(witness)?;
            Ok(CheckpointEvent::StreamCapture {
                checkpoint,
                actor_revision,
                epoch,
                witness: Rc::from(witness),
            })
        }
        2 => {
            let operation = r.u64()?;
            if operation == 0 {
                return Err(Error::InvalidInput);
            }
            let witness = r.blob(MAX_WITNESS_BYTES)?;
            check_witness(witness)?;
            Ok(CheckpointEvent::Reset {
                operation,
                witness: Rc::from(witness),
            })
        }
        0 => {
            let checkpoint = r.u64()?;
            let actor_revision = r.u64()?;
            let epoch = r.u64()?;
            if checkpoint == 0 {
                return Err(Error::InvalidInput);
            }
            let witness = r.blob(MAX_WITNESS_BYTES)?;
            check_witness(witness)?;
            Ok(CheckpointEvent::Capture {
                checkpoint,
                actor_revision,
                epoch,
                witness: Rc::from(witness),
            })
        }
        _ => Err(Error::InvalidInput),
    }
}
fn check_witness(witness: &[u8]) -> Result<(), Error> {
    if witness.is_empty() {
        return Err(Error::Incomplete);
    }
    if witness.len() > MAX_WITNESS_BYTES {
        return Err(Error::Limit);
    }
    Ok(())
}
