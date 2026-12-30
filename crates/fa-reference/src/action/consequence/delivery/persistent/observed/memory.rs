//! Judges that remember earlier requests, as a choice for a whole history.
use super::journal::Event;
use super::{FileOversight, JournalError};
use crate::Error;
use crate::action::consequence::oversight::CommitteeInput;
use crate::action::consequence::oversight::earlier::{EarlierChoice, EarlierRule};
use crate::action::consequence::oversight::evidence_source::EvidenceSnapshot;

impl FileOversight {
    /// From now on every judge also gets a list of the run's earlier requests,
    /// drawn from this journal by `rule`. It needs the registered file source
    /// and must be chosen before the first request. Nothing can change it or
    /// switch it off again for this history.
    pub fn enable_judge_memory(
        &mut self,
        revision: u64,
        rule: EarlierRule,
    ) -> Result<(), JournalError> {
        self.transact(revision, Event::JudgeMemory(EarlierChoice::new(rule)))?;
        Ok(())
    }

    /// The rule this history was created with, if its judges remember.
    pub fn judge_memory(&self) -> Option<EarlierRule> {
        self.machine.judge_memory()
    }

    /// What the judges of this attempt must be given for one observation of the
    /// source. The list is part of it if the judges remember, and so is a report
    /// about this action.
    pub fn judge_inputs(
        &self,
        attempt: u64,
        capture: &EvidenceSnapshot,
    ) -> Result<CommitteeInput, Error> {
        let action = self.machine.actions.get(&attempt).ok_or(Error::Missing)?;
        let inputs = capture.inputs_for(action, &self.profile.committee)?;
        self.machine.for_judges(attempt, inputs)
    }
}
