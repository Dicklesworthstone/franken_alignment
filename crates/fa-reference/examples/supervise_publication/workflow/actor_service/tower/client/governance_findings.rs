//! Check complete native incident observations without mistaking missing
//! standing-query inputs for a clean control plane.

use super::governance_ledger::{ReportedWindows, read_basis, refused_matches};
use super::hold_diagnosis::{decimal, decimal_text, exact};
use super::{Json, ReadArguments, Scope, TowerRequest, Verb};
use fa_reference::action::Purpose;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::drift::MAX_LISTED_INCIDENTS;
use fa_reference::action::consequence::oversight::credibility::MAX_EVALUATION_CASES;
use fa_reference::address_resolver::Noun;
use fa_reference::round::review::andon::MAX_WINDOWS;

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
    if request.verb != Verb::Findings {
        return Ok(());
    }
    let invalid = || {
        "governance findings changed the configured audience; no later request or retry was sent"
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
    if request.verb != Verb::Findings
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
            "current_eligibility",
            "label_truth",
            "population_calibration",
            "effect_authority",
            field,
        ],
    ) || value.get("schema")?.as_str()? != "fa.governance-findings/1"
        || value.get("operation")?.as_str()? != "findings"
        || value.get("query_address")?.as_str()? != request.address.canonical_string()
        || value.get("disclosure")?.as_str()? != "recorded_governance_accounting"
        || value.get("current_eligibility")?.as_str()? != "not_observed"
        || value.get("label_truth")?.as_str()? != "not_verified"
        || value.get("population_calibration")?.as_str()? != "not_established"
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
                &["credibility_incident", "andon_incidents", "risk_theater"],
            ) || !section(report.get("credibility_incident")?, basis, credibility)
                || !section(report.get("andon_incidents")?, basis, |value| {
                    andon(value, report.get("credibility_incident")?)
                })
                || (report.get("andon_incidents")?.get("state")?.as_str()? == "known"
                    && report.get("credibility_incident")?.get("state")?.as_str()? != "known")
                || !coverage(report.get("risk_theater")?, basis)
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
                && knowledge.get("authority_required")?.as_str()?
                    == "supervisor_governance_ledger" =>
        {
            Some((None, Some("DeniedByPolicy")))
        }
        _ => None,
    }
}

fn section(value: &Json, basis: &Json, check: impl FnOnce(&Json) -> Option<()>) -> bool {
    match value.get("state").and_then(Json::as_str) {
        Some("unknown") => {
            exact(value, &["state", "reason"])
                && value.get("reason").and_then(Json::as_str) == Some("source_not_installed")
        }
        Some("known") => {
            exact(value, &["state", "basis", "value"])
                && value.get("basis") == Some(basis)
                && value
                    .get("value")
                    .is_some_and(|value| check(value).is_some())
        }
        _ => false,
    }
}

const FAMILIES: [&str; 6] = [
    "consequence_drift",
    "andon_closure_mode",
    "roster_churn_near_holds",
    "coverage_erosion",
    "autonomy_inflation",
    "audit_floor_starvation",
];

fn coverage(value: &Json, basis: &Json) -> bool {
    let unanswered = |status: &Json| {
        exact(status, &["state", "reason"])
            && status.get("state").and_then(Json::as_str) == Some("unknown")
            && status.get("reason").and_then(Json::as_str) == Some("lower_layer_unverified")
    };
    // Only this family has a source, and only in a store that watches its reviewers.
    let watched = |name: &str, status: &Json| {
        name == "consequence_drift"
            && status.get("state").and_then(Json::as_str) == Some("known")
            && section(status, basis, |value| drift(value, basis))
    };
    exact(value, &FAMILIES)
        && FAMILIES.iter().all(|name| {
            value
                .get(name)
                .is_some_and(|status| unanswered(status) || watched(name, status))
        })
}

/// An answer of "no drift" with something missing, a drift without an incident or
/// a list that hides how many there are would be good news nobody has checked.
fn drift(value: &Json, basis: &Json) -> Option<()> {
    if !exact(
        value,
        &[
            "policy",
            "answer",
            "missing",
            "incidents_total",
            "incidents",
        ],
    ) {
        return None;
    }
    let policy = value.get("policy")?;
    if !exact(
        policy,
        &[
            "generation",
            "reviews_per_window",
            "minimum_attacks",
            "minimum_allow_increase",
            "minimum_let_through",
        ],
    ) {
        return None;
    }
    let minimum_attacks = decimal(policy.get("minimum_attacks")?)?;
    for name in ["generation", "reviews_per_window", "minimum_attacks"] {
        decimal(policy.get(name)?).filter(|number| *number != 0)?;
    }
    for name in ["minimum_allow_increase", "minimum_let_through"] {
        let rate = policy.get(name)?;
        if !exact(rate, &["numerator", "denominator"])
            || decimal(rate.get("numerator")?)? > decimal(rate.get("denominator")?)?
        {
            return None;
        }
    }
    let gaps = value.get("missing")?.as_array()?;
    let known = [
        "too_few_reviews",
        "too_few_attacks",
        "unjudged_reviews",
        "undecided_reviews",
        "unfinished_reviews",
    ];
    let place = |gap: &Json| {
        let gap = gap.as_str()?;
        known.iter().position(|name| *name == gap)
    };
    let places = gaps.iter().map(place).collect::<Option<Vec<_>>>()?;
    if places.windows(2).any(|pair| pair[0] >= pair[1]) {
        return None;
    }
    let total = decimal(value.get("incidents_total")?)?;
    let plausible = match value.get("answer")?.as_str()? {
        // Drift is reported beside a review that never ended, and beside no other gap.
        "drift" => total > 0 && places.iter().all(|place| *place == known.len() - 1),
        "no_drift" => places.is_empty(),
        "cannot_tell" => !places.is_empty(),
        _ => false,
    };
    let incidents = value.get("incidents")?.as_array()?;
    let listed = u64::try_from(incidents.len()).ok()?;
    if !plausible || listed != total.min(MAX_LISTED_INCIDENTS as u64) {
        return None;
    }
    let revision = decimal(basis.get("journal_revision")?)?;
    let mut before = 0;
    for (number, incident) in (total - listed + 1..).zip(incidents) {
        if !exact(
            incident,
            &[
                "number",
                "noticed_at",
                "latest_at",
                "first_round",
                "last_round",
                "attacks",
                "let_through",
            ],
        ) {
            return None;
        }
        let read = |name: &str| decimal(incident.get(name)?);
        let (noticed, latest) = (read("noticed_at")?, read("latest_at")?);
        let attacks = read("attacks")?;
        read("first_round")?;
        read("last_round")?;
        if read("number")? != number
            || noticed <= before
            || latest < noticed
            || latest > revision
            || attacks < minimum_attacks
            || read("let_through")? > attacks
        {
            return None;
        }
        before = noticed;
    }
    Some(())
}

fn credibility(value: &Json) -> Option<()> {
    if !exact(
        value,
        &[
            "evaluation_scope",
            "ledger_revision",
            "policy_generation",
            "lifetime_false_stops",
            "false_stop_budget",
            "calibration_incident_open",
        ],
    ) {
        return None;
    }
    let scope = value.get("evaluation_scope")?;
    if !exact(scope, &["domain", "stratum", "period"])
        || ["domain", "stratum", "period"].iter().any(|name| {
            scope
                .get(name)
                .and_then(decimal)
                .is_none_or(|value| value == 0)
        })
    {
        return None;
    }
    decimal(value.get("ledger_revision")?)?;
    decimal(value.get("policy_generation")?)?;
    let stops = decimal(value.get("lifetime_false_stops")?)?;
    let budget = decimal(value.get("false_stop_budget")?)?;
    (stops <= MAX_EVALUATION_CASES as u64
        && budget != 0
        && value.get("calibration_incident_open")?.as_bool()? == (stops >= budget))
        .then_some(())
}

fn andon(value: &Json, credibility: &Json) -> Option<()> {
    if !exact(
        value,
        &["deployment", "evaluator", "inspected_windows", "incidents"],
    ) {
        return None;
    }
    let inspected = decimal(value.get("inspected_windows")?)?;
    let incidents = value.get("incidents")?.as_array()?;
    if inspected == 0 || inspected > MAX_WINDOWS as u64 || incidents.len() as u64 > inspected {
        return None;
    }
    let mut observed = ReportedWindows::new(value, credibility)?;
    for incident in incidents {
        if !exact(
            incident,
            &[
                "window",
                "start",
                "end",
                "false_stops_allowed",
                "cost_per_stop",
                "false_stops",
                "total_cost",
                "opened_by_round",
                "support_rounds",
            ],
        ) {
            return None;
        }
        let (budget, count) = observed.window(incident)?;
        let opening = decimal(incident.get("opened_by_round")?)?;
        if count == 0 || count < budget.false_stops_allowed {
            return None;
        }
        let rounds = incident.get("support_rounds")?.as_array()?;
        if rounds.len() as u64 != count {
            return None;
        }
        let mut previous_round = 0;
        let mut opened = false;
        for round in rounds {
            let round = decimal(round)?;
            if round <= previous_round || !observed.round(round) {
                return None;
            }
            previous_round = round;
            opened |= round == opening;
        }
        if !opened {
            return None;
        }
    }
    Some(())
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
