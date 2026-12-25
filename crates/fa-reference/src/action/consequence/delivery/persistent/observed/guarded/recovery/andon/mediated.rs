//! Sealed ordinary recovery retaining original topology and native evaluation.
//! The same private engine executes each historical event only once.
use super::super::super::{
    FileOversightRoles,
    mediated::{FileMediatedRoles, FileTopologyRequirement},
};
use super::super::mediated::ReconciledMediatedOwner;
use super::{
    Error, EvaluationProtocol, FileAndonRecoveryRequirements, FileGuardedRecovery,
    FileGuardedRecoveryProgress, FileGuardedRecoveryStatus, FileHistoryAnchor, FileOversight,
    FileOversightProfile, JournalError, Machine, RecoveryReserve, storage,
};
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::persistent::{
    observed::{driver::topology::checkpoint::TopologyCheckpoint, journal},
    requests::FileRequestStatus,
};
use std::{fmt, path::Path};

/// Complete independent accounting, original/current graphs and availability
/// remain attached to one locked original history. A mandatory external anchor
/// binds that history; no caller-supplied summary seeds the reconstructed owner.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::FileMediatedAndonRecovery;
/// fn bypass(run: FileMediatedAndonRecovery) { run.into_inner().finish(); }
/// ```
#[must_use = "finish complete recovery or drop it without releasing live roles"]
pub struct FileMediatedAndonRecovery {
    inner: FileGuardedRecovery,
    expected: FileAndonRecoveryRequirements,
    topology: FileTopologyRequirement,
    protocol: EvaluationProtocol,
}

impl fmt::Debug for FileMediatedAndonRecovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileMediatedAndonRecovery")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}

impl FileOversight {
    /// Bind every original guard, evaluator/window/joint/publication contract,
    /// exact initial/current topology and independent history before event zero.
    /// Ready is reconstruction only. Only the acknowledged original completion
    /// can release fresh, separate human, topology and evaluator custody.
    pub fn begin_open_mediated_andon_guarded_anchored(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        topology: &FileTopologyRequirement,
        protocol: &EvaluationProtocol,
        anchor: &FileHistoryAnchor,
    ) -> Result<FileMediatedAndonRecovery, JournalError> {
        profile.delivery.limits.check()?;
        let store = storage::Store::open(directory.as_ref())?;
        let canonical = store.read(profile.delivery.limits.bytes)?;
        let events = journal::decode(&profile, store.identity(), &canonical)?;
        anchor.check(&profile, store.identity(), &events)?;
        expected.preflight_evaluated_with_topology(&events, protocol, None, Some(topology))?;
        let machine = Machine::new(&profile)?;
        let inner = FileGuardedRecovery {
            profile,
            expected: expected.base().clone(),
            store,
            canonical,
            events,
            machine,
            replayed: 0,
            attempted: 0,
            status: FileGuardedRecoveryStatus::Replaying,
        };
        Ok(FileMediatedAndonRecovery {
            inner,
            expected: expected.clone(),
            topology: topology.clone(),
            protocol: protocol.clone(),
        })
    }
}

impl FileMediatedAndonRecovery {
    pub fn progress(&self) -> FileGuardedRecoveryProgress {
        self.inner.progress()
    }

    /// Pin existing reserve bytes before the first event; never add or refill it.
    pub fn require_recovery_reserve(self, expected: RecoveryReserve) -> Result<Self, JournalError> {
        Ok(Self {
            inner: self.inner.require_recovery_reserve(expected)?,
            ..self
        })
    }

    /// Exact predecessors and native failure/unwind latches remain in force.
    /// The final topology and accounting check must pass before Ready is visible.
    pub fn advance(
        &mut self,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileGuardedRecoveryProgress, JournalError> {
        let expected = &self.expected;
        let topology = &self.topology;
        let protocol = &self.protocol;
        self.inner
            .advance_checked_with(expected_events, max_events, Machine::apply, |run| {
                check(run, expected, topology, protocol)
            })
    }

    /// Bounded lookup on the completely verified original request book. No
    /// source read, new case, Fence, clock or effect is produced by this query.
    pub fn recorded_request(&self, request: u64) -> Result<FileRequestStatus, JournalError> {
        match self.progress().status {
            FileGuardedRecoveryStatus::Ready => {}
            FileGuardedRecoveryStatus::Failed(error) => return Err(error.into()),
            FileGuardedRecoveryStatus::Interrupted => return Err(JournalError::Unavailable),
            _ => return Err(Error::Incomplete.into()),
        }
        Ok(self.inner.machine.requests.status(request)?)
    }

    pub fn cancel(self) -> FileGuardedRecoveryProgress {
        self.inner.cancel()
    }

    /// One original recovery Fence withdraws old source certification, human
    /// keys and clock eligibility. Pending labels and all spent charges remain.
    pub fn finish(self) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        let Self {
            inner,
            expected,
            topology,
            protocol,
        } = self;
        let (host, oversight) =
            inner.finish_checked(|run| check(run, &expected, &topology, &protocol))?;
        let roles = FileMediatedRoles::provision(&host, oversight, false, true);
        Ok((host, roles))
    }

    /// Original atomic Fence -> Time -> Sweep; inspect EVERY returned outcome.
    /// Unknown effects retain their charges and no effect is resent. Complete
    /// independent checks precede time, cleanup, persistence and fresh roles.
    pub fn finish_reconciled<F>(self, clock: F) -> Result<ReconciledMediatedOwner, JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        let Self {
            inner,
            expected,
            topology,
            protocol,
        } = self;
        let recovered = inner
            .finish_reconciled_checked(clock, |run| check(run, &expected, &topology, &protocol))?;
        let roles = FileMediatedRoles::provision(&recovered.owner, recovered.roles, false, true);
        Ok(ReconciledMediatedOwner {
            owner: recovered.owner,
            roles,
            outcomes: recovered.outcomes,
        })
    }

    /// Carry the exact independently retained source work through the SAME
    /// acknowledged Fence/Time/Sweep. Prepare source custody before mutation;
    /// acknowledge it against the original committed history while still locked.
    /// Nothing refreshes topology or restores spent checks/operation floors.
    pub fn finish_reconciled_with_checkpoint<F>(
        self,
        saved: &TopologyCheckpoint,
        clock: F,
    ) -> Result<(ReconciledMediatedOwner, TopologyCheckpoint), JournalError>
    where
        F: FnOnce() -> ElapsedTick,
    {
        let Self {
            inner,
            expected,
            topology,
            protocol,
        } = self;
        let mut prepared = None;
        let recovered = inner.finish_reconciled_history_checked(clock, |run| {
            check(run, &expected, &topology, &protocol)?;
            prepared = Some(saved.prepare_reconciled_start(
                &run.profile,
                run.store.identity(),
                &run.events,
                &run.machine.snapshot(run.events.len()),
            )?);
            Ok(())
        })?;
        let saved = prepared
            .expect("complete original checkpoint preflight")
            .acknowledge_reconciled(recovered.anchor, &recovered.owner);
        let oversight = FileOversightRoles::provision(&recovered.owner, recovered.human);
        let roles = FileMediatedRoles::provision(&recovered.owner, oversight, false, true);
        Ok((
            ReconciledMediatedOwner {
                owner: recovered.owner,
                roles,
                outcomes: recovered.outcomes,
            },
            saved,
        ))
    }

    /// Keep authenticated Stop available after complete verification without an
    /// ordinary Fence, clock, source read or early evaluator/topology role. The
    /// target owns the same private cursor and already provisioned terminal
    /// reserve; the original exact request and persistence boundary still apply.
    #[cfg(target_os = "linux")]
    pub fn into_recovery_stop(
        self,
        operation: u64,
    ) -> Result<crate::action::consequence::delivery::persistent::observed::reviewer::peer::control::FileRecoveryStop, JournalError>{
        use crate::action::consequence::delivery::persistent::observed::{
            BaseEvent, Event,
            reviewer::{client::ReviewerExpectation, peer::control::FileRecoveryStop},
        };
        let Self {
            inner,
            expected,
            topology,
            protocol,
        } = self;
        let request = inner
            .stop_request_checked(operation, |run| check(run, &expected, &topology, &protocol))?;
        if !inner
            .events
            .iter()
            .any(|event| matches!(event, Event::Core(BaseEvent::ReserveRecovery(_))))
        {
            return Err(Error::Incomplete.into());
        }
        let audience = ReviewerExpectation {
            reviewer: inner.profile.human.reviewer_id,
            scope: inner.profile.delivery.scope,
            clock_domain: inner.profile.delivery.clock_domain,
        };
        let recovery =
            inner.into_terminal_checked(|run| check(run, &expected, &topology, &protocol))?;
        Ok(FileRecoveryStop::from_verified(recovery, audience, request))
    }
}

fn check(
    run: &FileGuardedRecovery,
    expected: &FileAndonRecoveryRequirements,
    topology: &FileTopologyRequirement,
    protocol: &EvaluationProtocol,
) -> Result<(), Error> {
    expected.check_replayed_with_topology(
        &run.profile,
        &run.machine,
        &run.events,
        protocol,
        None,
        Some(topology),
    )
}

#[cfg(test)]
mod tests;
