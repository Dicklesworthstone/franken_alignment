//! Cooperative native checkpoint work through the SAME supervised driver.
//! Preparation never holds the live host across turns or acquires effect rights.
use super::super::super::decoder::checkpoint::{
    FileDecoderCheckpointPreparation, FileDecoderCheckpointPreparationProgress,
    FileDecoderResetPreparation,
    stream::{FileDecoderStreamCheckpointPreparation, FileDecoderStreamResetPreparation},
};
use super::{
    DecoderBudget, Error, FileDecoderCheckpoint, FileDecoderStreamCheckpoint, FileOversight,
    FileResetRequest, FileSupervisedDriver, HostedResetReceipt, JournalError,
};

impl FileSupervisedDriver {
    /// Capture a fresh ordinary native checkpoint at the current original cut.
    /// The independent total history ceiling is checked before reconstruction.
    /// No capture, reset, incident, refund or publication has occurred on return.
    /// Existing identities use the original synchronous exact-retry API.
    pub fn prepare_decoder_checkpoint(
        &self,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
        max_replay_events: usize,
    ) -> Result<FileDecoderCheckpointPreparation, JournalError> {
        self.with_decoder_checkpoint_host(|host| {
            host.prepare_decoder_checkpoint(
                host.revision(),
                checkpoint,
                actor_revision,
                authority_epoch,
                max_replay_events,
            )
        })
    }

    /// Verify at most one explicit quantum of the original frozen history.
    /// No mutable host borrow or actor-admission invalidation is needed. Return
    /// to independent Stop/deadline checks before another quantum or finalization.
    /// A historical event itself remains synchronous; Ready is not a mutation.
    pub fn advance_decoder_checkpoint_preparation(
        &mut self,
        preparation: &mut FileDecoderCheckpointPreparation,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.advance_decoder_checkpoint_task(|host| {
            preparation.advance(host, expected_events, max_events)
        })
    }

    /// Finalize the fully reconstructed original operation. The retained driver
    /// maintains current helper/key custody before return or a resumed unwind.
    /// Preflight failure preserves healthy work; entered failure retains the
    /// original ledger liabilities and follows the existing poison boundary.
    pub fn finish_decoder_checkpoint_preparation(
        &mut self,
        preparation: FileDecoderCheckpointPreparation,
    ) -> Result<FileDecoderCheckpoint, JournalError> {
        self.decoder_transition(|host| preparation.finish(host))
    }

    /// Capture a fresh receipt-confirmed native stream checkpoint at this cut.
    /// The independent total history ceiling is checked before reconstruction.
    /// No capture, reset, incident, refund or publication has occurred on return.
    /// Existing identities use the original synchronous exact-retry API.
    pub fn prepare_decoder_stream_checkpoint(
        &self,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
        after_request: u64,
        max_replay_events: usize,
    ) -> Result<FileDecoderStreamCheckpointPreparation, JournalError> {
        self.with_decoder_checkpoint_host(|host| {
            host.prepare_decoder_stream_checkpoint(
                host.revision(),
                checkpoint,
                actor_revision,
                authority_epoch,
                after_request,
                max_replay_events,
            )
        })
    }

    /// Verify at most one explicit quantum of the original frozen history.
    /// No mutable host borrow or actor-admission invalidation is needed. Return
    /// to independent Stop/deadline checks before another quantum or finalization.
    /// A historical event itself remains synchronous; Ready is not a mutation.
    pub fn advance_decoder_stream_checkpoint_preparation(
        &mut self,
        preparation: &mut FileDecoderStreamCheckpointPreparation,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.advance_decoder_checkpoint_task(|host| {
            preparation.advance(host, expected_events, max_events)
        })
    }

    /// Finalize the fully reconstructed original operation. The retained driver
    /// maintains current helper/key custody before return or a resumed unwind.
    /// Preflight failure preserves healthy work; entered failure retains the
    /// original ledger liabilities and follows the existing poison boundary.
    pub fn finish_decoder_stream_checkpoint_preparation(
        &mut self,
        preparation: FileDecoderStreamCheckpointPreparation,
    ) -> Result<FileDecoderStreamCheckpoint, JournalError> {
        self.decoder_transition(|host| preparation.finish(host))
    }

    /// Prepare a fresh ordinary native reset at the current original cut.
    /// The independent total history ceiling is checked before reconstruction.
    /// No capture, reset, incident, refund or publication has occurred on return.
    /// Existing identities use the original synchronous exact-retry API.
    pub fn prepare_decoder_reset(
        &self,
        checkpoint: &FileDecoderCheckpoint,
        control: FileResetRequest,
        budget: DecoderBudget,
        max_replay_events: usize,
    ) -> Result<FileDecoderResetPreparation, JournalError> {
        self.with_decoder_checkpoint_host(|host| {
            host.prepare_decoder_reset(
                host.revision(),
                checkpoint,
                control,
                budget,
                max_replay_events,
            )
        })
    }

    /// Verify at most one explicit quantum of the original frozen history.
    /// No mutable host borrow or actor-admission invalidation is needed. Return
    /// to independent Stop/deadline checks before another quantum or finalization.
    /// A historical event itself remains synchronous; Ready is not a mutation.
    pub fn advance_decoder_reset_preparation(
        &mut self,
        preparation: &mut FileDecoderResetPreparation,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.advance_decoder_checkpoint_task(|host| {
            preparation.advance(host, expected_events, max_events)
        })
    }

    /// Finalize the fully reconstructed original operation. The retained driver
    /// maintains current helper/key custody before return or a resumed unwind.
    /// Preflight failure preserves healthy work; entered failure retains the
    /// original ledger liabilities and follows the existing poison boundary.
    pub fn finish_decoder_reset_preparation(
        &mut self,
        preparation: FileDecoderResetPreparation,
    ) -> Result<Result<HostedResetReceipt, Error>, JournalError> {
        self.decoder_transition(|host| preparation.finish(host))
    }

    /// Prepare a fresh native stream reset within its original confirmed audience.
    /// The independent total history ceiling is checked before reconstruction.
    /// No capture, reset, incident, refund or publication has occurred on return.
    /// Existing identities use the original synchronous exact-retry API.
    pub fn prepare_decoder_stream_reset(
        &self,
        checkpoint: &FileDecoderStreamCheckpoint,
        control: FileResetRequest,
        budget: DecoderBudget,
        first_incident_sequence: u64,
        max_replay_events: usize,
    ) -> Result<FileDecoderStreamResetPreparation, JournalError> {
        self.with_decoder_checkpoint_host(|host| {
            host.prepare_decoder_stream_reset(
                host.revision(),
                checkpoint,
                control,
                budget,
                first_incident_sequence,
                max_replay_events,
            )
        })
    }

    /// Verify at most one explicit quantum of the original frozen history.
    /// No mutable host borrow or actor-admission invalidation is needed. Return
    /// to independent Stop/deadline checks before another quantum or finalization.
    /// A historical event itself remains synchronous; Ready is not a mutation.
    pub fn advance_decoder_stream_reset_preparation(
        &mut self,
        preparation: &mut FileDecoderStreamResetPreparation,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileDecoderCheckpointPreparationProgress, JournalError> {
        self.advance_decoder_checkpoint_task(|host| {
            preparation.advance(host, expected_events, max_events)
        })
    }

    /// Finalize the fully reconstructed original operation. The retained driver
    /// maintains current helper/key custody before return or a resumed unwind.
    /// Preflight failure preserves healthy work; entered failure retains the
    /// original ledger liabilities and follows the existing poison boundary.
    pub fn finish_decoder_stream_reset_preparation(
        &mut self,
        preparation: FileDecoderStreamResetPreparation,
    ) -> Result<Result<HostedResetReceipt, Error>, JournalError> {
        self.decoder_transition(|host| preparation.finish(host))
    }

    fn with_decoder_checkpoint_host<T>(
        &self,
        operation: impl FnOnce(&FileOversight) -> Result<T, JournalError>,
    ) -> Result<T, JournalError> {
        let host = self.supervisor.host()?;
        if let Some(job) = &self.job {
            job.check_owner(&host)?;
        }
        operation(&host)
    }

    fn advance_decoder_checkpoint_task<T>(
        &mut self,
        operation: impl FnOnce(&FileOversight) -> Result<T, JournalError>,
    ) -> Result<T, JournalError> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.with_decoder_checkpoint_host(operation)
        }));
        // The read borrow is gone. A stopped or faulted ORIGINAL owner can retire
        // its children even when a private historical reducer did not return.
        self.reap_helpers();
        match result {
            Ok(result) => result,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }
}
