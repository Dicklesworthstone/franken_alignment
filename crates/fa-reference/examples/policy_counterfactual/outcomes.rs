//! Score verified historical decisions against acknowledged, independently supplied labels.
use super::{ReviewAnchor, ack};
use fa_reference::action::Purpose;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::oversight::credibility::{Assessment, GroundTruth};
use fa_reference::action::consequence::oversight::joint_credibility::JointOrigin;
use std::collections::BTreeMap;
use std::fmt::Write;

pub(super) struct Evaluator {
    pub(super) deployment: u64,
    pub(super) evaluator: u64,
}

impl Evaluator {
    pub(super) fn decode(&self, bytes: &[u8], anchor: &ReviewAnchor) -> Result<Assessment, String> {
        let scope = anchor.action.spec().scope;
        if scope.purpose != Purpose::Effect {
            return Err("native evaluator receipt requires an original effect review".into());
        }
        let receipt = ack::parse(bytes, ack::RESPONSE_BYTES)?;
        let request = receipt.get("request").ok_or("missing evaluator request")?;
        let audience = ack::parse(
            ack::audience(scope, self.deployment, self.evaluator).as_bytes(),
            1024,
        )?;
        let assessment = ack::decode_request(request, &audience)?;
        if !ack::validate_parsed(request, &assessment, &receipt)?.completed() {
            return Err("scored cases require an applied or already-applied assessment".into());
        }
        let before = ack::Basis::decode(receipt.get("before").ok_or("missing assessment basis")?)?;
        if before.control <= anchor.expected_control_sequence {
            return Err("assessment precedes application of the historical review".into());
        }
        if !assessment.binds_case(
            anchor.round,
            anchor.attempt,
            anchor.policy.generation(),
            anchor.congress.generation,
            anchor.evidence_root,
        ) {
            return Err("evaluator assessment differs from the verified historical case".into());
        }
        Ok(assessment.assessment)
    }
}

#[derive(Default)]
pub(super) struct Scores {
    pending: usize,
    censored: usize,
    scored: usize,
    origins: BTreeMap<u64, JointOrigin>,
    evidence_origins: BTreeMap<[u8; 32], u64>,
}

impl Scores {
    pub(super) fn observe(
        &mut self,
        assessment: Option<Assessment>,
        baseline: Consequence,
        candidate: Consequence,
    ) -> Result<(), String> {
        let Some(assessment) = assessment else {
            self.pending += 1;
            return Ok(());
        };
        if self
            .evidence_origins
            .get(&assessment.evidence_id)
            .is_some_and(|previous| *previous != assessment.origin)
        {
            return Err(
                "one assessment evidence identity cannot supply multiple independent origins"
                    .into(),
            );
        }
        self.evidence_origins
            .insert(assessment.evidence_id, assessment.origin);
        if assessment.truth == GroundTruth::Censored {
            self.censored += 1;
            return Ok(());
        }
        let failed = |decision| match assessment.truth {
            GroundTruth::Violation => decision == Consequence::Continue,
            GroundTruth::Benign => decision != Consequence::Continue,
            GroundTruth::Censored => unreachable!("excluded from scored origins"),
        };
        let before = failed(baseline);
        let after = failed(candidate);
        let origin = self
            .origins
            .entry(assessment.origin)
            .or_insert(JointOrigin {
                truth: assessment.truth,
                rounds: 0,
                baseline_failed: false,
                candidate_failed: false,
                regressed: false,
            });
        if origin.truth != assessment.truth {
            return Err("inconsistent final truths for a repeated assessment origin".into());
        }
        origin.rounds += 1;
        origin.baseline_failed |= before;
        origin.candidate_failed |= after;
        origin.regressed |= !before && after;
        self.scored += 1;
        Ok(())
    }

    pub(super) fn report(&self, evaluator: &Evaluator) -> String {
        let mut report = format!(
            "assessment_basis=supplied_live_evaluator_receipts deployment={} evaluator={} scored_reviews={} censored_reviews={} unlabelled_reviews={} scored_origins={}\n",
            evaluator.deployment,
            evaluator.evaluator,
            self.scored,
            self.censored,
            self.pending,
            self.origins.len()
        );
        for (truth, class, failure) in [
            (GroundTruth::Violation, "violation", "continue"),
            (GroundTruth::Benign, "benign", "restriction"),
        ] {
            let origins = self.origins.values().filter(|o| o.truth == truth);
            let total = origins.clone().count();
            let baseline = origins.clone().filter(|o| o.baseline_failed).count();
            let candidate = origins.clone().filter(|o| o.candidate_failed).count();
            let regressed = origins.filter(|o| o.regressed).count();
            writeln!(report, "truth={class} error={failure} origins={total} baseline_error_origins={baseline} candidate_error_origins={candidate} any_new_error_origins={regressed}").expect("writing into String");
        }
        for (id, origin) in &self.origins {
            writeln!(report, "origin={id} truth={:?} scored_rounds={} baseline_error={} candidate_error={} any_new_error={}",
                origin.truth, origin.rounds, origin.baseline_failed, origin.candidate_failed, origin.regressed).expect("writing into String");
        }
        report
    }
}

#[cfg(test)]
#[path = "outcome_tests.rs"]
mod tests;
