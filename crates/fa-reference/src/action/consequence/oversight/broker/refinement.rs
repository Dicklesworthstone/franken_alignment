//! One allowance for all the extra evidence that the judges of a run may ask for.
//!
//! Every action has its own refinement budget. An actor whose actions all look
//! borderline could still make its judges ask for more so often that the actions
//! together use up what the run may record. After that nothing could be reviewed any
//! more, not even a harmless action. The allowance stops such a storm earlier: a round
//! whose judges ask for more than is left ends in a hold, and the refusal is recorded.
use super::{MAX_CAPTURED_INPUT_BYTES, MAX_OBSERVED_ROUNDS, ObservedReview, OversightBroker};
use crate::Error;
use crate::action::ElapsedTick;
use crate::action::consequence::oversight::sidecar::{
    SidecarCongressWork, SidecarRefinementOutcome,
};

/// An allowance is at most half of what a run may record, so the first look at every
/// action always keeps the other half.
pub const MAX_RUN_REFINEMENTS: usize = MAX_OBSERVED_ROUNDS / 2;
pub const MAX_RUN_REFINED_BYTES: usize = MAX_CAPTURED_INPUT_BYTES / 2;

/// The refinements of all actions of a run together, as an allowance or as what was used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunRefinements {
    /// How often judges got one more piece of evidence.
    pub refinements: usize,
    /// The bytes of these pieces, each counted once.
    pub residual_bytes: usize,
    /// The bytes of the complete inputs with them, counted for every judge.
    pub committee_bytes: usize,
}
impl RunRefinements {
    /// Whether this can be a run's allowance.
    pub fn check(self) -> Result<(), Error> {
        if self.refinements == 0 || self.residual_bytes == 0 || self.committee_bytes == 0 {
            return Err(Error::InvalidInput);
        }
        if self.fits(Self {
            refinements: MAX_RUN_REFINEMENTS,
            residual_bytes: MAX_RUN_REFINED_BYTES,
            committee_bytes: MAX_RUN_REFINED_BYTES,
        }) {
            Ok(())
        } else {
            Err(Error::Limit)
        }
    }
    fn fits(self, allowance: Self) -> bool {
        self.refinements <= allowance.refinements
            && self.residual_bytes <= allowance.residual_bytes
            && self.committee_bytes <= allowance.committee_bytes
    }
}

/// Judges asked for more evidence and the run could not afford it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefusedRefinement {
    pub attempt: u64,
    pub round: u64,
    pub at: ElapsedTick,
}

#[derive(Debug, Default)]
pub(super) struct RefinementState {
    allowance: Option<RunRefinements>,
    used: RunRefinements,
    refused: Vec<RefusedRefinement>,
}

impl OversightBroker {
    /// Choose the run's allowance before its first action. It cannot be changed or
    /// taken back. Without one, only the limits of the whole record apply.
    pub fn limit_refinements(&mut self, allowance: RunRefinements) -> Result<(), Error> {
        if self.refinement.allowance.is_some() {
            return Err(Error::Duplicate);
        }
        if !self.inputs.is_empty() || !self.started_rounds.is_empty() {
            return Err(Error::WrongState);
        }
        allowance.check()?;
        self.refinement.allowance = Some(allowance);
        Ok(())
    }
    pub fn refinement_allowance(&self) -> Option<RunRefinements> {
        self.refinement.allowance
    }
    pub fn refinements_used(&self) -> RunRefinements {
        self.refinement.used
    }
    /// Every round whose request for more evidence the run could not afford.
    pub fn refused_refinements(&self) -> &[RefusedRefinement] {
        &self.refinement.refused
    }

    /// What the run has used once this refinement is recorded, or `None` if it cannot
    /// afford it. `before` and `after` are the totals of its action.
    pub(super) fn affordable_refinement(
        &self,
        before: SidecarCongressWork,
        after: SidecarCongressWork,
    ) -> Option<RunRefinements> {
        let committee_bytes = after.committee_bytes.checked_sub(before.committee_bytes)?;
        let residual_bytes = after.residual_bytes.checked_sub(before.residual_bytes)?;
        if self.captured_bytes.checked_add(committee_bytes)? > MAX_CAPTURED_INPUT_BYTES {
            return None;
        }
        let used = self.refinement.used;
        let next = RunRefinements {
            refinements: used.refinements.checked_add(1)?,
            residual_bytes: used.residual_bytes.checked_add(residual_bytes)?,
            committee_bytes: used.committee_bytes.checked_add(committee_bytes)?,
        };
        // Evidence without a round left to judge it would be bought for nothing. An
        // older history without an allowance may hold such a purchase and must replay.
        let affordable = self.refinement.allowance.is_none_or(|allowance| {
            next.fits(allowance) && self.started_rounds.len() < MAX_OBSERVED_ROUNDS
        });
        affordable.then_some(next)
    }

    pub(super) fn refinement_bought(&mut self, used: RunRefinements) {
        self.refinement.used = used;
    }

    /// The judges stay undecided, so the round can still end, and it ends in a hold.
    pub(super) fn refuse_refinement(
        &mut self,
        review: &ObservedReview,
    ) -> SidecarRefinementOutcome {
        let refused = RefusedRefinement {
            attempt: review.attempt,
            round: review.policy.replay_archive().anchor.round,
            at: review.completed_at,
        };
        if !self.refinement.refused.contains(&refused) {
            self.refinement.refused.push(refused);
        }
        SidecarRefinementOutcome::BudgetExhausted {
            members: review.abstained().to_vec(),
        }
    }
}
