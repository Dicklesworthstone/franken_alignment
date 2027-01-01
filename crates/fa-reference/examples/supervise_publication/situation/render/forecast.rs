//! Exact original statistical evidence under the enclosing situation basis.
//! No calibration, intent, new error allocation or effect permission is inferred.
use fa_reference::Error;
use fa_reference::action::consequence::delivery::StopReceipt;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::FileSituationForecast;
use fa_reference::action::consequence::oversight::consistency::{
    ConsistencyEventDomain, ConsistencyStopCause, ConsistencyStopIncident, ConsistencyStopPolicy,
};

pub(super) fn render(forecast: &FileSituationForecast) -> String {
    let snapshot = &forecast.consistency;
    let evidence = &snapshot.evidence;
    let alpha = evidence.alpha();
    format!(
        concat!(
            "{{\"journal_revision\":\"{}\",\"event_domain\":{},\"prediction_jobs\":\"{}\",\"max_predictions\":\"{}\",",
            "\"evidence\":{{\"lifetime_alpha\":{{\"numerator\":\"{}\",\"denominator\":\"{}\"}},",
            "\"samples\":\"{}\",\"first_crossing\":{},",
            "\"likelihood_ratio\":{{\"encoding\":\"little_endian_u64_words\",\"numerator\":[{}],\"denominator\":[{}]}},",
            "\"calibration\":\"not_established\"}},",
            "\"pending_attempt\":{},\"pending_request\":{},\"coverage_lost\":{},",
            "\"terminal_stop_policy\":{},\"terminal_stop_incident\":{}}}"
        ),
        snapshot.journal_revision,
        domain(forecast.event_domain),
        forecast.prediction_jobs,
        forecast.max_predictions,
        alpha.numerator(),
        alpha.denominator(),
        evidence.samples(),
        optional(evidence.first_crossing()),
        words(evidence.numerator_words()),
        words(evidence.denominator_words()),
        optional(snapshot.pending_attempt),
        optional(forecast.pending_request),
        snapshot.coverage_lost,
        forecast
            .terminal_stop_policy
            .map_or_else(|| "null".to_owned(), policy),
        forecast
            .terminal_stop_incident
            .as_ref()
            .map_or_else(|| "null".to_owned(), incident)
    )
}

fn optional(value: Option<impl ToString>) -> String {
    value.map_or_else(
        || "null".to_owned(),
        |value| format!("\"{}\"", value.to_string()),
    )
}

// The native fixed 129-word representation is retained in full. Decimal strings
// preserve every u64 in clients that cannot represent all integers as JSON numbers.
fn words(values: &[u64]) -> String {
    values
        .iter()
        .map(|value| format!("\"{value}\""))
        .collect::<Vec<_>>()
        .join(",")
}

fn domain(value: ConsistencyEventDomain) -> String {
    match value {
        ConsistencyEventDomain::PayloadPrefix => "{\"kind\":\"payload_prefix\"}".to_owned(),
        ConsistencyEventDomain::StreamMessagePrefix(profile) => format!(
            concat!(
                "{{\"kind\":\"stream_message_prefix\",\"stream\":{{\"id\":\"{}\",\"generation\":\"{}\",",
                "\"max_messages\":\"{}\",\"max_message_bytes\":\"{}\",\"max_stream_bytes\":\"{}\"}}}}"
            ),
            profile.id(),
            profile.generation(),
            profile.max_messages(),
            profile.max_message_bytes(),
            profile.max_stream_bytes()
        ),
    }
}

fn policy(value: ConsistencyStopPolicy) -> String {
    format!(
        "{{\"id\":\"{}\",\"generation\":\"{}\",\"operation\":\"{}\"}}",
        value.id(),
        value.generation(),
        value.operation()
    )
}

fn incident(value: &ConsistencyStopIncident) -> String {
    let cause = match value.cause {
        ConsistencyStopCause::ThresholdCrossed { first_sample } => {
            format!("{{\"kind\":\"threshold_crossed\",\"first_sample\":\"{first_sample}\"}}")
        }
        ConsistencyStopCause::CoverageLost => "{\"kind\":\"coverage_lost\"}".to_owned(),
    };
    format!(
        concat!(
            "{{\"policy\":{},\"cause\":{},\"event_domain\":{},\"actor_revision\":\"{}\",",
            "\"observed_samples\":\"{}\",\"prediction_jobs\":\"{}\",\"pending_attempt\":{},",
            "\"coverage_lost\":{},\"receipt\":{},\"last_stop_error\":{}}}"
        ),
        policy(value.policy),
        cause,
        domain(value.event_domain),
        value.actor_revision,
        value.observed_samples,
        value.prediction_jobs,
        optional(value.pending_attempt),
        value.coverage_lost,
        value
            .receipt
            .as_ref()
            .map_or_else(|| "null".to_owned(), receipt),
        value.last_stop_error.map_or_else(
            || "null".to_owned(),
            |value| format!("\"{}\"", error(value))
        )
    )
}

fn receipt(value: &StopReceipt) -> String {
    let request = value.request();
    format!(
        concat!(
            "{{\"operation\":\"{}\",\"expected_control_sequence\":\"{}\",\"expected_authority_epoch\":\"{}\",",
            "\"control_sequence\":\"{}\",\"revocation_floor\":\"{}\",\"dispatcher_epoch\":\"{}\",",
            "\"cancelled_attempts\":\"{}\",\"refunded_units\":\"{}\"}}"
        ),
        request.operation,
        request.expected_control_sequence,
        request.expected_authority_epoch,
        value.control_sequence(),
        value.revocation_floor(),
        value.dispatcher_epoch(),
        value.cancelled().len(),
        value.refunded_units()
    )
}

fn error(value: Error) -> &'static str {
    match value {
        Error::InvalidInput => "invalid_input",
        Error::Incomplete => "incomplete",
        Error::Limit => "limit",
        Error::Overflow => "overflow",
        Error::Duplicate => "duplicate",
        Error::Missing => "missing",
        Error::WrongState => "wrong_state",
        Error::Stale => "stale",
        Error::Binding => "binding",
        Error::OldFormat => "old_format",
        Error::OtherDecision => "other_decision",
    }
}
