//! Review launch captures through the same live source gate as later steps.
use super::super::topology::FileDriverTopology;
use super::super::{FileDriverLaunch, FileSupervisedDriver, admitted};
use super::{FileOversight, FileReviewLaunch, FileSourceReviewError, durable_capture};
use crate::Error;
use crate::action::consequence::delivery::persistent::JournalError;
use crate::action::consequence::oversight::helper_processes::HelperProgram;
use crate::action::consequence::oversight::{
    CommitteeInput,
    evidence_source::{EvidenceFile, EvidenceIdentity, EvidenceSnapshot},
};
use crate::action::{ActionState, ElapsedTick};
use std::os::unix::net::UnixStream;
use std::rc::Rc;

struct PreparedInput {
    capture: Rc<EvidenceSnapshot>,
    inputs: CommitteeInput,
    root: [u8; 32],
    input_revision: u64,
}

impl FileSupervisedDriver {
    /// Validate the caller's exact predecessor BEFORE reading. With a registered
    /// source, persist the actual read through the native gate before launching
    /// workers. A changed observation can withdraw previous inputs; only revisions
    /// caused by THIS exclusively owned capture are adopted for the new review.
    /// No previously completed review, approval or reservation is reused here.
    pub fn start_file_review<S, F>(
        &mut self,
        source: &mut S,
        launch: FileReviewLaunch<UnixStream>,
        clock: F,
    ) -> Result<EvidenceIdentity, FileSourceReviewError>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        self.start_file_review_checked(source, launch, clock, |_, _| Ok(()))
    }

    pub(in super::super) fn start_file_review_checked<S, F>(
        &mut self,
        source: &mut S,
        launch: FileReviewLaunch<UnixStream>,
        mut clock: F,
        before_capture: impl FnOnce(
            &mut FileOversight,
            Option<&mut FileDriverTopology>,
        ) -> Result<(), JournalError>,
    ) -> Result<EvidenceIdentity, FileSourceReviewError>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        let prepared = self.file_review_inputs(source, &launch, &mut clock, before_capture)?;
        let observation = prepared.capture.identity();
        self.start_review(
            FileDriverLaunch {
                request: launch.request,
                round: launch.round,
                evidence_root: prepared.root,
                window: launch.window,
                expected_input_revision: prepared.input_revision,
                inputs: prepared.inputs,
                workers: launch.workers,
                limits: launch.limits,
            },
            prepared.capture.snapshot().clone(),
            clock,
        )
        .map_err(|error| FileSourceReviewError::Sockets { observation, error })?;
        Ok(observation)
    }

    /// Capture and commit before executable-helper admission or process creation.
    /// The original launcher retains every started child on partial failure and
    /// checks fresh time after spawn. No source read failure can launch a helper.
    pub fn start_file_process_review<S, F>(
        &mut self,
        source: &mut S,
        launch: FileReviewLaunch<HelperProgram>,
        clock: F,
    ) -> Result<EvidenceIdentity, FileSourceReviewError>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        self.start_file_process_review_checked(source, launch, clock, |_, _| Ok(()))
    }

    pub(in super::super) fn start_file_process_review_checked<S, F>(
        &mut self,
        source: &mut S,
        launch: FileReviewLaunch<HelperProgram>,
        mut clock: F,
        before_capture: impl FnOnce(
            &mut FileOversight,
            Option<&mut FileDriverTopology>,
        ) -> Result<(), JournalError>,
    ) -> Result<EvidenceIdentity, FileSourceReviewError>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        let prepared = self.file_review_inputs(source, &launch, &mut clock, before_capture)?;
        let observation = prepared.capture.identity();
        self.start_process_review(
            FileDriverLaunch {
                request: launch.request,
                round: launch.round,
                evidence_root: prepared.root,
                window: launch.window,
                expected_input_revision: prepared.input_revision,
                inputs: prepared.inputs,
                workers: launch.workers,
                limits: launch.limits,
            },
            prepared.capture.snapshot().clone(),
            clock,
        )
        .map_err(|error| FileSourceReviewError::Processes { observation, error })?;
        Ok(observation)
    }

    fn file_review_inputs<S, W, F>(
        &mut self,
        source: &mut S,
        launch: &FileReviewLaunch<W>,
        clock: &mut F,
        before_capture: impl FnOnce(
            &mut FileOversight,
            Option<&mut FileDriverTopology>,
        ) -> Result<(), JournalError>,
    ) -> Result<PreparedInput, FileSourceReviewError>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        if self.job.is_some() {
            return Err(Error::WrongState.into());
        }
        self.ensure_child_slot()?;
        let mut host = self.supervisor.host_mut()?;
        if host.storage_failure().is_some() {
            return Err(JournalError::Unavailable.into());
        }
        let (attempt, state) = admitted(host.request_status(launch.request)?)?;
        if state != ActionState::Reviewing {
            return Err(Error::WrongState.into());
        }
        if host.input_revision(attempt)? != launch.expected_input_revision {
            return Err(Error::Stale.into());
        }
        if !launch
            .workers
            .keys()
            .eq(host.profile.committee.members().keys())
        {
            return Err(Error::Binding.into());
        }
        // The selected topology remains in this driver. The hook can qualify
        // it under the same exclusive owner borrow without detaching custody,
        // resetting its work, or checking a successor against its own writes.
        before_capture(&mut host, self.topology.as_mut())?;
        // Retain the exclusive original owner across the read. A stale caller
        // cannot hide behind a subsequent source-driven input revision change.
        let captured = if host.file_source_required() {
            Ok(durable_capture(&mut host, source, clock)
                .map_err(FileSourceReviewError::DurableSource)?)
        } else {
            // The explicit legacy profile preserves its original clock calls.
            source.read_evidence()
        };
        let captured = captured.and_then(|capture| {
            if !capture.snapshot().complete {
                return Err(Error::Incomplete.into());
            }
            let inputs = host.judge_inputs(attempt, &capture)?;
            Ok((capture, inputs))
        });
        match captured {
            Ok((capture, inputs)) => Ok(PreparedInput {
                root: host
                    .report_root(attempt, &inputs)
                    .unwrap_or_else(|| capture.reference_root()),
                capture,
                inputs,
                input_revision: host.input_revision(attempt)?,
            }),
            Err(error) => {
                let revision = host.revision();
                let expected = host.input_revision(attempt)?;
                let withdrawal = host.inputs_unavailable(revision, attempt, expected).err();
                Err(FileSourceReviewError::Source { error, withdrawal })
            }
        }
    }
}
