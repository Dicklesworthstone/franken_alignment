//! A review that needs a report cannot begin without one (plan §9.10).
//!
//! The report is fixed before anybody votes. Every judge gets it with its input,
//! and the root that every sealed vote is bound to covers the action, all inputs
//! and the report. Whoever wants to change the report has to begin a new round.
use super::super::CommitteeInput;
use super::super::escalation::{EscalationReport, ReportDue, ReportFault, ReportRules};
use super::OversightBroker;
use crate::Error;
use crate::action::consequence::Consequence;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Debug)]
struct Filed {
    report: EscalationReport,
    /// What the judges were shown when the helper wrote the report.
    examined: Rc<CommitteeInput>,
}

#[derive(Debug)]
pub(super) struct ReportGate {
    rules: ReportRules,
    /// The latest report about each attempt.
    filed: BTreeMap<u64, Filed>,
}

impl OversightBroker {
    /// From now on reviews need a report when `rules` say so. It cannot be taken
    /// back, and it cannot be asked for once a review has begun.
    pub fn require_reports(&mut self, rules: ReportRules) -> Result<(), Error> {
        if self.reports.is_some() {
            return Err(Error::Duplicate);
        }
        if !self.started_rounds.is_empty() {
            return Err(Error::WrongState);
        }
        let judges = self.contracts.members();
        if !rules
            .reporters()
            .keys()
            .all(|name| judges.contains_key(name))
        {
            return Err(Error::Missing);
        }
        self.reports = Some(ReportGate {
            rules,
            filed: BTreeMap::new(),
        });
        Ok(())
    }

    pub fn report_rules(&self) -> Option<&ReportRules> {
        self.reports.as_ref().map(|gate| &gate.rules)
    }

    /// Whether the next review of this action needs a report.
    pub fn report_due(&self, id: u64) -> bool {
        self.report_rules().is_some_and(|rules| match rules.due() {
            ReportDue::EveryReview => true,
            ReportDue::AfterObjection => self
                .latest_applied_review(id)
                .is_some_and(|last| last.control.decision.consequence != Consequence::Continue),
        })
    }

    /// What [`Self::file_report`] would answer. The inner error says what is wrong
    /// with the report.
    pub fn examine_report(
        &self,
        id: u64,
        expected: u64,
        report: &EscalationReport,
    ) -> Result<Result<(), ReportFault>, Error> {
        let gate = self.reports.as_ref().ok_or(Error::WrongState)?;
        let slot = self.inputs.get(&id).ok_or(Error::Missing)?;
        if slot.revision != expected {
            return Err(Error::Stale);
        }
        let inputs = slot.current.as_ref().ok_or(Error::Incomplete)?;
        Ok(gate.rules.check(&self.contracts, report, inputs))
    }

    /// Check a report against the inputs that are recorded now, and keep it. The
    /// inputs have to be recorded again, together with the report. A round that
    /// has already begun can therefore no longer approve anything.
    ///
    /// A report that is refused changes nothing.
    pub fn file_report(
        &mut self,
        id: u64,
        expected: u64,
        report: EscalationReport,
    ) -> Result<Result<[u8; 32], ReportFault>, Error> {
        if let Err(fault) = self.examine_report(id, expected, &report)? {
            return Ok(Err(fault));
        }
        let gate = self.reports.as_mut().ok_or(Error::WrongState)?;
        let slot = self.inputs.get_mut(&id).ok_or(Error::Missing)?;
        let revision = slot.revision.checked_add(1).ok_or(Error::Overflow)?;
        let examined = slot.current.take().ok_or(Error::Incomplete)?;
        slot.approved = None;
        slot.revision = revision;
        let digest = report.digest();
        gate.filed.insert(id, Filed { report, examined });
        Ok(Ok(digest))
    }

    pub fn filed_report(&self, id: u64) -> Option<&EscalationReport> {
        Some(&self.reports.as_ref()?.filed.get(&id)?.report)
    }

    /// `inputs` with the report that was filed about this attempt, for
    /// `record_inputs`, and the root that the review then has to begin with.
    pub fn inputs_with_report(
        &self,
        id: u64,
        inputs: &CommitteeInput,
    ) -> Result<(CommitteeInput, [u8; 32]), Error> {
        let gate = self.reports.as_ref().ok_or(Error::WrongState)?;
        let filed = gate.filed.get(&id).ok_or(Error::Incomplete)?;
        let inputs = inputs.with_report(&self.contracts, &filed.report, &filed.examined)?;
        let root = inputs.evidence_root(&filed.report);
        Ok((inputs, root))
    }

    /// Once there is a report, no review can leave it out, whether it was due or
    /// not.
    pub(super) fn check_report(
        &self,
        id: u64,
        inputs: &CommitteeInput,
        root: &[u8; 32],
    ) -> Result<(), Error> {
        let filed = self.reports.as_ref().and_then(|gate| gate.filed.get(&id));
        match filed {
            None if self.report_due(id) => Err(Error::Incomplete),
            None => Ok(()),
            Some(filed)
                if inputs.carries_report(&filed.report, &filed.examined)
                    && inputs.evidence_root(&filed.report) == *root =>
            {
                Ok(())
            }
            Some(_) => Err(Error::Binding),
        }
    }
}

#[cfg(test)]
mod tests;
