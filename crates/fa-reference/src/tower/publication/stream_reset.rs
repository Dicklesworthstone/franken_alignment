//! Separately granted, queued reset of the original learned stream.
//! Socket dispatch never replays history or performs the numerical reset.

use super::{
    ActorKnowledge, ActorUnknownReason, PublicationResponse, PublicationResult, PublicationTower,
    ReadArguments, ReasonCode, TowerAccess, TowerInstallError, TowerRequest, Verb,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileStreamResetBasis, FileStreamResetError, FileStreamResetPlanResult, FileStreamResetRequest,
    FileStreamResetResult, FileStreamResetSelection, FileSupervisorStreamResetPort,
};
use crate::address_resolver::Address;
use crate::tower::request::stream_reset::{validate_reset, validate_selection};
use crate::typestate_cx::PurposeTag;

/// One exact operator-selected checkpoint plan, not a pause or reset authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedStreamResetNext {
    registration: Address,
    query_address: Address,
    query_operation_id: String,
    query_idempotency_key: Option<String>,
    operation: u64,
    selection: FileStreamResetSelection,
    native: FileStreamResetPlanResult,
}

impl LinkedStreamResetNext {
    pub fn registration(&self) -> &Address {
        &self.registration
    }
    pub fn query_address(&self) -> &Address {
        &self.query_address
    }
    pub fn query_operation_id(&self) -> &str {
        &self.query_operation_id
    }
    pub fn query_idempotency_key(&self) -> Option<&str> {
        self.query_idempotency_key.as_deref()
    }
    pub fn operation(&self) -> u64 {
        self.operation
    }
    pub fn selection(&self) -> &FileStreamResetSelection {
        &self.selection
    }
    pub fn native(&self) -> &FileStreamResetPlanResult {
        &self.native
    }

    /// A complete request for explicit operator selection. This does not reserve
    /// the predecessor, spend reset work or open a host generation opportunity.
    pub fn action(&self) -> Result<Option<TowerRequest>, TowerInstallError> {
        let Ok(ActorKnowledge::Known { value, basis }) = &self.native else {
            return Ok(None);
        };
        if value.basis() != *basis
            || value.operation() != self.operation
            || value.selection() != &self.selection
        {
            return Err(TowerInstallError::SnapshotMismatch);
        }
        let Some(native) = value.request() else {
            return Ok(None);
        };
        if native.expected() != *basis
            || native.operation() != self.operation
            || native.selection() != &self.selection
            || validate_reset(&native).is_err()
        {
            return Err(TowerInstallError::SnapshotMismatch);
        }
        let mut request = TowerRequest::new(
            format!("reset-stream-{}", self.operation),
            self.registration.clone(),
            Verb::Reset,
        );
        request.arguments = ReadArguments::StreamReset { request: native };
        request.idempotency_key = Some(self.operation.to_string());
        Ok(Some(request))
    }
}

/// Original queued/progress/completed observation sealed to the exact request.
/// A queued operation is not an acknowledged restoration or publication permit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedStreamReset {
    registration: Address,
    query_address: Address,
    query_operation_id: String,
    attempted: FileStreamResetRequest,
    native: FileStreamResetResult,
}

impl LinkedStreamReset {
    pub fn registration(&self) -> &Address {
        &self.registration
    }
    pub fn query_address(&self) -> &Address {
        &self.query_address
    }
    pub fn query_operation_id(&self) -> &str {
        &self.query_operation_id
    }
    pub fn attempted(&self) -> &FileStreamResetRequest {
        &self.attempted
    }
    pub fn native(&self) -> &FileStreamResetResult {
        &self.native
    }
}

impl PublicationTower {
    /// Accept only the original supervisor's finite reset port. Rejected
    /// replacement withdraws the old installation without spending either grant.
    pub fn set_stream_reset(
        &mut self,
        port: Option<FileSupervisorStreamResetPort>,
    ) -> Result<(), TowerInstallError> {
        self.stream_reset = None;
        if let Some(port) = port {
            if !port.belongs_to(self.wire.request_port()) {
                return Err(TowerInstallError::SnapshotMismatch);
            }
            self.stream_reset = Some(port);
        }
        Ok(())
    }

    pub(super) fn dispatch_stream_reset(
        &self,
        access: &TowerAccess,
        request: TowerRequest,
    ) -> PublicationResponse {
        if !access.operator {
            return self.withheld(&request);
        }
        if !access.allowed_purposes.contains(&PurposeTag::Permit) {
            return self.refusal(&request, ReasonCode::PurposeMismatch, false);
        }
        if request.address.without_generation() != self.mount.without_generation() {
            return self.refusal(&request, ReasonCode::MissingRequiredObservation, false);
        }
        match &request.arguments {
            ReadArguments::StreamResetNext {
                operation,
                selection,
            } if request.verb == Verb::Next => {
                if *operation == 0
                    || validate_selection(selection).is_err()
                    || request
                        .idempotency_key
                        .as_ref()
                        .is_some_and(|key| key != &operation.to_string())
                {
                    return self.refusal(&request, ReasonCode::IntegrityFailure, false);
                }
                let Some(port) = &self.stream_reset else {
                    return self.refusal(&request, ReasonCode::CapabilityUnsupported, true);
                };
                let native = port.next(*operation, selection.clone());
                let reason = reset_reason(&native);
                let linked = LinkedStreamResetNext {
                    registration: self.mount.clone(),
                    query_address: request.address.clone(),
                    query_operation_id: request.operation_id.clone(),
                    query_idempotency_key: request.idempotency_key.clone(),
                    operation: *operation,
                    selection: selection.clone(),
                    native,
                };
                self.bounded_response(self.response(
                    &request,
                    PublicationResult::StreamResetNext(linked),
                    reason,
                    true,
                ))
            }
            ReadArguments::StreamReset { request: attempted } if request.verb == Verb::Reset => {
                if request.address != self.mount
                    || attempted.expected().scope != self.scope
                    || validate_reset(attempted).is_err()
                    || request.idempotency_key.as_deref()
                        != Some(attempted.operation().to_string().as_str())
                {
                    return self.refusal(&request, ReasonCode::IntegrityFailure, false);
                }
                let Some(port) = &self.stream_reset else {
                    return self.refusal(&request, ReasonCode::CapabilityUnsupported, false);
                };
                // Native admission only queues data. The trusted generation
                // owner separately services Stop before each bounded work step.
                let native = port.reset(attempted.clone());
                let reason = reset_reason(&native);
                let linked = LinkedStreamReset {
                    registration: self.mount.clone(),
                    query_address: request.address.clone(),
                    query_operation_id: request.operation_id.clone(),
                    attempted: attempted.clone(),
                    native,
                };
                self.bounded_response(self.response(
                    &request,
                    PublicationResult::StreamReset(linked),
                    reason,
                    false,
                ))
            }
            _ => self.refusal(&request, ReasonCode::IntegrityFailure, false),
        }
    }
}

fn reset_reason<T>(
    result: &Result<ActorKnowledge<T, FileStreamResetBasis>, FileStreamResetError>,
) -> Option<ReasonCode> {
    match result {
        Ok(ActorKnowledge::Known { .. }) => None,
        Ok(ActorKnowledge::Unknown {
            reason: ActorUnknownReason::ControllerUnavailable,
        }) => Some(ReasonCode::LowerLayerUnverified),
        Ok(ActorKnowledge::Withheld {
            authority_required: "supervisor_stream_reset",
        }) => Some(ReasonCode::DeniedByPolicy),
        Err(FileStreamResetError::Capacity) => Some(ReasonCode::BudgetExhausted),
        Err(FileStreamResetError::Unsupported) => Some(ReasonCode::CapabilityUnsupported),
        Err(FileStreamResetError::StalePredecessor) => Some(ReasonCode::StaleGeneration),
        Err(FileStreamResetError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
        Ok(_) | Err(_) => Some(ReasonCode::IntegrityFailure),
    }
}
