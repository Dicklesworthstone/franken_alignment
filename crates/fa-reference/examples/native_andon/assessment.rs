//! One bounded assessment contract shared by offline and live evaluator intake.
//! The caller supplies a label, never a replacement case or a saved score. Only
//! the separately retained native evaluator role can attach it to the original
//! acknowledged review. This module owns no socket, recovery or effect path.

use crate::config::{debug, hex};
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight, credibility::FileIndependentEvaluator,
};
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
#[path = "assessment/wire.rs"]
mod wire;
pub(crate) use wire::{AssessmentRequest, MAX_ASSESSMENT_BYTES};

impl AssessmentRequest {
    /// Preserve the original ticket, label history and native accounting law.
    /// Exact retries do not read a new clock or incur another false-stop charge.
    /// An acknowledged Time before a failed label remains real journal history.
    pub(crate) fn apply(
        &self,
        host: &mut FileOversight,
        evaluator: &FileIndependentEvaluator,
        checkpoint: &mut impl FnMut() -> Result<(), String>,
        clock: &mut impl FnMut() -> Result<ElapsedTick, String>,
    ) -> Result<bool, String> {
        checkpoint()?;
        // A foreign role must refuse before even a benign label's Time event.
        // Numeric scope/case equality does not establish original owner custody.
        evaluator.check_owner(host).map_err(debug)?;
        let ticket = host.evaluation_ticket(self.round).map_err(debug)?;
        let case = ticket.case();
        if !self.binds_case(
            case.round,
            case.attempt,
            case.policy_generation,
            case.congress_generation,
            case.evidence_root,
        ) {
            return Err("assessment does not bind the original applied case".into());
        }
        let repeated =
            host.evaluation_history(self.round).map_err(debug)?.last() == Some(&self.assessment);
        if !repeated {
            if host.credibility_report().map_err(debug)?.revision != self.expected_revision {
                return Err("stale expected evaluation revision".into());
            }
            if self.assessment.truth == GroundTruth::Benign {
                checkpoint()?;
                let tick = clock()?;
                checkpoint()?;
                host.observe_time(host.revision(), tick).map_err(debug)?;
                checkpoint()?;
            }
        }
        let revision = host.revision();
        evaluator
            .assess(host, revision, &ticket, self.assessment)
            .map_err(debug)
    }
}
