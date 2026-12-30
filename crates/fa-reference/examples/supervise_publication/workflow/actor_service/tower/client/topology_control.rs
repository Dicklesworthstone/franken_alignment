//! Correlate explicitly selected original-source control without opening any
//! successor file. Historical check results never become a publication key.
use super::hold_diagnosis::{decimal, decimal_text, exact};
use super::{Json, Limits, ReadArguments, Scope, TowerRequest, Verb, encode_request, strict_json};
use fa_reference::action::consequence::delivery::persistent::{
    observed::mediation::source::TOPOLOGY_REFRESH_READ_BYTES,
    requests::actor::{FileTopologyAction, FileTopologyBasis, FileTopologyRequest},
};
use fa_reference::action::{ElapsedTick, MAX_ATTEMPTS, Purpose};
use fa_reference::address_resolver::Noun;

pub(super) fn selected(request: &TowerRequest) -> bool {
    matches!(
        &request.arguments,
        ReadArguments::TopologyNext { .. } | ReadArguments::TopologyControl { .. }
    )
}

/// All explicitly supplied documents pass before any connection or first write.
/// The local role restriction is no substitute for the server's separate grant.
pub(super) fn check_request(
    request: &TowerRequest,
    scope: Scope,
    operator: bool,
) -> Result<(), String> {
    if !selected(request) {
        return Ok(());
    }
    if !operator {
        return Err("topology control requires the separately selected operator exchange".into());
    }
    if scope.purpose != Purpose::Effect
        || request.address.kind != Noun::Run
        || request.address.tenant != scope.tenant.to_string()
        || request.address.id != scope.run.to_string()
        || matches!(&request.arguments, ReadArguments::TopologyControl { request }
            if request.expected().scope != scope)
    {
        return Err("topology control changed the configured original audience".into());
    }
    Ok(())
}

pub(super) fn check_profile(
    parsed: &Json,
    request: &TowerRequest,
    scope: Scope,
) -> Result<(), String> {
    check_request(request, scope, true)?;
    if !selected(request) {
        return Ok(());
    }
    let knowledge = parsed
        .get("result")
        .and_then(|v| v.get("value"))
        .and_then(|v| v.get("knowledge"));
    if knowledge.is_some_and(|value| {
        value.get("state").and_then(Json::as_str) == Some("known")
            && value.get("basis").and_then(basis).map(|basis| basis.scope) != Some(scope)
    }) {
        return Err("topology control response changed the configured original audience; no later request or retry was sent".into());
    }
    Ok(())
}

pub(super) fn matches(value: &Json, request: &TowerRequest, envelope: &Json) -> bool {
    validate(value, request).is_some() && envelope_matches(value, request, envelope)
}

pub(super) fn refused_matches(value: &Json, request: &TowerRequest, envelope: &Json) -> bool {
    if !selected(request) {
        return true;
    }
    if value.get("type").and_then(Json::as_str) != Some("PublicationRefusal")
        || envelope.get("status").and_then(Json::as_str) != Some("error")
        || !globals_unavailable(envelope)
        || !missing_matches(envelope, request, true)
        || value
            .get("would_change_this")
            .and_then(Json::as_str)
            .is_none()
        || envelope.get("retry_safe").and_then(Json::as_bool).is_none()
        || (request.verb == Verb::Propose
            && envelope.get("retry_safe").and_then(Json::as_bool) != Some(false))
        || !matches!(
            envelope.get("reason_code").and_then(Json::as_str),
            Some(
                "DeniedByPolicy"
                    | "MissingRequiredObservation"
                    | "StaleGeneration"
                    | "CapabilityUnsupported"
                    | "BudgetExhausted"
                    | "PermitConsumed"
                    | "DeadlineExpired"
                    | "OutcomeUnknown"
                    | "ReplayClosureUnavailable"
                    | "IntegrityFailure"
                    | "PurposeMismatch"
                    | "LowerLayerUnverified"
            )
        )
    {
        return false;
    }
    match value.get("state").and_then(Json::as_str) {
        Some("Unknown") => {
            exact(value, &["type", "state", "reason", "would_change_this"])
                && matches!(
                    value.get("reason").and_then(Json::as_str),
                    Some("Unavailable" | "Incomplete")
                )
        }
        Some("Withheld") => {
            exact(
                value,
                &["type", "state", "authority_required", "would_change_this"],
            ) && value.get("authority_required").and_then(Json::as_str) == Some("Verify")
                && envelope.get("reason_code").and_then(Json::as_str) == Some("DeniedByPolicy")
                && envelope.get("retry_safe").and_then(Json::as_bool) == Some(false)
        }
        _ => false,
    }
}

fn envelope_matches(value: &Json, request: &TowerRequest, envelope: &Json) -> bool {
    let reason = if let Some(error) = value.get("error") {
        match error.as_str() {
            Some("malformed_request" | "idempotency_conflict") => Some("IntegrityFailure"),
            Some("stale_predecessor") => Some("StaleGeneration"),
            Some("capacity") => Some("BudgetExhausted"),
            Some("unsupported") => Some("CapabilityUnsupported"),
            Some("unavailable") => Some("LowerLayerUnverified"),
            _ => return false,
        }
    } else {
        match value
            .get("knowledge")
            .and_then(|v| v.get("state"))
            .and_then(Json::as_str)
        {
            Some("known") => None,
            Some("unknown") => Some("LowerLayerUnverified"),
            Some("withheld") => Some("DeniedByPolicy"),
            _ => return false,
        }
    };
    if !globals_unavailable(envelope)
        || !missing_matches(envelope, request, reason.is_some())
        || envelope.get("retry_safe").and_then(Json::as_bool) != Some(request.verb == Verb::Next)
    {
        return false;
    }
    match reason {
        Some(reason) => {
            envelope.get("status").and_then(Json::as_str) == Some("error")
                && envelope.get("reason_code").and_then(Json::as_str) == Some(reason)
        }
        None => {
            envelope.get("status").and_then(Json::as_str) == Some("ok")
                && envelope.get("reason_code").is_some_and(Json::is_null)
        }
    }
}

fn globals_unavailable(envelope: &Json) -> bool {
    [
        ("generation", "SemanticGeneration"),
        ("control_seq", "ControlSequence"),
        ("source_frontiers", "SourceFrontiers"),
        ("budgets_remaining", "RemainingPublicationBudget"),
        ("realized_cost", "RealizedPublicationCost"),
        ("affordances", "Affordances"),
    ]
    .iter()
    .all(|(name, kind)| {
        envelope.get(name).is_some_and(|value| {
            exact(value, &["type", "state", "reason", "would_change_this"])
                && value.get("type").and_then(Json::as_str) == Some(*kind)
                && value.get("state").and_then(Json::as_str) == Some("Unknown")
                && value.get("reason").and_then(Json::as_str) == Some("Unavailable")
                && value.get("would_change_this").and_then(Json::as_str)
                    == Some("resolve Unknown(Unavailable) by capturing closed-scope evidence")
        })
    })
}

fn missing_matches(envelope: &Json, request: &TowerRequest, missing: bool) -> bool {
    ["missing", "would_change_this"].iter().all(|name| {
        let Some(addresses) = envelope.get(name).and_then(Json::as_array) else {
            return false;
        };
        if missing {
            addresses.len() == 1
                && addresses[0].as_str() == Some(request.address.canonical_string().as_str())
        } else {
            addresses.is_empty()
        }
    })
}

fn request_json(request: &TowerRequest) -> Option<Json> {
    strict_json::parse(
        encode_request(request).ok()?.as_bytes(),
        Limits {
            max_bytes: fa_reference::tower::MAX_REQUEST_BYTES,
            max_depth: 16,
            max_items: 4096,
            max_string_bytes: fa_reference::tower::MAX_REQUEST_STRING_BYTES,
        },
    )
    .ok()
}

fn validate(value: &Json, request: &TowerRequest) -> Option<()> {
    let (operation, action, expected) = match (request.verb, &request.arguments) {
        (Verb::Next, ReadArguments::TopologyNext { operation, action }) => {
            (*operation, *action, None)
        }
        (Verb::Propose, ReadArguments::TopologyControl { request }) => (
            request.operation(),
            request.action(),
            Some(request.expected()),
        ),
        _ => return None,
    };
    if operation == 0
        || request.address.kind != Noun::Run
        || request.address.generation == Some(0)
        || decimal_text(&request.address.tenant)? == 0
        || decimal_text(&request.address.id)? == 0
        || matches!(action, FileTopologyAction::Rebind { selection: 0 })
        || request
            .idempotency_key
            .as_deref()
            .is_some_and(|key| key != operation.to_string())
        || (expected.is_some()
            && (request.address.generation.is_none()
                || request.idempotency_key.as_deref() != Some(operation.to_string().as_str())))
    {
        return None;
    }
    let mut selection =
        TowerRequest::new("topology-selection", request.address.clone(), Verb::Next);
    selection.arguments = ReadArguments::TopologyNext { operation, action };
    if value.get("selection") != request_json(&selection)?.get("arguments") {
        return None;
    }
    let mut fields = vec![
        "schema",
        "operation",
        "registration",
        "topology_operation",
        "selection",
        "historical",
        "clock_read",
        "live_evidence_read",
        "effect_authority",
        "payload_disclosed",
        "source_changed_by_query",
        "idempotency_scope",
    ];
    if expected.is_some() {
        fields.push("expected");
    }
    fields.push(if value.get("error").is_some() {
        "error"
    } else {
        "knowledge"
    });
    if !exact(value, &fields)
        || value.get("schema")?.as_str()?
            != if expected.is_some() {
                "fa.topology-control/1"
            } else {
                "fa.topology-next/1"
            }
        || value.get("operation")?.as_str()? != request.verb.as_str()
        || decimal(value.get("topology_operation")?)? != operation
        || !value.get("historical")?.as_bool()?
        || value.get("idempotency_scope")?.as_str()? != "live_topology_grant"
        || [
            "clock_read",
            "live_evidence_read",
            "effect_authority",
            "payload_disclosed",
            "source_changed_by_query",
        ]
        .iter()
        .any(|key| value.get(key).and_then(Json::as_bool) != Some(false))
    {
        return None;
    }
    let prefix = format!(
        "fa://{}/run/{}@",
        request.address.tenant, request.address.id
    );
    let generation = decimal_text(value.get("registration")?.as_str()?.strip_prefix(&prefix)?)?;
    if generation == 0 || request.address.generation.is_some_and(|v| v != generation) {
        return None;
    }
    if let Some(expected) = expected
        && (value.get("expected") != request_json(request)?.get("arguments")?.get("expected")
            || expected.scope.tenant.to_string() != request.address.tenant
            || expected.scope.run.to_string() != request.address.id)
    {
        return None;
    }
    if let Some(error) = value.get("error") {
        return matches!(
            error.as_str()?,
            "malformed_request"
                | "idempotency_conflict"
                | "stale_predecessor"
                | "capacity"
                | "unsupported"
                | "unavailable"
        )
        .then_some(());
    }
    let knowledge = value.get("knowledge")?;
    match knowledge.get("state")?.as_str()? {
        "unknown" => (exact(knowledge, &["state", "reason"])
            && knowledge.get("reason")?.as_str()? == "controller_unavailable")
            .then_some(()),
        "withheld" => (exact(knowledge, &["state", "authority_required"])
            && knowledge.get("authority_required")?.as_str()? == "supervisor_topology")
            .then_some(()),
        "known" => {
            if !exact(knowledge, &["state", "basis", "value"]) {
                return None;
            }
            let observed = basis(knowledge.get("basis")?)?;
            if observed.scope.tenant.to_string() != request.address.tenant
                || observed.scope.run.to_string() != request.address.id
            {
                return None;
            }
            match expected {
                None => plan(
                    knowledge.get("value")?,
                    operation,
                    action,
                    observed,
                    generation,
                    request,
                ),
                Some(expected) => receipt(knowledge.get("value")?, expected, action, observed),
            }
        }
        _ => None,
    }
}

fn plan(
    value: &Json,
    operation: u64,
    selection: FileTopologyAction,
    basis: FileTopologyBasis,
    generation: u64,
    request: &TowerRequest,
) -> Option<()> {
    if !exact(
        value,
        &["can_apply", "block_reason", "action", "current_eligibility"],
    ) || !unobserved(value.get("current_eligibility")?)
    {
        return None;
    }
    if value.get("can_apply")?.as_bool()? {
        if !value.get("block_reason")?.is_null() {
            return None;
        }
        let mut address = request.address.clone();
        address.generation = Some(generation);
        let mut action = TowerRequest::new(format!("topology-{operation}"), address, Verb::Propose);
        action.idempotency_key = Some(operation.to_string());
        action.arguments = ReadArguments::TopologyControl {
            request: FileTopologyRequest::new(operation, basis, selection).ok()?,
        };
        if value.get("action") != Some(&request_json(&action)?) {
            return None;
        }
    } else if !value.get("action")?.is_null()
        || !matches!(
            value.get("block_reason")?.as_str()?,
            "outside_opportunity"
                | "stopped"
                | "suspended"
                | "pending_operation"
                | "operation_already_used"
                | "operation_limit"
                | "source_budget_exhausted"
                | "unknown_selection"
                | "stale_selection"
        )
    {
        return None;
    }
    Some(())
}

fn receipt(
    value: &Json,
    expected: FileTopologyBasis,
    action: FileTopologyAction,
    observed: FileTopologyBasis,
) -> Option<()> {
    if !exact(
        value,
        &[
            "phase",
            "after",
            "rebind",
            "refresh",
            "failure",
            "current_eligibility",
        ],
    ) || !unobserved(value.get("current_eligibility")?)
    {
        return None;
    }
    let phase = value.get("phase")?.as_str()?;
    let after = match value.get("after")? {
        Json::Null => None,
        value => Some(basis(value)?),
    };
    if after.unwrap_or(expected) != observed {
        return None;
    }
    let rebound = matches!(action, FileTopologyAction::Rebind { .. });
    let rebind = value.get("rebind")?;
    let refresh = value.get("refresh")?;
    let failure = value.get("failure")?;
    match phase {
        "pending"
            if after.is_none() && rebind.is_null() && refresh.is_null() && failure.is_null() =>
        {
            return Some(());
        }
        "rebound"
            if rebound
                && after.is_some()
                && !rebind.is_null()
                && refresh.is_null()
                && failure.is_null() => {}
        "completed"
            if after.is_some()
                && !refresh.is_null()
                && failure.is_null()
                && !rebind.is_null() == rebound => {}
        "failed"
            if !failure.is_null()
                && refresh.is_null()
                && after.is_some() == !rebind.is_null()
                && (rebind.is_null() || rebound) =>
        {
            if !matches!(
                failure.as_str()?,
                "interrupted"
                    | "opportunity_closed"
                    | "stopped"
                    | "suspended"
                    | "stale_predecessor"
                    | "source_changed"
                    | "source_budget_exhausted"
                    | "native_refusal"
            ) {
                return None;
            }
            if after.is_none() {
                return Some(());
            }
        }
        _ => return None,
    }
    let after = after?;
    if after.scope != expected.scope
        || after.control_sequence != expected.control_sequence
        || after.actor_revision != expected.actor_revision
        || after.recorded_at != expected.recorded_at
        || after.journal_revision < expected.journal_revision
        || after.authority_epoch < expected.authority_epoch
        || after.source_checks < expected.source_checks
        || after.source_read_bytes < expected.source_read_bytes
    {
        return None;
    }
    let mut checked_at = expected.journal_revision;
    let mut floor = expected.authority_epoch;
    if !rebind.is_null() {
        floor = floor.checked_add(1)?;
        checked_at = checked_at.checked_add(1)?;
        if after.graph_generation <= expected.graph_generation
            || after.inventory_generation <= expected.inventory_generation
        {
            return None;
        }
        change(
            rebind,
            expected.graph_generation,
            expected.inventory_generation,
            Some((after.graph_generation, after.inventory_generation)),
            floor,
        )?;
    } else if after.graph_generation != expected.graph_generation
        || after.inventory_generation != expected.inventory_generation
    {
        return None;
    }
    let checks = after.source_checks.checked_sub(expected.source_checks)?;
    if checks > 1
        || expected
            .source_read_bytes
            .checked_add(checks.checked_mul(TOPOLOGY_REFRESH_READ_BYTES)?)?
            != after.source_read_bytes
    {
        return None;
    }
    if refresh.is_null() {
        return (checks == 0
            && after.journal_revision == checked_at
            && after.authority_epoch == floor)
            .then_some(());
    }
    refresh_report(refresh, after, checked_at, floor, checks, !rebind.is_null())
}

fn refresh_report(
    value: &Json,
    after: FileTopologyBasis,
    previous_revision: u64,
    previous_floor: u64,
    checks: u64,
    rebound: bool,
) -> Option<()> {
    if !exact(
        value,
        &[
            "journal_revision",
            "source_checks",
            "source_read_bytes",
            "check",
            "refusal",
            "withdrawal",
        ],
    ) || decimal(value.get("journal_revision")?)? != after.journal_revision
        || decimal(value.get("source_checks")?)? != after.source_checks
        || decimal(value.get("source_read_bytes")?)? != after.source_read_bytes
    {
        return None;
    }
    let check = value.get("check")?.as_str()?;
    let refusal = value.get("refusal")?;
    let withdrawal = value.get("withdrawal")?;
    let (journal_events, revocations) = match check {
        "verified" if refusal.is_null() && withdrawal.is_null() && checks == 1 => (1, 0),
        "not_checked"
            if refusal.as_str() == Some("coverage_unavailable")
                && withdrawal.is_null()
                && checks == 0
                && !rebound =>
        {
            (0, 0)
        }
        "not_checked"
            if matches!(
                refusal.as_str(),
                Some("input_invalid" | "changed_input" | "silent")
            ) && !withdrawal.is_null()
                && checks == 1 =>
        {
            (1, 1)
        }
        "not_checked"
            if refusal.as_str() == Some("budget_exhausted")
                && !withdrawal.is_null()
                && checks == 0 =>
        {
            (1, 1)
        }
        "bypass" | "unreachable" | "checker_error"
            if refusal.as_str() == Some("not_certified")
                && !withdrawal.is_null()
                && checks == 1 =>
        {
            (2, 1)
        }
        _ => return None,
    };
    if after.journal_revision != previous_revision.checked_add(journal_events)?
        || after.authority_epoch != previous_floor.checked_add(revocations)?
    {
        return None;
    }
    if !withdrawal.is_null() {
        change(
            withdrawal,
            after.graph_generation,
            after.inventory_generation,
            None,
            after.authority_epoch,
        )?;
        // No new attempt can enter between the exact rebind and check cuts.
        // Rebind already cancelled every undispatched reservation.
        if rebound
            && (!withdrawal.get("cancelled")?.as_array()?.is_empty()
                || decimal(withdrawal.get("refunded_units")?)? != 0)
        {
            return None;
        }
    }
    Some(())
}

fn change(
    value: &Json,
    previous_graph: u64,
    previous_inventory: u64,
    current: Option<(u64, u64)>,
    floor: u64,
) -> Option<()> {
    if !exact(
        value,
        &[
            "previous_graph_generation",
            "previous_inventory_generation",
            "graph_generation",
            "inventory_generation",
            "revocation_floor",
            "cancelled",
            "refunded_units",
        ],
    ) || decimal(value.get("previous_graph_generation")?)? != previous_graph
        || decimal(value.get("previous_inventory_generation")?)? != previous_inventory
        || decimal(value.get("revocation_floor")?)? != floor
    {
        return None;
    }
    match current {
        Some((graph, inventory))
            if decimal(value.get("graph_generation")?)? == graph
                && decimal(value.get("inventory_generation")?)? == inventory => {}
        None if value.get("graph_generation")?.is_null()
            && value.get("inventory_generation")?.is_null() => {}
        _ => return None,
    }
    let cancelled = value.get("cancelled")?.as_array()?;
    if cancelled.len() > MAX_ATTEMPTS
        || (cancelled.is_empty() && decimal(value.get("refunded_units")?)? != 0)
    {
        return None;
    }
    decimal(value.get("refunded_units")?)?;
    let mut previous = 0;
    for id in cancelled {
        let id = decimal(id)?;
        if id <= previous {
            return None;
        }
        previous = id;
    }
    Some(())
}

fn basis(value: &Json) -> Option<FileTopologyBasis> {
    if !exact(
        value,
        &[
            "scope",
            "journal_revision",
            "control_sequence",
            "actor_revision",
            "authority_epoch",
            "recorded_at",
            "graph_generation",
            "inventory_generation",
            "source_checks",
            "source_read_bytes",
        ],
    ) {
        return None;
    }
    let audience = value.get("scope")?;
    if !exact(
        audience,
        &[
            "tenant",
            "principal",
            "run",
            "branch",
            "authority",
            "purpose",
        ],
    ) || audience.get("purpose")?.as_str()? != "effect"
    {
        return None;
    }
    let scope = Scope {
        tenant: decimal(audience.get("tenant")?)?,
        principal: decimal(audience.get("principal")?)?,
        run: decimal(audience.get("run")?)?,
        branch: decimal(audience.get("branch")?)?,
        authority: decimal(audience.get("authority")?)?,
        purpose: Purpose::Effect,
    };
    let graph_generation = decimal(value.get("graph_generation")?)?;
    let inventory_generation = decimal(value.get("inventory_generation")?)?;
    if [
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
        graph_generation,
        inventory_generation,
    ]
    .contains(&0)
    {
        return None;
    }
    Some(FileTopologyBasis {
        scope,
        journal_revision: decimal(value.get("journal_revision")?)?,
        control_sequence: decimal(value.get("control_sequence")?)?,
        actor_revision: decimal(value.get("actor_revision")?)?,
        authority_epoch: decimal(value.get("authority_epoch")?)?,
        recorded_at: match value.get("recorded_at")? {
            Json::Null => None,
            at => Some(ElapsedTick(decimal(at)?)),
        },
        graph_generation,
        inventory_generation,
        source_checks: decimal(value.get("source_checks")?)?,
        source_read_bytes: decimal(value.get("source_read_bytes")?)?,
    })
}

fn unobserved(value: &Json) -> bool {
    exact(value, &["state", "reason"])
        && value.get("state").and_then(Json::as_str) == Some("unknown")
        && value.get("reason").and_then(Json::as_str) == Some("not_observed")
}
