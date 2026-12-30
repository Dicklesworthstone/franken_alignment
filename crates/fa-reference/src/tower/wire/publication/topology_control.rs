//! Sealed original-source plans and acknowledgments, never publication keys.
use super::{Encoder, TowerEncodingError, object_json, quote};
use crate::action::consequence::delivery::TopologyChange;
use crate::action::consequence::delivery::persistent::observed::mediation::source::{
    TOPOLOGY_REFRESH_READ_BYTES, TopologyRefresh, TopologySourceRefusal,
};
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileTopologyAction, FileTopologyBasis, FileTopologyBlockReason, FileTopologyError,
    FileTopologyFailure, FileTopologyOutcome, FileTopologyReceipt,
};
use crate::action::consequence::mediation::CutCheck;
use crate::action::consequence::oversight::actor::{Knowledge, UnknownReason};
use crate::address_resolver::{Address, Noun};
use crate::observation_algebra::{Knowledge as QueryKnowledge, UnknownReason as QueryUnknown};
use crate::tower::publication::{LinkedTopologyControl, LinkedTopologyNext, PublicationLimits};
use crate::tower::request::topology_control::{
    encode_arguments, encode_basis, validate_basis, validate_request,
};
use crate::tower::{RESPONSE_SCHEMA, ReasonCode, ResponseStatus, TowerEnvelope};

pub(super) fn validate_envelope<T>(
    native: &Result<Knowledge<T, FileTopologyBasis>, FileTopologyError>,
    envelope: &TowerEnvelope<PublicationLimits>,
    read: bool,
) -> Result<(), TowerEncodingError> {
    fn unobserved<T>(v: &QueryKnowledge<T>) -> bool {
        matches!(
            v,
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
        | Err(FileTopologyError::Unavailable) => Some(ReasonCode::LowerLayerUnverified),
        Ok(Knowledge::Withheld {
            authority_required: "supervisor_topology",
        }) => Some(ReasonCode::DeniedByPolicy),
        Err(FileTopologyError::Capacity) => Some(ReasonCode::BudgetExhausted),
        Err(FileTopologyError::Unsupported) => Some(ReasonCode::CapabilityUnsupported),
        Err(FileTopologyError::StalePredecessor) => Some(ReasonCode::StaleGeneration),
        Err(FileTopologyError::MalformedRequest | FileTopologyError::IdempotencyConflict) => {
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
    linked: &LinkedTopologyNext,
    address: &Address,
    operation_id: &str,
    idempotency_key: Option<&str>,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    registration(linked.registration(), linked.query_address(), address)?;
    if operation_id != linked.query_operation_id()
        || idempotency_key != linked.query_idempotency_key()
        || linked.operation() == 0
        || idempotency_key.is_some_and(|key| key != linked.operation().to_string())
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let (field, result) = match linked.native() {
        Ok(Knowledge::Known { value, basis }) => {
            basis_scope(*basis, linked.registration())?;
            if value.basis() != *basis
                || value.operation() != linked.operation()
                || value.action() != linked.selection()
                || value.can_apply() != value.block_reason().is_none()
            {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            let action = linked
                .action()
                .map_err(|_| TowerEncodingError::InvalidKnowledge)?
                .map_or(Ok("null".to_owned()), |request| {
                    crate::tower::encode_request(&request)
                        .map_err(|_| TowerEncodingError::InvalidKnowledge)
                })?;
            (
                "knowledge",
                object_json(&[
                    ("state", quote("known")),
                    ("basis", encode_basis(*basis)),
                    (
                        "value",
                        object_json(&[
                            ("can_apply", value.can_apply().to_string()),
                            (
                                "block_reason",
                                value
                                    .block_reason()
                                    .map_or_else(|| "null".to_owned(), |r| quote(block(r))),
                            ),
                            ("action", action),
                            ("current_eligibility", unobserved()),
                        ]),
                    ),
                ]),
            )
        }
        Ok(value) => ("knowledge", unavailable(value)?),
        Err(error) => ("error", error_json(*error)),
    };
    let values = common(
        "fa.topology-next/1",
        "next",
        linked.registration(),
        linked.operation(),
        linked.selection(),
    );
    let mut values = values;
    values.push((field, result));
    encoder.bounded(object_json(&values))
}
pub(super) fn encode_control(
    linked: &LinkedTopologyControl,
    address: &Address,
    operation_id: &str,
    idempotency_key: Option<&str>,
    encoder: &Encoder,
) -> Result<String, TowerEncodingError> {
    registration(linked.registration(), linked.query_address(), address)?;
    let input = linked.attempted();
    validate_request(input).map_err(|_| TowerEncodingError::InvalidKnowledge)?;
    basis_scope(input.expected(), linked.registration())?;
    if address != linked.registration()
        || operation_id != linked.query_operation_id()
        || idempotency_key != Some(input.operation().to_string().as_str())
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    let (field, result) = match linked.native() {
        Ok(Knowledge::Known { value, basis }) => {
            if value.request() != input || value.after().unwrap_or(input.expected()) != *basis {
                return Err(TowerEncodingError::InvalidKnowledge);
            }
            validate_receipt(value)?;
            (
                "knowledge",
                object_json(&[
                    ("state", quote("known")),
                    ("basis", encode_basis(*basis)),
                    (
                        "value",
                        object_json(&[
                            ("phase", quote(phase(value.outcome()))),
                            (
                                "after",
                                value
                                    .after()
                                    .map_or_else(|| "null".to_owned(), encode_basis),
                            ),
                            (
                                "rebind",
                                value
                                    .rebind()
                                    .map_or_else(|| "null".to_owned(), change_json),
                            ),
                            (
                                "refresh",
                                value
                                    .refresh()
                                    .map_or_else(|| "null".to_owned(), refresh_json),
                            ),
                            (
                                "failure",
                                value
                                    .failure()
                                    .map_or_else(|| "null".to_owned(), |r| quote(failure(r))),
                            ),
                            ("current_eligibility", unobserved()),
                        ]),
                    ),
                ]),
            )
        }
        Ok(value) => ("knowledge", unavailable(value)?),
        Err(error) => ("error", error_json(*error)),
    };
    let mut values = common(
        "fa.topology-control/1",
        "propose",
        linked.registration(),
        input.operation(),
        input.action(),
    );
    values.push(("expected", encode_basis(input.expected())));
    values.push((field, result));
    encoder.bounded(object_json(&values))
}
fn common(
    schema: &str,
    operation: &str,
    registration: &Address,
    id: u64,
    action: FileTopologyAction,
) -> Vec<(&'static str, String)> {
    vec![
        ("schema", quote(schema)),
        ("operation", quote(operation)),
        ("registration", quote(&registration.canonical_string())),
        ("topology_operation", number(id)),
        ("selection", encode_arguments(id, action, None)),
        ("historical", "true".into()),
        ("clock_read", "false".into()),
        ("live_evidence_read", "false".into()),
        ("effect_authority", "false".into()),
        ("payload_disclosed", "false".into()),
        ("source_changed_by_query", "false".into()),
        ("idempotency_scope", quote("live_topology_grant")),
    ]
}
fn validate_receipt(receipt: &FileTopologyReceipt) -> Result<(), TowerEncodingError> {
    let invalid = || TowerEncodingError::InvalidKnowledge;
    let before = receipt.request().expected();
    let rebound = matches!(
        receipt.request().action(),
        FileTopologyAction::Rebind { .. }
    );
    let after = receipt.after();
    match receipt.outcome() {
        FileTopologyOutcome::Pending
            if after.is_none()
                && receipt.rebind().is_none()
                && receipt.refresh().is_none()
                && receipt.failure().is_none() => {}
        FileTopologyOutcome::Rebound
            if rebound
                && after.is_some()
                && receipt.rebind().is_some()
                && receipt.refresh().is_none()
                && receipt.failure().is_none() => {}
        FileTopologyOutcome::Completed
            if after.is_some()
                && receipt.refresh().is_some()
                && receipt.failure().is_none()
                && receipt.rebind().is_some() == rebound => {}
        FileTopologyOutcome::Failed
            if receipt.failure().is_some()
                && receipt.refresh().is_none()
                && after.is_some() == receipt.rebind().is_some()
                && (receipt.rebind().is_none() || rebound) => {}
        _ => return Err(invalid()),
    }
    if let Some(after) = after {
        validate_basis(after).map_err(|_| invalid())?;
        if after.scope != before.scope
            || after.journal_revision < before.journal_revision
            || after.control_sequence != before.control_sequence
            || after.actor_revision != before.actor_revision
            || after.authority_epoch < before.authority_epoch
            || after.recorded_at != before.recorded_at
            || after.source_checks < before.source_checks
            || after.source_read_bytes < before.source_read_bytes
        {
            return Err(invalid());
        }
        if let Some(change) = receipt.rebind() {
            let current = change.current.as_ref().ok_or_else(invalid)?;
            if change.previous.spec().generation != before.graph_generation
                || change.previous.spec().inventory_generation != before.inventory_generation
                || current.spec().generation != after.graph_generation
                || current.spec().inventory_generation != after.inventory_generation
                || after.graph_generation <= before.graph_generation
                || after.inventory_generation <= before.inventory_generation
                || change.revocation_floor <= before.authority_epoch
                || change.revocation_floor > after.authority_epoch
                || change.cancelled.len() > crate::action::MAX_ATTEMPTS
                || change.cancelled.contains(&0)
                || change.cancelled.windows(2).any(|p| p[0] >= p[1])
                || (change.cancelled.is_empty() && change.refunded_units != 0)
            {
                return Err(invalid());
            }
        } else if after.graph_generation != before.graph_generation
            || after.inventory_generation != before.inventory_generation
        {
            return Err(invalid());
        }
        let rebound = u64::from(receipt.rebind().is_some());
        let withdrawal = u64::from(receipt.refresh().is_some_and(|r| r.withdrawal.is_some()));
        let checked = u64::from(receipt.refresh().is_some_and(|r| r.checked.is_some()));
        if before
            .journal_revision
            .checked_add(rebound + withdrawal + checked)
            != Some(after.journal_revision)
            || before.authority_epoch.checked_add(rebound + withdrawal)
                != Some(after.authority_epoch)
        {
            return Err(invalid());
        }
        if let Some(change) = receipt.rebind()
            && before.authority_epoch.checked_add(1) != Some(change.revocation_floor)
        {
            return Err(invalid());
        }
        if let Some(change) = receipt.refresh().and_then(|r| r.withdrawal.as_ref()) {
            if change.current.is_some()
                || change.previous.spec().generation != after.graph_generation
                || change.previous.spec().inventory_generation != after.inventory_generation
                || change.revocation_floor != after.authority_epoch
                || change.cancelled.contains(&0)
                || change.cancelled.len() > crate::action::MAX_ATTEMPTS
                || change.cancelled.windows(2).any(|p| p[0] >= p[1])
                || (change.cancelled.is_empty() && change.refunded_units != 0)
            {
                return Err(invalid());
            }
        }
        let extra = after.source_checks - before.source_checks;
        if extra > 1
            || before
                .source_read_bytes
                .checked_add(
                    extra
                        .checked_mul(TOPOLOGY_REFRESH_READ_BYTES)
                        .ok_or_else(invalid)?,
                )
                .ok_or_else(invalid)?
                != after.source_read_bytes
        {
            return Err(invalid());
        }
        if let Some(report) = receipt.refresh() {
            if report.journal_revision != after.journal_revision
                || report.work.checks != after.source_checks
                || report.work.reserved_read_bytes != after.source_read_bytes
                || (report.checked.is_some()
                    && (extra != 1 || after.journal_revision <= before.journal_revision))
                || (report.refusal.is_none()
                    && !matches!(report.checked, Some(Ok(CutCheck::Verified(_)))))
            {
                return Err(invalid());
            }
        } else if extra != 0 {
            return Err(invalid());
        }
    }
    Ok(())
}
fn change_json(change: &TopologyChange) -> String {
    object_json(&[
        (
            "previous_graph_generation",
            number(change.previous.spec().generation),
        ),
        (
            "previous_inventory_generation",
            number(change.previous.spec().inventory_generation),
        ),
        (
            "graph_generation",
            change
                .current
                .as_ref()
                .map_or_else(|| "null".into(), |g| number(g.spec().generation)),
        ),
        (
            "inventory_generation",
            change
                .current
                .as_ref()
                .map_or_else(|| "null".into(), |g| number(g.spec().inventory_generation)),
        ),
        ("revocation_floor", number(change.revocation_floor)),
        (
            "cancelled",
            format!(
                "[{}]",
                change
                    .cancelled
                    .iter()
                    .map(|v| number(*v))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        ),
        ("refunded_units", number(change.refunded_units)),
    ])
}
fn refresh_json(report: &TopologyRefresh) -> String {
    let check = match &report.checked {
        None => "not_checked",
        Some(Err(_)) => "checker_error",
        Some(Ok(CutCheck::Verified(_))) => "verified",
        Some(Ok(CutCheck::Bypass(_))) => "bypass",
        Some(Ok(CutCheck::Unreachable { .. })) => "unreachable",
    };
    object_json(&[
        ("journal_revision", number(report.journal_revision)),
        ("source_checks", number(report.work.checks)),
        ("source_read_bytes", number(report.work.reserved_read_bytes)),
        ("check", quote(check)),
        (
            "refusal",
            report
                .refusal
                .as_ref()
                .map_or_else(|| "null".into(), |r| quote(refusal(r))),
        ),
        (
            "withdrawal",
            report
                .withdrawal
                .as_ref()
                .map_or_else(|| "null".into(), change_json),
        ),
    ])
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
        || registration.generation.is_none_or(|g| g == 0)
        || outer
            .generation
            .is_some_and(|g| Some(g) != registration.generation)
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    Ok(())
}
fn basis_scope(basis: FileTopologyBasis, registration: &Address) -> Result<(), TowerEncodingError> {
    validate_basis(basis).map_err(|_| TowerEncodingError::InvalidKnowledge)?;
    if registration.tenant != basis.scope.tenant.to_string()
        || registration.id != basis.scope.run.to_string()
    {
        return Err(TowerEncodingError::InvalidKnowledge);
    }
    Ok(())
}
fn unavailable<T>(value: &Knowledge<T, FileTopologyBasis>) -> Result<String, TowerEncodingError> {
    match value {
        Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        } => Ok(object_json(&[
            ("state", quote("unknown")),
            ("reason", quote("controller_unavailable")),
        ])),
        Knowledge::Withheld {
            authority_required: "supervisor_topology",
        } => Ok(object_json(&[
            ("state", quote("withheld")),
            ("authority_required", quote("supervisor_topology")),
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
fn number(value: u64) -> String {
    quote(&value.to_string())
}
fn error_json(error: FileTopologyError) -> String {
    quote(match error {
        FileTopologyError::MalformedRequest => "malformed_request",
        FileTopologyError::IdempotencyConflict => "idempotency_conflict",
        FileTopologyError::StalePredecessor => "stale_predecessor",
        FileTopologyError::Capacity => "capacity",
        FileTopologyError::Unsupported => "unsupported",
        FileTopologyError::Unavailable => "unavailable",
    })
}
fn phase(value: FileTopologyOutcome) -> &'static str {
    match value {
        FileTopologyOutcome::Pending => "pending",
        FileTopologyOutcome::Rebound => "rebound",
        FileTopologyOutcome::Completed => "completed",
        FileTopologyOutcome::Failed => "failed",
    }
}
fn failure(value: FileTopologyFailure) -> &'static str {
    match value {
        FileTopologyFailure::Interrupted => "interrupted",
        FileTopologyFailure::OpportunityClosed => "opportunity_closed",
        FileTopologyFailure::Stopped => "stopped",
        FileTopologyFailure::Suspended => "suspended",
        FileTopologyFailure::StalePredecessor => "stale_predecessor",
        FileTopologyFailure::SourceChanged => "source_changed",
        FileTopologyFailure::SourceBudgetExhausted => "source_budget_exhausted",
        FileTopologyFailure::NativeRefusal => "native_refusal",
    }
}
fn block(value: FileTopologyBlockReason) -> &'static str {
    match value {
        FileTopologyBlockReason::OutsideOpportunity => "outside_opportunity",
        FileTopologyBlockReason::Stopped => "stopped",
        FileTopologyBlockReason::Suspended => "suspended",
        FileTopologyBlockReason::PendingOperation => "pending_operation",
        FileTopologyBlockReason::OperationAlreadyUsed => "operation_already_used",
        FileTopologyBlockReason::OperationLimit => "operation_limit",
        FileTopologyBlockReason::SourceBudgetExhausted => "source_budget_exhausted",
        FileTopologyBlockReason::UnknownSelection => "unknown_selection",
        FileTopologyBlockReason::StaleSelection => "stale_selection",
    }
}
fn refusal(value: &TopologySourceRefusal) -> &'static str {
    match value {
        TopologySourceRefusal::Interrupted => "interrupted",
        TopologySourceRefusal::BudgetExhausted => "budget_exhausted",
        TopologySourceRefusal::OperationExhausted => "operation_exhausted",
        TopologySourceRefusal::CheckNotAcknowledged => "check_not_acknowledged",
        TopologySourceRefusal::Input(_) => "input_invalid",
        TopologySourceRefusal::ChangedInput => "changed_input",
        TopologySourceRefusal::Silent => "silent",
        TopologySourceRefusal::CoverageUnavailable => "coverage_unavailable",
        TopologySourceRefusal::NotCertified => "not_certified",
    }
}
