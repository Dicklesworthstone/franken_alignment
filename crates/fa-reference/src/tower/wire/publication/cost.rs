//! Exact original-owner logical counters, preserving their native time scope.
//! A counter is not a physical resource bill, execution eligibility or a permit.

use super::{Encoder, TowerEncodingError, object_json, quote};
use crate::action::Purpose;
use crate::action::consequence::activation::monitor::decoder::MonitoringWork;
use crate::action::consequence::activation::tensor::kv::decoder::DecoderWork;
use crate::action::consequence::activation::tensor::kv::decoder::sampling::monitored::{
    GenerationTelemetryWork, GenerationWork,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileCostBasis, FileCostSnapshot, FileNumericalCost,
};
use crate::action::consequence::oversight::actor::{ActorError, Knowledge, UnknownReason};
use crate::address_resolver::{Address, Noun};
use crate::observation_algebra::{Knowledge as QueryKnowledge, UnknownReason as QueryUnknown};
use crate::tower::publication::{LinkedCost, PublicationLimits};
use crate::tower::{RESPONSE_SCHEMA, ReasonCode, ResponseStatus, TowerEnvelope};

pub(super) fn validate_envelope(
    linked: &LinkedCost,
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
        Ok(Knowledge::Known { .. }) => None,
        Ok(Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        })
        | Err(ActorError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_cost",
        }) => Some(ReasonCode::DeniedByPolicy),
        Err(ActorError::Capacity) => Some(ReasonCode::BudgetExhausted),
        _ => return Err(TowerEncodingError::InvalidKnowledge),
    };
    let status = if reason.is_some() {
        ResponseStatus::Error
    } else {
        ResponseStatus::Ok
    };
    let expected_missing = if reason.is_some() {
        vec![envelope.address.clone()]
    } else {
        Vec::new()
    };
    if envelope.schema_version != RESPONSE_SCHEMA
        || envelope.status != status
        || envelope.reason_code != reason
        || !envelope.retry_safe
        || envelope.missing != expected_missing
        || envelope.would_change_this != expected_missing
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
    linked: &LinkedCost,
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
            ("knowledge", known(value, *basis, registration, encoder)?)
        }
        Ok(Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        }) => ("knowledge", unknown("controller_unavailable")),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_cost",
        }) => (
            "knowledge",
            object_json(&[
                ("state", quote("withheld")),
                ("authority_required", quote("supervisor_cost")),
            ]),
        ),
        Err(ActorError::Capacity) => ("error", object_json(&[("code", quote("capacity"))])),
        Err(ActorError::Unavailable) => ("error", object_json(&[("code", quote("unavailable"))])),
        Ok(_) | Err(_) => return Err(TowerEncodingError::InvalidKnowledge),
    };
    encoder.bounded(object_json(&[
        ("schema", quote("fa.cost/1")),
        ("operation", quote("cost")),
        ("registration", quote(&registration.canonical_string())),
        ("query_address", quote(&address.canonical_string())),
        ("disclosure", quote("recorded_logical_cost")),
        ("effect_authority", "false".to_owned()),
        (field, value),
    ]))
}

fn known(
    snapshot: &FileCostSnapshot,
    basis: FileCostBasis,
    registration: &Address,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    let scope = basis.scope;
    if snapshot.basis() != basis
        || scope.purpose != Purpose::Effect
        || [
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
        ]
        .contains(&0)
        || registration.tenant != scope.tenant.to_string()
        || registration.id != scope.run.to_string()
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let numerical = match snapshot.numerical() {
        Some(value) => observed(numerical(value), basis),
        None => unknown("numerical_source_not_installed"),
    };
    encoder.bounded(observed(
        object_json(&[
            ("numerical", numerical),
            ("physical_latency", unknown("not_observed")),
            ("currency", unknown("not_observed")),
            ("control_overhead", unknown("not_observed")),
        ]),
        basis,
    ))
}

fn numerical(value: &FileNumericalCost) -> String {
    match value {
        FileNumericalCost::Decoder(value) => object_json(&[
            ("profile", quote("decoder")),
            ("actor_revision", number(value.actor_revision())),
            ("position", number(value.position())),
            ("sampled_draws", number(value.sampled_draws())),
            ("numerical_scope", quote("cumulative_including_recovery")),
            ("numerical", decoder_work(&value.numerical())),
            ("monitoring_scope", quote("cumulative_including_recovery")),
            ("monitoring", monitoring_work(&value.monitoring())),
            ("cache_bytes", number(value.cache_bytes())),
            ("sampler_bytes", number(value.sampler_bytes())),
        ]),
        FileNumericalCost::Learned(value) => object_json(&[
            ("profile", quote("learned")),
            ("actor_revision", number(value.actor_revision())),
            ("position", number(value.position())),
            ("sampled_draws", number(value.sampled_draws())),
            ("work_scope", quote("active_timeline")),
            ("work", generation_work(&value.work())),
            ("telemetry_scope", quote("active_timeline")),
            ("telemetry", telemetry_work(&value.telemetry())),
            (
                "cumulative_scope",
                quote("including_abandoned_continuations"),
            ),
            ("cumulative_work", generation_work(&value.cumulative_work())),
            (
                "cumulative_telemetry",
                telemetry_work(&value.cumulative_telemetry()),
            ),
            ("cache_bytes", number(value.cache_bytes())),
            ("sampler_bytes", number(value.sampler_bytes())),
        ]),
    }
}

fn decoder_work(value: &DecoderWork) -> String {
    object_json(&[
        ("tokens", number(value.tokens)),
        ("matrix_products", number(value.matrix_products)),
        ("attention_products", number(value.attention_products)),
        (
            "attention_exponentials",
            number(value.attention_exponentials),
        ),
        (
            "normalization_coordinates",
            number(value.normalization_coordinates),
        ),
        ("rotary_pairs", number(value.rotary_pairs)),
        ("gate_coordinates", number(value.gate_coordinates)),
        ("cache_values_appended", number(value.cache_values_appended)),
    ])
}

fn monitoring_work(value: &MonitoringWork) -> String {
    object_json(&[
        ("frame_reviews", number(value.frame_reviews)),
        ("encoded_bytes", number(value.encoded_bytes)),
        ("probe_coordinates", number(value.probe_coordinates)),
        ("codec_coordinates", number(value.codec_coordinates)),
    ])
}

fn generation_work(value: &GenerationWork) -> String {
    object_json(&[
        ("admitted_tokens", number(value.admitted_tokens)),
        (
            "reserved_decoder_products",
            number(value.reserved_decoder_products),
        ),
        ("sampling_attempts", number(value.sampling_attempts)),
        (
            "reserved_vocabulary_scores",
            number(value.reserved_vocabulary_scores),
        ),
        ("accepted_decoder", decoder_work(&value.accepted_decoder)),
    ])
}

fn telemetry_work(value: &GenerationTelemetryWork) -> String {
    object_json(&[
        (
            "compression_source_values",
            number(value.compression_source_values),
        ),
        (
            "compression_encoded_bytes",
            number(value.compression_encoded_bytes),
        ),
        (
            "compression_work_units",
            number(value.compression_work_units),
        ),
        ("source_check_values", number(value.source_check_values)),
        (
            "source_check_encoded_bytes",
            number(value.source_check_encoded_bytes),
        ),
        (
            "source_check_reconstruction_products",
            number(value.source_check_reconstruction_products),
        ),
        ("monitor_encoded_bytes", number(value.monitor_encoded_bytes)),
        (
            "monitor_probe_coordinates",
            number(value.monitor_probe_coordinates),
        ),
        (
            "monitor_reconstruction_products",
            number(value.monitor_reconstruction_products),
        ),
        (
            "monitor_materialized_values",
            number(value.monitor_materialized_values),
        ),
        ("monitor_refinements", number(value.monitor_refinements)),
    ])
}

fn basis_json(basis: FileCostBasis) -> String {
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
            basis
                .recorded_at
                .map_or_else(|| "null".to_owned(), |tick| number(tick.0)),
        ),
    ])
}

fn observed(value: String, basis: FileCostBasis) -> String {
    object_json(&[
        ("state", quote("known")),
        ("basis", basis_json(basis)),
        ("value", value),
    ])
}

fn unknown(reason: &str) -> String {
    object_json(&[("state", quote("unknown")), ("reason", quote(reason))])
}

fn number(value: impl ToString) -> String {
    quote(&value.to_string())
}
