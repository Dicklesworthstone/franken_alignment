//! Replays the report rules and every report through the original broker.
use super::{Machine, Transition};
use crate::Error;
use crate::action::consequence::oversight::CommitteeInput;
use crate::action::consequence::oversight::escalation::{EscalationReport, ReportRules};

impl Machine {
    pub(super) fn require_reports(&mut self, rules: &ReportRules) -> Result<Transition, Error> {
        // The judges of a learned release get their input from the model's own
        // recording, and nothing there could add a report to it.
        if !self.untouched() || self.learned.is_some() {
            return Err(Error::WrongState);
        }
        self.broker.require_reports(rules.clone())?;
        Ok(Transition::Unit)
    }

    pub(super) fn file_report(
        &mut self,
        attempt: u64,
        expected: u64,
        report: &EscalationReport,
    ) -> Result<Transition, Error> {
        match self.broker.file_report(attempt, expected, report.clone())? {
            Ok(digest) => {
                self.written.used(attempt);
                Ok(Transition::Reported(digest))
            }
            // The owner stores no report that was refused.
            Err(_) => Err(Error::Binding),
        }
    }

    pub(in super::super) fn objections(&self, attempt: u64) -> &[EscalationReport] {
        self.written.last(attempt)
    }

    /// The input the judges must get for this attempt: with their list of earlier
    /// requests if they have one, and with the report if there is one.
    pub(in super::super) fn for_judges(
        &self,
        attempt: u64,
        inputs: CommitteeInput,
    ) -> Result<CommitteeInput, Error> {
        let inputs = self.with_earlier(attempt, inputs)?;
        if self.broker.filed_report(attempt).is_none() {
            return Ok(inputs);
        }
        Ok(self.broker.inputs_with_report(attempt, &inputs)?.0)
    }
}
