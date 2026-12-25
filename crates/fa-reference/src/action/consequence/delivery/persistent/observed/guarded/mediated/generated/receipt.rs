//! Receipt-only native source custody over the same independently guarded replay.
use super::{
    FileGeneratedSourceRecovery, FileGeneratedSourceRecoveryProgress,
    FileGeneratedSourceRecoveryStatus, FileMediatedGeneratedSourceRecovery,
    FileReconciledGeneratedReceipt, JournalError, TextGenerationRequest, TopologyCheckpoint,
};
use crate::action::consequence::delivery::persistent::observed::guarded::{
    FileRecoveryFloor, evaluation::andon::generated::FileMediatedAndonGeneratedSourceRecovery,
    mediated::FileTopologyRequirement,
};
use crate::{Error, action::ElapsedTick};
use std::fmt;

enum Inner {
    Mediated(FileMediatedGeneratedSourceRecovery),
    Accounted(FileMediatedAndonGeneratedSourceRecovery),
}

/// The original native replay restricted to one selected historical Message or
/// Finish and an independently retained source cut. An unchanged cut performs
/// one original Fence/Time/Sweep. An exact existing triplet is confirmed without
/// a new clock, event or replacement, including after an ambiguous final sync.
/// Confirmation still synchronizes the canonical image and cleans staging.
///
/// This repairs source custody, not the identity of a command: Sweep records no
/// triggering request. Full numerical, policy, accounting, source and topology
/// validation remains mandatory. No live owner, new generation, source capture
/// or approval role can escape either finalization path.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::mediated::generated::FileGeneratedReceiptTopologyRecovery;
/// fn owner(run: FileGeneratedReceiptTopologyRecovery) { run.finish(); }
/// ```
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::mediated::generated::FileGeneratedReceiptTopologyRecovery;
/// fn escape(run: FileGeneratedReceiptTopologyRecovery) { run.into_inner(); }
/// ```
#[must_use = "finish the selected receipt custody or drop without mutation"]
pub struct FileGeneratedReceiptTopologyRecovery {
    inner: Inner,
    saved: TopologyCheckpoint,
    request: u64,
    generation: u64,
    expected: TextGenerationRequest,
    finish_after: Option<u64>,
    reconciled: bool,
}

impl fmt::Debug for FileGeneratedReceiptTopologyRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileGeneratedReceiptTopologyRecovery")
            .field("request", &self.request)
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

// Both sealed wrappers call this before numerical event zero, after requiring
// the original terminal reserve. Only the availability explained by this fixed
// source-free suffix may change. All independently selected floors strengthen.
pub(in crate::action::consequence::delivery::persistent::observed::guarded) fn prepare(
    inner: &FileGeneratedSourceRecovery,
    progress: FileGeneratedSourceRecoveryProgress,
    topology: &mut FileTopologyRequirement,
    minimum: &mut FileRecoveryFloor,
    saved: &TopologyCheckpoint,
) -> Result<bool, JournalError> {
    if progress.replayed_events != 0
        || progress.status != FileGeneratedSourceRecoveryStatus::Replaying
    {
        return Err(Error::WrongState.into());
    }
    if &topology.current != saved.expected().graph() || topology.available != saved.available() {
        return Err(Error::Binding.into());
    }
    let (profile, events, identity) = inner.guarded_history();
    let available = saved.reconciled_successor_available(profile, identity, events)?;
    let reconciled = events.len() as u64 != saved.history_anchor().revision();
    let floor = saved.minimum();
    minimum.journal_revision = minimum.journal_revision.max(floor.journal_revision);
    minimum.control_sequence = minimum.control_sequence.max(floor.control_sequence);
    minimum.authority_epoch = minimum.authority_epoch.max(floor.authority_epoch);
    topology.available = available;
    Ok(reconciled)
}

impl FileGeneratedReceiptTopologyRecovery {
    pub(super) fn mediated(
        inner: FileMediatedGeneratedSourceRecovery,
        saved: &TopologyCheckpoint,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
        reconciled: bool,
    ) -> Self {
        Self {
            inner: Inner::Mediated(inner),
            saved: saved.clone(),
            request,
            generation,
            expected: expected.clone(),
            finish_after,
            reconciled,
        }
    }

    pub(in crate::action::consequence::delivery::persistent::observed::guarded) fn accounted(
        inner: FileMediatedAndonGeneratedSourceRecovery,
        saved: &TopologyCheckpoint,
        request: u64,
        generation: u64,
        expected: &TextGenerationRequest,
        finish_after: Option<u64>,
        reconciled: bool,
    ) -> Self {
        Self {
            inner: Inner::Accounted(inner),
            saved: saved.clone(),
            request,
            generation,
            expected: expected.clone(),
            finish_after,
            reconciled,
        }
    }

    pub fn progress(&self) -> FileGeneratedSourceRecoveryProgress {
        match &self.inner {
            Inner::Mediated(run) => run.progress(),
            Inner::Accounted(run) => run.progress(),
        }
    }

    /// At most max_events original reducer calls, with no partial authority.
    pub fn advance(
        &mut self,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileGeneratedSourceRecoveryProgress, JournalError> {
        match &mut self.inner {
            Inner::Mediated(run) => run.advance(expected_events, max_events),
            Inner::Accounted(run) => run.advance(expected_events, max_events),
        }
    }

    /// Select the original raw recipe only after all original guards pass.
    pub fn check_request(&self) -> Result<(), JournalError> {
        match (&self.inner, self.finish_after) {
            (Inner::Mediated(run), None) => {
                run.recorded_message(self.request, self.generation, &self.expected)
            }
            (Inner::Mediated(run), Some(after)) => {
                run.recorded_finish(after, self.request, self.generation, &self.expected)
            }
            (Inner::Accounted(run), None) => {
                run.recorded_message(self.request, self.generation, &self.expected)
            }
            (Inner::Accounted(run), Some(after)) => {
                run.recorded_finish(after, self.request, self.generation, &self.expected)
            }
        }
    }

    /// Return only immutable original receipt custody. Existing exact triplets
    /// consume no clock, append or replacement; other suffixes cannot enter this
    /// type. Unchanged cuts retain the original ordinary-capacity requirements.
    pub fn finish_reconciled_receipt_with_history<F>(
        self,
        clock: F,
    ) -> Result<FileReconciledGeneratedReceipt, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        self.check_request()?;
        let Self {
            inner,
            saved,
            request,
            generation,
            expected,
            finish_after,
            reconciled,
        } = self;
        match (inner, reconciled) {
            (Inner::Mediated(run), true) => run.confirm_reconciled_receipt_with_checkpoint(
                request,
                generation,
                &expected,
                finish_after,
                &saved,
            ),
            (Inner::Accounted(run), true) => run.confirm_reconciled_receipt_with_checkpoint(
                request,
                generation,
                &expected,
                finish_after,
                &saved,
            ),
            (Inner::Mediated(run), false) => run.finish_reconciled_receipt_with_checkpoint(
                request,
                generation,
                &expected,
                finish_after,
                &saved,
                clock,
            ),
            (Inner::Accounted(run), false) => run.finish_reconciled_receipt_with_checkpoint(
                request,
                generation,
                &expected,
                finish_after,
                &saved,
                clock,
            ),
        }
    }
}
