//! Bounded independent cut checking on the original declared mediation graph.
//! The read retains its exact query and never certifies the live admission gate.

use super::{
    ActorKnowledge, ActorUnknownReason, PublicationResponse, PublicationResult, PublicationTower,
    ReadArguments, ReasonCode, TowerAccess, TowerInstallError, TowerRequest,
};
use crate::Error;
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileMediationVerificationOutcome, FileMediationVerificationRejection,
    FileMediationVerificationRequest, FileMediationVerificationResult,
    FileSupervisorMediationVerificationPort,
};
use crate::action::consequence::mediation::MAX_CUT_NODES;
use crate::action::consequence::oversight::actor::ActorError;
use crate::address_resolver::Address;

/// A conditional graph observation sealed to its original registration, query
/// pins and enforcer selection. Editing a public envelope cannot rebind it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkedMediationVerification {
    registration: Address,
    query_address: Address,
    query_operation_id: String,
    query_idempotency_key: Option<String>,
    query: FileMediationVerificationRequest,
    native: FileMediationVerificationResult,
}

impl LinkedMediationVerification {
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
    pub fn query(&self) -> &FileMediationVerificationRequest {
        &self.query
    }
    pub fn native(&self) -> &FileMediationVerificationResult {
        &self.native
    }
}

impl PublicationTower {
    /// Install only separately granted read custody for this exact owner.
    /// Failed replacement withdraws the old port, and rebuilding a facade
    /// never replenishes the original grant's shared finite query allowance.
    pub fn set_mediation_verification(
        &mut self,
        port: Option<FileSupervisorMediationVerificationPort>,
    ) -> Result<(), TowerInstallError> {
        self.mediation_verification = None;
        if let Some(port) = port {
            if !port.belongs_to(self.wire.request_port()) {
                return Err(TowerInstallError::SnapshotMismatch);
            }
            self.mediation_verification = Some(port);
        }
        Ok(())
    }

    pub(super) fn dispatch_mediation_verification(
        &self,
        access: &TowerAccess,
        request: TowerRequest,
    ) -> PublicationResponse {
        if !access.operator {
            return self.withheld(&request);
        }
        if request.address.without_generation() != self.mount.without_generation() {
            return self.refusal(&request, ReasonCode::MissingRequiredObservation, true);
        }
        let ReadArguments::MediationVerification {
            expected,
            enforcers,
        } = &request.arguments
        else {
            return self.refusal(&request, ReasonCode::IntegrityFailure, true);
        };
        // Bound typed inputs before copying them. The same native constructor
        // owns canonical selection for both typed and decoded callers.
        if enforcers.len() > MAX_CUT_NODES {
            return self.refusal(&request, ReasonCode::BudgetExhausted, true);
        }
        let query = match FileMediationVerificationRequest::new(
            expected.graph_generation,
            expected.inventory_generation,
            expected.authority_epoch,
            enforcers.clone(),
        ) {
            Ok(query) => query,
            Err(Error::Limit) => {
                return self.refusal(&request, ReasonCode::BudgetExhausted, true);
            }
            Err(_) => return self.refusal(&request, ReasonCode::IntegrityFailure, true),
        };
        let Some(port) = &self.mediation_verification else {
            return self.refusal(&request, ReasonCode::CapabilityUnsupported, true);
        };
        let native = port.verify(&query);
        let reason = match &native {
            Ok(ActorKnowledge::Known { value, .. }) => match value.outcome() {
                FileMediationVerificationOutcome::Verified(_)
                | FileMediationVerificationOutcome::Bypass(_)
                | FileMediationVerificationOutcome::Unreachable { .. } => None,
                FileMediationVerificationOutcome::Unknown { .. } => {
                    Some(ReasonCode::LowerLayerUnverified)
                }
                FileMediationVerificationOutcome::Stale => Some(ReasonCode::StaleGeneration),
                FileMediationVerificationOutcome::Rejected { reason } => Some(match reason {
                    FileMediationVerificationRejection::UnregisteredGates => {
                        ReasonCode::IntegrityFailure
                    }
                    FileMediationVerificationRejection::CheckerBudgetExhausted => {
                        ReasonCode::BudgetExhausted
                    }
                }),
            },
            Ok(ActorKnowledge::Unknown {
                reason: ActorUnknownReason::ControllerUnavailable,
            })
            | Err(ActorError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
            Ok(ActorKnowledge::Withheld {
                authority_required: "supervisor_mediation_verification",
            }) => Some(ReasonCode::DeniedByPolicy),
            Err(ActorError::Capacity) => Some(ReasonCode::BudgetExhausted),
            Ok(_) | Err(_) => Some(ReasonCode::IntegrityFailure),
        };
        let linked = LinkedMediationVerification {
            registration: self.mount.clone(),
            query_address: request.address.clone(),
            query_operation_id: request.operation_id.clone(),
            query_idempotency_key: request.idempotency_key.clone(),
            query,
            native,
        };
        // An accepted query remains spent if encoding cannot fit the complete
        // observation. Neither truncation nor automatic recapture is permitted.
        self.bounded_response(self.response(
            &request,
            PublicationResult::MediationVerification(linked),
            reason,
            true,
        ))
    }
}
