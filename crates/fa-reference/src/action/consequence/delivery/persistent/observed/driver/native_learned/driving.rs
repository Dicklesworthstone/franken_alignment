//! One native-model review loop through the ORIGINAL source and effect gates.
//! Numerical custody is retained across live policy reads and publication. No
//! caller supplies helper packets, a verdict, a permit or a replacement source.
mod publication;
use super::super::evidence::FileEvidenceReport;
use super::super::learned::evidence::{current_provider, policy_file_provider};
use super::super::provider::EvidenceProvider;
use super::super::{
    FileCredentialPermit, FileDriverEvent, FileHumanPermit, FileHumanRequest, JournalError, Phase,
    observe, sample, stage,
};
use super::{FileNativeDriverProgress, FileNativeSupervisedDriver, NativeReviewStatus};
use crate::action::consequence::oversight::evidence_source::EvidenceFile;
use crate::action::{ActionState, ElapsedTick};
use crate::{Error, Snapshot};

/// Supervisor-only progress. Original actor tickets keep their existing
/// Knowledge projection; this event cannot be used as either publication key.
#[derive(Debug)]
pub enum FileNativeDriverEvent {
    Review(FileNativeDriverProgress),
    Driver(FileDriverEvent),
}

impl FileNativeSupervisedDriver {
    /// One original review quantum OR one original effect transition. Resolve
    /// current learned input before and after each policy callback, including
    /// every refinement and both captures around automatic reservation. A
    /// completed native review yields before requesting or consuming either key.
    pub fn step<F, P>(
        &mut self,
        clock: F,
        snapshot: P,
        human: Option<&FileHumanPermit>,
    ) -> Result<FileNativeDriverEvent, JournalError>
    where
        F: FnMut() -> ElapsedTick,
        P: FnMut() -> Result<Snapshot, Error>,
    {
        self.step_current(clock, snapshot, human, None)
    }

    /// The existing credential is consulted only by the original publication
    /// gate. Numerical work, human review and reservation do not consume it.
    pub fn step_with_credential<F, P>(
        &mut self,
        clock: F,
        snapshot: P,
        human: Option<&FileHumanPermit>,
        credential: &FileCredentialPermit,
    ) -> Result<FileNativeDriverEvent, JournalError>
    where
        F: FnMut() -> ElapsedTick,
        P: FnMut() -> Result<Snapshot, Error>,
    {
        self.step_current(clock, snapshot, human, Some(credential))
    }

    /// Same original policy-only file contract as the computed-probe driver:
    /// exact scope and complete roster with EMPTY helper contexts. Bootstrapped
    /// policy-only sources use their original durable floors and read-start lease;
    /// legacy sources retain their reader-local guarantees. Current learned
    /// provenance is checked before reading; query-only settlement never reads.
    pub fn step_from_policy_file<S, F>(
        &mut self,
        source: &mut S,
        clock: F,
        human: Option<&FileHumanPermit>,
    ) -> FileEvidenceReport<FileNativeDriverEvent>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        self.step_policy_file(source, clock, human, None)
    }

    pub fn step_from_policy_file_with_credential<S, F>(
        &mut self,
        source: &mut S,
        clock: F,
        human: Option<&FileHumanPermit>,
        credential: &FileCredentialPermit,
    ) -> FileEvidenceReport<FileNativeDriverEvent>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        self.step_policy_file(source, clock, human, Some(credential))
    }

    /// Request, never approve, the independent human key using the original
    /// CURRENT learned input. The separately held reviewer still supplies it.
    pub fn request_human_approval(
        &mut self,
        key: u64,
        expires_at: ElapsedTick,
        now: ElapsedTick,
    ) -> Result<FileHumanRequest, JournalError> {
        if self.review.status() == NativeReviewStatus::Running {
            return Err(Error::WrongState.into());
        }
        self.driver
            .request_learned_human_approval(key, expires_at, now)
    }

    /// Refresh policy and freeze the original human request without acquiring
    /// the independent reviewer. A running/failed congress cannot request a key.
    pub fn request_human_approval_from_policy_file<S, F>(
        &mut self,
        source: &mut S,
        key: u64,
        expires_at: ElapsedTick,
        clock: F,
    ) -> FileEvidenceReport<FileHumanRequest>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        if self.review.status() == NativeReviewStatus::Running {
            return FileEvidenceReport {
                observations: Vec::new(),
                source_updates: Vec::new(),
                result: Err(Error::WrongState.into()),
            };
        }
        self.driver
            .request_learned_human_approval_from_policy_file(source, key, expires_at, clock)
    }

    pub fn next_review_deadline(&self) -> Option<ElapsedTick> {
        if self.review.status() != NativeReviewStatus::Running {
            return None;
        }
        let now = self
            .supervisor()
            .host()
            .ok()?
            .inspect()
            .control
            .ledger
            .elapsed?;
        let window = self.review.round().window;
        Some(if now < window.commit_by {
            window.commit_by
        } else {
            window.reveal_by
        })
    }

    fn step_current<F, P>(
        &mut self,
        clock: F,
        snapshot: P,
        human: Option<&FileHumanPermit>,
        credential: Option<&FileCredentialPermit>,
    ) -> Result<FileNativeDriverEvent, JournalError>
    where
        F: FnMut() -> ElapsedTick,
        P: FnMut() -> Result<Snapshot, Error>,
    {
        let expected = self
            .driver
            .job
            .as_ref()
            .map(|job| (job.attempt, job.input_revision));
        self.step_with_provider(
            clock,
            &mut current_provider(expected, snapshot),
            human,
            credential,
        )
    }

    fn step_policy_file<S, F>(
        &mut self,
        source: &mut S,
        clock: F,
        human: Option<&FileHumanPermit>,
        credential: Option<&FileCredentialPermit>,
    ) -> FileEvidenceReport<FileNativeDriverEvent>
    where
        S: EvidenceFile + ?Sized,
        F: FnMut() -> ElapsedTick,
    {
        let mut observations = Vec::with_capacity(2);
        let mut source_updates = Vec::with_capacity(2);
        let expected = self
            .driver
            .job
            .as_ref()
            .map(|job| (job.attempt, job.input_revision));
        let result = self.step_with_provider(
            clock,
            &mut policy_file_provider(expected, source, &mut observations, &mut source_updates),
            human,
            credential,
        );
        FileEvidenceReport {
            observations,
            source_updates,
            result,
        }
    }

    fn step_with_provider<F, P>(
        &mut self,
        mut clock: F,
        provider: &mut P,
        human: Option<&FileHumanPermit>,
        credential: Option<&FileCredentialPermit>,
    ) -> Result<FileNativeDriverEvent, JournalError>
    where
        F: FnMut() -> ElapsedTick,
        P: EvidenceProvider,
    {
        self.driver.reap_helpers();
        if self.review.status() != NativeReviewStatus::Running {
            // A live offered Hold retains this exact closed publication job.
            // Idle polling reads no source/clock, starts no model quantum and
            // neither selects nor consumes the independent successor request.
            if self.convene_custody.is_some()
                && (self.held_successor_round().is_some() || self.has_reserved_successor())
                && self.supervisor().has_live_convening()?
            {
                return Ok(FileNativeDriverEvent::Driver(FileDriverEvent::Idle));
            }
            // A cancelled, stale, revoked or expired held owner cannot leave
            // its provisioned future models available to a later grant.
            self.clear_native_convene_offer()?;
            if self.review.held_successor_round().is_some()
                || self.review.reserved_successor_available()
            {
                self.review.cancel(self.review.revision())?;
            }
            // A caught original numerical unwind may leave a Reviewing job,
            // never a usable result. Preserve Ready and query-only obligations.
            if let Some(job) = &mut self.driver.job
                && job.phase == Phase::Review
            {
                job.close();
            }
            if self
                .driver
                .job
                .as_ref()
                .is_some_and(|job| job.phase == Phase::Closed)
            {
                self.driver.job = None;
            }
            return self
                .driver
                .step_with_provider(clock, provider, human, credential)
                .map(FileNativeDriverEvent::Driver);
        }
        let mut pending = NativeObservation {
            owner: self,
            acknowledged: false,
        };
        let result = pending.owner.advance_with_provider(&mut clock, provider);
        pending.acknowledged = result.is_ok();
        result.map(FileNativeDriverEvent::Review)
    }

    fn advance_with_provider<F, P>(
        &mut self,
        clock: &mut F,
        provider: &mut P,
    ) -> Result<FileNativeDriverProgress, JournalError>
    where
        F: FnMut() -> ElapsedTick,
        P: EvidenceProvider,
    {
        let revision = self.review.revision();
        let live = {
            let host = self.supervisor().host()?;
            let job = self.driver.job.as_ref().ok_or(Error::Missing)?;
            job.check_owner(&host)?;
            host.storage_failure().is_none()
                && host.inspect().stop.is_none()
                && stage(&host, self.request)? == ActionState::Reviewing
        };
        if !live {
            // The original advance checks actual cancellation/stop/storage BEFORE
            // snapshot or time admission. Do not invoke either external callback
            // merely to retire numerical custody or preserve an unknown effect.
            return self.advance(revision, ElapsedTick(0), Snapshot::default());
        }
        let now = clock();
        let only_thought = {
            let job = self.driver.job.as_ref().ok_or(Error::Missing)?;
            let mut host = self.driver.supervisor.host_mut()?;
            let quiet = self.review.only_thinks(&host, now)
                && provider.unchanged(&mut host, &job.action, now);
            if quiet {
                // The judges only go on computing and the evidence is the recorded
                // one. Writing that down for every token they read would fill the
                // journal, and each of those writes would delay their answer.
                self.review.think(&mut host, revision, now)?;
            }
            quiet
        };
        if only_thought {
            return Ok(self.progress());
        }
        let (now, snapshot) = {
            let job = self.driver.job.as_ref().ok_or(Error::Missing)?;
            let mut host = self.driver.supervisor.host_mut()?;
            observe(&mut host, now)?;
            let captured = sample(&mut host, job, provider, clock)?;
            if let Some(error) = captured.failure {
                return Err(error.into());
            }
            if captured.evidence.inputs.as_ref() != job.inputs.as_ref() {
                return Err(Error::Stale.into());
            }
            let now = clock();
            observe(&mut host, now)?;
            (now, captured.evidence.snapshot)
        };
        // Only the actual privately owned native sequence evaluates its models,
        // queues its commitments/reveals, refines and applies the congress result.
        self.advance(revision, now, snapshot)
    }
}

/// A policy/clock refusal or caught unwind ends this automatic review attempt.
/// Original numerical work/future reservations remain inspectable; no request
/// cancellation, refund, permitting receipt or replacement native roster is made.
struct NativeObservation<'a> {
    owner: &'a mut FileNativeSupervisedDriver,
    acknowledged: bool,
}
impl Drop for NativeObservation<'_> {
    fn drop(&mut self) {
        if self.acknowledged {
            return;
        }
        if self.owner.review.status() == NativeReviewStatus::Running
            || self.owner.review.held_successor_round().is_some()
            || self.owner.review.reserved_successor_available()
        {
            let _ = self.owner.review.cancel(self.owner.review.revision());
        }
        let _ = self.owner.clear_native_convene_offer();
        if let Some(job) = &mut self.owner.driver.job
            && job.phase != Phase::Reconcile
        {
            job.close();
        }
        self.owner.driver.reap_helpers();
    }
}
