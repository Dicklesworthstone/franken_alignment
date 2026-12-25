//! Host-owned quiet opportunities for the original selected topology source.
use super::super::FileDriverPhase;
use super::*;
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileSupervisorTopologyGrant, FileSupervisorTopologyPort, FileTopologyError, FileTopologyReceipt,
};

impl FileSupervisedDriver {
    /// Bind one finite grant to the SAME installed source. All immutable
    /// successors are independently selected before this call. No source is
    /// read, graph installed or cut certified here. Revoked grants cannot be
    /// replaced, including after releasing and reinstalling the source custody.
    pub fn topology_control_port(
        &self,
        queries: usize,
        operations: usize,
        selections: Vec<(u64, LoadedAuthorityTopology)>,
    ) -> Result<(FileSupervisorTopologyPort, FileSupervisorTopologyGrant), JournalError> {
        let topology = self.topology.as_ref().ok_or(Error::Missing)?;
        let mut slot = topology
            .control
            .try_borrow_mut()
            .map_err(|_| JournalError::Unavailable)?;
        if slot.is_some() {
            return Err(Error::Duplicate.into());
        }
        let (selected, port, grant) = DriverTopologyControl::install(
            &self.supervisor,
            &topology.source,
            queries,
            operations,
            selections,
        )?;
        *slot = Some(selected);
        Ok((port, grant))
    }

    /// A query never opens this window. The host keeps ordinary source/time/
    /// generation writes quiet and checks independent Stop between advances.
    pub fn set_topology_control_opportunity(
        &mut self,
        open: bool,
    ) -> Result<(), FileTopologyError> {
        if open && (self.phase() != FileDriverPhase::Idle || self.learned_review.is_some()) {
            return Err(FileTopologyError::Unsupported);
        }
        let topology = self
            .topology
            .as_ref()
            .ok_or(FileTopologyError::Unsupported)?;
        let selected = topology
            .control
            .try_borrow()
            .map_err(|_| FileTopologyError::Unavailable)?;
        let selected = selected.as_ref().ok_or(FileTopologyError::Unsupported)?;
        let host = self
            .supervisor
            .host_mut()
            .map_err(|_| FileTopologyError::Unavailable)?;
        selected.set_opportunity(&host, &topology.source, open)
    }

    /// Rebind and fresh source verification are separate turns. The resulting
    /// cut never supplies either publication key or skips final source checking.
    pub fn advance_topology_control(
        &mut self,
    ) -> Result<Option<FileTopologyReceipt>, FileTopologyError> {
        if self.phase() != FileDriverPhase::Idle || self.learned_review.is_some() {
            return Err(FileTopologyError::Unsupported);
        }
        let topology = self
            .topology
            .as_mut()
            .ok_or(FileTopologyError::Unsupported)?;
        let selected = topology
            .control
            .get_mut()
            .as_ref()
            .ok_or(FileTopologyError::Unsupported)?;
        let mut host = self
            .supervisor
            .host_mut()
            .map_err(|_| FileTopologyError::Unavailable)?;
        let started = host.revision();
        let receipt = selected.advance(&mut host, &mut topology.source)?;
        if let Some(report) = receipt.as_ref().and_then(FileTopologyReceipt::refresh) {
            topology.last = Some(DriverTopologyObservation {
                request: None,
                attempt: None,
                started_at_revision: started,
                outcome: DriverTopologyOutcome::Finished(Ok(report.clone())),
            });
        }
        Ok(receipt)
    }
}
