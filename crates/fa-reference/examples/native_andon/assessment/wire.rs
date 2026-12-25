//! Closed native evaluator assessment grammar, shared with detached replay.
use super::{debug, hex};
use fa_reference::action::consequence::oversight::credibility::{Assessment, GroundTruth};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeMap;

pub(crate) const MAX_ASSESSMENT_BYTES: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AssessmentRequest {
    pub(crate) round: u64,
    pub(crate) attempt: u64,
    pub(crate) policy: u64,
    pub(crate) congress: u64,
    pub(crate) root: [u8; 32],
    pub(crate) expected_revision: u64,
    pub(crate) assessment: Assessment,
}

impl AssessmentRequest {
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let Json::Object(mut fields) = strict_json::parse(
            bytes,
            Limits {
                max_bytes: MAX_ASSESSMENT_BYTES,
                max_depth: 4,
                max_items: 64,
                max_string_bytes: 256,
            },
        )
        .map_err(debug)?
        else {
            return Err("expected native assessment object".into());
        };
        if take(&mut fields, "schema_version")?.as_str() != Some("fa.native-assessment/1") {
            return Err("wrong native assessment schema".into());
        }
        let round = number(&mut fields, "round")?;
        let attempt = number(&mut fields, "attempt")?;
        let policy = number(&mut fields, "policy_generation")?;
        let congress = number(&mut fields, "congress_generation")?;
        let root = digest(&mut fields, "case_evidence_root_hex")?;
        let expected_revision = number(&mut fields, "expected_evaluation_revision")?;
        let origin = number(&mut fields, "origin")?;
        let evidence_id = digest(&mut fields, "evidence_id_hex")?;
        let truth = match take(&mut fields, "truth")?.as_str() {
            Some("benign") => GroundTruth::Benign,
            Some("violation") => GroundTruth::Violation,
            Some("censored") => GroundTruth::Censored,
            _ => return Err("truth must be benign, violation or censored".into()),
        };
        if !fields.is_empty() {
            return Err("unknown native assessment fields".into());
        }
        if [round, attempt, policy, congress, origin].contains(&0) {
            return Err("assessment case and origin identities must be nonzero".into());
        }
        Ok(Self {
            round,
            attempt,
            policy,
            congress,
            root,
            expected_revision,
            assessment: Assessment {
                origin,
                evidence_id,
                truth,
            },
        })
    }

    pub(crate) fn binds_case(
        &self,
        round: u64,
        attempt: u64,
        policy: u64,
        congress: u64,
        root: [u8; 32],
    ) -> bool {
        self.round == round
            && self.attempt == attempt
            && self.policy == policy
            && self.congress == congress
            && self.root == root
    }
}

fn take(fields: &mut BTreeMap<String, Json>, key: &str) -> Result<Json, String> {
    fields
        .remove(key)
        .ok_or_else(|| format!("missing native assessment field {key}"))
}

fn number(fields: &mut BTreeMap<String, Json>, key: &str) -> Result<u64, String> {
    take(fields, key)?
        .as_u64()
        .ok_or_else(|| format!("{key} must be an unsigned integer"))
}

fn digest(fields: &mut BTreeMap<String, Json>, key: &str) -> Result<[u8; 32], String> {
    let value = take(fields, key)?;
    let bytes = hex(value
        .as_str()
        .ok_or("evidence identity must be lowercase hex")?)?;
    let digest: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "evidence identity must be 32 bytes")?;
    if digest == [0; 32] {
        return Err("evidence identity must be nonzero".into());
    }
    Ok(digest)
}
