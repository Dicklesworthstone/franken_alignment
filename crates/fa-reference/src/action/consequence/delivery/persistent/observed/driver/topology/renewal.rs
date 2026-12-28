//! A new request needs a current topology certificate.
//!
//! Replacing the policy, changing a judge's standing or narrowing the run
//! withdraws the accepted certificate and keeps the graph. The journal then
//! refuses every new proposal. The driver that owns the original source renews
//! the certificate at the moment a verified actor really submits new work: not
//! during the change itself, and not for polls, cancellations or exact retries.
//! Each renewal spends the original finite source allowance. A withdrawn graph
//! is never certified here; only an explicit rebind can replace it.
#[cfg(target_os = "linux")]
use super::FileSupervisedDriver;
use super::{FileDriverTopology, FileOversight, JournalError};
use crate::Error;
use crate::action::consequence::delivery::persistent::requests::actor::FileActorSupervisor;
#[cfg(target_os = "linux")]
use crate::action::consequence::delivery::persistent::requests::actor::source_wire::FileActorPeerDriveError;
use crate::action::consequence::mediation::CutCheck;
use crate::action::consequence::oversight::actor::ActorError;

/// One bounded intake turn. A failed renewal is told to the actor only as
/// "unavailable"; the supervisor receives the original error.
pub(in crate::action::consequence::delivery::persistent) struct Renewal<'a> {
    topology: Option<&'a mut FileDriverTopology>,
    failure: Option<JournalError>,
}

impl Renewal<'_> {
    /// An intake without a driver keeps its original behavior: work that lacks a
    /// certificate is recorded as not admitted.
    pub(in crate::action::consequence::delivery::persistent) fn none() -> Self {
        Self {
            topology: None,
            failure: None,
        }
    }

    /// Call this after every check of the submission's own form and routing, and
    /// before its evidence is read.
    pub(in crate::action::consequence::delivery::persistent) fn before_submission(
        &mut self,
        supervisor: &mut FileActorSupervisor<FileOversight>,
        request: u64,
    ) -> Result<(), ActorError> {
        if self.failure.is_some() {
            return Err(ActorError::Unavailable);
        }
        let Some(topology) = self.topology.as_deref_mut() else {
            return Ok(());
        };
        renew(topology, supervisor, request).map_err(|error| {
            self.failure = Some(error);
            ActorError::Unavailable
        })
    }
}

#[cfg(target_os = "linux")]
impl FileSupervisedDriver {
    /// Run one turn of an actor intake with this driver's own topology source.
    /// A transport error keeps its place; otherwise a failed renewal ends the
    /// turn. Original helper cleanup follows in every case.
    pub(in crate::action::consequence::delivery::persistent) fn drive_intake<T>(
        &mut self,
        turn: impl FnOnce(
            &mut FileActorSupervisor<FileOversight>,
            &mut Renewal<'_>,
        ) -> Result<T, FileActorPeerDriveError>,
    ) -> Result<T, FileActorPeerDriveError> {
        let mut renewal = Renewal {
            topology: self.topology.as_mut(),
            failure: None,
        };
        let result = match (turn(&mut self.supervisor, &mut renewal), renewal.failure) {
            (Ok(_), Some(error)) => Err(FileActorPeerDriveError::Topology(error)),
            (result, _) => result,
        };
        self.reap_helpers();
        result
    }
}

fn renew(
    topology: &mut FileDriverTopology,
    supervisor: &mut FileActorSupervisor<FileOversight>,
    request: u64,
) -> Result<(), JournalError> {
    let mut host = supervisor.host_mut()?;
    // The original intake still reports every other status or owner failure.
    if !matches!(
        host.request_status(request),
        Err(JournalError::Contract(Error::Missing))
    ) {
        return Ok(());
    }
    // The operator's own rebind certifies its new graph in a separate step.
    if topology
        .control
        .get_mut()
        .as_ref()
        .is_some_and(|control| control.busy())
    {
        return Ok(());
    }
    let current = host.mediation_snapshot()?;
    if !current.available || current.accepted.is_some() {
        return Ok(());
    }
    let revision = host.revision();
    let report = topology.refresh(&mut host, revision, None)?;
    if report.refusal.is_none() && matches!(report.checked, Some(Ok(CutCheck::Verified(_)))) {
        Ok(())
    } else {
        Err(Error::Incomplete.into())
    }
}
