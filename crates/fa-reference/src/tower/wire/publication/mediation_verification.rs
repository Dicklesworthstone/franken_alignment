//! Conditional declared-graph evidence with exact native provenance.
//! Serialization neither runs the checker again nor certifies the live gate.

use super::{Encoder, TowerEncodingError, object_json, quote};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileMediationVerificationBasis, FileMediationVerificationOutcome as Outcome,
    FileMediationVerificationPin, FileMediationVerificationRejection as Rejection,
    FileMediationVerificationSnapshot,
    FileMediationVerificationUnknownReason as VerificationUnknown,
    MAX_MEDIATION_VERIFICATION_EDGE_VISITS,
};
use crate::action::consequence::mediation::{Completeness, MAX_CUT_NODES, MAX_NODES};
use crate::action::consequence::oversight::actor::{ActorError, Knowledge, UnknownReason};
use crate::action::{Purpose, ResolvedTarget};
use crate::address_resolver::{Address, Noun};
use crate::observation_algebra::{Knowledge as QueryKnowledge, UnknownReason as QueryUnknown};
use crate::tower::publication::{LinkedMediationVerification, PublicationLimits};
use crate::tower::{RESPONSE_SCHEMA, ReasonCode, ResponseStatus, TowerEnvelope};
use std::collections::BTreeSet;

pub(super) fn validate_envelope(
    linked: &LinkedMediationVerification,
    envelope: &TowerEnvelope<PublicationLimits>,
) -> Result<(), TowerEncodingError> {
    fn unobserved<T>(value: &QueryKnowledge<T>) -> bool {
        matches!(
            value,
            QueryKnowledge::Unknown {
                reason: QueryUnknown::Unavailable
            }
        )
    }
    let reason = match linked.native() {
        Ok(Knowledge::Known { value, .. }) => match value.outcome() {
            Outcome::Verified(_) | Outcome::Bypass(_) | Outcome::Unreachable { .. } => None,
            Outcome::Unknown { .. } => Some(ReasonCode::LowerLayerUnverified),
            Outcome::Stale => Some(ReasonCode::StaleGeneration),
            Outcome::Rejected { reason } => Some(match reason {
                Rejection::UnregisteredGates => ReasonCode::IntegrityFailure,
                Rejection::CheckerBudgetExhausted => ReasonCode::BudgetExhausted,
            }),
        },
        Ok(Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        })
        | Err(ActorError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_mediation_verification",
        }) => Some(ReasonCode::DeniedByPolicy),
        Err(ActorError::Capacity) => Some(ReasonCode::BudgetExhausted),
        _ => return Err(TowerEncodingError::InvalidKnowledge),
    };
    let status = if reason.is_some() {
        ResponseStatus::Error
    } else {
        ResponseStatus::Ok
    };
    let missing = if reason.is_some() {
        vec![envelope.address.clone()]
    } else {
        Vec::new()
    };
    if envelope.schema_version != RESPONSE_SCHEMA
        || envelope.status != status
        || envelope.reason_code != reason
        || !envelope.retry_safe
        || envelope.missing != missing
        || envelope.would_change_this != missing
        || !unobserved(&envelope.generation)
        || !unobserved(&envelope.control_seq)
        || !unobserved(&envelope.source_frontiers)
        || !unobserved(&envelope.budgets_remaining)
        || !unobserved(&envelope.realized_cost)
        || !unobserved(&envelope.affordances)
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    Ok(())
}

pub(super) fn encode(
    linked: &LinkedMediationVerification,
    address: &Address,
    operation_id: &str,
    idempotency_key: Option<&str>,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    let registration = linked.registration();
    if address != linked.query_address()
        || operation_id != linked.query_operation_id()
        || idempotency_key != linked.query_idempotency_key()
        || address.without_generation() != registration.without_generation()
        || registration.kind != Noun::Run
        || registration.generation.is_none_or(|value| value == 0)
        || address
            .generation
            .is_some_and(|value| Some(value) != registration.generation)
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let (field, value) = match linked.native() {
        Ok(Knowledge::Known { value, basis }) => {
            ("knowledge", known(linked, value, *basis, encoder)?)
        }
        Ok(Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        }) => (
            "knowledge",
            object_json(&[
                ("state", quote("unknown")),
                ("reason", quote("controller_unavailable")),
            ]),
        ),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_mediation_verification",
        }) => (
            "knowledge",
            object_json(&[
                ("state", quote("withheld")),
                (
                    "authority_required",
                    quote("supervisor_mediation_verification"),
                ),
            ]),
        ),
        Err(ActorError::Capacity) => ("error", object_json(&[("code", quote("capacity"))])),
        Err(ActorError::Unavailable) => ("error", object_json(&[("code", quote("unavailable"))])),
        Ok(_) | Err(_) => return Err(TowerEncodingError::InvalidKnowledge),
    };
    encoder.bounded(object_json(&[
        ("schema", quote("fa.mediation-verification/1")),
        ("operation", quote("verify")),
        ("registration", quote(&registration.canonical_string())),
        ("query_address", quote(&address.canonical_string())),
        ("disclosure", quote("declared_graph_cut")),
        ("claim_scope", quote("declared_graph_only")),
        ("effect_authority", "false".to_owned()),
        ("enforcer_certification", "false".to_owned()),
        ("expected", pin_json(linked.query().expected())),
        ("enforcers", ids(linked.query().gates())),
        (field, value),
    ]))
}

fn known(
    linked: &LinkedMediationVerification,
    snapshot: &FileMediationVerificationSnapshot,
    basis: FileMediationVerificationBasis,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    let scope = basis.scope;
    if snapshot.basis() != basis
        || snapshot.request() != linked.query()
        || scope.purpose != Purpose::Effect
        || [
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
        ]
        .contains(&0)
        || linked.registration().tenant != scope.tenant.to_string()
        || linked.registration().id != scope.run.to_string()
        || snapshot.checker_edge_budget() == 0
        || snapshot.checker_edge_budget() > MAX_MEDIATION_VERIFICATION_EDGE_VISITS
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let graph = match snapshot.graph() {
        Some(graph) => {
            let spec = graph.spec();
            if spec.scope != scope
                || basis.graph_generation != Some(spec.generation)
                || basis.inventory_generation != Some(spec.inventory_generation)
                || snapshot.available().is_none()
            {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            let complete = match spec.completeness {
                Completeness::Unknown => None,
                Completeness::DeclaredComplete {
                    inventory_generation,
                } => Some(inventory_generation),
            };
            object_json(&[
                ("graph_generation", number(spec.generation)),
                ("inventory_generation", number(spec.inventory_generation)),
                ("declared_target", target(spec.target)),
                ("node_count", number(spec.nodes.len())),
                ("edge_count", number(spec.edges.len())),
                ("registered_enforcer_count", number(spec.enforcers.len())),
                (
                    "declared_complete_inventory_generation",
                    optional_number(complete),
                ),
            ])
        }
        None => {
            if basis.graph_generation.is_some()
                || basis.inventory_generation.is_some()
                || snapshot.available().is_some()
            {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            "null".to_owned()
        }
    };
    let outcome = outcome_json(snapshot)?;
    encoder.bounded(object_json(&[
        ("state", quote("known")),
        ("basis", basis_json(basis)),
        (
            "value",
            object_json(&[
                ("graph", graph),
                (
                    "available",
                    snapshot
                        .available()
                        .map_or_else(|| "null".to_owned(), |value| value.to_string()),
                ),
                (
                    "checker_edge_budget",
                    number(snapshot.checker_edge_budget()),
                ),
                ("outcome", outcome),
            ]),
        ),
    ]))
}

fn outcome_json(
    snapshot: &FileMediationVerificationSnapshot,
) -> Result<String, TowerEncodingError> {
    let basis = snapshot.basis();
    let expected = snapshot.request().expected();
    let pinned = basis.graph_generation == Some(expected.graph_generation)
        && basis.inventory_generation == Some(expected.inventory_generation)
        && basis.authority_epoch == expected.authority_epoch;
    let available = snapshot.graph().is_some() && snapshot.available() == Some(true);
    match snapshot.outcome() {
        Outcome::Unknown {
            reason: VerificationUnknown::SourceNotInstalled,
        } => {
            if snapshot.graph().is_some() || snapshot.available().is_some() {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
        }
        Outcome::Unknown {
            reason: VerificationUnknown::SourceWithdrawn,
        } => {
            if snapshot.graph().is_none() || snapshot.available() != Some(false) {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
        }
        Outcome::Stale => {
            if !available || pinned {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
        }
        _ => {
            if !available || !pinned {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
        }
    }
    if matches!(
        snapshot.outcome(),
        Outcome::Verified(_) | Outcome::Bypass(_) | Outcome::Unreachable { .. }
    ) {
        let graph = snapshot
            .graph()
            .ok_or(TowerEncodingError::InvalidKnowledge)?;
        if graph.spec().completeness
            != (Completeness::DeclaredComplete {
                inventory_generation: graph.spec().inventory_generation,
            })
        {
            return Err(TowerEncodingError::InvalidKnowledge);
        }
    }
    Ok(match snapshot.outcome() {
        Outcome::Verified(cut) => {
            if Some(cut.graph()) != snapshot.graph()
                || cut.gates() != snapshot.request().gates()
                || !canonical_ids(cut.gates(), MAX_CUT_NODES)
                || !canonical_ids(cut.reachable(), MAX_NODES)
                || cut.reachable().iter().any(|id| cut.gates().contains(id))
                || cut.edge_visits() == 0
                || cut.edge_visits() > snapshot.checker_edge_budget()
            {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            object_json(&[
                ("kind", quote("verified")),
                ("enforcers", ids(cut.gates())),
                ("reachable", ids(cut.reachable())),
                ("edge_visits", number(cut.edge_visits())),
            ])
        }
        Outcome::Bypass(path) => {
            if path.nodes.len() < 2
                || path.nodes.len() > MAX_NODES
                || path.edges.len() + 1 != path.nodes.len()
                || path.nodes.contains(&0)
                || path.edges.contains(&0)
                || path.nodes.iter().collect::<BTreeSet<_>>().len() != path.nodes.len()
                || path.edges.iter().collect::<BTreeSet<_>>().len() != path.edges.len()
                || path
                    .nodes
                    .iter()
                    .any(|id| snapshot.request().gates().contains(id))
            {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            object_json(&[
                ("kind", quote("bypass")),
                ("nodes", ids(&path.nodes)),
                ("edges", ids(&path.edges)),
            ])
        }
        Outcome::Unreachable { sinks } => {
            if !canonical_ids(sinks, MAX_NODES) {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            object_json(&[("kind", quote("unreachable")), ("sinks", ids(sinks))])
        }
        Outcome::Unknown { reason } => object_json(&[
            ("kind", quote("unknown")),
            (
                "reason",
                quote(match reason {
                    VerificationUnknown::SourceNotInstalled => "source_not_installed",
                    VerificationUnknown::SourceWithdrawn => "source_withdrawn",
                    VerificationUnknown::IncompleteInventory => "incomplete_inventory",
                    VerificationUnknown::StaleInventory => "stale_inventory",
                    VerificationUnknown::UnqualifiedInventory => "unqualified_inventory",
                }),
            ),
        ]),
        Outcome::Stale => object_json(&[("kind", quote("stale"))]),
        Outcome::Rejected { reason } => object_json(&[
            ("kind", quote("rejected")),
            (
                "reason",
                quote(match reason {
                    Rejection::UnregisteredGates => "unregistered_enforcers",
                    Rejection::CheckerBudgetExhausted => "checker_budget_exhausted",
                }),
            ),
        ]),
    })
}

fn canonical_ids(values: &[u64], maximum: usize) -> bool {
    !values.is_empty()
        && values.len() <= maximum
        && !values.contains(&0)
        && values.windows(2).all(|pair| pair[0] < pair[1])
}

fn target(value: ResolvedTarget) -> String {
    object_json(&[
        ("adapter", number(value.adapter)),
        ("object", number(value.object)),
        ("contract_version", number(value.contract_version)),
        ("expected_version", number(value.expected_version)),
        ("generation", number(value.generation)),
    ])
}

fn pin_json(value: FileMediationVerificationPin) -> String {
    object_json(&[
        ("graph_generation", number(value.graph_generation)),
        ("inventory_generation", number(value.inventory_generation)),
        ("authority_epoch", number(value.authority_epoch)),
    ])
}

fn basis_json(basis: FileMediationVerificationBasis) -> String {
    let scope = basis.scope;
    object_json(&[
        (
            "scope",
            object_json(&[
                ("tenant", number(scope.tenant)),
                ("principal", number(scope.principal)),
                ("run", number(scope.run)),
                ("branch", number(scope.branch)),
                ("authority", number(scope.authority)),
                ("purpose", quote("effect")),
            ]),
        ),
        ("origin", quote("acknowledged_owner")),
        ("journal_revision", number(basis.journal_revision)),
        ("control_sequence", number(basis.control_sequence)),
        ("authority_epoch", number(basis.authority_epoch)),
        (
            "recorded_at",
            optional_number(basis.recorded_at.map(|value| value.0)),
        ),
        ("graph_generation", optional_number(basis.graph_generation)),
        (
            "inventory_generation",
            optional_number(basis.inventory_generation),
        ),
    ])
}

fn ids(values: &[u64]) -> String {
    format!(
        "[{}]",
        values.iter().map(number).collect::<Vec<_>>().join(",")
    )
}

fn optional_number(value: Option<u64>) -> String {
    value.map_or_else(|| "null".to_owned(), number)
}

fn number(value: impl ToString) -> String {
    quote(&value.to_string())
}
