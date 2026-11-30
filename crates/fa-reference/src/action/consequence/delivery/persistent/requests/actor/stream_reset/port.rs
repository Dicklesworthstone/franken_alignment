use super::*;
use super::super::{FileActorPort, FileActorSupervisor, JournalError, UnknownReason};

impl FileActorSupervisor<FileOversight> {
    /// Select this gateway's ONE finite grant. A new custodian cannot replace a
    /// dropped/exhausted one. Each queued operation reserves TWO complete
    /// max_replay_events prefixes, including all subsequently adopted tails.
    /// The selected audit ceiling also applies to every operation and its
    /// aggregate scalar reservations must fit without overflow.
    pub fn learned_stream_reset_port(&self, queries: usize, operations: usize,
        max_replay_events: usize, numerical_replay_events: usize, max_reset_budget: KvRestartBudget)
        -> Result<(FileSupervisorStreamResetPort, FileSupervisorStreamResetGrant), JournalError>
    {
        if queries == 0 || operations == 0 || max_replay_events == 0 || numerical_replay_events == 0 {
            return Err(Error::InvalidInput.into());
        }
        if queries > MAX_STREAM_RESET_QUERIES || operations > MAX_STREAM_RESET_OPERATIONS
            || max_replay_events > MAX_STREAM_RESET_REPLAY_EVENTS
            || max_reset_budget.cache_values > MAX_MODEL_KV_VALUES {
            return Err(Error::Limit.into());
        }
        let reservation = max_replay_events.checked_mul(2).ok_or(Error::Overflow)?;
        let possible = reservation.checked_mul(operations).ok_or(Error::Overflow)?;
        if numerical_replay_events < reservation || numerical_replay_events > possible {
            return Err(Error::Limit.into());
        }
        if budget_values(max_reset_budget).ok_or(Error::Limit)?.into_iter()
            .any(|value| value.checked_mul(operations as u64).is_none()) {
            return Err(Error::Overflow.into());
        }
        let mut owner = self.owner.try_borrow_mut().map_err(|_| JournalError::Unavailable)?;
        if owner.host.storage_failure().is_some() { return Err(JournalError::Unavailable); }
        if !owner.host.learned_text_stream_required() { return Err(Error::Incomplete.into()); }
        if owner.stream_reset.is_some() { return Err(Error::Duplicate.into()); }
        let scope = owner.host.actor_explanation_scope();
        let issuer = owner.host.journal_tail_identity();
        let grant = Rc::new(Grant {
            queries: Cell::new(queries), operations: Cell::new(operations), max_replay_events,
            remaining_numerical_replay_events: Cell::new(numerical_replay_events),
            max_reset_budget, records: RefCell::new(BTreeMap::new()),
        });
        owner.stream_reset = Some(Selection { grant: Rc::downgrade(&grant), scope,
            issuer: issuer.clone(), opportunity: false, entered: None, active: None });
        Ok((FileSupervisorStreamResetPort { owner: Rc::downgrade(&self.owner),
            grant: Rc::downgrade(&grant), scope, issuer }, FileSupervisorStreamResetGrant { grant }))
    }

    /// Independently selected host scheduling window, never changed by Next.
    /// The service must keep ordinary generation/source/time writes paused while
    /// this window is open and still service Stop and its own finite deadline.
    /// Closing never clears a task or abandons an acknowledged native intent.
    pub fn set_stream_reset_opportunity(&mut self, open: bool) -> Result<(), FileStreamResetError> {
        let mut owner = self.owner.try_borrow_mut().map_err(|_| FileStreamResetError::Unavailable)?;
        if owner.host.storage_failure().is_some() { return Err(FileStreamResetError::Unavailable); }
        let selected = owner.stream_reset.as_ref().ok_or(FileStreamResetError::Unsupported)?;
        if selected.grant.upgrade().is_none()
            || selected.scope != owner.host.actor_explanation_scope()
            || !Weak::ptr_eq(&selected.issuer, &owner.host.journal_tail_identity()) {
            return Err(FileStreamResetError::Unavailable);
        }
        if open {
            let state = owner.host.inspect();
            if state.stop.is_some() || state.control.suspended { return Err(FileStreamResetError::Unsupported); }
        }
        owner.snapshot = None;
        owner.stream_reset.as_mut().expect("selected reset grant").opportunity = open;
        Ok(())
    }
}

impl FileSupervisorStreamResetPort {
    pub(crate) fn belongs_to(&self, actor: &FileActorPort<FileOversight>) -> bool {
        Weak::ptr_eq(&self.owner, &actor.owner) && self.scope == actor.scope
    }

    /// Spend one finite query and inspect the caller's complete selection. This
    /// never changes scheduling, reserves an operation, replays history or
    /// publishes a fresh snapshot. A blocked plan is still an observation.
    pub fn next(&self, operation: u64, selection: FileStreamResetSelection) -> FileStreamResetPlanResult {
        if operation == 0 { return Err(FileStreamResetError::MalformedRequest); }
        let Some(grant) = self.grant.upgrade() else { return Ok(withheld()); };
        let Some(owner) = self.owner.upgrade() else { return Ok(unknown()); };
        let Ok(owner) = owner.try_borrow() else { return Ok(unknown()); };
        if !live(self, &owner.host) { return Ok(unknown()); }
        let Some(selected) = &owner.stream_reset else { return Ok(unknown()); };
        if !Weak::ptr_eq(&selected.grant, &self.grant) { return Ok(unknown()); }
        let remaining = grant.queries.get();
        if remaining == 0 { return Err(FileStreamResetError::Capacity); }
        let records = grant.records.try_borrow().map_err(|_| FileStreamResetError::Unavailable)?;
        grant.queries.set(remaining - 1);
        let basis = match basis(self.scope, &owner.host) { Ok(value) => value, Err(_) => return Ok(unknown()) };
        let request = FileStreamResetRequest { operation, expected: basis, selection: selection.clone() };
        let block_reason = if records.contains_key(&operation) || operation_used(&owner.host, operation) {
            Some(FileStreamResetBlockReason::OperationAlreadyUsed)
        } else { blocked(&owner.host, &grant, selected, &request) };
        Ok(Knowledge::Known { value: FileStreamResetPlan { basis, operation, selection, block_reason }, basis })
    }

    /// Accept only the exact current cut, spend the entire finite reservation,
    /// clear the unused admission snapshot, and retain a sealed queue entry.
    /// No original Begin, historical reducer, numerical audit or journal write
    /// executes in this socket-facing call. Exact retries retain the same key
    /// and fixed instruction, even if a later cut has moved; healthy original
    /// ownership and surviving original custody are checked BEFORE the cache.
    pub fn reset(&self, input: FileStreamResetRequest) -> FileStreamResetResult {
        let Some(grant) = self.grant.upgrade() else { return Ok(withheld()); };
        let Some(owner) = self.owner.upgrade() else { return Ok(unknown()); };
        let Ok(mut owner) = owner.try_borrow_mut() else { return Ok(unknown()); };
        if !live(self, &owner.host) { return Ok(unknown()); }
        let Some(selected) = &owner.stream_reset else { return Ok(unknown()); };
        if !Weak::ptr_eq(&selected.grant, &self.grant) { return Ok(unknown()); }
        let mut records = grant.records.try_borrow_mut().map_err(|_| FileStreamResetError::Unavailable)?;
        if let Some(receipt) = records.get(&input.operation) {
            if receipt.request != input { return Err(FileStreamResetError::IdempotencyConflict); }
            return Ok(known(receipt.clone()));
        }
        if operation_used(&owner.host, input.operation) { return Err(FileStreamResetError::IdempotencyConflict); }
        let current = match basis(self.scope, &owner.host) { Ok(value) => value, Err(_) => return Ok(unknown()) };
        if input.expected != current { return Err(FileStreamResetError::StalePredecessor); }
        if let Some(reason) = blocked(&owner.host, &grant, selected, &input) {
            return Err(match reason {
                FileStreamResetBlockReason::ReplayLimit | FileStreamResetBlockReason::NumericalReplayLimit
                | FileStreamResetBlockReason::ResetBudgetLimit | FileStreamResetBlockReason::OperationLimit =>
                    FileStreamResetError::Capacity,
                _ => FileStreamResetError::Unsupported,
            });
        }
        let position = owner.host.learned_generation_inspection().map_err(native_error)?.numerical.position;
        let reservation = grant.max_replay_events.checked_mul(2).ok_or(FileStreamResetError::Capacity)?;
        let remaining = grant.remaining_numerical_replay_events.get().checked_sub(reservation)
            .ok_or(FileStreamResetError::Capacity)?;
        // Both finite reservations precede key retention, task allocation and
        // snapshot withdrawal. Cancellation, failures, warm work and custody
        // loss refund neither one. New grant issuance is independently refused.
        grant.remaining_numerical_replay_events.set(remaining);
        grant.operations.set(grant.operations.get() - 1);
        let receipt = FileStreamResetReceipt { request: input.clone(),
            outcome: FileStreamResetOutcome::Pending, replayed_events: 0,
            after: None, completion: None, failure: None };
        records.insert(input.operation, receipt.clone());
        owner.snapshot = None;
        let selected = owner.stream_reset.as_mut().expect("validated selected grant");
        selected.entered = Some(input.operation);
        selected.active = Some(Active { receipt: receipt.clone(), position, intent_replayed: 0,
            begun: false, stage: Stage::Queued });
        Ok(known(receipt))
    }
}

fn live(port: &FileSupervisorStreamResetPort, host: &FileOversight) -> bool {
    host.storage_failure().is_none() && host.actor_explanation_scope() == port.scope
        && Weak::ptr_eq(&port.issuer, &host.journal_tail_identity())
}
pub(super) fn basis(scope: Scope, host: &FileOversight) -> Result<FileStreamResetBasis, JournalError> {
    let state = host.inspect();
    let numerical = host.learned_generation_inspection()?.numerical;
    Ok(FileStreamResetBasis { scope, journal_revision: state.revision,
        control_sequence: state.control.sequence, actor_revision: numerical.actor_revision,
        authority_epoch: state.control.ledger.epoch, recorded_at: state.control.ledger.elapsed })
}
fn operation_used(host: &FileOversight, operation: u64) -> bool {
    host.learned_reset_result(operation).is_ok() || host.pending_learned_reset().ok().flatten()
        .is_some_and(|pending| pending.intent.control().operation == operation)
}
fn blocked(host: &FileOversight, grant: &Grant, selected: &Selection,
    request: &FileStreamResetRequest) -> Option<FileStreamResetBlockReason>
{
    use FileStreamResetBlockReason::*;
    if !selected.opportunity { return Some(OutsideOpportunity); }
    let state = host.inspect();
    if state.stop.is_some() { return Some(Stopped); }
    if state.control.suspended { return Some(Suspended); }
    if selected.entered.is_some() || host.pending_learned_reset().ok().flatten().is_some() {
        return Some(PendingOperation);
    }
    if !host.learned_text_stream_required() { return Some(UnsupportedHistory); }
    let checkpoint = match host.learned_stream_checkpoint(request.selection.checkpoint) {
        Ok(checkpoint) => checkpoint,
        Err(JournalError::Contract(Error::Missing)) => return Some(MissingCheckpoint),
        Err(_) => return Some(StaleCheckpoint),
    };
    let incident = request.selection.first_incident_sequence;
    if incident <= checkpoint.info().control_sequence || incident > state.control.sequence {
        return Some(InvalidIncidentFrontier);
    }
    if usize::try_from(state.revision).ok().and_then(|events| events.checked_add(1))
        .is_none_or(|events| events > grant.max_replay_events) { return Some(ReplayLimit); }
    if !budget_within(request.selection.budget, grant.max_reset_budget) { return Some(ResetBudgetLimit); }
    if grant.operations.get() == 0 { return Some(OperationLimit); }
    if grant.remaining_numerical_replay_events.get() < grant.max_replay_events.saturating_mul(2) {
        return Some(NumericalReplayLimit);
    }
    // This constructor does no history replay or numerical audit. Its private
    // empty candidate is dropped here; original admission is repeated by the
    // trusted cooperative driver before any durable Begin can be acknowledged.
    match host.prepare_learned_stream_reset_intent(state.revision, &checkpoint, request.control(),
        request.selection.budget, incident) {
        Ok(_) => None,
        Err(JournalError::Contract(Error::Stale)) => Some(StaleCheckpoint),
        Err(JournalError::Contract(Error::Limit | Error::Overflow)) => Some(ReplayLimit),
        Err(_) => Some(UnsupportedHistory),
    }
}
pub(super) fn native_error(error: JournalError) -> FileStreamResetError {
    match error {
        JournalError::Contract(Error::Limit | Error::Overflow) => FileStreamResetError::Capacity,
        JournalError::Contract(Error::Stale) => FileStreamResetError::StalePredecessor,
        _ => FileStreamResetError::Unavailable,
    }
}
pub(super) fn known(receipt: FileStreamResetReceipt) -> FileStreamResetObservation {
    let basis = receipt.after.unwrap_or(receipt.request.expected);
    Knowledge::Known { value: receipt, basis }
}
fn unknown<T>() -> Knowledge<T, FileStreamResetBasis> {
    Knowledge::Unknown { reason: UnknownReason::ControllerUnavailable }
}
fn withheld<T>() -> Knowledge<T, FileStreamResetBasis> {
    Knowledge::Withheld { authority_required: "supervisor_stream_reset" }
}
