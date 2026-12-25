//! Bounded rendering of historical observations. No policy or outcome reducer.
#[path = "render/forecast.rs"]
mod forecast;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::{
    FileSituationAttempt, FileSituationBasis, FileSituationForecast, FileSituationOrigin,
    FileSituationPage, FileSituationSummary, MAX_SITUATION_PAGE_ATTEMPTS,
};
use fa_reference::action::{ActionState, Purpose};

pub(super) const MAX_PAGE_BYTES: usize = 65_536;

fn optional(value: Option<u64>) -> String {
    value.map_or_else(|| "null".to_owned(), |n| format!("\"{n}\""))
}

pub(super) fn basis(basis: FileSituationBasis) -> String {
    let scope = basis.scope;
    let origin = match basis.origin {
        FileSituationOrigin::AcknowledgedOwner => "acknowledged_owner",
        FileSituationOrigin::CanonicalImage => "canonical_image",
    };
    let purpose = match scope.purpose {
        Purpose::Effect => "effect",
        Purpose::Experiment => "experiment",
    };
    format!(
        concat!(
            "{{\"scope\":{{\"tenant\":\"{}\",\"principal\":\"{}\",\"run\":\"{}\",\"branch\":\"{}\",\"authority\":\"{}\",\"purpose\":\"{}\"}},",
            "\"journal_revision\":\"{}\",\"control_sequence\":\"{}\",\"recorded_at\":{},",
            "\"origin\":\"{}\",\"anchored_through\":{}}}"
        ),
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
        purpose,
        basis.journal_revision,
        basis.control_sequence,
        optional(basis.recorded_at.map(|tick| tick.0)),
        origin,
        optional(basis.anchored_through)
    )
}

pub(super) fn summary(summary: FileSituationSummary) -> String {
    format!(
        concat!(
            "{{\"total_units\":\"{}\",\"available_units\":\"{}\",\"reserved_units\":\"{}\",\"charged_units\":\"{}\",",
            "\"policy_epoch\":\"{}\",\"dispatcher_epoch\":\"{}\",\"suspended\":{},\"stop_recorded\":{},\"executions\":\"{}\",",
            "\"attempts\":\"{}\",\"retained_requests\":\"{}\",\"pending_attempts\":\"{}\",\"unresolved_attempts\":\"{}\",",
            "\"irrecoverably_unknown_attempts\":\"{}\",\"terminal_attempts\":\"{}\"}}"
        ),
        summary.total_units,
        summary.available_units,
        summary.reserved_units,
        summary.charged_units,
        summary.policy_epoch,
        summary.dispatcher_epoch,
        summary.suspended,
        summary.stop_recorded,
        summary.executions,
        summary.attempts,
        summary.retained_requests,
        summary.pending_attempts,
        summary.unresolved_attempts,
        summary.irrecoverably_unknown_attempts,
        summary.terminal_attempts
    )
}

pub(super) fn attempt(row: &FileSituationAttempt, include_request: bool) -> String {
    let t = row.target;
    let request = if include_request {
        format!(",\"external_request\":{}", optional(row.external_request))
    } else {
        String::new()
    };
    format!(
        concat!(
            "{{\"address\":\"{}\",\"attempt\":\"{}\",\"stage\":\"{}\",\"target\":{{",
            "\"adapter\":\"{}\",\"object\":\"{}\",\"contract_version\":\"{}\",",
            "\"expected_version\":\"{}\",\"generation\":\"{}\"}},",
            "\"units\":\"{}\",\"payload_bytes\":\"{}\",\"proposal_policy_epoch\":\"{}\",\"deadline\":\"{}\"{}}}"
        ),
        row.address,
        row.attempt,
        stage(row.stage),
        t.adapter,
        t.object,
        t.contract_version,
        t.expected_version,
        t.generation,
        row.units,
        row.payload_bytes,
        row.proposal_policy_epoch,
        row.deadline.0,
        request
    )
}

/// One forecast projection for ordinary pages and for either comparison cut.
pub(super) fn forecast_at_cut(value: Option<&FileSituationForecast>) -> String {
    value.map_or_else(|| "null".to_owned(), forecast::render)
}

pub(super) fn page(
    page: &FileSituationPage,
    observed: FileSituationBasis,
) -> Result<Vec<u8>, String> {
    if page.attempts.len() > MAX_SITUATION_PAGE_ATTEMPTS {
        return Err("situation page exceeds native entry bound".into());
    }
    // Forecast-bearing pages have a separate closed schema; ordinary output
    // retains its original shape and bytes.
    let (schema, forecast) = match &page.forecast {
        Some(value) => (
            "fa.publication-situation/3",
            format!(",\"forecast\":{}", forecast::render(value)),
        ),
        None => ("fa.publication-situation/1", String::new()),
    };
    let rows: Vec<_> = page
        .attempts
        .iter()
        .map(|row| attempt(row, false))
        .collect();
    let bytes = format!(
        concat!(
            "{{\"schema\":\"{}\",\"operation\":\"situation\",",
            "\"historical\":true,\"current_eligibility\":\"not_observed\",",
            "\"knowledge\":{{\"state\":\"known\",\"basis\":{},\"value\":{{\"summary\":{}{},",
            "\"offset\":\"{}\",\"enumeration_complete\":{},\"attempts\":[{}]}}}}}}\n"
        ),
        schema,
        basis(observed),
        summary(page.summary),
        forecast,
        page.offset,
        page.next.is_none(),
        rows.join(",")
    )
    .into_bytes();
    if bytes.len() > MAX_PAGE_BYTES {
        return Err("situation encoded page exceeds byte bound".into());
    }
    Ok(bytes)
}

fn stage(value: ActionState) -> &'static str {
    match value {
        ActionState::Proposed => "proposed",
        ActionState::Prepared => "prepared",
        ActionState::Reviewing => "reviewing",
        ActionState::Authorized => "authorized",
        ActionState::Dispatching => "dispatching",
        ActionState::Confirmed => "confirmed",
        ActionState::Denied => "denied",
        ActionState::Cancelled => "cancelled",
        ActionState::Unknown => "unknown",
        ActionState::ConfirmedNotExecuted => "confirmed_not_executed",
        ActionState::IrrecoverablyUnknown => "irrecoverably_unknown",
    }
}
