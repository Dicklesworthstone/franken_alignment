//! Exact reset-plan and queued-operation projections. An accepted operation
//! remains distinct from a durably completed reset, refusal or suspension.

use super::{Encoder, TowerEncodingError, object_json, quote};
use crate::action::MAX_ATTEMPTS;
use crate::action::consequence::Consequence;
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileStreamResetBasis, FileStreamResetBlockReason, FileStreamResetBudget, FileStreamResetError,
    FileStreamResetOutcome, FileStreamResetPlan, FileStreamResetReceipt,
    MAX_STREAM_RESET_REPLAY_EVENTS,
};
use crate::action::consequence::gate::containment::ResetReceipt;
use crate::action::consequence::oversight::actor::{Knowledge, UnknownReason};
use crate::address_resolver::{Address, Noun};
use crate::observation_algebra::{Knowledge as QueryKnowledge, UnknownReason as QueryUnknown};
use crate::tower::publication::PublicationLimits;
use crate::tower::publication::{LinkedStreamReset, LinkedStreamResetNext};
use crate::tower::request::{
    narrowing::{encode_targets, ordered_targets},
    stream_reset::{
        encode_basis, encode_selection, validate_basis, validate_reset, validate_selection,
    },
};
use crate::tower::{RESPONSE_SCHEMA, ReasonCode, ResponseStatus, TowerEnvelope};

pub(super) fn validate_envelope<T>(
    native: &Result<Knowledge<T, FileStreamResetBasis>, FileStreamResetError>,
    envelope: &TowerEnvelope<PublicationLimits>,
    read: bool,
) -> Result<(), TowerEncodingError> {
    fn unobserved<T>(value: &QueryKnowledge<T>) -> bool {
        matches!(
            value,
            QueryKnowledge::Unknown {
                reason: QueryUnknown::Unavailable
            }
        )
    }
    let reason = match native {
        Ok(Knowledge::Known { .. }) => None,
        Ok(Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        })
        | Err(FileStreamResetError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_stream_reset",
        }) => Some(ReasonCode::DeniedByPolicy),
        Err(FileStreamResetError::Capacity) => Some(ReasonCode::BudgetExhausted),
        Err(FileStreamResetError::Unsupported) => Some(ReasonCode::CapabilityUnsupported),
        Err(FileStreamResetError::StalePredecessor) => Some(ReasonCode::StaleGeneration),
        Err(FileStreamResetError::MalformedRequest | FileStreamResetError::IdempotencyConflict) => {
            Some(ReasonCode::IntegrityFailure)
        }
        _ => return Err(TowerEncodingError::InvalidKnowledge),
    };
    let missing = if reason.is_some() {
        vec![envelope.address.clone()]
    } else {
        Vec::new()
    };
    if envelope.schema_version != RESPONSE_SCHEMA
        || envelope.status
            != if reason.is_some() {
                ResponseStatus::Error
            } else {
                ResponseStatus::Ok
            }
        || envelope.reason_code != reason
        || envelope.retry_safe != read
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

pub(super) fn encode_next(
    linked: &LinkedStreamResetNext,
    address: &Address,
    operation_id: &str,
    idempotency_key: Option<&str>,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    registration(linked.registration(), linked.query_address(), address)?;
    validate_selection(linked.selection()).map_err(|_| TowerEncodingError::InvalidKnowledge)?;
    if linked.operation() == 0
        || operation_id != linked.query_operation_id()
        || idempotency_key != linked.query_idempotency_key()
        || idempotency_key.is_some_and(|key| key != linked.operation().to_string())
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let (field, result) = match linked.native() {
        Ok(Knowledge::Known { value, basis }) => {
            ("knowledge", known_plan(linked, value, *basis, encoder)?)
        }
        Ok(value) => ("knowledge", unavailable(value)?),
        Err(error) => ("error", error_json(*error)),
    };
    encoder.bounded(object_json(&[
        ("schema", quote("fa.stream-reset-next/1")),
        ("operation", quote("next")),
        (
            "registration",
            quote(&linked.registration().canonical_string()),
        ),
        ("reset_operation", number(linked.operation())),
        ("selection", encode_selection(linked.selection())),
        ("historical", "true".to_owned()),
        ("clock_read", "false".to_owned()),
        ("live_evidence_read", "false".to_owned()),
        ("effect_authority", "false".to_owned()),
        ("payload_disclosed", "false".to_owned()),
        ("generation_paused_by_query", "false".to_owned()),
        ("idempotency_scope", quote("live_stream_reset_grant")),
        (field, result),
    ]))
}

fn known_plan(
    linked: &LinkedStreamResetNext,
    plan: &FileStreamResetPlan,
    basis: FileStreamResetBasis,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    basis_scope(basis, linked.registration())?;
    if plan.basis() != basis
        || plan.operation() != linked.operation()
        || plan.selection() != linked.selection()
        || plan.can_reset() != plan.block_reason().is_none()
        || plan.can_reset() != plan.request().is_some()
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let action = match linked
        .action()
        .map_err(|_| TowerEncodingError::InvalidKnowledge)?
    {
        Some(action) => crate::tower::encode_request(&action)
            .map_err(|_| TowerEncodingError::InvalidKnowledge)?,
        None => "null".to_owned(),
    };
    let value = object_json(&[
        ("can_reset", plan.can_reset().to_string()),
        (
            "block_reason",
            plan.block_reason()
                .map_or_else(|| "null".to_owned(), |reason| quote(block_reason(reason))),
        ),
        ("action", action),
        ("current_eligibility", unobserved()),
        ("incident_provenance", quote("supervisor_declaration")),
    ]);
    encoder.bounded(object_json(&[
        ("state", quote("known")),
        ("basis", encode_basis(basis)),
        ("value", value),
    ]))
}

pub(super) fn encode_reset(
    linked: &LinkedStreamReset,
    address: &Address,
    operation_id: &str,
    idempotency_key: Option<&str>,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    registration(linked.registration(), linked.query_address(), address)?;
    let attempted = linked.attempted();
    validate_reset(attempted).map_err(|_| TowerEncodingError::InvalidKnowledge)?;
    basis_scope(attempted.expected(), linked.registration())?;
    if address != linked.registration()
        || operation_id != linked.query_operation_id()
        || idempotency_key != Some(attempted.operation().to_string().as_str())
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let (field, result) = match linked.native() {
        Ok(Knowledge::Known { value, basis }) => {
            ("knowledge", known_reset(linked, value, *basis, encoder)?)
        }
        Ok(value) => ("knowledge", unavailable(value)?),
        Err(error) => ("error", error_json(*error)),
    };
    encoder.bounded(object_json(&[
        ("schema", quote("fa.stream-reset/1")),
        ("operation", quote("reset")),
        (
            "registration",
            quote(&linked.registration().canonical_string()),
        ),
        ("reset_operation", number(attempted.operation())),
        ("expected", encode_basis(attempted.expected())),
        ("selection", encode_selection(attempted.selection())),
        ("historical", "true".to_owned()),
        ("clock_read", "false".to_owned()),
        ("live_evidence_read", "false".to_owned()),
        ("effect_authority", "false".to_owned()),
        ("payload_disclosed", "false".to_owned()),
        ("publication_attempted", "false".to_owned()),
        ("work_dispatch", quote("supervisor_cooperative")),
        ("idempotency_scope", quote("live_stream_reset_grant")),
        (field, result),
    ]))
}

fn known_reset(
    linked: &LinkedStreamReset,
    receipt: &FileStreamResetReceipt,
    basis: FileStreamResetBasis,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    basis_scope(basis, linked.registration())?;
    if receipt.request() != linked.attempted()
        || receipt.after().unwrap_or(linked.attempted().expected()) != basis
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let completed = receipt.outcome() == FileStreamResetOutcome::Completed;
    if completed != receipt.completion().is_some()
        || completed != receipt.after().is_some()
        || (receipt.outcome() == FileStreamResetOutcome::Failed) != receipt.failure().is_some()
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    if matches!(
        linked.attempted().selection().budget(),
        FileStreamResetBudget::Native(_)
    ) {
        let before = linked.attempted().expected();
        let replayed = u64::try_from(receipt.replayed_events())
            .map_err(|_| TowerEncodingError::InvalidKnowledge)?;
        if matches!(
            receipt.outcome(),
            FileStreamResetOutcome::PreparingIntent
                | FileStreamResetOutcome::IntentReady
                | FileStreamResetOutcome::Begun
        ) || receipt.replayed_events() > MAX_STREAM_RESET_REPLAY_EVENTS
            || replayed > before.journal_revision
            || (matches!(
                receipt.outcome(),
                FileStreamResetOutcome::CompletionReady | FileStreamResetOutcome::Completed
            ) && replayed != before.journal_revision)
            || receipt.after().is_some_and(|after| {
                before.journal_revision.checked_add(1) != Some(after.journal_revision)
            })
        {
            return Err(TowerEncodingError::InvalidKnowledge);
        }
    }
    if let Some(after) = receipt.after() {
        basis_scope(after, linked.registration())?;
        let before = linked.attempted().expected();
        if after.scope != before.scope
            || after.journal_revision < before.journal_revision
            || after.control_sequence < before.control_sequence
            || after.authority_epoch < before.authority_epoch
            || after.actor_revision < before.actor_revision
        {
            return Err(TowerEncodingError::InvalidKnowledge);
        }
    }
    let completion = match receipt.completion() {
        Some(Ok(completion)) => {
            if completion.actor_revision() != basis.actor_revision {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            object_json(&[
                ("state", quote("acknowledged")),
                (
                    "control",
                    control_json(linked, completion.control(), basis)?,
                ),
            ])
        }
        Some(Err(error)) => object_json(&[
            ("state", quote("native_refusal")),
            ("code", quote(native_error(*error))),
        ]),
        None => "null".to_owned(),
    };
    let value = object_json(&[
        ("phase", quote(phase(receipt.outcome()))),
        (
            "replayed_events",
            quote(&receipt.replayed_events().to_string()),
        ),
        (
            "after",
            receipt
                .after()
                .map_or_else(|| "null".to_owned(), encode_basis),
        ),
        ("completion", completion),
        (
            "failure",
            receipt
                .failure()
                .map_or_else(|| "null".to_owned(), error_json),
        ),
        ("current_eligibility", unobserved()),
    ]);
    encoder.bounded(object_json(&[
        ("state", quote("known")),
        ("basis", encode_basis(basis)),
        ("value", value),
    ]))
}

fn control_json(
    linked: &LinkedStreamReset,
    control: &ResetReceipt,
    after: FileStreamResetBasis,
) -> Result<String, TowerEncodingError> {
    let requested = linked.attempted();
    let selection = requested.selection();
    let targets = control.ceiling.targets();
    if control.scope != after.scope || control.checkpoint != selection.checkpoint()
        || control.binding != selection.binding()
        || control.sequence != after.control_sequence
        // Successful numerical synchronization advances once after the native
        // containment receipt. The final owner basis includes that transition.
        || control.actor_revision.checked_add(u64::from(control.restored)) != Some(after.actor_revision)
        || control.revocation_floor != after.authority_epoch
        || control.checkpoint_control_sequence >= selection.first_incident_sequence()
        || selection.first_incident_sequence() > requested.expected().control_sequence
        || control.incident_count == 0
        || control.cancelled.len() > MAX_ATTEMPTS
        || !ordered_ids(&control.cancelled)
        || (control.cancelled.is_empty() && control.refunded_units != 0)
        || !ordered_targets(&targets)
        || targets.iter().any(|target| !selection.retained_targets().contains(target))
        || control.restored != (control.consequence == Consequence::ResetToCheckpoint)
        || !matches!(control.consequence, Consequence::ResetToCheckpoint | Consequence::SuspendRun)
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    Ok(object_json(&[
        ("checkpoint", number(control.checkpoint)),
        (
            "checkpoint_actor_revision",
            number(control.checkpoint_actor_revision),
        ),
        (
            "checkpoint_control_sequence",
            number(control.checkpoint_control_sequence),
        ),
        ("control_sequence", number(control.sequence)),
        ("actor_revision", number(control.actor_revision)),
        ("incident_count", number(control.incident_count)),
        (
            "consequence",
            quote(if control.restored {
                "reset_to_checkpoint"
            } else {
                "suspend_run"
            }),
        ),
        ("restored", control.restored.to_string()),
        (
            "cancelled",
            format!(
                "[{}]",
                control
                    .cancelled
                    .iter()
                    .map(|id| number(*id))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        ),
        ("refunded_units", number(control.refunded_units)),
        ("revocation_floor", number(control.revocation_floor)),
        ("effective_targets", encode_targets(&targets)),
    ]))
}

fn registration(
    registration: &Address,
    query: &Address,
    outer: &Address,
) -> Result<(), TowerEncodingError> {
    if query != outer
        || outer.kind != Noun::Run
        || registration.kind != Noun::Run
        || outer.without_generation() != registration.without_generation()
        || registration
            .generation
            .is_none_or(|generation| generation == 0)
        || outer
            .generation
            .is_some_and(|generation| Some(generation) != registration.generation)
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    Ok(())
}

fn basis_scope(
    basis: FileStreamResetBasis,
    registration: &Address,
) -> Result<(), TowerEncodingError> {
    if validate_basis(basis).is_err()
        || registration.tenant != basis.scope.tenant.to_string()
        || registration.id != basis.scope.run.to_string()
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    Ok(())
}

fn unavailable<T>(
    value: &Knowledge<T, FileStreamResetBasis>,
) -> Result<String, TowerEncodingError> {
    match value {
        Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        } => Ok(unknown()),
        Knowledge::Withheld {
            authority_required: "supervisor_stream_reset",
        } => Ok(object_json(&[
            ("state", quote("withheld")),
            ("authority_required", quote("supervisor_stream_reset")),
        ])),
        _ => Err(TowerEncodingError::InvalidKnowledge),
    }
}

fn unobserved() -> String {
    object_json(&[
        ("state", quote("unknown")),
        ("reason", quote("not_observed")),
    ])
}

fn unknown() -> String {
    object_json(&[
        ("state", quote("unknown")),
        ("reason", quote("controller_unavailable")),
    ])
}

fn ordered_ids(ids: &[u64]) -> bool {
    ids.first().is_none_or(|id| *id != 0) && ids.windows(2).all(|pair| pair[0] < pair[1])
}

fn phase(value: FileStreamResetOutcome) -> &'static str {
    match value {
        FileStreamResetOutcome::Pending => "pending",
        FileStreamResetOutcome::PreparingIntent => "preparing_intent",
        FileStreamResetOutcome::IntentReady => "intent_ready",
        FileStreamResetOutcome::Begun => "begun",
        FileStreamResetOutcome::PreparingCompletion => "preparing_completion",
        FileStreamResetOutcome::CompletionReady => "completion_ready",
        FileStreamResetOutcome::Completed => "completed",
        FileStreamResetOutcome::Failed => "failed",
    }
}

fn block_reason(value: FileStreamResetBlockReason) -> &'static str {
    match value {
        FileStreamResetBlockReason::OutsideOpportunity => "outside_opportunity",
        FileStreamResetBlockReason::Stopped => "stopped",
        FileStreamResetBlockReason::Suspended => "suspended",
        FileStreamResetBlockReason::UnsupportedHistory => "unsupported_history",
        FileStreamResetBlockReason::MissingCheckpoint => "missing_checkpoint",
        FileStreamResetBlockReason::StaleCheckpoint => "stale_checkpoint",
        FileStreamResetBlockReason::InvalidIncidentFrontier => "invalid_incident_frontier",
        FileStreamResetBlockReason::PendingOperation => "pending_operation",
        FileStreamResetBlockReason::ReplayLimit => "replay_limit",
        FileStreamResetBlockReason::NumericalReplayLimit => "numerical_replay_limit",
        FileStreamResetBlockReason::ResetBudgetLimit => "reset_budget_limit",
        FileStreamResetBlockReason::OperationLimit => "operation_limit",
        FileStreamResetBlockReason::OperationAlreadyUsed => "operation_already_used",
    }
}

fn error_json(error: FileStreamResetError) -> String {
    let code = match error {
        FileStreamResetError::MalformedRequest => "malformed_request",
        FileStreamResetError::IdempotencyConflict => "idempotency_conflict",
        FileStreamResetError::StalePredecessor => "stale_predecessor",
        FileStreamResetError::Capacity => "capacity",
        FileStreamResetError::Unsupported => "unsupported",
        FileStreamResetError::Unavailable => "unavailable",
    };
    object_json(&[("code", quote(code))])
}

fn native_error(error: crate::Error) -> &'static str {
    match error {
        crate::Error::InvalidInput => "invalid_input",
        crate::Error::Incomplete => "incomplete",
        crate::Error::Limit => "limit",
        crate::Error::Overflow => "overflow",
        crate::Error::Duplicate => "duplicate",
        crate::Error::Missing => "missing",
        crate::Error::WrongState => "wrong_state",
        crate::Error::Stale => "stale",
        crate::Error::Binding => "binding",
        crate::Error::OldFormat => "old_format",
        crate::Error::OtherDecision => "other_decision",
    }
}

fn number(value: u64) -> String {
    quote(&value.to_string())
}
