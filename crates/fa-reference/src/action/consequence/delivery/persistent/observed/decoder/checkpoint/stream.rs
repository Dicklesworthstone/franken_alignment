//! Original native recovery within one receipt-confirmed complete Message cut.
pub use super::preparation::{
    FileDecoderStreamCheckpointPreparation, FileDecoderStreamResetPreparation,
};
use super::{
    CheckpointRequest, DecoderBudget, FileDecoderCheckpointInfo, FileOversight, FileResetRequest,
    HostedResetReceipt, JournalError,
};
use crate::Error;
use std::rc::Rc;

/// Historical stream-kind capture, with no numerical bytes, audience rights or
/// publication keys. Reacquire under the original recovered owner's new brand.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::observed::decoder::checkpoint::{
///     FileDecoderCheckpoint, stream::FileDecoderStreamCheckpoint};
/// fn downgrade(saved: FileDecoderStreamCheckpoint) -> FileDecoderCheckpoint { saved }
/// ```
#[derive(Clone, Debug)]
pub struct FileDecoderStreamCheckpoint {
    issuer: Rc<()>,
    info: FileDecoderCheckpointInfo,
    after_request: u64,
}
impl FileDecoderStreamCheckpoint {
    pub fn id(&self) -> u64 {
        self.info.checkpoint
    }
    pub fn info(&self) -> &FileDecoderCheckpointInfo {
        &self.info
    }
    pub fn after_request(&self) -> u64 {
        self.after_request
    }
}

impl FileOversight {
    /// Capture the exact completed native generation behind the latest accepted
    /// Executed Message receipt. The entire confirmed audience frame, profile,
    /// target and original request/source identity are replayed and retained.
    /// Pending, unconfirmed, finished, superseded numerical and predictor cuts
    /// refuse. An ordinary historical checkpoint cannot be reclassified here.
    pub fn capture_decoder_stream_checkpoint(
        &mut self,
        revision: u64,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
        after_request: u64,
    ) -> Result<FileDecoderStreamCheckpoint, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        match self.machine.decoder_stream_checkpoint_info(checkpoint) {
            Ok(info) => {
                if info.actor_revision != actor_revision
                    || info.authority_epoch != authority_epoch
                    || self
                        .machine
                        .decoder_stream_checkpoint_after_request(checkpoint)?
                        != after_request
                {
                    return Err(Error::Binding.into());
                }
                return self.decoder_stream_checkpoint(checkpoint);
            }
            Err(Error::Missing) => {}
            Err(error) => return Err(error.into()),
        }
        self.transact_checkpoint(
            revision,
            CheckpointRequest::StreamCapture {
                checkpoint,
                actor_revision,
                epoch: authority_epoch,
                after_request,
            },
        )?;
        self.decoder_stream_checkpoint(checkpoint)
    }

    /// Historical identity only. This lookup does not assert current reset or
    /// continuation eligibility and cannot recover an old approval key.
    pub fn decoder_stream_checkpoint(
        &self,
        checkpoint: u64,
    ) -> Result<FileDecoderStreamCheckpoint, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(FileDecoderStreamCheckpoint {
            issuer: Rc::clone(&self.issuer),
            info: self.machine.decoder_stream_checkpoint_info(checkpoint)?,
            after_request: self
                .machine
                .decoder_stream_checkpoint_after_request(checkpoint)?,
        })
    }

    pub(in crate::action::consequence::delivery::persistent::observed) fn check_decoder_stream_checkpoint(
        &self,
        checkpoint: &FileDecoderStreamCheckpoint,
    ) -> Result<(), JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if !Rc::ptr_eq(&self.issuer, &checkpoint.issuer)
            || self
                .machine
                .decoder_stream_checkpoint_info(checkpoint.id())?
                != checkpoint.info
            || self
                .machine
                .decoder_stream_checkpoint_after_request(checkpoint.id())?
                != checkpoint.after_request
        {
            return Err(Error::Binding.into());
        }
        Ok(())
    }

    /// Reset only within the SAME confirmed/published audience boundary through
    /// original numerical replay, lifetime accounting and containment. The
    /// incident sequence is an explicit supervisor declaration, not authenticated
    /// incident provenance; it must strictly follow capture and exist already.
    ///
    /// A pending generation must be completed or explicitly cancelled through
    /// its original API first. A sent/Unknown or unconfirmed stream effect cannot
    /// be hidden by this reset. Old generation IDs, work, effects, revocation,
    /// source/topology custody and recovered pause are never rewound.
    /// An exact retry returns its historical result before checking today's cut;
    /// only explicit continuation preparation may test that result for use now.
    pub fn reset_decoder_stream_checkpoint(
        &mut self,
        revision: u64,
        checkpoint: &FileDecoderStreamCheckpoint,
        control: FileResetRequest,
        budget: DecoderBudget,
        first_incident_sequence: u64,
    ) -> Result<Result<HostedResetReceipt, Error>, JournalError> {
        self.check_decoder_stream_checkpoint(checkpoint)?;
        let operation = control.operation;
        let request = CheckpointRequest::StreamReset {
            checkpoint: checkpoint.id(),
            control,
            budget,
            first_incident_sequence,
        };
        request.validate()?;
        if let Some(result) = self.machine.decoder_reset_retry(&request)? {
            return Ok(result);
        }
        self.transact_checkpoint(revision, request)?;
        self.decoder_reset_result(operation)
    }
}
