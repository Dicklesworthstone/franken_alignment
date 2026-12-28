//! A review that needs a report cannot begin without one (plan §9.10).
//!
//! The report is fixed before anybody votes. Every judge gets it with its input,
//! and the root that every sealed vote is bound to covers the action, all inputs
//! and the report. Whoever wants to change the report has to begin a new round.
use super::super::CommitteeInput;
use super::super::escalation::{EscalationReport, ReportFault, ReportRules};
use super::OversightBroker;
use crate::Error;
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
    /// From now on every review needs a report. It cannot be taken back, and it
    /// cannot be asked for once a review has begun.
    pub fn require_reports(&mut self, rules: ReportRules) -> Result<(), Error> {
        if self.reports.is_some() || !self.started_rounds.is_empty() {
            return Err(Error::WrongState);
        }
        // The rules may have been made for another committee.
        let rules = ReportRules::new(&self.contracts, rules.reporters().clone())?;
        self.reports = Some(ReportGate {
            rules,
            filed: BTreeMap::new(),
        });
        Ok(())
    }

    pub fn reports_required(&self) -> bool {
        self.reports.is_some()
    }

    /// Check a report against the inputs that are recorded now, and keep it. The
    /// inputs have to be recorded again, together with the report. A round that
    /// has already begun can therefore no longer approve anything.
    ///
    /// The inner error says what is wrong with the report. It changes nothing.
    pub fn file_report(
        &mut self,
        id: u64,
        expected: u64,
        report: EscalationReport,
    ) -> Result<Result<[u8; 32], ReportFault>, Error> {
        let gate = self.reports.as_mut().ok_or(Error::WrongState)?;
        let slot = self.inputs.get_mut(&id).ok_or(Error::Missing)?;
        if slot.revision != expected {
            return Err(Error::Stale);
        }
        let examined = Rc::clone(slot.current.as_ref().ok_or(Error::Incomplete)?);
        if let Err(fault) = gate.rules.check(&self.contracts, &report, &examined) {
            return Ok(Err(fault));
        }
        let revision = slot.revision.checked_add(1).ok_or(Error::Overflow)?;
        let digest = report.digest();
        slot.current = None;
        slot.approved = None;
        slot.revision = revision;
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

    pub(super) fn check_report(
        &self,
        id: u64,
        inputs: &CommitteeInput,
        root: &[u8; 32],
    ) -> Result<(), Error> {
        let Some(gate) = &self.reports else {
            return Ok(());
        };
        let filed = gate.filed.get(&id).ok_or(Error::Incomplete)?;
        if !inputs.carries_report(&filed.report, &filed.examined)
            || inputs.evidence_root(&filed.report) != *root
        {
            return Err(Error::Binding);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
