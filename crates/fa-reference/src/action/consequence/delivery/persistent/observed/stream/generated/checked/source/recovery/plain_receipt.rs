//! Source-free receipt settlement for a completely guarded native history.
use super::{
    BaseEvent, Event, FileDeliverySnapshot, FileGeneratedSourceRecovery, FileHistoryAnchor,
    FileOversight, JournalError, TextGenerationRequest,
};
use crate::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use crate::{Error, action::ElapsedTick};
use std::fmt;

/// Acknowledgment of the original native Fence/Time/Sweep and the selected
/// historical actor observation. An acknowledged transaction does not imply
/// that its selected effect is known: missing or expired receipts keep their
/// original Unknown observation and charged liability.
///
/// Only the redacted outcome is actor-facing. The snapshot and exact history
/// are sensitive operator evidence. No owner, reviewer, evaluator, source
/// reader, generation cursor or effect capability escapes this result.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::stream::generated::checked::source::FileReconciledGeneratedHistory;
/// fn owner(receipt: FileReconciledGeneratedHistory) { receipt.into_inner(); }
/// ```
#[derive(Clone, PartialEq, Eq)]
#[must_use = "retain the acknowledged history and inspect the original actor observation"]
pub struct FileReconciledGeneratedHistory {
    outcome: Knowledge<ActorOutcome>,
    snapshot: FileDeliverySnapshot,
    anchor: FileHistoryAnchor,
    reconciled_from: u64,
}

impl fmt::Debug for FileReconciledGeneratedHistory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileReconciledGeneratedHistory")
            .field("reconciled_from", &self.reconciled_from)
            .field("revision", &self.anchor.revision())
            .finish_non_exhaustive()
    }
}

impl FileReconciledGeneratedHistory {
    pub fn outcome(&self) -> &Knowledge<ActorOutcome> {
        &self.outcome
    }
    pub fn snapshot(&self) -> &FileDeliverySnapshot {
        &self.snapshot
    }
    pub fn history_anchor(&self) -> &FileHistoryAnchor {
        &self.anchor
    }
    pub fn reconciled_from(&self) -> u64 {
        self.reconciled_from
    }
    pub fn into_parts(self) -> (Knowledge<ActorOutcome>, FileHistoryAnchor) {
        (self.outcome, self.anchor)
    }
}

impl FileGeneratedSourceRecovery {
    // Only the sealed plain/Andon wrappers call this after checking their full
    // independent guard, current-policy, accounting and floor requirements.
    // The raw source cursor deliberately exposes no public receipt finalizer.
    pub(in crate::action::consequence::delivery::persistent::observed) fn finish_unmediated_receipt<
        F,
    >(
        self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
        repair: bool,
        clock: F,
    ) -> Result<FileReconciledGeneratedHistory, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        match finish_after {
            Some(after) => self.recorded_finish(after, request, generation, expected)?,
            None => self.recorded_message(request, generation, expected)?,
        }
        let reconciled_from = self.anchored_revision.ok_or(Error::Incomplete)?;
        let start = usize::try_from(reconciled_from).map_err(|_| Error::Limit)?;
        let suffix = self.events.get(start..).ok_or(Error::Binding)?;
        let confirmed = match suffix {
            [] => false,
            [
                Event::Core(BaseEvent::Fence),
                Event::Core(BaseEvent::Time(_)),
                Event::Core(BaseEvent::Sweep),
            ] if repair => true,
            _ => return Err(Error::Stale.into()),
        };
        if confirmed {
            // The original full replay validates every receipt transition.
            // Confirm only this exact visible successor; do not sample time,
            // append another fence or expose a live owner to repair custody.
            let outcome = self.machine.requests.status(request)?.actor_observation();
            let snapshot = self.machine.snapshot(self.events.len());
            if self.store.read(self.profile.delivery.limits.bytes)? != self.canonical {
                return Err(Error::Binding.into());
            }
            self.store.confirm_and_cleanup()?;
            let anchor = FileHistoryAnchor::from_acknowledged(self.events.len(), self.canonical);
            return Ok(FileReconciledGeneratedHistory {
                outcome,
                snapshot,
                anchor,
                reconciled_from,
            });
        }
        // Move the SAME private reconstruction and locked store into the fixed
        // original transaction. No source capture, fresh inference, resend or
        // caller-asserted settlement can occur through this composition.
        let Self {
            profile,
            store,
            canonical,
            events,
            machine,
            ..
        } = self;
        let recovered = FileOversight::finish_reconciled_history(
            profile, store, events, machine, canonical, clock,
        )?;
        let outcome = recovered.owner.request_status(request)?.actor_observation();
        let snapshot = recovered.owner.inspect();
        Ok(FileReconciledGeneratedHistory {
            outcome,
            snapshot,
            anchor: recovered.anchor,
            reconciled_from,
        })
    }
}
