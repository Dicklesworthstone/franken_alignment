//! Validate explicit live reset plans and cooperative operation observations.
//! Pending/replay/Begin receipts never imply a completed restore or effect authority.
use super::hold_diagnosis::{decimal, decimal_text, exact};
use super::{Json, Limits, ReadArguments, TowerRequest, Verb, encode_request, strict_json};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileStreamResetBasis, FileStreamResetBudget, FileStreamResetRequest, FileStreamResetSelection,
    MAX_STREAM_RESET_REPLAY_EVENTS,
};
use fa_reference::action::{ElapsedTick, MAX_ATTEMPTS, Purpose, ResolvedTarget, Scope};
use fa_reference::address_resolver::Noun;

fn selected(request: &TowerRequest) -> bool {
    matches!(
        &request.arguments,
        ReadArguments::StreamResetNext { .. } | ReadArguments::StreamReset { .. }
    )
}

pub(super) fn check_request(request: &TowerRequest, scope: Scope) -> Result<(), String> {
    if !selected(request) {
        return Ok(());
    }
    if scope.purpose != Purpose::Effect
        || request.address.kind != Noun::Run
        || request.address.tenant != scope.tenant.to_string()
        || request.address.id != scope.run.to_string()
        || matches!(&request.arguments, ReadArguments::StreamReset { request }
            if request.expected().scope != scope)
    {
        return Err("live stream reset request changed the configured original audience".into());
    }
    Ok(())
}

pub(super) fn check_profile(
    parsed: &Json,
    request: &TowerRequest,
    scope: Scope,
) -> Result<(), String> {
    check_request(request, scope)?;
    if !selected(request) {
        return Ok(());
    }
    let knowledge = parsed
        .get("result")
        .and_then(|result| result.get("value"))
        .and_then(|value| value.get("knowledge"));
    if knowledge.is_some_and(|knowledge| {
        knowledge.get("state").and_then(Json::as_str) == Some("known")
            && knowledge
                .get("basis")
                .and_then(basis)
                .map(|basis| basis.scope)
                != Some(scope)
    }) {
        return Err("live stream reset response changed the configured original audience; no later request or retry was sent".into());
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
        || value
            .get("would_change_this")
            .and_then(Json::as_str)
            .is_none()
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
        match error.get("code").and_then(Json::as_str) {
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
            .and_then(|knowledge| knowledge.get("state"))
            .and_then(Json::as_str)
        {
            Some("known") => None,
            Some("unknown") => Some("LowerLayerUnverified"),
            Some("withheld") => Some("DeniedByPolicy"),
            _ => return false,
        }
    };
    if envelope.get("retry_safe").and_then(Json::as_bool) != Some(request.verb == Verb::Next)
        || [
            ("generation", "SemanticGeneration"),
            ("control_seq", "ControlSequence"),
            ("source_frontiers", "SourceFrontiers"),
            ("budgets_remaining", "RemainingPublicationBudget"),
            ("realized_cost", "RealizedPublicationCost"),
            ("affordances", "Affordances"),
        ]
        .iter()
        .any(|(name, kind)| {
            !envelope
                .get(name)
                .is_some_and(|value| global_unavailable(value, kind))
        })
        || ["missing", "would_change_this"].iter().any(|name| {
            let Some(addresses) = envelope.get(name).and_then(Json::as_array) else {
                return true;
            };
            if reason.is_some() {
                addresses.len() != 1
                    || addresses[0].as_str() != Some(request.address.canonical_string().as_str())
            } else {
                !addresses.is_empty()
            }
        })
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

fn global_unavailable(value: &Json, kind: &str) -> bool {
    exact(value, &["type", "state", "reason", "would_change_this"])
        && value.get("type").and_then(Json::as_str) == Some(kind)
        && value.get("state").and_then(Json::as_str) == Some("Unknown")
        && value.get("reason").and_then(Json::as_str) == Some("Unavailable")
        && value.get("would_change_this").and_then(Json::as_str)
            == Some("resolve Unknown(Unavailable) by capturing closed-scope evidence")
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
    let (operation, selection, expected) = match (request.verb, &request.arguments) {
        (
            Verb::Next,
            ReadArguments::StreamResetNext {
                operation,
                selection,
            },
        ) => (*operation, selection, None),
        (Verb::Reset, ReadArguments::StreamReset { request }) => (
            request.operation(),
            request.selection(),
            Some(request.expected()),
        ),
        _ => return None,
    };
    let canonical = request_json(request)?;
    let arguments = canonical.get("arguments")?;
    if operation == 0
        || request.address.kind != Noun::Run
        || request.address.generation == Some(0)
        || decimal_text(&request.address.tenant)? == 0
        || decimal_text(&request.address.id)? == 0
        || value.get("selection") != arguments.get("selection")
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
    let mut fields = vec![
        "schema",
        "operation",
        "registration",
        "reset_operation",
        "selection",
        "historical",
        "clock_read",
        "live_evidence_read",
        "effect_authority",
        "payload_disclosed",
        "idempotency_scope",
    ];
    fields.extend(if expected.is_some() {
        &["expected", "publication_attempted", "work_dispatch"][..]
    } else {
        &["generation_paused_by_query"][..]
    });
    fields.push(if value.get("error").is_some() {
        "error"
    } else {
        "knowledge"
    });
    if !exact(value, &fields)
        || value.get("schema")?.as_str()?
            != if expected.is_some() {
                "fa.stream-reset/1"
            } else {
                "fa.stream-reset-next/1"
            }
        || value.get("operation")?.as_str()? != request.verb.as_str()
        || decimal(value.get("reset_operation")?)? != operation
        || !value.get("historical")?.as_bool()?
        || value.get("idempotency_scope")?.as_str()? != "live_stream_reset_grant"
        || [
            "clock_read",
            "live_evidence_read",
            "effect_authority",
            "payload_disclosed",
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
    if generation == 0
        || request
            .address
            .generation
            .is_some_and(|expected| expected != generation)
    {
        return None;
    }
    if let Some(expected) = expected {
        if value.get("expected") != arguments.get("expected")
            || expected.scope.tenant.to_string() != request.address.tenant
            || expected.scope.run.to_string() != request.address.id
            || value.get("publication_attempted")?.as_bool()?
            || value.get("work_dispatch")?.as_str()? != "supervisor_cooperative"
        {
            return None;
        }
    } else if value.get("generation_paused_by_query")?.as_bool()? {
        return None;
    }
    if let Some(error) = value.get("error") {
        return error_code(error).map(|_| ());
    }
    let knowledge = value.get("knowledge")?;
    match knowledge.get("state")?.as_str()? {
        "unknown" => (exact(knowledge, &["state", "reason"])
            && knowledge.get("reason")?.as_str()? == "controller_unavailable")
            .then_some(()),
        "withheld" => (exact(knowledge, &["state", "authority_required"])
            && knowledge.get("authority_required")?.as_str()? == "supervisor_stream_reset")
            .then_some(()),
        "known" => {
            if !exact(knowledge, &["state", "basis", "value"]) {
                return None;
            }
            let basis = basis(knowledge.get("basis")?)?;
            if basis.scope.tenant.to_string() != request.address.tenant
                || basis.scope.run.to_string() != request.address.id
            {
                return None;
            }
            match expected {
                None => plan(
                    knowledge.get("value")?,
                    operation,
                    selection,
                    basis,
                    generation,
                    request,
                ),
                Some(expected) => receipt(knowledge.get("value")?, expected, selection, basis),
            }
        }
        _ => None,
    }
}

fn plan(
    value: &Json,
    operation: u64,
    selection: &FileStreamResetSelection,
    basis: FileStreamResetBasis,
    generation: u64,
    request: &TowerRequest,
) -> Option<()> {
    if !exact(
        value,
        &[
            "can_reset",
            "block_reason",
            "action",
            "current_eligibility",
            "incident_provenance",
        ],
    ) || !unobserved(value.get("current_eligibility")?)
        || value.get("incident_provenance")?.as_str()? != "supervisor_declaration"
    {
        return None;
    }
    if value.get("can_reset")?.as_bool()? {
        if !value.get("block_reason")?.is_null() {
            return None;
        }
        let mut address = request.address.clone();
        address.generation = Some(generation);
        let mut action =
            TowerRequest::new(format!("reset-stream-{operation}"), address, Verb::Reset);
        action.idempotency_key = Some(operation.to_string());
        action.arguments = ReadArguments::StreamReset {
            request: FileStreamResetRequest::new(operation, basis, selection.clone()).ok()?,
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
                | "unsupported_history"
                | "missing_checkpoint"
                | "stale_checkpoint"
                | "invalid_incident_frontier"
                | "pending_operation"
                | "replay_limit"
                | "numerical_replay_limit"
                | "reset_budget_limit"
                | "operation_limit"
                | "operation_already_used"
        )
    {
        return None;
    }
    Some(())
}

fn receipt(
    value: &Json,
    expected: FileStreamResetBasis,
    selection: &FileStreamResetSelection,
    observed: FileStreamResetBasis,
) -> Option<()> {
    let native = matches!(selection.budget(), FileStreamResetBudget::Native(_));
    let stages = if native { 1 } else { 2 };
    let replayed = decimal(value.get("replayed_events")?)?;
    if !exact(
        value,
        &[
            "phase",
            "replayed_events",
            "after",
            "completion",
            "failure",
            "current_eligibility",
        ],
    ) || !unobserved(value.get("current_eligibility")?)
        || replayed > MAX_STREAM_RESET_REPLAY_EVENTS.checked_mul(stages)? as u64
        || (native && replayed > expected.journal_revision)
    {
        return None;
    }
    let phase = value.get("phase")?.as_str()?;
    if native && matches!(phase, "preparing_intent" | "intent_ready" | "begun") {
        return None;
    }
    if native
        && matches!(phase, "completion_ready" | "completed")
        && replayed != expected.journal_revision
    {
        return None;
    }
    let after = match value.get("after")? {
        Json::Null => None,
        value => Some(basis(value)?),
    };
    if after.unwrap_or(expected) != observed {
        return None;
    }
    if let Some(after) = after {
        if after.scope != expected.scope
            || after.journal_revision < expected.journal_revision
            || (native && after.journal_revision != expected.journal_revision.checked_add(1)?)
            || after.control_sequence < expected.control_sequence
            || after.actor_revision < expected.actor_revision
            || after.authority_epoch < expected.authority_epoch
            || expected
                .recorded_at
                .is_some_and(|before| after.recorded_at.is_none_or(|at| at < before))
        {
            return None;
        }
    }
    let completion = value.get("completion")?;
    let failure = value.get("failure")?;
    match phase {
        "pending"
        | "preparing_intent"
        | "intent_ready"
        | "begun"
        | "preparing_completion"
        | "completion_ready"
            if after.is_none() =>
        {
            (completion.is_null() && failure.is_null()).then_some(())
        }
        "failed" if after.is_none() => {
            (completion.is_null() && error_code(failure).is_some()).then_some(())
        }
        "completed" if after.is_some() && failure.is_null() => {
            match completion.get("state")?.as_str()? {
                "native_refusal" if exact(completion, &["state", "code"]) => matches!(
                    completion.get("code")?.as_str()?,
                    "invalid_input"
                        | "incomplete"
                        | "limit"
                        | "overflow"
                        | "duplicate"
                        | "missing"
                        | "wrong_state"
                        | "stale"
                        | "binding"
                )
                .then_some(()),
                "acknowledged" if exact(completion, &["state", "control"]) => {
                    control(completion.get("control")?, expected, selection, after?)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn control(
    value: &Json,
    expected: FileStreamResetBasis,
    selection: &FileStreamResetSelection,
    after: FileStreamResetBasis,
) -> Option<()> {
    let native = matches!(selection.budget(), FileStreamResetBudget::Native(_));
    let journal_steps = if native { 1 } else { 2 };
    if !exact(
        value,
        &[
            "checkpoint",
            "checkpoint_actor_revision",
            "checkpoint_control_sequence",
            "control_sequence",
            "actor_revision",
            "incident_count",
            "consequence",
            "restored",
            "cancelled",
            "refunded_units",
            "revocation_floor",
            "effective_targets",
        ],
    ) || decimal(value.get("checkpoint")?)? != selection.checkpoint()
        || decimal(value.get("checkpoint_actor_revision")?)? > expected.actor_revision
        || decimal(value.get("checkpoint_control_sequence")?)?
            >= selection.first_incident_sequence()
        || selection.first_incident_sequence() > expected.control_sequence
        || decimal(value.get("control_sequence")?)? != after.control_sequence
        || after.control_sequence != expected.control_sequence.checked_add(1)?
        || decimal(value.get("actor_revision")?)? != expected.actor_revision.checked_add(1)?
        || decimal(value.get("revocation_floor")?)? != after.authority_epoch
        || after.authority_epoch <= expected.authority_epoch
        || after.journal_revision < expected.journal_revision.checked_add(journal_steps)?
        || decimal(value.get("incident_count")?)? == 0
    {
        return None;
    }
    let restored = value.get("restored")?.as_bool()?;
    if value.get("consequence")?.as_str()?
        != if restored {
            "reset_to_checkpoint"
        } else {
            "suspend_run"
        }
        || decimal(value.get("actor_revision")?)?.checked_add(u64::from(restored))
            != Some(after.actor_revision)
        || (restored && after.actor_revision <= expected.actor_revision)
    {
        return None;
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
        let current = decimal(id)?;
        if current <= previous {
            return None;
        }
        previous = current;
    }
    let targets = value.get("effective_targets")?.as_array()?;
    if targets.len() > selection.retained_targets().len() {
        return None;
    }
    let mut previous = None;
    for value in targets {
        if !exact(
            value,
            &[
                "adapter",
                "object",
                "contract_version",
                "expected_version",
                "generation",
            ],
        ) {
            return None;
        }
        let target = ResolvedTarget {
            adapter: decimal(value.get("adapter")?)?,
            object: decimal(value.get("object")?)?,
            contract_version: decimal(value.get("contract_version")?)?,
            expected_version: decimal(value.get("expected_version")?)?,
            generation: decimal(value.get("generation")?)?,
        };
        let key = [
            target.adapter,
            target.object,
            target.contract_version,
            target.expected_version,
            target.generation,
        ];
        if key.contains(&0)
            || previous.is_some_and(|prior| prior >= key)
            || !selection.retained_targets().contains(&target)
        {
            return None;
        }
        previous = Some(key);
    }
    Some(())
}

fn basis(value: &Json) -> Option<FileStreamResetBasis> {
    if !exact(
        value,
        &[
            "scope",
            "journal_revision",
            "control_sequence",
            "actor_revision",
            "authority_epoch",
            "recorded_at",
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
    if [
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
    ]
    .contains(&0)
    {
        return None;
    }
    Some(FileStreamResetBasis {
        scope,
        journal_revision: decimal(value.get("journal_revision")?)?,
        control_sequence: decimal(value.get("control_sequence")?)?,
        actor_revision: decimal(value.get("actor_revision")?)?,
        authority_epoch: decimal(value.get("authority_epoch")?)?,
        recorded_at: match value.get("recorded_at")? {
            Json::Null => None,
            at => Some(ElapsedTick(decimal(at)?)),
        },
    })
}

fn error_code(value: &Json) -> Option<&str> {
    if !exact(value, &["code"]) {
        return None;
    }
    let code = value.get("code")?.as_str()?;
    matches!(
        code,
        "malformed_request"
            | "idempotency_conflict"
            | "stale_predecessor"
            | "capacity"
            | "unsupported"
            | "unavailable"
    )
    .then_some(code)
}

fn unobserved(value: &Json) -> bool {
    exact(value, &["state", "reason"])
        && value.get("state").and_then(Json::as_str) == Some("unknown")
        && value.get("reason").and_then(Json::as_str) == Some("not_observed")
}
