//! Durable external keys through the original FULL-INPUT two-key authority.
//! Sharing the request book does not substitute the simpler profile's reducer.
mod completion;
mod precheck;
use super::super::super::JournalError;
use super::super::super::requests::{FileRequestDisposition, FileRequestStatus};
use super::super::{BaseEvent, Event, FileOversight};
use super::{Machine, Transition};
use crate::action::{ActionSpec, ActionState, FrozenAction};
use crate::{Error, Snapshot};

impl Machine {
    pub(super) fn apply_request(
        &mut self,
        request: u64,
        spec: &ActionSpec,
        snapshot: &Snapshot,
    ) -> Result<Transition, Error> {
        let inspection = self.broker.inspect();
        let prepared = self.requests.prepare(
            request,
            spec,
            self.scope,
            &self.broker.inspect(),
            self.broker.stop_receipt().is_some(),
        )?;
        let allocated = prepared.attempt();
        let result = if self.consistency_request.is_none()
            && spec
                .target
                .is_some_and(|t| t.expected_version != self.endpoint.target().expected_version)
        {
            Err(Error::Stale)
        } else if self.consistency_request.is_none() && spec.units > inspection.ledger.available {
            Err(Error::Limit)
        } else {
            self.broker.propose(allocated, spec.clone(), snapshot)
        };
        match self.requests.finish(prepared, result) {
            Some((attempt, action)) => {
                self.actions.insert(attempt, action);
                self.remember_admitted(attempt)?;
            }
            None => self.remember_refused(request),
        }
        self.finish_consistency_request(request, allocated)?;
        Ok(Transition::Unit)
    }
}

impl FileOversight {
    /// Persist exactly one original proposal/refusal per external key. A retry
    /// neither reconstructs review sessions nor recovers automatic/human keys.
    /// Snapshot, revision and current-time checks apply only to NEW admissions.
    pub fn submit_request(
        &mut self,
        revision: u64,
        request: u64,
        spec: ActionSpec,
        snapshot: Snapshot,
    ) -> Result<FileRequestStatus, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if let Some(status) = self.machine.requests.retry(request, &spec)? {
            return Ok(status);
        }
        self.transact(
            revision,
            Event::Core(BaseEvent::SubmitRequest(request, spec, snapshot)),
        )?;
        self.request_status(request)
    }

    /// Supervisor data only; a transport must use the existing restricted actor
    /// projection rather than disclose internal IDs or admission diagnostics.
    pub fn request_status(&self, request: u64) -> Result<FileRequestStatus, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(self.machine.requests.status(request)?)
    }
    pub fn request_action(&self, request: u64) -> Result<&FrozenAction, JournalError> {
        match self.request_status(request)?.disposition {
            FileRequestDisposition::NotAdmitted(_) => Err(Error::WrongState.into()),
            FileRequestDisposition::Admitted { attempt, .. } => self
                .machine
                .actions
                .get(&attempt)
                .ok_or_else(|| Error::Missing.into()),
        }
    }
    pub fn cancel_request(&mut self, revision: u64, request: u64) -> Result<(), JournalError> {
        if let FileRequestDisposition::Admitted { attempt, stage } =
            self.request_status(request)?.disposition
            && matches!(
                stage,
                ActionState::Proposed
                    | ActionState::Prepared
                    | ActionState::Reviewing
                    | ActionState::Authorized
            )
        {
            return self.cancel(revision, attempt);
        }
        Ok(())
    }
    pub fn retained_requests(&self) -> usize {
        self.machine.requests.len()
    }
    pub fn retained_request_bytes(&self) -> usize {
        self.machine.requests.bytes()
    }
}

impl FileOversight {
    /// Consume this exact locked full-input/two-key host. Its independently
    /// supplied human-reviewer role stays separate; it is never stored in the
    /// port, mailbox or wire session. No admission snapshot survives reopening.
    ///
    /// ```compile_fail,E0599
    /// use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
    /// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileActorPort;
    /// fn escape(port: FileActorPort<FileOversight>) { port.host_mut(); }
    /// ```
    pub fn into_actor_gateway(
        self,
    ) -> (
        super::super::super::requests::actor::FileActorPort<Self>,
        super::super::super::requests::actor::FileActorSupervisor<Self>,
    ) {
        let scope = self.profile.delivery.scope;
        super::super::super::requests::actor::gateway(self, scope)
    }
}
