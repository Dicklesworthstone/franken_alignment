//! Validate the bounded forecast projection, retaining it under ONE native cut.
//! Wire validation does not establish calibration or independently replay evidence.
use super::{INVALID, Json, nonzero, number, object, optional_number};
use fa_reference::action::consequence::activation::consistency::{
    ErrorBudget, LIKELIHOOD_WORDS, LikelihoodEvidence, MAX_SAMPLES,
};

pub(super) fn check(value: &Json, basis: &Json, summary: &Json) -> Result<(), String> {
    let forecast = object(
        value,
        &[
            "journal_revision",
            "event_domain",
            "evidence",
            "prediction_jobs",
            "max_predictions",
            "pending_attempt",
            "pending_request",
            "coverage_lost",
            "terminal_stop_policy",
            "terminal_stop_incident",
        ],
    )?;
    if number(&forecast["journal_revision"])?
        != number(basis.get("journal_revision").ok_or(INVALID)?)?
    {
        return Err(INVALID.into());
    }
    domain(&forecast["event_domain"])?;
    let jobs = number(&forecast["prediction_jobs"])?;
    let maximum = nonzero(&forecast["max_predictions"])?;
    if jobs > maximum || maximum > MAX_SAMPLES as u64 {
        return Err(INVALID.into());
    }
    let evidence = object(
        &forecast["evidence"],
        &[
            "lifetime_alpha",
            "samples",
            "first_crossing",
            "likelihood_ratio",
            "calibration",
        ],
    )?;
    let alpha = object(&evidence["lifetime_alpha"], &["numerator", "denominator"])?;
    let alpha = ErrorBudget::new(number(&alpha["numerator"])?, number(&alpha["denominator"])?)
        .map_err(|_| INVALID)?;
    if evidence["calibration"].as_str() != Some("not_established") {
        return Err(INVALID.into());
    }
    let samples = number(&evidence["samples"])?;
    let crossing = optional_positive(&evidence["first_crossing"])?;
    if samples > jobs {
        return Err(INVALID.into());
    }
    let ratio = object(
        &evidence["likelihood_ratio"],
        &["encoding", "numerator", "denominator"],
    )?;
    if ratio["encoding"].as_str() != Some("little_endian_u64_words") {
        return Err(INVALID.into());
    }
    LikelihoodEvidence::check_projection(
        alpha,
        samples as usize, // bounded above by jobs <= MAX_SAMPLES
        crossing
            .map(usize::try_from)
            .transpose()
            .map_err(|_| INVALID)?,
        words(&ratio["numerator"])?,
        words(&ratio["denominator"])?,
    )
    .map_err(|_| INVALID)?;
    optional_positive(&forecast["pending_attempt"])?;
    optional_positive(&forecast["pending_request"])?;
    let coverage_lost = forecast["coverage_lost"].as_bool().ok_or(INVALID)?;
    let policy_value = &forecast["terminal_stop_policy"];
    if !policy_value.is_null() {
        policy(policy_value)?;
    }
    let incident_value = &forecast["terminal_stop_incident"];
    if !incident_value.is_null() {
        let incident = object(
            incident_value,
            &[
                "policy",
                "cause",
                "event_domain",
                "actor_revision",
                "observed_samples",
                "prediction_jobs",
                "pending_attempt",
                "coverage_lost",
                "receipt",
                "last_stop_error",
            ],
        )?;
        let incident_samples = number(&incident["observed_samples"])?;
        let incident_jobs = number(&incident["prediction_jobs"])?;
        if policy_value.is_null()
            || &incident["policy"] != policy_value
            || incident["event_domain"] != forecast["event_domain"]
            || incident_samples > samples
            || incident_jobs > jobs
            || incident_samples > incident_jobs
        {
            return Err(INVALID.into());
        }
        number(&incident["actor_revision"])?;
        optional_positive(&incident["pending_attempt"])?;
        let incident_lost_coverage = incident["coverage_lost"].as_bool().ok_or(INVALID)?;
        if incident_lost_coverage && !coverage_lost {
            return Err(INVALID.into());
        }
        let cause = &incident["cause"];
        match cause.get("kind").and_then(Json::as_str) {
            Some("threshold_crossed") => {
                let cause = object(cause, &["kind", "first_sample"])?;
                let first = nonzero(&cause["first_sample"])?;
                if Some(first) != crossing || first > incident_samples {
                    return Err(INVALID.into());
                }
            }
            Some("coverage_lost")
                if incident_lost_coverage
                    && crossing.is_none_or(|first| first > incident_samples) =>
            {
                object(cause, &["kind"])?;
            }
            _ => return Err(INVALID.into()),
        }
        let receipt_value = &incident["receipt"];
        if !receipt_value.is_null() {
            let receipt = object(
                receipt_value,
                &[
                    "operation",
                    "expected_control_sequence",
                    "expected_authority_epoch",
                    "control_sequence",
                    "revocation_floor",
                    "dispatcher_epoch",
                    "cancelled_attempts",
                    "refunded_units",
                ],
            )?;
            for value in receipt.values() {
                number(value)?;
            }
            nonzero(&receipt["operation"])?;
            // Recovery may advance the enclosing sequences and epochs. The
            // original local Stop must still be visible in this captured cut,
            // including when an earlier independent Stop supplied the receipt.
            let sequence = number(&receipt["control_sequence"])?;
            let floor = number(&receipt["revocation_floor"])?;
            let dispatcher = nonzero(&receipt["dispatcher_epoch"])?;
            if summary.get("stop_recorded").and_then(Json::as_bool) != Some(true)
                || number(&receipt["expected_control_sequence"])?.checked_add(1) != Some(sequence)
                || number(&receipt["expected_authority_epoch"])? >= floor
                || sequence > number(basis.get("control_sequence").ok_or(INVALID)?)?
                || floor > number(summary.get("policy_epoch").ok_or(INVALID)?)?
                || dispatcher > number(summary.get("dispatcher_epoch").ok_or(INVALID)?)?
            {
                return Err(INVALID.into());
            }
        }
        let error = &incident["last_stop_error"];
        if receipt_value.is_null() == error.is_null() {
            return Err(INVALID.into());
        }
        if !error.is_null()
            && !matches!(
                error.as_str(),
                Some(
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
            )
        {
            return Err(INVALID.into());
        }
    }
    Ok(())
}

fn optional_positive(value: &Json) -> Result<Option<u64>, String> {
    let result = optional_number(value)?;
    if result == Some(0) {
        return Err(INVALID.into());
    }
    Ok(result)
}

fn words(value: &Json) -> Result<[u64; LIKELIHOOD_WORDS], String> {
    let words = value.as_array().ok_or(INVALID)?;
    if words.len() != LIKELIHOOD_WORDS {
        return Err(INVALID.into());
    }
    let mut decoded = [0; LIKELIHOOD_WORDS];
    for (out, word) in decoded.iter_mut().zip(words) {
        *out = number(word)?;
    }
    Ok(decoded)
}

fn policy(value: &Json) -> Result<(), String> {
    for value in object(value, &["id", "generation", "operation"])?.values() {
        nonzero(value)?;
    }
    Ok(())
}

fn domain(value: &Json) -> Result<(), String> {
    match value.get("kind").and_then(Json::as_str) {
        Some("payload_prefix") => {
            object(value, &["kind"])?;
        }
        Some("stream_message_prefix") => {
            let domain = object(value, &["kind", "stream"])?;
            let stream = object(
                &domain["stream"],
                &[
                    "id",
                    "generation",
                    "max_messages",
                    "max_message_bytes",
                    "max_stream_bytes",
                ],
            )?;
            for value in stream.values() {
                nonzero(value)?;
            }
            if number(&stream["max_message_bytes"])? > number(&stream["max_stream_bytes"])? {
                return Err(INVALID.into());
            }
        }
        _ => return Err(INVALID.into()),
    }
    Ok(())
}
