//! Finite queued control of the SAME original topology source.
//! Independently loaded successors are fixed before a grant exists. A wire
//! request selects their IDs; it cannot provide graphs, paths, limits or cuts.
use super::{FileActorPort, FileActorSupervisor, Knowledge, OwnerRef, UnknownReason};
use crate::Error;
use crate::action::consequence::delivery::TopologyChange;
use crate::action::consequence::delivery::persistent::observed::mediation::source::{
    FileTopologySource, TOPOLOGY_REFRESH_READ_BYTES, TopologyRefresh, TopologySourceWork,
};
use crate::action::consequence::delivery::persistent::{JournalError, observed::FileOversight};
use crate::action::{ElapsedTick, Scope};
use crate::perimeter_inventory::topology::LoadedAuthorityTopology;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::rc::{Rc, Weak};

pub const MAX_TOPOLOGY_CONTROL_QUERIES: usize = 1024;
pub const MAX_TOPOLOGY_CONTROL_OPERATIONS: usize = 128;
pub const MAX_TOPOLOGY_CONTROL_SELECTIONS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTopologyError {
    MalformedRequest,
    IdempotencyConflict,
    StalePredecessor,
    Capacity,
    Unsupported,
    Unavailable,
}
impl fmt::Display for FileTopologyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for FileTopologyError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTopologyAction {
    Refresh,
    Rebind { selection: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileTopologyBasis {
    pub scope: Scope,
    pub journal_revision: u64,
    pub control_sequence: u64,
    pub actor_revision: u64,
    pub authority_epoch: u64,
    pub recorded_at: Option<ElapsedTick>,
    pub graph_generation: u64,
    pub inventory_generation: u64,
    pub source_checks: u64,
    pub source_read_bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileTopologyRequest {
    operation: u64,
    expected: FileTopologyBasis,
    action: FileTopologyAction,
}
impl FileTopologyRequest {
    pub fn new(
        operation: u64,
        expected: FileTopologyBasis,
        action: FileTopologyAction,
    ) -> Result<Self, FileTopologyError> {
        if operation == 0
            || expected.graph_generation == 0
            || expected.inventory_generation == 0
            || matches!(action, FileTopologyAction::Rebind { selection: 0 })
        {
            return Err(FileTopologyError::MalformedRequest);
        }
        Ok(Self {
            operation,
            expected,
            action,
        })
    }
    pub fn operation(&self) -> u64 {
        self.operation
    }
    pub fn expected(&self) -> FileTopologyBasis {
        self.expected
    }
    pub fn action(&self) -> FileTopologyAction {
        self.action
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTopologyBlockReason {
    OutsideOpportunity,
    Stopped,
    Suspended,
    PendingOperation,
    OperationAlreadyUsed,
    OperationLimit,
    SourceBudgetExhausted,
    UnknownSelection,
    StaleSelection,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTopologyPlan {
    basis: FileTopologyBasis,
    operation: u64,
    action: FileTopologyAction,
    block_reason: Option<FileTopologyBlockReason>,
}
impl FileTopologyPlan {
    pub fn basis(&self) -> FileTopologyBasis {
        self.basis
    }
    pub fn operation(&self) -> u64 {
        self.operation
    }
    pub fn action(&self) -> FileTopologyAction {
        self.action
    }
    pub fn block_reason(&self) -> Option<FileTopologyBlockReason> {
        self.block_reason
    }
    pub fn can_apply(&self) -> bool {
        self.block_reason.is_none()
    }
    pub fn request(&self) -> Option<FileTopologyRequest> {
        self.can_apply().then_some(FileTopologyRequest {
            operation: self.operation,
            expected: self.basis,
            action: self.action,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTopologyOutcome {
    Pending,
    Rebound,
    Completed,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileTopologyFailure {
    Interrupted,
    OpportunityClosed,
    Stopped,
    Suspended,
    StalePredecessor,
    SourceChanged,
    SourceBudgetExhausted,
    NativeRefusal,
}
/// Acknowledged rebind is separate from the fresh independent check. Completed
/// is not synonymous with Verified: native source/checker refusals are retained.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::{FilePermit,
///     requests::actor::FileTopologyReceipt};
/// fn cannot_publish(receipt: FileTopologyReceipt) -> FilePermit { receipt }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTopologyReceipt {
    request: FileTopologyRequest,
    outcome: FileTopologyOutcome,
    after: Option<FileTopologyBasis>,
    rebind: Option<TopologyChange>,
    refresh: Option<TopologyRefresh>,
    failure: Option<FileTopologyFailure>,
}
impl FileTopologyReceipt {
    pub fn request(&self) -> &FileTopologyRequest {
        &self.request
    }
    pub fn outcome(&self) -> FileTopologyOutcome {
        self.outcome
    }
    pub fn after(&self) -> Option<FileTopologyBasis> {
        self.after
    }
    pub fn rebind(&self) -> Option<&TopologyChange> {
        self.rebind.as_ref()
    }
    pub fn refresh(&self) -> Option<&TopologyRefresh> {
        self.refresh.as_ref()
    }
    pub fn failure(&self) -> Option<FileTopologyFailure> {
        self.failure
    }
    pub fn terminal(&self) -> bool {
        matches!(
            self.outcome,
            FileTopologyOutcome::Completed | FileTopologyOutcome::Failed
        )
    }
}
pub type FileTopologyPlanObservation = Knowledge<FileTopologyPlan, FileTopologyBasis>;
pub type FileTopologyPlanResult = Result<FileTopologyPlanObservation, FileTopologyError>;
pub type FileTopologyObservation = Knowledge<FileTopologyReceipt, FileTopologyBasis>;
pub type FileTopologyResult = Result<FileTopologyObservation, FileTopologyError>;

struct Grant {
    queries: Cell<usize>,
    operations: Cell<usize>,
    selections: BTreeMap<u64, LoadedAuthorityTopology>,
    state: RefCell<State>,
}
struct State {
    opportunity: bool,
    source_current: bool,
    expected: LoadedAuthorityTopology,
    work: TopologySourceWork,
    active: Option<u64>,
    records: BTreeMap<u64, FileTopologyReceipt>,
}
/// Retain independently from the driver. Revocation never retains an owner,
/// source lock, native observer or effect permit.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorTopologyGrant;
/// fn no_refill(grant: FileSupervisorTopologyGrant) { grant.clone(); }
/// ```
#[must_use = "retain the original finite topology-control custody"]
pub struct FileSupervisorTopologyGrant {
    grant: Rc<Grant>,
}
impl FileSupervisorTopologyGrant {
    pub fn remaining_queries(&self) -> usize {
        self.grant.queries.get()
    }
    pub fn remaining_operations(&self) -> usize {
        self.grant.operations.get()
    }
    pub fn selections(&self) -> usize {
        self.grant.selections.len()
    }
    pub fn revoke(self) {
        drop(self);
    }
}
impl fmt::Debug for FileSupervisorTopologyGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSupervisorTopologyGrant")
            .field("remaining_queries", &self.remaining_queries())
            .field("remaining_operations", &self.remaining_operations())
            .finish_non_exhaustive()
    }
}
/// Queue data without holding an original source or owner lock.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorTopologyPort;
/// fn cannot_borrow_source(port: FileSupervisorTopologyPort) { port.host_mut(); }
/// ```
#[derive(Clone)]
pub struct FileSupervisorTopologyPort {
    owner: Weak<OwnerRef<FileOversight>>,
    grant: Weak<Grant>,
    source: Weak<()>,
    issuer: Weak<()>,
    scope: Scope,
}
impl fmt::Debug for FileSupervisorTopologyPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FileSupervisorTopologyPort { .. }")
    }
}

/// Lives in the original FileDriverTopology, including custody handoffs. Its
/// one-time slot survives grant loss, and its token dies with that source.
pub(in crate::action::consequence::delivery::persistent) struct DriverTopologyControl {
    grant: Weak<Grant>,
    _source: Rc<()>,
    owner: Weak<OwnerRef<FileOversight>>,
    issuer: Weak<()>,
}
impl fmt::Debug for DriverTopologyControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DriverTopologyControl { .. }")
    }
}
impl DriverTopologyControl {
    pub(in crate::action::consequence::delivery::persistent) fn install(
        supervisor: &FileActorSupervisor<FileOversight>,
        source: &FileTopologySource,
        queries: usize,
        operations: usize,
        selections: Vec<(u64, LoadedAuthorityTopology)>,
    ) -> Result<
        (
            Self,
            FileSupervisorTopologyPort,
            FileSupervisorTopologyGrant,
        ),
        JournalError,
    > {
        if queries == 0 || operations == 0 {
            return Err(Error::InvalidInput.into());
        }
        if queries > MAX_TOPOLOGY_CONTROL_QUERIES
            || operations > MAX_TOPOLOGY_CONTROL_OPERATIONS
            || selections.len() > MAX_TOPOLOGY_CONTROL_SELECTIONS
        {
            return Err(Error::Limit.into());
        }
        let host = supervisor.host()?;
        if host.storage_failure().is_some() {
            return Err(JournalError::Unavailable);
        }
        let current = source.expected();
        if &host.mediation_snapshot()?.graph != current.graph() {
            return Err(Error::Binding.into());
        }
        let before = current.graph().spec();
        let mut selected = BTreeMap::new();
        for (id, next) in selections {
            let after = next.graph().spec();
            if id == 0 {
                return Err(Error::InvalidInput.into());
            }
            if after.generation <= before.generation
                || after.inventory_generation <= before.inventory_generation
            {
                return Err(Error::Stale.into());
            }
            if after.scope != before.scope
                || after.target != before.target
                || after.family.scope != before.family.scope
                || after.family.family != before.family.family
                || next.source_limits() != source.limits()
                || next.check_edge_budget() != current.check_edge_budget()
            {
                return Err(Error::Binding.into());
            }
            if selected.insert(id, next).is_some() {
                return Err(Error::Duplicate.into());
            }
        }
        let scope = host.actor_explanation_scope();
        let issuer = host.journal_tail_identity();
        let source_token = Rc::new(());
        let grant = Rc::new(Grant {
            queries: Cell::new(queries),
            operations: Cell::new(operations),
            selections: selected,
            state: RefCell::new(State {
                opportunity: false,
                source_current: true,
                expected: current.clone(),
                work: source.work(),
                active: None,
                records: BTreeMap::new(),
            }),
        });
        let owner = Rc::downgrade(&supervisor.owner);
        let port = FileSupervisorTopologyPort {
            owner: owner.clone(),
            grant: Rc::downgrade(&grant),
            source: Rc::downgrade(&source_token),
            issuer: issuer.clone(),
            scope,
        };
        Ok((
            Self {
                grant: Rc::downgrade(&grant),
                _source: source_token,
                owner,
                issuer,
            },
            port,
            FileSupervisorTopologyGrant { grant },
        ))
    }

    pub(in crate::action::consequence::delivery::persistent) fn set_opportunity(
        &self,
        host: &FileOversight,
        source: &FileTopologySource,
        open: bool,
    ) -> Result<(), FileTopologyError> {
        let grant = self.grant.upgrade().ok_or(FileTopologyError::Unavailable)?;
        self.check_host(host)?;
        let mut state = grant
            .state
            .try_borrow_mut()
            .map_err(|_| FileTopologyError::Unavailable)?;
        if open && state.active.is_some() {
            return Err(FileTopologyError::Unsupported);
        }
        let current = host.inspect();
        if open && (current.stop.is_some() || current.control.suspended) {
            return Err(FileTopologyError::Unsupported);
        }
        state.opportunity = open;
        state.expected = source.expected().clone();
        state.work = source.work();
        state.source_current = true;
        Ok(())
    }

    /// While the operator's opportunity is open or one of its operations is
    /// queued, that control orders all source work itself.
    pub(in crate::action::consequence::delivery::persistent) fn busy(&self) -> bool {
        self.grant.upgrade().is_some_and(|grant| {
            grant
                .state
                .try_borrow()
                .map_or(true, |state| state.opportunity || state.active.is_some())
        })
    }

    /// Direct trusted source work invalidates this scheduling opportunity.
    /// It never changes the independent selection or refunds a queued operation.
    pub(in crate::action::consequence::delivery::persistent) fn external_change(&self) {
        if let Some(grant) = self.grant.upgrade()
            && let Ok(mut state) = grant.state.try_borrow_mut()
        {
            state.opportunity = false;
            state.source_current = false;
        }
    }

    /// Publish a current source projection only after the original operation
    /// returned an acknowledged result. Unwind/error leaves it unavailable.
    pub(in crate::action::consequence::delivery::persistent) fn source_observed(
        &self,
        host: &FileOversight,
        source: &FileTopologySource,
    ) {
        if let Some(grant) = self.grant.upgrade()
            && let Ok(mut state) = grant.state.try_borrow_mut()
        {
            state.source_current = self.check_host(host).is_ok()
                && host
                    .mediation_snapshot()
                    .is_ok_and(|current| &current.graph == source.expected().graph());
            if state.source_current {
                state.expected = source.expected().clone();
                state.work = source.work();
            }
        }
    }

    fn check_host(&self, host: &FileOversight) -> Result<(), FileTopologyError> {
        if self.owner.upgrade().is_none()
            || host.storage_failure().is_some()
            || !Weak::ptr_eq(&self.issuer, &host.journal_tail_identity())
        {
            return Err(FileTopologyError::Unavailable);
        }
        Ok(())
    }

    /// At most ONE original operation per turn. Rebind always yields before
    /// refreshing files/checking the new cut, allowing a new independent Stop.
    pub(in crate::action::consequence::delivery::persistent) fn advance(
        &self,
        host: &mut FileOversight,
        source: &mut FileTopologySource,
    ) -> Result<Option<FileTopologyReceipt>, FileTopologyError> {
        let grant = self.grant.upgrade().ok_or(FileTopologyError::Unavailable)?;
        self.check_host(host)?;
        let mut state = grant
            .state
            .try_borrow_mut()
            .map_err(|_| FileTopologyError::Unavailable)?;
        let Some(operation) = state.active else {
            return Ok(None);
        };
        let mut receipt = state
            .records
            .get(&operation)
            .cloned()
            .ok_or(FileTopologyError::Unavailable)?;
        if receipt.terminal() {
            state.active = None;
            return Ok(Some(receipt));
        }
        let expected = receipt.after.unwrap_or(receipt.request.expected);
        let actual = basis(host, source.expected(), source.work()).map_err(native_error)?;
        let current = host.inspect();
        let failure = if !state.opportunity {
            Some(FileTopologyFailure::OpportunityClosed)
        } else if current.stop.is_some() {
            Some(FileTopologyFailure::Stopped)
        } else if current.control.suspended {
            Some(FileTopologyFailure::Suspended)
        } else if expected != actual {
            Some(FileTopologyFailure::StalePredecessor)
        } else if state.expected != *source.expected() {
            Some(FileTopologyFailure::SourceChanged)
        } else if !source_capacity(source.expected(), source.work()) {
            Some(FileTopologyFailure::SourceBudgetExhausted)
        } else {
            None
        };
        if let Some(failure) = failure {
            receipt.outcome = FileTopologyOutcome::Failed;
            receipt.failure = Some(failure);
            state.active = None;
            state.records.insert(operation, receipt.clone());
            return Ok(Some(receipt));
        }
        // A panic cannot leave a resumable entry after an unknown native write.
        state.source_current = false;
        let previous_phase = receipt.outcome;
        receipt.outcome = FileTopologyOutcome::Failed;
        receipt.failure = Some(FileTopologyFailure::Interrupted);
        state.records.insert(operation, receipt.clone());
        state.active = None;
        let result = match (previous_phase, receipt.request.action) {
            (FileTopologyOutcome::Pending, FileTopologyAction::Rebind { selection }) => {
                let selected = grant
                    .selections
                    .get(&selection)
                    .ok_or(FileTopologyError::Unsupported)?
                    .clone();
                source
                    .rebind_next(host, actual.journal_revision, selected)
                    .map(|change| {
                        receipt.rebind = change;
                        receipt.outcome = FileTopologyOutcome::Rebound;
                    })
            }
            (FileTopologyOutcome::Pending, FileTopologyAction::Refresh)
            | (FileTopologyOutcome::Rebound, FileTopologyAction::Rebind { .. }) => source
                .refresh_next(host, actual.journal_revision)
                .map(|report| {
                    receipt.refresh = Some(report);
                    receipt.outcome = FileTopologyOutcome::Completed;
                }),
            _ => return Err(FileTopologyError::Unavailable),
        };
        state.expected = source.expected().clone();
        state.work = source.work();
        match result {
            Ok(()) => {
                receipt.after =
                    Some(basis(host, source.expected(), source.work()).map_err(native_error)?);
                state.source_current = true;
                receipt.failure = None;
                if receipt.outcome == FileTopologyOutcome::Rebound {
                    state.active = Some(operation);
                }
            }
            Err(_) => {
                receipt.failure = Some(FileTopologyFailure::NativeRefusal);
            }
        }
        state.records.insert(operation, receipt.clone());
        // A poisoned original owner has no usable cached result.
        if host.storage_failure().is_some() {
            return Err(FileTopologyError::Unavailable);
        }
        Ok(Some(receipt))
    }
}

impl FileSupervisorTopologyPort {
    pub(crate) fn belongs_to(&self, actor: &FileActorPort<FileOversight>) -> bool {
        Weak::ptr_eq(&self.owner, &actor.owner) && self.scope == actor.scope
    }
    pub(crate) fn capability_snapshot(&self) -> super::FileOperatorCapabilityObservation {
        super::capabilities::observe(
            &self.owner,
            &self.grant,
            self.scope,
            "supervisor_topology",
            |grant| {
                self.source.upgrade().map(|_| {
                    (
                        self.issuer.clone(),
                        super::FileOperatorCapabilityBudget::new(&[
                            ("remaining_queries", grant.queries.get()),
                            ("remaining_operations", grant.operations.get()),
                            ("selections", grant.selections.len()),
                        ]),
                    )
                })
            },
        )
    }
    fn live(&self, host: &FileOversight) -> bool {
        self.source.upgrade().is_some()
            && host.storage_failure().is_none()
            && host.actor_explanation_scope() == self.scope
            && Weak::ptr_eq(&self.issuer, &host.journal_tail_identity())
    }
    pub fn next(&self, operation: u64, action: FileTopologyAction) -> FileTopologyPlanResult {
        if operation == 0 || matches!(action, FileTopologyAction::Rebind { selection: 0 }) {
            return Err(FileTopologyError::MalformedRequest);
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
        if !self.live(&owner.host) {
            return Ok(unknown());
        }
        let state = grant
            .state
            .try_borrow()
            .map_err(|_| FileTopologyError::Unavailable)?;
        if !state.source_current {
            return Ok(unknown());
        }
        let remaining = grant.queries.get();
        if remaining == 0 {
            return Err(FileTopologyError::Capacity);
        }
        grant.queries.set(remaining - 1);
        let basis = basis(&owner.host, &state.expected, state.work).map_err(native_error)?;
        let block_reason = if state.records.contains_key(&operation) {
            Some(FileTopologyBlockReason::OperationAlreadyUsed)
        } else {
            blocked(&owner.host, &grant, &state, action)
        };
        Ok(Knowledge::Known {
            value: FileTopologyPlan {
                basis,
                operation,
                action,
                block_reason,
            },
            basis,
        })
    }
    /// Queue immutable data only. Original file reads, revocation and cut
    /// certification execute later through the trusted original driver.
    pub fn apply(&self, input: FileTopologyRequest) -> FileTopologyResult {
        let Some(grant) = self.grant.upgrade() else {
            return Ok(withheld());
        };
        let Some(owner) = self.owner.upgrade() else {
            return Ok(unknown());
        };
        let Ok(mut owner) = owner.try_borrow_mut() else {
            return Ok(unknown());
        };
        if !self.live(&owner.host) {
            return Ok(unknown());
        }
        let mut state = grant
            .state
            .try_borrow_mut()
            .map_err(|_| FileTopologyError::Unavailable)?;
        if let Some(record) = state.records.get(&input.operation) {
            if record.request != input {
                return Err(FileTopologyError::IdempotencyConflict);
            }
            return Ok(known(record.clone()));
        }
        if !state.source_current {
            return Ok(unknown());
        }
        if input.expected
            != basis(&owner.host, &state.expected, state.work).map_err(native_error)?
        {
            return Err(FileTopologyError::StalePredecessor);
        }
        if let Some(reason) = blocked(&owner.host, &grant, &state, input.action) {
            return Err(match reason {
                FileTopologyBlockReason::OperationLimit
                | FileTopologyBlockReason::SourceBudgetExhausted => FileTopologyError::Capacity,
                _ => FileTopologyError::Unsupported,
            });
        }
        grant.operations.set(grant.operations.get() - 1);
        let receipt = FileTopologyReceipt {
            request: input,
            outcome: FileTopologyOutcome::Pending,
            after: None,
            rebind: None,
            refresh: None,
            failure: None,
        };
        state.records.insert(input.operation, receipt.clone());
        state.active = Some(input.operation);
        owner.snapshot = None;
        Ok(known(receipt))
    }
}
fn blocked(
    host: &FileOversight,
    grant: &Grant,
    state: &State,
    action: FileTopologyAction,
) -> Option<FileTopologyBlockReason> {
    use FileTopologyBlockReason::*;
    if !state.opportunity {
        return Some(OutsideOpportunity);
    }
    let current = host.inspect();
    if current.stop.is_some() {
        return Some(Stopped);
    }
    if current.control.suspended {
        return Some(Suspended);
    }
    if state.active.is_some() {
        return Some(PendingOperation);
    }
    if grant.operations.get() == 0 {
        return Some(OperationLimit);
    }
    if !source_capacity(&state.expected, state.work) {
        return Some(SourceBudgetExhausted);
    }
    if let FileTopologyAction::Rebind { selection } = action {
        let Some(next) = grant.selections.get(&selection) else {
            return Some(UnknownSelection);
        };
        let before = state.expected.graph().spec();
        let after = next.graph().spec();
        if after.generation <= before.generation
            || after.inventory_generation <= before.inventory_generation
        {
            return Some(StaleSelection);
        }
    }
    None
}
fn source_capacity(expected: &LoadedAuthorityTopology, work: TopologySourceWork) -> bool {
    work.checks
        .checked_add(1)
        .is_some_and(|v| v <= expected.source_limits().checks)
        && work
            .reserved_read_bytes
            .checked_add(TOPOLOGY_REFRESH_READ_BYTES)
            .is_some_and(|v| v <= expected.source_limits().read_bytes)
}
fn basis(
    host: &FileOversight,
    expected: &LoadedAuthorityTopology,
    work: TopologySourceWork,
) -> Result<FileTopologyBasis, JournalError> {
    let current = host.inspect();
    let graph = host.mediation_snapshot()?.graph;
    if &graph != expected.graph() {
        return Err(Error::Binding.into());
    }
    Ok(FileTopologyBasis {
        scope: host.actor_explanation_scope(),
        journal_revision: current.revision,
        control_sequence: current.control.sequence,
        actor_revision: host.actor_snapshot()?.actor_revision,
        authority_epoch: current.control.ledger.epoch,
        recorded_at: current.control.ledger.elapsed,
        graph_generation: graph.spec().generation,
        inventory_generation: graph.spec().inventory_generation,
        source_checks: work.checks,
        source_read_bytes: work.reserved_read_bytes,
    })
}
fn native_error(error: JournalError) -> FileTopologyError {
    match error {
        JournalError::Contract(Error::Limit | Error::Overflow) => FileTopologyError::Capacity,
        JournalError::Contract(Error::Stale) => FileTopologyError::StalePredecessor,
        _ => FileTopologyError::Unavailable,
    }
}
fn known(receipt: FileTopologyReceipt) -> FileTopologyObservation {
    Knowledge::Known {
        basis: receipt.after.unwrap_or(receipt.request.expected),
        value: receipt,
    }
}
fn unknown<T>() -> Knowledge<T, FileTopologyBasis> {
    Knowledge::Unknown {
        reason: UnknownReason::ControllerUnavailable,
    }
}
fn withheld<T>() -> Knowledge<T, FileTopologyBasis> {
    Knowledge::Withheld {
        authority_required: "supervisor_topology",
    }
}
