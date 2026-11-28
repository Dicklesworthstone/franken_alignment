//! Validate conditional evidence about the original declared graph. A successful
//! cut cannot become a live certificate, an authenticity claim or effect authority.
use super::governance_ledger::read_basis;
use super::hold_diagnosis::{decimal, decimal_text, exact};
use super::{Json, ReadArguments, Scope, TowerRequest, Verb};
use fa_reference::action::Purpose;
use fa_reference::action::consequence::delivery::persistent::requests::actor::FileMediationVerificationPin;
use fa_reference::action::consequence::mediation::{
    MAX_CHECK_EDGE_VISITS, MAX_CUT_NODES, MAX_EDGES, MAX_NODES,
};
use fa_reference::address_resolver::Noun;
use std::collections::BTreeSet;

pub(super) fn check_request(request: &TowerRequest, scope: Scope) -> Result<(), String> {
    if !matches!(
        &request.arguments,
        ReadArguments::MediationVerification { .. }
    ) {
        return Ok(());
    }
    if selected(request).is_none() || !audience(request, scope) {
        return Err("mediation verification changed the configured audience or selection; no request was sent".into());
    }
    Ok(())
}

pub(super) fn check_profile(
    parsed: &Json,
    request: &TowerRequest,
    scope: Scope,
    checker_edge_budget: Option<usize>,
) -> Result<(), String> {
    if !matches!(
        &request.arguments,
        ReadArguments::MediationVerification { .. }
    ) {
        return Ok(());
    }
    let invalid = || {
        "mediation verification changed the configured audience or checker ceiling; no later request or retry was sent".to_owned()
    };
    if !audience(request, scope) {
        return Err(invalid());
    }
    let result = parsed.get("result").ok_or_else(invalid)?;
    let value = result.get("value").ok_or_else(invalid)?;
    if result.get("kind").and_then(Json::as_str) == Some("refused") {
        return if refused_matches(value, request, parsed.get("envelope").ok_or_else(invalid)?) {
            Ok(())
        } else {
            Err(invalid())
        };
    }
    let (observed, _) = validate(value, request).ok_or_else(invalid)?;
    if observed.is_some_and(|observed| observed != scope) {
        return Err(invalid());
    }
    if let (Some(_), Some(expected)) = (observed, checker_edge_budget) {
        let actual = value
            .get("knowledge")
            .and_then(|value| value.get("value"))
            .and_then(|value| value.get("checker_edge_budget"))
            .and_then(decimal)
            .and_then(|value| usize::try_from(value).ok());
        if actual != Some(expected) {
            return Err(invalid());
        }
    }
    Ok(())
}

fn audience(request: &TowerRequest, scope: Scope) -> bool {
    scope.purpose == Purpose::Effect
        && request.address.kind == Noun::Run
        && request.address.tenant == scope.tenant.to_string()
        && request.address.id == scope.run.to_string()
}

pub(super) fn matches(value: &Json, request: &TowerRequest, envelope: &Json) -> bool {
    let Some((_, reason)) = validate(value, request) else {
        return false;
    };
    let missing = Json::Array(if reason.is_some() {
        vec![Json::String(request.address.canonical_string())]
    } else {
        Vec::new()
    });
    native_envelope(envelope)
        && envelope.get("missing") == Some(&missing)
        && envelope.get("would_change_this") == Some(&missing)
        && envelope.get("status").and_then(Json::as_str)
            == Some(if reason.is_some() { "error" } else { "ok" })
        && envelope.get("retry_safe").and_then(Json::as_bool) == Some(true)
        && match reason {
            Some(reason) => envelope.get("reason_code").and_then(Json::as_str) == Some(reason),
            None => envelope.get("reason_code").is_some_and(Json::is_null),
        }
}

pub(super) fn refused_matches(value: &Json, request: &TowerRequest, envelope: &Json) -> bool {
    if request.verb != Verb::Verify {
        return true;
    }
    if value.get("type").and_then(Json::as_str) != Some("PublicationRefusal")
        || envelope.get("status").and_then(Json::as_str) != Some("error")
        || envelope.get("retry_safe").and_then(Json::as_bool).is_none()
        || value
            .get("would_change_this")
            .and_then(Json::as_str)
            .is_none()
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
                && matches!(
                    envelope.get("reason_code").and_then(Json::as_str),
                    Some(
                        "DeniedByPolicy"
                            | "MissingRequiredObservation"
                            | "StaleGeneration"
                            | "CapabilityUnsupported"
                            | "BudgetExhausted"
                            | "IntegrityFailure"
                            | "PurposeMismatch"
                            | "LowerLayerUnverified"
                    )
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

fn selected(request: &TowerRequest) -> Option<(FileMediationVerificationPin, &[u64])> {
    let ReadArguments::MediationVerification {
        expected,
        enforcers,
    } = &request.arguments
    else {
        return None;
    };
    if request.verb != Verb::Verify
        || request.address.kind != Noun::Run
        || request.address.generation == Some(0)
        || decimal_text(&request.address.tenant)? == 0
        || decimal_text(&request.address.id)? == 0
        || expected.graph_generation == 0
        || expected.inventory_generation == 0
        || enforcers.is_empty()
        || enforcers.len() > MAX_CUT_NODES
        || enforcers.contains(&0)
        || enforcers.windows(2).any(|pair| pair[0] >= pair[1])
    {
        return None;
    }
    Some((*expected, enforcers))
}

fn pin(value: &Json) -> Option<FileMediationVerificationPin> {
    if !exact(
        value,
        &[
            "graph_generation",
            "inventory_generation",
            "authority_epoch",
        ],
    ) {
        return None;
    }
    Some(FileMediationVerificationPin {
        graph_generation: positive(value.get("graph_generation")?)?,
        inventory_generation: positive(value.get("inventory_generation")?)?,
        authority_epoch: decimal(value.get("authority_epoch")?)?,
    })
}

fn validate(value: &Json, request: &TowerRequest) -> Option<(Option<Scope>, Option<&'static str>)> {
    let (expected, enforcers) = selected(request)?;
    let field = match (value.get("knowledge"), value.get("error")) {
        (Some(_), None) => "knowledge",
        (None, Some(_)) => "error",
        _ => return None,
    };
    if !exact(
        value,
        &[
            "schema",
            "operation",
            "registration",
            "query_address",
            "disclosure",
            "claim_scope",
            "effect_authority",
            "enforcer_certification",
            "expected",
            "enforcers",
            field,
        ],
    ) || value.get("schema")?.as_str()? != "fa.mediation-verification/1"
        || value.get("operation")?.as_str()? != "verify"
        || value.get("query_address")?.as_str()? != request.address.canonical_string()
        || value.get("disclosure")?.as_str()? != "declared_graph_cut"
        || value.get("claim_scope")?.as_str()? != "declared_graph_only"
        || value.get("effect_authority")?.as_bool()?
        || value.get("enforcer_certification")?.as_bool()?
        || pin(value.get("expected")?)? != expected
        || ids(value.get("enforcers")?, MAX_CUT_NODES, true)?.as_slice() != enforcers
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
            .is_some_and(|selected| selected != generation)
    {
        return None;
    }
    if field == "error" {
        let error = value.get("error")?;
        if !exact(error, &["code"]) {
            return None;
        }
        return Some((
            None,
            Some(match error.get("code")?.as_str()? {
                "capacity" => "BudgetExhausted",
                "unavailable" => "LowerLayerUnverified",
                _ => return None,
            }),
        ));
    }
    let knowledge = value.get("knowledge")?;
    match knowledge.get("state")?.as_str()? {
        "known" => {
            if !exact(knowledge, &["state", "basis", "value"]) {
                return None;
            }
            let basis = knowledge.get("basis")?;
            let scope = acknowledged_basis(basis, request)?;
            let reason = observation(knowledge.get("value")?, basis, expected, enforcers)?;
            Some((Some(scope), reason))
        }
        "unknown"
            if exact(knowledge, &["state", "reason"])
                && knowledge.get("reason")?.as_str()? == "controller_unavailable" =>
        {
            Some((None, Some("LowerLayerUnverified")))
        }
        "withheld"
            if exact(knowledge, &["state", "authority_required"])
                && knowledge.get("authority_required")?.as_str()?
                    == "supervisor_mediation_verification" =>
        {
            Some((None, Some("DeniedByPolicy")))
        }
        _ => None,
    }
}

fn acknowledged_basis(value: &Json, request: &TowerRequest) -> Option<Scope> {
    if !exact(
        value,
        &[
            "scope",
            "origin",
            "journal_revision",
            "control_sequence",
            "authority_epoch",
            "recorded_at",
            "graph_generation",
            "inventory_generation",
        ],
    ) {
        return None;
    }
    optional_positive(value.get("graph_generation")?)?;
    optional_positive(value.get("inventory_generation")?)?;
    // Reuse the same exact acknowledged owner/scope contract as other native
    // observations; this profile adds two separately validated graph coordinates.
    let mut original = value.as_object()?.clone();
    original.remove("graph_generation");
    original.remove("inventory_generation");
    read_basis(&Json::Object(original), request)
}

struct Graph {
    generation: u64,
    inventory: u64,
    complete: Option<u64>,
    nodes: usize,
    edges: usize,
    enforcers: usize,
}

fn graph(value: &Json) -> Option<Graph> {
    if !exact(
        value,
        &[
            "graph_generation",
            "inventory_generation",
            "declared_target",
            "node_count",
            "edge_count",
            "registered_enforcer_count",
            "declared_complete_inventory_generation",
        ],
    ) {
        return None;
    }
    let target = value.get("declared_target")?;
    let fields = [
        "adapter",
        "object",
        "contract_version",
        "expected_version",
        "generation",
    ];
    if !exact(target, &fields)
        || fields
            .iter()
            .any(|name| target.get(name).and_then(positive).is_none())
    {
        return None;
    }
    let nodes = usize::try_from(decimal(value.get("node_count")?)?).ok()?;
    let edges = usize::try_from(decimal(value.get("edge_count")?)?).ok()?;
    let enforcers = usize::try_from(decimal(value.get("registered_enforcer_count")?)?).ok()?;
    if !(2..=MAX_NODES).contains(&nodes)
        || edges > MAX_EDGES
        || enforcers > MAX_CUT_NODES
        || enforcers > nodes
    {
        return None;
    }
    Some(Graph {
        generation: positive(value.get("graph_generation")?)?,
        inventory: positive(value.get("inventory_generation")?)?,
        complete: optional_decimal(value.get("declared_complete_inventory_generation")?)?,
        nodes,
        edges,
        enforcers,
    })
}

fn observation(
    value: &Json,
    basis: &Json,
    expected: FileMediationVerificationPin,
    enforcers: &[u64],
) -> Option<Option<&'static str>> {
    if !exact(
        value,
        &["graph", "available", "checker_edge_budget", "outcome"],
    ) {
        return None;
    }
    let budget = decimal(value.get("checker_edge_budget")?)?;
    if budget == 0 || budget > MAX_CHECK_EDGE_VISITS as u64 {
        return None;
    }
    let graph_value = value.get("graph")?;
    let outcome = value.get("outcome")?;
    let actual_graph = optional_positive(basis.get("graph_generation")?)?;
    let actual_inventory = optional_positive(basis.get("inventory_generation")?)?;
    if graph_value.is_null() {
        return (actual_graph.is_none()
            && actual_inventory.is_none()
            && value.get("available")?.is_null()
            && unknown(outcome, "source_not_installed"))
        .then_some(Some("LowerLayerUnverified"));
    }
    let graph = graph(graph_value)?;
    if actual_graph != Some(graph.generation) || actual_inventory != Some(graph.inventory) {
        return None;
    }
    if !value.get("available")?.as_bool()? {
        return unknown(outcome, "source_withdrawn").then_some(Some("LowerLayerUnverified"));
    }
    let actual = FileMediationVerificationPin {
        graph_generation: graph.generation,
        inventory_generation: graph.inventory,
        authority_epoch: decimal(basis.get("authority_epoch")?)?,
    };
    if expected != actual {
        return (exact(outcome, &["kind"]) && outcome.get("kind")?.as_str()? == "stale")
            .then_some(Some("StaleGeneration"));
    }
    let kind = outcome.get("kind")?.as_str()?;
    if kind == "rejected"
        && exact(outcome, &["kind", "reason"])
        && outcome.get("reason")?.as_str()? == "unregistered_enforcers"
    {
        return Some(Some("IntegrityFailure"));
    }
    if enforcers.len() > graph.enforcers {
        return None;
    }
    if kind == "unknown" {
        if !exact(outcome, &["kind", "reason"]) {
            return None;
        }
        let supported = match outcome.get("reason")?.as_str()? {
            "incomplete_inventory" => {
                graph.complete.is_none() || graph.complete == Some(graph.inventory)
            }
            "stale_inventory" => graph
                .complete
                .is_some_and(|complete| complete != graph.inventory),
            "unqualified_inventory" => graph.complete == Some(graph.inventory),
            _ => false,
        };
        return supported.then_some(Some("LowerLayerUnverified"));
    }
    if graph.complete != Some(graph.inventory) {
        return None;
    }
    match kind {
        "verified" => {
            if !exact(outcome, &["kind", "enforcers", "reachable", "edge_visits"])
                || ids(outcome.get("enforcers")?, MAX_CUT_NODES, true)?.as_slice() != enforcers
            {
                return None;
            }
            let reachable = ids(outcome.get("reachable")?, graph.nodes, true)?;
            let visits = positive(outcome.get("edge_visits")?)?;
            if reachable.is_empty()
                || reachable.iter().any(|id| enforcers.contains(id))
                || visits > budget
                || graph.edges == 0
            {
                return None;
            }
            Some(None)
        }
        "bypass" => {
            if !exact(outcome, &["kind", "nodes", "edges"]) {
                return None;
            }
            // This is an ordered path, not a sorted set. Decreasing IDs are
            // valid; duplicated vertices/edges and selected gates are not.
            let nodes = ids(outcome.get("nodes")?, graph.nodes, false)?;
            let edges = ids(outcome.get("edges")?, graph.edges, false)?;
            if nodes.len() < 2
                || edges.len().checked_add(1)? != nodes.len()
                || nodes.iter().any(|id| enforcers.contains(id))
            {
                return None;
            }
            Some(None)
        }
        "unreachable" => {
            if !exact(outcome, &["kind", "sinks"]) {
                return None;
            }
            let sinks = ids(outcome.get("sinks")?, graph.nodes, true)?;
            if sinks.is_empty() || sinks.iter().any(|id| enforcers.contains(id)) {
                return None;
            }
            Some(None)
        }
        "rejected"
            if exact(outcome, &["kind", "reason"])
                && outcome.get("reason")?.as_str()? == "checker_budget_exhausted" =>
        {
            Some(Some("BudgetExhausted"))
        }
        _ => None,
    }
}

fn unknown(value: &Json, reason: &str) -> bool {
    exact(value, &["kind", "reason"])
        && value.get("kind").and_then(Json::as_str) == Some("unknown")
        && value.get("reason").and_then(Json::as_str) == Some(reason)
}

fn ids(value: &Json, limit: usize, sorted: bool) -> Option<Vec<u64>> {
    let values = value.as_array()?;
    if values.len() > limit {
        return None;
    }
    let values: Vec<_> = values.iter().map(positive).collect::<Option<_>>()?;
    if values.iter().copied().collect::<BTreeSet<_>>().len() != values.len()
        || (sorted && values.windows(2).any(|pair| pair[0] >= pair[1]))
    {
        return None;
    }
    Some(values)
}
fn positive(value: &Json) -> Option<u64> {
    decimal(value).filter(|value| *value != 0)
}
fn optional_decimal(value: &Json) -> Option<Option<u64>> {
    if value.is_null() {
        Some(None)
    } else {
        decimal(value).map(Some)
    }
}
fn optional_positive(value: &Json) -> Option<Option<u64>> {
    if value.is_null() {
        Some(None)
    } else {
        positive(value).map(Some)
    }
}

fn native_envelope(envelope: &Json) -> bool {
    [
        ("generation", "SemanticGeneration"),
        ("control_seq", "ControlSequence"),
        ("source_frontiers", "SourceFrontiers"),
        ("budgets_remaining", "RemainingPublicationBudget"),
        ("realized_cost", "RealizedPublicationCost"),
        ("affordances", "Affordances"),
    ]
    .iter()
    .all(|(field, kind)| {
        envelope.get(field).is_some_and(|value| {
            exact(value, &["type", "state", "reason", "would_change_this"])
                && value.get("type").and_then(Json::as_str) == Some(*kind)
                && value.get("state").and_then(Json::as_str) == Some("Unknown")
                && value.get("reason").and_then(Json::as_str) == Some("Unavailable")
                && value
                    .get("would_change_this")
                    .and_then(Json::as_str)
                    .is_some()
        })
    })
}
