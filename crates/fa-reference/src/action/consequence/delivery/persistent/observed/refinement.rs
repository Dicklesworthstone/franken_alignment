//! A run's allowance for extra evidence, as a choice for a whole history.
use super::journal::Event;
use super::{FileOversight, JournalError};
use crate::action::consequence::delivery::persistent::JournalLimits;
use crate::action::consequence::oversight::refinement::{RefusedRefinement, RunRefinements};

impl FileOversight {
    /// From now on all actions together may use only `allowance` for the extra evidence
    /// that their judges ask for, and none of it goes into the last quarter of the
    /// journal. A round that asks for more ends in a hold. This must be chosen before
    /// the first request, and nothing can change it for this history.
    pub fn limit_refinements(
        &mut self,
        revision: u64,
        allowance: RunRefinements,
    ) -> Result<(), JournalError> {
        self.transact(revision, Event::LimitRefinements(allowance))?;
        Ok(())
    }

    /// The allowance this history was created with, if there is one.
    pub fn refinement_allowance(&self) -> Option<RunRefinements> {
        self.machine.broker.refinement_allowance()
    }

    /// What the extra evidence of all actions adds up to so far.
    pub fn refinements_used(&self) -> RunRefinements {
        self.machine.broker.refinements_used()
    }

    /// Every round whose judges asked for more than the run could afford. A growing
    /// list is the sign of a storm.
    pub fn refused_refinements(&self) -> &[RefusedRefinement] {
        self.machine.broker.refused_refinements()
    }
}

/// The last quarter stays free for what is still open: an answer from the endpoint, a
/// withdrawal, a Stop.
pub(super) fn leaves_journal_room(limits: JournalLimits, events: usize, bytes: usize) -> bool {
    events <= limits.events - limits.events / 4 && bytes <= limits.bytes - limits.bytes / 4
}
