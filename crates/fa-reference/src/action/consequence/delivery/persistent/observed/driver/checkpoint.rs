//! Native checkpoint recovery through the SAME durable driver and child owner.
//! Original numerical replay and original authority decide every durable effect.
mod preparation;

use super::super::containment::FileResetRequest;
use super::super::decoder::{
    checkpoint::{FileDecoderCheckpoint, stream::FileDecoderStreamCheckpoint},
    text::FileTextGenerationCommand,
};
use super::{FileOversight, FileSupervisedDriver, Job, JournalError, Phase};
use crate::Error;
use crate::action::consequence::activation::monitor::decoder::sampled::generation::text::TextGenerationRequest;
use crate::action::consequence::activation::tensor::kv::decoder::DecoderBudget;
use crate::action::consequence::oversight::decoder_host::HostedResetReceipt;

impl FileSupervisedDriver {
    /// Capture the original paired numerical/control checkpoint at this owner's
    /// current journal cut. The handle grants neither dispatch nor human rights.
    /// A recovered paused owner still requires its original explicit resume.
    pub fn capture_decoder_checkpoint(
        &mut self,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
    ) -> Result<FileDecoderCheckpoint, JournalError> {
        self.decoder_transition(|host| {
            host.capture_decoder_checkpoint(
                host.revision(),
                checkpoint,
                actor_revision,
                authority_epoch,
            )
        })
    }

    /// Reacquire a historical handle branded by this original recovered owner.
    /// Its saved prefix is evidence; no old key, source lease or child is restored.
    pub fn decoder_checkpoint(
        &self,
        checkpoint: u64,
    ) -> Result<FileDecoderCheckpoint, JournalError> {
        self.supervisor.host()?.decoder_checkpoint(checkpoint)
    }

    /// Replay and reset through the original durable numerical/control pair.
    /// An inner refusal is acknowledged history and may include spent replay
    /// work and sticky source withdrawal. An outer error is not an acknowledgment.
    ///
    /// Cleanup consults the CURRENT original source and ledger, including on
    /// caught unwinds. A historical successful retry cannot retire a newer valid
    /// review. Failed preflight preserves a valid cohort and local permit; an
    /// entered replay failure drops only invalid local custody, never cancelling
    /// or refunding the original reservation or an uncertain dispatched effect.
    /// Publication/reconciliation, topology custody, paused recovery and pending
    /// generation keep their original gates. This operation never resends work.
    pub fn reset_decoder_checkpoint(
        &mut self,
        checkpoint: &FileDecoderCheckpoint,
        request: FileResetRequest,
        budget: DecoderBudget,
    ) -> Result<Result<HostedResetReceipt, Error>, JournalError> {
        self.decoder_transition(|host| {
            host.reset_decoder_checkpoint(host.revision(), checkpoint, request, budget)
        })
    }

    /// Capture the exact receipt-confirmed native Message through the original
    /// driver owner. The native source, full audience frame, target and numerical
    /// predecessor must all match. This distinct handle cannot stand in for an
    /// ordinary checkpoint, a pending publication or an old numerical result.
    pub fn capture_decoder_stream_checkpoint(
        &mut self,
        checkpoint: u64,
        actor_revision: u64,
        authority_epoch: u64,
        after_request: u64,
    ) -> Result<FileDecoderStreamCheckpoint, JournalError> {
        self.decoder_transition(|host| {
            host.capture_decoder_stream_checkpoint(
                host.revision(),
                checkpoint,
                actor_revision,
                authority_epoch,
                after_request,
            )
        })
    }

    /// Reacquire historical stream custody under this recovered owner's brand.
    /// Lookup does not assert eligibility to reset, continue, resume or publish.
    pub fn decoder_stream_checkpoint(
        &self,
        checkpoint: u64,
    ) -> Result<FileDecoderStreamCheckpoint, JournalError> {
        self.supervisor
            .host()?
            .decoder_stream_checkpoint(checkpoint)
    }

    /// Restore only within the original receipt-confirmed audience cut, retaining
    /// all native work, effects, source custody, revocation and incident history.
    /// The incident sequence is a trusted supervisor declaration, not evidence
    /// authenticated by the driver. Sent/Unknown and unconfirmed effects refuse;
    /// only original undispatched successors can be cancelled and refunded.
    ///
    /// Retire invalid local keys and helpers before returning, including after an
    /// entered replay refusal or unwind. A preflight refusal or cached historical
    /// acknowledgment cannot retire a still-valid current cohort. Recovery pause
    /// remains in force; a successful reset grants neither resume nor publication.
    pub fn reset_decoder_stream_checkpoint(
        &mut self,
        checkpoint: &FileDecoderStreamCheckpoint,
        control: FileResetRequest,
        budget: DecoderBudget,
        first_incident_sequence: u64,
    ) -> Result<Result<HostedResetReceipt, Error>, JournalError> {
        self.decoder_transition(|host| {
            host.reset_decoder_stream_checkpoint(
                host.revision(),
                checkpoint,
                control,
                budget,
                first_incident_sequence,
            )
        })
    }

    /// Prepare a new original native text intent from the exact stored successful
    /// typed reset and its still-current control/numerical/audience cut. This is
    /// read-only, also while paused. It cannot renew a consumed generation ID,
    /// replenish work, use a generic reset receipt or authorize an external effect.
    pub fn prepare_decoder_text_after_stream_reset(
        &self,
        checkpoint: &FileDecoderStreamCheckpoint,
        operation: u64,
        generation: u64,
        request: TextGenerationRequest,
    ) -> Result<FileTextGenerationCommand, JournalError> {
        self.supervisor
            .host()?
            .prepare_decoder_text_after_stream_reset(checkpoint, operation, generation, request)
    }

    /// Recheck the original successful stream-reset cut and persist the original
    /// new text intent. No token or publication is produced. Explicit resume,
    /// current source/time and qualification remain the native owner's gates.
    /// After commitment, retry/recover that original intent instead of preparing
    /// another. Ordinary helper review and the independent human key still guard
    /// every new Message and Finish.
    pub fn begin_decoder_text_after_stream_reset(
        &mut self,
        checkpoint: &FileDecoderStreamCheckpoint,
        operation: u64,
        command: FileTextGenerationCommand,
    ) -> Result<(), JournalError> {
        self.decoder_transition(|host| {
            host.begin_decoder_text_after_stream_reset(
                host.revision(),
                checkpoint,
                operation,
                command,
            )
        })
    }

    fn decoder_transition<T>(
        &mut self,
        operation: impl FnOnce(&mut FileOversight) -> Result<T, JournalError>,
    ) -> Result<T, JournalError> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut host = self.supervisor.host_mut()?;
            if let Some(job) = &self.job {
                job.check_owner(&host)?;
            }
            operation(&mut host)
        }));
        // The host borrow has unwound. Its original ambiguous-storage marker or
        // unavailable source can now retire owned children before any next I/O.
        self.reap_helpers();
        match result {
            Ok(result) => result,
            Err(payload) => std::panic::resume_unwind(payload),
        }
    }
}

/// Only the original native decoder's undispatched local continuation is tested.
/// Learned/predictive owners and sent publication/reconciliation keep their own
/// existing lifecycle. This read spends no source work and changes no ledger.
pub(super) fn check_native_review_source(
    host: &FileOversight,
    job: &Job,
) -> Result<(), JournalError> {
    if !matches!(job.phase, Phase::Review | Phase::Ready)
        || host.machine.decoder_contract().is_none()
    {
        return Ok(());
    }
    job.check_owner(host)?;
    if host.storage_failure().is_some() {
        return Err(JournalError::Unavailable);
    }
    if host.machine.decoder_paused() || host.machine.pending_decoder_generation().is_some() {
        return Err(Error::Incomplete.into());
    }
    host.machine.broker.check_decoder_source(job.attempt)?;
    Ok(())
}
