//! Finite original-owner logical cost disclosure without execution authority.
//! Every read retains the exact registered request and acknowledged owner cut.

use super::{
    ActorKnowledge, ActorUnknownReason, PublicationResponse, PublicationResult, PublicationTower,
    ReadArguments, ReasonCode, TowerAccess, TowerInstallError, TowerRequest,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileCostResult, FileSupervisorCostPort,
};
use crate::action::consequence::oversight::actor::ActorError;
use crate::address_resolver::Address;

/// A summary from one acknowledged native owner, sealed to the original
/// registration and exact query. Public envelope fields cannot relabel it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedCost {
    registration: Address,
    query_address: Address,
    query_operation_id: String,
    query_idempotency_key: Option<String>,
    native: FileCostResult,
}

impl LinkedCost {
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

    pub fn native(&self) -> &FileCostResult {
        &self.native
    }
}

impl PublicationTower {
    /// Install only the explicitly granted cost observation of this exact
    /// original owner. A failed replacement withdraws the old port first;
    /// rebuilding a facade never replenishes the native shared read allowance.
    pub fn set_cost(
        &mut self,
        port: Option<FileSupervisorCostPort>,
    ) -> Result<(), TowerInstallError> {
        self.cost = None;
        if let Some(port) = port {
            if !port.belongs_to(self.wire.request_port()) {
                return Err(TowerInstallError::SnapshotMismatch);
            }
            self.cost = Some(port);
        }
        Ok(())
    }

    pub(super) fn dispatch_cost(
        &self,
        access: &TowerAccess,
        request: TowerRequest,
    ) -> PublicationResponse {
        // Common syntax, tenant and registration checks have already run.
        // An actor cannot use an address to discover an installed cost.
        if !access.operator {
            return self.withheld(&request);
        }
        if request.address.without_generation() != self.mount.without_generation() {
            return self.refusal(&request, ReasonCode::MissingRequiredObservation, true);
        }
        if request.arguments != ReadArguments::None {
            return self.refusal(&request, ReasonCode::IntegrityFailure, true);
        }
        let Some(port) = &self.cost else {
            return self.refusal(&request, ReasonCode::CapabilityUnsupported, true);
        };
        let native = port.cost();
        let reason = match &native {
            Ok(ActorKnowledge::Known { .. }) => None,
            Ok(ActorKnowledge::Unknown {
                reason: ActorUnknownReason::ControllerUnavailable,
            })
            | Err(ActorError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
            Ok(ActorKnowledge::Withheld {
                authority_required: "supervisor_cost",
            }) => Some(ReasonCode::DeniedByPolicy),
            Err(ActorError::Capacity) => Some(ReasonCode::BudgetExhausted),
            Ok(_) | Err(_) => Some(ReasonCode::IntegrityFailure),
        };
        let linked = LinkedCost {
            registration: self.mount.clone(),
            query_address: request.address.clone(),
            query_operation_id: request.operation_id.clone(),
            query_idempotency_key: request.idempotency_key.clone(),
            native,
        };
        // The original observation costs one finite query even when its full
        // projection exceeds this response budget. Never truncate or retry it.
        self.bounded_response(self.response(
            &request,
            PublicationResult::Cost(linked),
            reason,
            true,
        ))
    }
}
