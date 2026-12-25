//! Validate original logical-work observations without converting counters into
//! currency, latency, a complete overhead ratio or current effect authority.

use super::governance_ledger::{read_basis, refused_matches};
use super::hold_diagnosis::{decimal, decimal_text, exact};
use super::{Json, ReadArguments, Scope, TowerRequest, Verb};
use fa_reference::action::Purpose;
use fa_reference::address_resolver::Noun;

pub(super) fn matches(value: &Json, request: &TowerRequest, envelope: &Json) -> bool {
    let Some((_, reason)) = validate(value, request) else {
        return false;
    };
    let expected_missing = Json::Array(if reason.is_some() {
        vec![Json::String(request.address.canonical_string())]
    } else {
        Vec::new()
    });
    native_envelope(envelope)
        && envelope.get("missing") == Some(&expected_missing)
        && envelope.get("would_change_this") == Some(&expected_missing)
        && envelope.get("status").and_then(Json::as_str)
            == Some(if reason.is_some() { "error" } else { "ok" })
        && envelope.get("retry_safe").and_then(Json::as_bool) == Some(true)
        && match reason {
            Some(reason) => envelope.get("reason_code").and_then(Json::as_str) == Some(reason),
            None => envelope.get("reason_code").is_some_and(Json::is_null),
        }
}

pub(super) fn check_profile(
    parsed: &Json,
    request: &TowerRequest,
    scope: Scope,
) -> Result<(), String> {
    if request.verb != Verb::Cost {
        return Ok(());
    }
    let invalid = || {
        "logical cost changed the configured audience; no later request or retry was sent"
            .to_owned()
    };
    if scope.purpose != Purpose::Effect
        || request.address.kind != Noun::Run
        || request.address.tenant != scope.tenant.to_string()
        || request.address.id != scope.run.to_string()
    {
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
    Ok(())
}

fn validate(value: &Json, request: &TowerRequest) -> Option<(Option<Scope>, Option<&'static str>)> {
    if request.verb != Verb::Cost
        || request.arguments != ReadArguments::None
        || request.address.kind != Noun::Run
        || request.address.generation == Some(0)
        || decimal_text(&request.address.tenant)? == 0
        || decimal_text(&request.address.id)? == 0
    {
        return None;
    }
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
            "effect_authority",
            field,
        ],
    ) || value.get("schema")?.as_str()? != "fa.cost/1"
        || value.get("operation")?.as_str()? != "cost"
        || value.get("query_address")?.as_str()? != request.address.canonical_string()
        || value.get("disclosure")?.as_str()? != "recorded_logical_cost"
        || value.get("effect_authority")?.as_bool()?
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
            let scope = read_basis(basis, request)?;
            let report = knowledge.get("value")?;
            if !exact(
                report,
                &[
                    "numerical",
                    "physical_latency",
                    "currency",
                    "control_overhead",
                ],
            ) || !numerical(report.get("numerical")?, basis)
                || !unobserved(report.get("physical_latency")?)
                || !unobserved(report.get("currency")?)
                || !unobserved(report.get("control_overhead")?)
            {
                return None;
            }
            Some((Some(scope), None))
        }
        "unknown"
            if exact(knowledge, &["state", "reason"])
                && knowledge.get("reason")?.as_str()? == "controller_unavailable" =>
        {
            Some((None, Some("LowerLayerUnverified")))
        }
        "withheld"
            if exact(knowledge, &["state", "authority_required"])
                && knowledge.get("authority_required")?.as_str()? == "supervisor_cost" =>
        {
            Some((None, Some("DeniedByPolicy")))
        }
        _ => None,
    }
}

fn unobserved(value: &Json) -> bool {
    exact(value, &["state", "reason"])
        && value.get("state").and_then(Json::as_str) == Some("unknown")
        && value.get("reason").and_then(Json::as_str) == Some("not_observed")
}

fn numerical(value: &Json, basis: &Json) -> bool {
    match value.get("state").and_then(Json::as_str) {
        Some("unknown") => {
            exact(value, &["state", "reason"])
                && value.get("reason").and_then(Json::as_str)
                    == Some("numerical_source_not_installed")
        }
        Some("known") => {
            exact(value, &["state", "basis", "value"])
                && value.get("basis") == Some(basis)
                && value
                    .get("value")
                    .is_some_and(|value| numerical_value(value).is_some())
        }
        _ => false,
    }
}

fn numerical_value(value: &Json) -> Option<()> {
    for name in [
        "actor_revision",
        "position",
        "sampled_draws",
        "cache_bytes",
        "sampler_bytes",
    ] {
        decimal(value.get(name)?)?;
    }
    match value.get("profile")?.as_str()? {
        "decoder" => {
            if !exact(
                value,
                &[
                    "profile",
                    "actor_revision",
                    "position",
                    "sampled_draws",
                    "cache_bytes",
                    "sampler_bytes",
                    "numerical_scope",
                    "monitoring_scope",
                    "numerical",
                    "monitoring",
                ],
            ) || value.get("numerical_scope")?.as_str()? != "cumulative_including_recovery"
                || value.get("monitoring_scope")?.as_str()? != "cumulative_including_recovery"
            {
                return None;
            }
            decoder_work(value.get("numerical")?)?;
            numeric_fields(
                value.get("monitoring")?,
                &[
                    "frame_reviews",
                    "encoded_bytes",
                    "probe_coordinates",
                    "codec_coordinates",
                ],
            )?;
        }
        "learned" => {
            if !exact(
                value,
                &[
                    "profile",
                    "actor_revision",
                    "position",
                    "sampled_draws",
                    "cache_bytes",
                    "sampler_bytes",
                    "work_scope",
                    "telemetry_scope",
                    "cumulative_scope",
                    "work",
                    "telemetry",
                    "cumulative_work",
                    "cumulative_telemetry",
                ],
            ) || value.get("work_scope")?.as_str()? != "active_timeline"
                || value.get("telemetry_scope")?.as_str()? != "active_timeline"
                || value.get("cumulative_scope")?.as_str()? != "including_abandoned_continuations"
            {
                return None;
            }
            generation_work(value.get("work")?)?;
            generation_work(value.get("cumulative_work")?)?;
            telemetry(value.get("telemetry")?)?;
            telemetry(value.get("cumulative_telemetry")?)?;
        }
        _ => return None,
    }
    Some(())
}

fn numeric_fields(value: &Json, fields: &[&str]) -> Option<()> {
    if !exact(value, fields) {
        return None;
    }
    for name in fields {
        decimal(value.get(name)?)?;
    }
    Some(())
}

fn decoder_work(value: &Json) -> Option<()> {
    numeric_fields(
        value,
        &[
            "tokens",
            "matrix_products",
            "attention_products",
            "attention_exponentials",
            "normalization_coordinates",
            "rotary_pairs",
            "gate_coordinates",
            "cache_values_appended",
        ],
    )
}

fn generation_work(value: &Json) -> Option<()> {
    if !exact(
        value,
        &[
            "admitted_tokens",
            "reserved_decoder_products",
            "sampling_attempts",
            "reserved_vocabulary_scores",
            "accepted_decoder",
        ],
    ) {
        return None;
    }
    for name in [
        "admitted_tokens",
        "reserved_decoder_products",
        "sampling_attempts",
        "reserved_vocabulary_scores",
    ] {
        decimal(value.get(name)?)?;
    }
    decoder_work(value.get("accepted_decoder")?)
}

fn telemetry(value: &Json) -> Option<()> {
    numeric_fields(
        value,
        &[
            "compression_source_values",
            "compression_encoded_bytes",
            "compression_work_units",
            "source_check_values",
            "source_check_encoded_bytes",
            "source_check_reconstruction_products",
            "monitor_encoded_bytes",
            "monitor_probe_coordinates",
            "monitor_reconstruction_products",
            "monitor_materialized_values",
            "monitor_refinements",
        ],
    )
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
