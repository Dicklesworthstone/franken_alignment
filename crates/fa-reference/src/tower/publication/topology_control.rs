//! Queue topology work for the same original source; never execute it in a socket.
use super::{
    ActorKnowledge, ActorUnknownReason, PublicationResponse, PublicationResult, PublicationTower,
    ReadArguments, ReasonCode, TowerAccess, TowerInstallError, TowerRequest, Verb,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileSupervisorTopologyPort, FileTopologyAction, FileTopologyBasis, FileTopologyError,
    FileTopologyPlanResult, FileTopologyRequest, FileTopologyResult,
};
use crate::address_resolver::Address;
use crate::tower::request::topology_control::validate_request;
use crate::typestate_cx::PurposeTag;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedTopologyNext {
    registration: Address,
    query_address: Address,
    query_operation_id: String,
    query_idempotency_key: Option<String>,
    operation: u64,
    selection: FileTopologyAction,
    native: FileTopologyPlanResult,
}
impl LinkedTopologyNext {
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
    pub fn selection(&self) -> FileTopologyAction {
        self.selection
    }
    pub fn native(&self) -> &FileTopologyPlanResult {
        &self.native
    }
    pub fn action(&self) -> Result<Option<TowerRequest>, TowerInstallError> {
        let Ok(ActorKnowledge::Known { value, basis }) = &self.native else {
            return Ok(None);
        };
        if value.basis() != *basis
            || value.operation() != self.operation
            || value.action() != self.selection
        {
            return Err(TowerInstallError::SnapshotMismatch);
        }
        let Some(native) = value.request() else {
            return Ok(None);
        };
        if native.expected() != *basis || validate_request(&native).is_err() {
            return Err(TowerInstallError::SnapshotMismatch);
        }
        let mut request = TowerRequest::new(
            format!("topology-{}", self.operation),
            self.registration.clone(),
            Verb::Propose,
        );
        request.arguments = ReadArguments::TopologyControl { request: native };
        request.idempotency_key = Some(self.operation.to_string());
        Ok(Some(request))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedTopologyControl {
    registration: Address,
    query_address: Address,
    query_operation_id: String,
    attempted: FileTopologyRequest,
    native: FileTopologyResult,
}
impl LinkedTopologyControl {
    pub fn registration(&self) -> &Address {
        &self.registration
    }
    pub fn query_address(&self) -> &Address {
        &self.query_address
    }
    pub fn query_operation_id(&self) -> &str {
        &self.query_operation_id
    }
    pub fn attempted(&self) -> &FileTopologyRequest {
        &self.attempted
    }
    pub fn native(&self) -> &FileTopologyResult {
        &self.native
    }
}
impl PublicationTower {
    pub fn set_topology_control(
        &mut self,
        port: Option<FileSupervisorTopologyPort>,
    ) -> Result<(), TowerInstallError> {
        self.topology_control = None;
        if let Some(port) = port {
            if !port.belongs_to(self.wire.request_port()) {
                return Err(TowerInstallError::SnapshotMismatch);
            }
            self.topology_control = Some(port);
        }
        Ok(())
    }
    pub(super) fn dispatch_topology_control(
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
            ReadArguments::TopologyNext { operation, action } if request.verb == Verb::Next => {
                if *operation == 0
                    || matches!(action, FileTopologyAction::Rebind { selection: 0 })
                    || request
                        .idempotency_key
                        .as_ref()
                        .is_some_and(|key| key != &operation.to_string())
                {
                    return self.refusal(&request, ReasonCode::IntegrityFailure, false);
                }
                let Some(port) = &self.topology_control else {
                    return self.refusal(&request, ReasonCode::CapabilityUnsupported, true);
                };
                let native = port.next(*operation, *action);
                let reason = topology_reason(&native);
                let linked = LinkedTopologyNext {
                    registration: self.mount.clone(),
                    query_address: request.address.clone(),
                    query_operation_id: request.operation_id.clone(),
                    query_idempotency_key: request.idempotency_key.clone(),
                    operation: *operation,
                    selection: *action,
                    native,
                };
                self.bounded_response(self.response(
                    &request,
                    PublicationResult::TopologyNext(linked),
                    reason,
                    true,
                ))
            }
            ReadArguments::TopologyControl { request: attempted }
                if request.verb == Verb::Propose =>
            {
                if request.address != self.mount
                    || attempted.expected().scope != self.scope
                    || validate_request(attempted).is_err()
                    || request.idempotency_key.as_deref()
                        != Some(attempted.operation().to_string().as_str())
                {
                    return self.refusal(&request, ReasonCode::IntegrityFailure, false);
                }
                let Some(port) = &self.topology_control else {
                    return self.refusal(&request, ReasonCode::CapabilityUnsupported, false);
                };
                let native = port.apply(*attempted);
                let reason = topology_reason(&native);
                let linked = LinkedTopologyControl {
                    registration: self.mount.clone(),
                    query_address: request.address.clone(),
                    query_operation_id: request.operation_id.clone(),
                    attempted: *attempted,
                    native,
                };
                self.bounded_response(self.response(
                    &request,
                    PublicationResult::TopologyControl(linked),
                    reason,
                    false,
                ))
            }
            _ => self.refusal(&request, ReasonCode::IntegrityFailure, false),
        }
    }
}
pub(super) fn topology_reason<T>(
    result: &Result<ActorKnowledge<T, FileTopologyBasis>, FileTopologyError>,
) -> Option<ReasonCode> {
    match result {
        Ok(ActorKnowledge::Known { .. }) => None,
        Ok(ActorKnowledge::Unknown {
            reason: ActorUnknownReason::ControllerUnavailable,
        })
        | Err(FileTopologyError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
        Ok(ActorKnowledge::Withheld {
            authority_required: "supervisor_topology",
        }) => Some(ReasonCode::DeniedByPolicy),
        Err(FileTopologyError::Capacity) => Some(ReasonCode::BudgetExhausted),
        Err(FileTopologyError::Unsupported) => Some(ReasonCode::CapabilityUnsupported),
        Err(FileTopologyError::StalePredecessor) => Some(ReasonCode::StaleGeneration),
        Ok(_) | Err(_) => Some(ReasonCode::IntegrityFailure),
    }
}
