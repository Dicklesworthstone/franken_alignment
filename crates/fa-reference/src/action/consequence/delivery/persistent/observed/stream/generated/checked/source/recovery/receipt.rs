//! Immutable native receipt and paired source custody from one original replay.
use super::{
    FileDeliverySnapshot, FileGeneratedSourceRecovery, FileHistoryAnchor, FileOversight,
    JournalError, TextGenerationRequest, TopologyCheckpoint,
};
use crate::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use crate::{Error, action::ElapsedTick};
use std::fmt;

/// One acknowledged native Fence/Time/Sweep and the selected historical actor
/// observation. The exact source documents, expenditure and history are paired
/// before the original exclusive owner is released. No live owner, source reader,
/// reviewer, observer, evaluator or send capability escapes this result.
///
/// A confirmed exact suffix repairs source custody; Sweep records no identity
/// for the command that triggered it. The selected request need not have caused
/// that sweep. Missing or expired receipts remain unknown, with their charges.
/// Only outcome() is the redacted actor projection; the retained history,
/// snapshot and topology documents are sensitive operator evidence.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::stream::generated::checked::source::FileReconciledGeneratedReceipt;
/// fn owner(receipt: FileReconciledGeneratedReceipt) { receipt.into_inner(); }
/// ```
#[derive(Clone, PartialEq, Eq)]
#[must_use = "retain both acknowledged archives before discarding receipt custody"]
pub struct FileReconciledGeneratedReceipt {
    outcome: Knowledge<ActorOutcome>,
    snapshot: FileDeliverySnapshot,
    anchor: FileHistoryAnchor,
    topology: TopologyCheckpoint,
    reconciled_from: u64,
}

impl fmt::Debug for FileReconciledGeneratedReceipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileReconciledGeneratedReceipt")
            .field("reconciled_from", &self.reconciled_from)
            .field("revision", &self.anchor.revision())
            .finish_non_exhaustive()
    }
}

impl FileReconciledGeneratedReceipt {
    pub fn outcome(&self) -> &Knowledge<ActorOutcome> {
        &self.outcome
    }
    pub fn snapshot(&self) -> &FileDeliverySnapshot {
        &self.snapshot
    }
    pub fn history_anchor(&self) -> &FileHistoryAnchor {
        &self.anchor
    }
    pub fn topology_checkpoint(&self) -> &TopologyCheckpoint {
        &self.topology
    }
    pub fn reconciled_from(&self) -> u64 {
        self.reconciled_from
    }
    pub fn into_parts(
        self,
    ) -> (
        Knowledge<ActorOutcome>,
        FileHistoryAnchor,
        TopologyCheckpoint,
    ) {
        (self.outcome, self.anchor, self.topology)
    }
}

impl FileGeneratedSourceRecovery {
    fn check_receipt_request(
        &self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
    ) -> Result<(), JournalError> {
        match finish_after {
            Some(after) => self.recorded_finish(after, request, generation, expected),
            None => self.recorded_message(request, generation, expected),
        }
    }

    // Called only after a sealed topology wrapper checks every independently
    // selected native, policy, evaluation and accounting contract. Selection and
    // all source-document copying precede the clock, cleanup and fixed original
    // transaction. The original numerical machine is moved, never replayed twice.
    pub(in crate::action::consequence::delivery::persistent::observed) fn finish_reconciled_receipt_with_checkpoint<
        F,
    >(
        self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
        saved: &TopologyCheckpoint,
        clock: F,
    ) -> Result<FileReconciledGeneratedReceipt, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        self.check_receipt_request(request, generation, expected, finish_after)?;
        let prepared = saved.prepare_reconciled_start(
            &self.profile,
            self.store.identity(),
            &self.events,
            &self.machine.snapshot(self.events.len()),
        )?;
        let reconciled_from = self.events.len() as u64;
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
        let topology = prepared.acknowledge_reconciled(recovered.anchor.clone(), &recovered.owner);
        Ok(FileReconciledGeneratedReceipt {
            outcome,
            snapshot,
            anchor: recovered.anchor,
            topology,
            reconciled_from,
        })
    }

    // Only the consumed receipt-checkpoint wrapper can confirm an existing
    // triplet. Full original replay and selected raw recipe checks precede this
    // no-clock, no-append durability confirmation. No live owner is constructed.
    pub(in crate::action::consequence::delivery::persistent::observed) fn confirm_reconciled_receipt_with_checkpoint(
        self,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
        saved: &TopologyCheckpoint,
    ) -> Result<FileReconciledGeneratedReceipt, JournalError> {
        self.check_receipt_request(request, generation, expected, finish_after)?;
        let snapshot = self.machine.snapshot(self.events.len());
        let prepared = saved.prepare_reconciled_confirmation(
            &self.profile,
            self.store.identity(),
            &self.events,
            &snapshot,
        )?;
        let outcome = self.machine.requests.status(request)?.actor_observation();
        if self.store.read(self.profile.delivery.limits.bytes)? != self.canonical {
            return Err(Error::Binding.into());
        }
        self.store.confirm_and_cleanup()?;
        let anchor = FileHistoryAnchor::from_acknowledged(self.events.len(), self.canonical);
        let topology = prepared.confirm_reconciled(anchor.clone(), &snapshot);
        Ok(FileReconciledGeneratedReceipt {
            outcome,
            snapshot,
            anchor,
            topology,
            reconciled_from: saved.history_anchor().revision(),
        })
    }
}
