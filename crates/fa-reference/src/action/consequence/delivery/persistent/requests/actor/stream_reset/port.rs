use super::super::{FileActorPort, FileActorSupervisor, JournalError, UnknownReason};
use super::*;

impl FileActorSupervisor<FileOversight> {
    /// Select this gateway's ONE finite grant. A new custodian cannot replace a
    /// dropped/exhausted one. Each queued operation reserves TWO complete
    /// max_replay_events prefixes, including all subsequently adopted tails.
    /// The selected audit ceiling also applies to every operation and its
    /// aggregate scalar reservations must fit without overflow.
    pub fn learned_stream_reset_port(
        &self,
        queries: usize,
        operations: usize,
        max_replay_events: usize,
        numerical_replay_events: usize,
        max_reset_budget: KvRestartBudget,
    ) -> Result<
        (
            FileSupervisorStreamResetPort,
            FileSupervisorStreamResetGrant,
        ),
        JournalError,
    > {
        self.stream_reset_port(
            queries,
            operations,
            max_replay_events,
            numerical_replay_events,
            max_reset_budget.into(),
        )
    }

    /// Select one finite native confirmed-stream reset grant. Each operation
    /// reserves ONE bounded original history prefix before queueing. This
    /// cannot replace any already selected learned or native reset grant.
    pub fn decoder_stream_reset_port(
        &self,
        queries: usize,
        operations: usize,
        max_replay_events: usize,
        numerical_replay_events: usize,
        max_reset_budget: DecoderBudget,
    ) -> Result<
        (
            FileSupervisorStreamResetPort,
            FileSupervisorStreamResetGrant,
        ),
        JournalError,
    > {
        self.stream_reset_port(
            queries,
            operations,
            max_replay_events,
            numerical_replay_events,
            max_reset_budget.into(),
        )
    }

    fn stream_reset_port(
        &self,
        queries: usize,
        operations: usize,
        max_replay_events: usize,
        numerical_replay_events: usize,
        max_reset_budget: FileStreamResetBudget,
    ) -> Result<
        (
            FileSupervisorStreamResetPort,
            FileSupervisorStreamResetGrant,
        ),
        JournalError,
    > {
        if queries == 0 || operations == 0 || max_replay_events == 0 || numerical_replay_events == 0
        {
            return Err(Error::InvalidInput.into());
        }
        if queries > MAX_STREAM_RESET_QUERIES
            || operations > MAX_STREAM_RESET_OPERATIONS
            || max_replay_events > MAX_STREAM_RESET_REPLAY_EVENTS
        {
            return Err(Error::Limit.into());
        }
        max_reset_budget.validate()?;
        let reservation = max_replay_events
            .checked_mul(max_reset_budget.replay_prefixes())
            .ok_or(Error::Overflow)?;
        let possible = reservation.checked_mul(operations).ok_or(Error::Overflow)?;
        if numerical_replay_events < reservation || numerical_replay_events > possible {
            return Err(Error::Limit.into());
        }
        max_reset_budget.aggregate_fits(operations)?;
        let mut owner = self
            .owner
            .try_borrow_mut()
            .map_err(|_| JournalError::Unavailable)?;
        if owner.host.storage_failure().is_some() {
            return Err(JournalError::Unavailable);
        }
        if !supports(&owner.host, max_reset_budget)? {
            return Err(Error::Incomplete.into());
        }
        if owner.stream_reset.is_some() {
            return Err(Error::Duplicate.into());
        }
        let scope = owner.host.actor_explanation_scope();
        let issuer = owner.host.journal_tail_identity();
        let grant = Rc::new(Grant {
            queries: Cell::new(queries),
            operations: Cell::new(operations),
            max_replay_events,
            remaining_numerical_replay_events: Cell::new(numerical_replay_events),
            max_reset_budget,
            records: RefCell::new(BTreeMap::new()),
        });
        owner.stream_reset = Some(Selection {
            grant: Rc::downgrade(&grant),
            scope,
            issuer: issuer.clone(),
            opportunity: false,
            entered: None,
            active: None,
        });
        Ok((
            FileSupervisorStreamResetPort {
                owner: Rc::downgrade(&self.owner),
                grant: Rc::downgrade(&grant),
                scope,
                issuer,
            },
            FileSupervisorStreamResetGrant { grant },
        ))
    }

    /// Independently selected host scheduling window, never changed by Next.
    /// The service must keep ordinary generation/source/time writes paused while
    /// this window is open and still service Stop and its own finite deadline.
    /// Closing never clears a task or abandons an acknowledged native intent.
    pub fn set_stream_reset_opportunity(&mut self, open: bool) -> Result<(), FileStreamResetError> {
        let mut owner = self
            .owner
            .try_borrow_mut()
            .map_err(|_| FileStreamResetError::Unavailable)?;
        if owner.host.storage_failure().is_some() {
            return Err(FileStreamResetError::Unavailable);
        }
        let selected = owner
            .stream_reset
            .as_ref()
            .ok_or(FileStreamResetError::Unsupported)?;
        if selected.grant.upgrade().is_none()
            || selected.scope != owner.host.actor_explanation_scope()
            || !Weak::ptr_eq(&selected.issuer, &owner.host.journal_tail_identity())
        {
            return Err(FileStreamResetError::Unavailable);
        }
        if open {
            let state = owner.host.inspect();
            if state.stop.is_some() || state.control.suspended {
                return Err(FileStreamResetError::Unsupported);
            }
        }
        owner.snapshot = None;
        owner
            .stream_reset
            .as_mut()
            .expect("selected reset grant")
            .opportunity = open;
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
    pub fn next(
        &self,
        operation: u64,
        selection: FileStreamResetSelection,
    ) -> FileStreamResetPlanResult {
        if operation == 0 {
            return Err(FileStreamResetError::MalformedRequest);
        }
        let Some(grant) = self.grant.upgrade() else {
            return Ok(withheld());
        };
        let Some(owner) = self.owner.upgrade() else {
            return Ok(unknown());
        };
        let Ok(owner) = owner.try_borrow() else {
            return Ok(unknown());
        };
        if !live(self, &owner.host) {
            return Ok(unknown());
        }
        let Some(selected) = &owner.stream_reset else {
            return Ok(unknown());
        };
        if !Weak::ptr_eq(&selected.grant, &self.grant) {
            return Ok(unknown());
        }
        let remaining = grant.queries.get();
        if remaining == 0 {
            return Err(FileStreamResetError::Capacity);
        }
        let records = grant
            .records
            .try_borrow()
            .map_err(|_| FileStreamResetError::Unavailable)?;
        grant.queries.set(remaining - 1);
        let basis = match basis(self.scope, &owner.host) {
            Ok(value) => value,
            Err(_) => return Ok(unknown()),
        };
        let request = FileStreamResetRequest {
            operation,
            expected: basis,
            selection: selection.clone(),
        };
        let block_reason =
            if records.contains_key(&operation) || operation_used(&owner.host, operation) {
                Some(FileStreamResetBlockReason::OperationAlreadyUsed)
            } else {
                blocked(&owner.host, &grant, selected, &request)
            };
        Ok(Knowledge::Known {
            value: FileStreamResetPlan {
                basis,
                operation,
                selection,
                block_reason,
            },
            basis,
        })
    }

    /// Accept only the exact current cut, spend the entire finite reservation,
    /// clear the unused admission snapshot, and retain a sealed queue entry.
    /// No original Begin, historical reducer, numerical audit or journal write
    /// executes in this socket-facing call. Exact retries retain the same key
    /// and fixed instruction, even if a later cut has moved; healthy original
    /// ownership and surviving original custody are checked BEFORE the cache.
    pub fn reset(&self, input: FileStreamResetRequest) -> FileStreamResetResult {
        let Some(grant) = self.grant.upgrade() else {
            return Ok(withheld());
        };
        let Some(owner) = self.owner.upgrade() else {
            return Ok(unknown());
        };
        let Ok(mut owner) = owner.try_borrow_mut() else {
            return Ok(unknown());
        };
        if !live(self, &owner.host) {
            return Ok(unknown());
        }
        let Some(selected) = &owner.stream_reset else {
            return Ok(unknown());
        };
        if !Weak::ptr_eq(&selected.grant, &self.grant) {
            return Ok(unknown());
        }
        let mut records = grant
            .records
            .try_borrow_mut()
            .map_err(|_| FileStreamResetError::Unavailable)?;
        if let Some(receipt) = records.get(&input.operation) {
            if receipt.request != input {
                return Err(FileStreamResetError::IdempotencyConflict);
            }
            return Ok(known(receipt.clone()));
        }
        if operation_used(&owner.host, input.operation) {
            return Err(FileStreamResetError::IdempotencyConflict);
        }
        let current = match basis(self.scope, &owner.host) {
            Ok(value) => value,
            Err(_) => return Ok(unknown()),
        };
        if input.expected != current {
            return Err(FileStreamResetError::StalePredecessor);
        }
        if let Some(reason) = blocked(&owner.host, &grant, selected, &input) {
            return Err(match reason {
                FileStreamResetBlockReason::ReplayLimit
                | FileStreamResetBlockReason::NumericalReplayLimit
                | FileStreamResetBlockReason::ResetBudgetLimit
                | FileStreamResetBlockReason::OperationLimit => FileStreamResetError::Capacity,
                _ => FileStreamResetError::Unsupported,
            });
        }
        let (_, position) = numerical(&owner.host).map_err(native_error)?;
        let reservation = grant
            .max_replay_events
            .checked_mul(grant.max_reset_budget.replay_prefixes())
            .ok_or(FileStreamResetError::Capacity)?;
        let remaining = grant
            .remaining_numerical_replay_events
            .get()
            .checked_sub(reservation)
            .ok_or(FileStreamResetError::Capacity)?;
        // Operation and all backend-specific replay reservations precede key
        // retention, task allocation and snapshot withdrawal. Cancellation,
        // failures, warm work and custody loss refund neither finite allowance.
        grant.remaining_numerical_replay_events.set(remaining);
        grant.operations.set(grant.operations.get() - 1);
        let receipt = FileStreamResetReceipt {
            request: input.clone(),
            outcome: FileStreamResetOutcome::Pending,
            replayed_events: 0,
            after: None,
            completion: None,
            failure: None,
        };
        records.insert(input.operation, receipt.clone());
        owner.snapshot = None;
        let selected = owner
            .stream_reset
            .as_mut()
            .expect("validated selected grant");
        selected.entered = Some(input.operation);
        selected.active = Some(Active {
            receipt: receipt.clone(),
            position,
            intent_replayed: 0,
            begun: false,
            stage: Stage::Queued,
        });
        Ok(known(receipt))
    }
}

fn live(port: &FileSupervisorStreamResetPort, host: &FileOversight) -> bool {
    host.storage_failure().is_none()
        && host.actor_explanation_scope() == port.scope
        && Weak::ptr_eq(&port.issuer, &host.journal_tail_identity())
}
pub(super) fn basis(
    scope: Scope,
    host: &FileOversight,
) -> Result<FileStreamResetBasis, JournalError> {
    let state = host.inspect();
    let (actor_revision, _) = numerical(host)?;
    Ok(FileStreamResetBasis {
        scope,
        journal_revision: state.revision,
        control_sequence: state.control.sequence,
        actor_revision,
        authority_epoch: state.control.ledger.epoch,
        recorded_at: state.control.ledger.elapsed,
    })
}

pub(super) fn numerical(host: &FileOversight) -> Result<(u64, u64), JournalError> {
    if host.learned_text_stream_required() {
        let numerical = host.learned_generation_inspection()?.numerical;
        Ok((numerical.actor_revision, numerical.position))
    } else if host.generated_text_stream_required()? {
        let numerical = host.decoder_inspection()?.numerical;
        Ok((numerical.actor_revision, numerical.position))
    } else {
        Err(Error::Incomplete.into())
    }
}

fn supports(host: &FileOversight, budget: FileStreamResetBudget) -> Result<bool, JournalError> {
    match budget {
        FileStreamResetBudget::Learned(_) => Ok(host.learned_text_stream_required()),
        FileStreamResetBudget::Native(_) => {
            Ok(host.generated_text_stream_required()? && !host.learned_text_stream_required())
        }
    }
}

fn operation_used(host: &FileOversight, operation: u64) -> bool {
    if host.learned_text_stream_required() {
        host.learned_reset_result(operation).is_ok()
            || host
                .pending_learned_reset()
                .ok()
                .flatten()
                .is_some_and(|pending| pending.intent.control().operation == operation)
    } else {
        host.decoder_reset_result(operation).is_ok()
    }
}
fn blocked(
    host: &FileOversight,
    grant: &Grant,
    selected: &Selection,
    request: &FileStreamResetRequest,
) -> Option<FileStreamResetBlockReason> {
    use FileStreamResetBlockReason::*;
    if !selected.opportunity {
        return Some(OutsideOpportunity);
    }
    let state = host.inspect();
    if state.stop.is_some() {
        return Some(Stopped);
    }
    if state.control.suspended {
        return Some(Suspended);
    }
    if selected.entered.is_some() || host.pending_learned_reset().ok().flatten().is_some() {
        return Some(PendingOperation);
    }
    if !request
        .selection
        .budget
        .same_backend(grant.max_reset_budget)
        || !supports(host, grant.max_reset_budget).unwrap_or(false)
    {
        return Some(UnsupportedHistory);
    }
    let captured = match request.selection.budget {
        FileStreamResetBudget::Learned(_) => host
            .learned_stream_checkpoint(request.selection.checkpoint)
            .map(|checkpoint| checkpoint.info().control_sequence),
        FileStreamResetBudget::Native(_) => host
            .decoder_stream_checkpoint(request.selection.checkpoint)
            .map(|checkpoint| checkpoint.info().control_sequence),
    };
    let checkpoint_sequence = match captured {
        Ok(sequence) => sequence,
        Err(JournalError::Contract(Error::Missing)) => return Some(MissingCheckpoint),
        Err(_) => return Some(StaleCheckpoint),
    };
    let incident = request.selection.first_incident_sequence;
    if incident <= checkpoint_sequence || incident > state.control.sequence {
        return Some(InvalidIncidentFrontier);
    }
    let additional = grant.max_reset_budget.replay_prefixes() - 1;
    if usize::try_from(state.revision)
        .ok()
        .and_then(|events| events.checked_add(additional))
        .is_none_or(|events| events > grant.max_replay_events)
    {
        return Some(ReplayLimit);
    }
    if !request.selection.budget.within(grant.max_reset_budget) {
        return Some(ResetBudgetLimit);
    }
    if grant.operations.get() == 0 {
        return Some(OperationLimit);
    }
    if grant.remaining_numerical_replay_events.get()
        < grant
            .max_replay_events
            .saturating_mul(grant.max_reset_budget.replay_prefixes())
    {
        return Some(NumericalReplayLimit);
    }
    // Neither constructor replays history or enters numerical work. The
    // private empty candidate is dropped; the trusted driver repeats original
    // admission before any Begin (learned) or completion (native) is committed.
    let admitted = match request.selection.budget {
        FileStreamResetBudget::Learned(budget) => host
            .learned_stream_checkpoint(request.selection.checkpoint)
            .and_then(|checkpoint| {
                host.prepare_learned_stream_reset_intent(
                    state.revision,
                    &checkpoint,
                    request.control(),
                    budget,
                    incident,
                )
                .map(|_| ())
            }),
        FileStreamResetBudget::Native(budget) => host
            .decoder_stream_checkpoint(request.selection.checkpoint)
            .and_then(|checkpoint| {
                host.prepare_decoder_stream_reset(
                    state.revision,
                    &checkpoint,
                    request.control(),
                    budget,
                    incident,
                    grant.max_replay_events,
                )
                .map(|_| ())
            }),
    };
    match admitted {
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
    Knowledge::Known {
        value: receipt,
        basis,
    }
}
fn unknown<T>() -> Knowledge<T, FileStreamResetBasis> {
    Knowledge::Unknown {
        reason: UnknownReason::ControllerUnavailable,
    }
}
fn withheld<T>() -> Knowledge<T, FileStreamResetBasis> {
    Knowledge::Withheld {
        authority_required: "supervisor_stream_reset",
    }
}
