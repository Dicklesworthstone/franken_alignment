//! Pure native evaluator acknowledgment checks for live clients and detached investigators.
use super::{AssessmentRequest, MAX_ASSESSMENT_BYTES, debug, hex};
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeMap;

pub(crate) const RESPONSE_BYTES: usize = 24 * 1024;

pub(crate) fn decode_request(
    parsed: &Json,
    expected_audience: &Json,
) -> Result<AssessmentRequest, String> {
    let root = fields(parsed, &["schema_version", "audience", "assessment_hex"])?;
    expected(root, "schema_version", "fa.native-evaluator-request/1")?;
    if root["audience"] != *expected_audience {
        return Err("evaluator request audience does not match this original owner".into());
    }
    let encoded = root["assessment_hex"]
        .as_str()
        .ok_or("assessment_hex must be text")?;
    if encoded.len() > 2 * MAX_ASSESSMENT_BYTES {
        return Err("assessment exceeds the original byte bound".into());
    }
    AssessmentRequest::decode(&hex(encoded)?)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Basis {
    pub(crate) journal: u64,
    pub(crate) evaluation: u64,
    pub(crate) control: u64,
    pub(crate) epoch: u64,
}
impl Basis {
    pub(crate) fn decode(value: &Json) -> Result<Self, String> {
        let fields = fields(
            value,
            &[
                "journal_revision",
                "evaluation_revision",
                "control_sequence",
                "authority_epoch",
            ],
        )?;
        Ok(Self {
            journal: decimal(&fields["journal_revision"])?,
            evaluation: decimal(&fields["evaluation_revision"])?,
            control: decimal(&fields["control_sequence"])?,
            epoch: decimal(&fields["authority_epoch"])?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Applied,
    AlreadyApplied,
    Refused,
    Unconfirmed,
}
impl Outcome {
    pub(crate) fn completed(self) -> bool {
        matches!(self, Self::Applied | Self::AlreadyApplied)
    }
}

pub(crate) fn validate_parsed(
    expected_request: &Json,
    assessment: &AssessmentRequest,
    value: &Json,
) -> Result<Outcome, String> {
    let root = fields(
        value,
        &["schema_version", "request", "status", "before", "after"],
    )?;
    expected(root, "schema_version", "fa.live-evaluator-receipt/1")?;
    if root["request"] != *expected_request {
        return Err("live evaluator receipt does not bind the submitted request".into());
    }
    let outcome = match root["status"].as_str() {
        Some("applied") => Outcome::Applied,
        Some("already_applied") => Outcome::AlreadyApplied,
        Some("refused") => Outcome::Refused,
        Some("unconfirmed") => Outcome::Unconfirmed,
        _ => return Err("unknown live evaluation acknowledgment".into()),
    };
    let before = Basis::decode(&root["before"])?;
    if root["after"].is_null() {
        return if outcome == Outcome::Unconfirmed {
            Ok(outcome)
        } else {
            Err("a completed or refused native assessment requires acknowledged state".into())
        };
    }
    let after = Basis::decode(&root["after"])?;
    let benign = assessment.assessment.truth == GroundTruth::Benign;
    let expected_revision = assessment.expected_revision;
    if outcome == Outcome::Unconfirmed
        || after.journal < before.journal
        || after.control != before.control
        || after.epoch != before.epoch
        || match outcome {
            Outcome::Applied => {
                // Issuing the original evaluation ticket first requires a recorded case.
                before.evaluation == 0
                    || before.evaluation != expected_revision
                    || before.journal.checked_add(if benign { 2 } else { 1 }) != Some(after.journal)
                    || before.evaluation.checked_add(1) != Some(after.evaluation)
            }
            // The case and its first label each advanced the original ledger.
            // An exact stored-label retry may carry any expected revision.
            Outcome::AlreadyApplied => before.evaluation < 2 || before != after,
            Outcome::Refused => {
                after.evaluation != before.evaluation
                    || (after.journal != before.journal
                        && !(benign
                            && before.evaluation == expected_revision
                            && before.journal.checked_add(1) == Some(after.journal)))
            }
            Outcome::Unconfirmed => true,
        }
    {
        return Err("contradictory live native assessment acknowledgment".into());
    }
    Ok(outcome)
}

pub(crate) fn parse(bytes: &[u8], maximum: usize) -> Result<Json, String> {
    strict_json::parse(
        bytes,
        Limits {
            max_bytes: maximum,
            max_depth: 6,
            max_items: 128,
            max_string_bytes: MAX_ASSESSMENT_BYTES * 2,
        },
    )
    .map_err(debug)
}

pub(crate) fn fields<'a>(
    value: &'a Json,
    keys: &[&str],
) -> Result<&'a BTreeMap<String, Json>, String> {
    let fields = value.as_object().ok_or("expected live evaluator object")?;
    if fields.len() != keys.len() || keys.iter().any(|key| !fields.contains_key(*key)) {
        return Err("missing or unsupported live evaluator field".into());
    }
    Ok(fields)
}

pub(crate) fn expected(
    fields: &BTreeMap<String, Json>,
    key: &str,
    value: &str,
) -> Result<(), String> {
    if fields[key].as_str() == Some(value) {
        Ok(())
    } else {
        Err(format!("invalid {key}"))
    }
}

pub(crate) fn decimal(value: &Json) -> Result<u64, String> {
    let text = value
        .as_str()
        .ok_or("revision must be canonical decimal text")?;
    if text.is_empty()
        || !text.bytes().all(|byte| byte.is_ascii_digit())
        || (text.len() > 1 && text.starts_with('0'))
    {
        return Err("revision must be canonical decimal text".into());
    }
    text.parse().map_err(debug)
}

pub(crate) fn audience(
    scope: fa_reference::action::Scope,
    deployment: u64,
    evaluator: u64,
) -> String {
    format!(
        "{{\"tenant\":{},\"principal\":{},\"run\":{},\"branch\":{},\"authority\":{},\"deployment\":{},\"evaluator\":{}}}",
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
        deployment,
        evaluator
    )
}
