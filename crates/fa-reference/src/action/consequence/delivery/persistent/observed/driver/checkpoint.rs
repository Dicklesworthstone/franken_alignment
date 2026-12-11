//! Native checkpoint recovery through the SAME durable driver and child owner.
//! Original numerical replay and original authority decide every durable effect.
use super::{FileOversight, FileSupervisedDriver, Job, JournalError, Phase};
use super::super::containment::FileResetRequest;
use super::super::decoder::checkpoint::FileDecoderCheckpoint;
use crate::Error;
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
                host.revision(), checkpoint, actor_revision, authority_epoch,
            )
        })
    }

    /// Reacquire a historical handle branded by this original recovered owner.
    /// Its saved prefix is evidence; no old key, source lease or child is restored.
    pub fn decoder_checkpoint(&self, checkpoint: u64)
        -> Result<FileDecoderCheckpoint, JournalError>
    {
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
