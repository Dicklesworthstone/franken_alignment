//! Same closed assessment request; distinct live acknowledgment without a
//! fabricated recovery Fence or an assertion that independent custody was saved.
#[path = "protocol/case.rs"]
pub(crate) mod case;
#[path = "protocol/cases.rs"]
pub(crate) mod cases;
#[path = "protocol/pending.rs"]
pub(crate) mod pending;

use super::{
    Settings,
    assessment::{AssessmentRequest, MAX_ASSESSMENT_BYTES},
};
use crate::config::{debug, hex};
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::strict_json::Json;
#[path = "protocol/ack.rs"]
mod ack;
pub(super) use ack::{Basis, Outcome, RESPONSE_BYTES};
use ack::{decimal, expected, fields, parse};

pub(super) const REQUEST_BYTES: usize = 20 * 1024;

pub(super) struct Request {
    pub(super) wire: Vec<u8>,
    pub(super) parsed: Json,
    pub(super) assessment: AssessmentRequest,
}
impl Request {
    pub(super) fn prepare(settings: &Settings, bytes: &[u8]) -> Result<Self, String> {
        AssessmentRequest::decode(bytes)?;
        let encoded: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        let wire = format!(
            "{{\"schema_version\":\"fa.native-evaluator-request/1\",\"audience\":{},\"assessment_hex\":\"{encoded}\"}}",
            audience(settings)
        );
        Self::accept(settings, wire.as_bytes())
    }

    pub(super) fn accept(settings: &Settings, wire: &[u8]) -> Result<Self, String> {
        let parsed = parse(wire, REQUEST_BYTES)?;
        let expected_audience = parse(audience(settings).as_bytes(), REQUEST_BYTES)?;
        let assessment = ack::decode_request(&parsed, &expected_audience)?;
        Ok(Self {
            wire: wire.to_vec(),
            parsed,
            assessment,
        })
    }
}

impl Basis {
    pub(super) fn observe(host: &FileOversight) -> Result<Self, String> {
        let report = host.credibility_report().map_err(debug)?;
        let state = host.inspect();
        Ok(Self {
            journal: host.revision(),
            evaluation: report.revision,
            control: state.control.sequence,
            epoch: state.control.ledger.epoch,
        })
    }

    fn json(self) -> String {
        format!(
            "{{\"journal_revision\":\"{}\",\"evaluation_revision\":\"{}\",\"control_sequence\":\"{}\",\"authority_epoch\":\"{}\"}}",
            self.journal, self.evaluation, self.control, self.epoch
        )
    }
}

impl Outcome {
    fn name(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::AlreadyApplied => "already_applied",
            Self::Refused => "refused",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}

pub(super) fn receipt(
    request: &Request,
    outcome: Outcome,
    before: Basis,
    after: Option<Basis>,
) -> Result<Vec<u8>, String> {
    let after = after.map_or_else(|| "null".to_owned(), Basis::json);
    let wire = format!("{{\"schema_version\":\"fa.live-evaluator-receipt/1\",\"request\":{},\"status\":\"{}\",\"before\":{},\"after\":{after}}}",
        std::str::from_utf8(&request.wire).map_err(debug)?, outcome.name(), before.json()).into_bytes();
    validate(request, &wire)?;
    Ok(wire)
}

pub(super) fn validate(expected_request: &Request, wire: &[u8]) -> Result<Outcome, String> {
    let value = parse(wire, RESPONSE_BYTES)?;
    ack::validate_parsed(
        &expected_request.parsed,
        &expected_request.assessment,
        &value,
    )
}

fn audience(settings: &Settings) -> String {
    ack::audience(settings.scope, settings.deployment, settings.evaluator_id)
}
