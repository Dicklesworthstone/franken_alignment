//! Reports that call on the judges, in a durable history (plan §9.10).
//!
//! The journal keeps the whole report where it was filed, before the round that
//! is about it. That round's root covers the report, so the history shows what
//! each vote was about. A replay checks every stored report again.
use super::super::codec::shared::{Reader, Writer};
use super::journal::Event;
use super::machine::Transition;
use super::{FileOversight, JournalError, views};
use crate::Error;
use crate::action::consequence::Consequence;
use crate::action::consequence::oversight::CommitteeInput;
use crate::action::consequence::oversight::escalation::{
    EscalationReport, MAX_REPORT_BYTES, MAX_REPORT_SIGNATURES, ReportDue, ReportFault, ReportRules,
    ReporterRule, SignatureRef,
};
use crate::reducer::MAX_VOTES;
use std::collections::{BTreeMap, BTreeSet};

impl FileOversight {
    /// From now on reviews need a report when `rules` say so. This must be chosen
    /// before the first request, and nothing can change it for this history.
    pub fn require_reports(
        &mut self,
        revision: u64,
        rules: ReportRules,
    ) -> Result<(), JournalError> {
        self.transact(revision, Event::RequireReports(rules))?;
        Ok(())
    }

    /// The rules this history was created with, if it uses reports.
    pub fn report_rules(&self) -> Option<&ReportRules> {
        self.machine.broker.report_rules()
    }

    /// Whether the next review of this action needs a report.
    pub fn report_due(&self, attempt: u64) -> bool {
        self.machine.broker.report_due(attempt)
    }

    /// Check a report about the inputs that are recorded now, and keep it. The
    /// inputs have to be recorded again, from [`FileOversight::judge_inputs`].
    ///
    /// The inner error says what is wrong with the report. A report that is
    /// refused is not stored, so a helper cannot fill the journal with them.
    pub fn file_report(
        &mut self,
        revision: u64,
        attempt: u64,
        expected: u64,
        report: &EscalationReport,
    ) -> Result<Result<[u8; 32], ReportFault>, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if revision != self.revision() {
            return Err(Error::Stale.into());
        }
        let broker = &self.machine.broker;
        if let Err(fault) = broker.examine_report(attempt, expected, report)? {
            return Ok(Err(fault));
        }
        let event = Event::Report(attempt, expected, report.clone());
        match self.transact(revision, event)? {
            Transition::Reported(digest) => Ok(Ok(digest)),
            _ => unreachable!("report transition"),
        }
    }

    /// What judges wrote with the votes they opened in the last review of this
    /// action, as reports, the gravest first. Empty if that review let the action go
    /// on, if another one has begun or if one of them was filed. The rules have not
    /// been applied to them yet.
    pub fn objections(&self, attempt: u64) -> &[EscalationReport] {
        self.machine.objections(attempt)
    }

    /// File the first of [`FileOversight::objections`] that the rules admit. Every one
    /// that was looked at comes back, with what is wrong with it. If the last one has
    /// no fault, it is the report.
    pub fn file_objection(
        &mut self,
        revision: u64,
        attempt: u64,
    ) -> Result<Vec<(EscalationReport, Option<ReportFault>)>, JournalError> {
        let mut examined = Vec::new();
        for report in self.objections(attempt).to_vec() {
            let expected = self.input_revision(attempt)?;
            let fault = self
                .file_report(revision, attempt, expected, &report)?
                .err();
            examined.push((report, fault));
            if fault.is_none() {
                break;
            }
        }
        Ok(examined)
    }

    pub fn filed_report(&self, attempt: u64) -> Option<&EscalationReport> {
        self.machine.broker.filed_report(attempt)
    }

    /// The root a review of these inputs has to begin with if there is a report
    /// about the action. It covers the action, all inputs and the report.
    pub fn report_root(&self, attempt: u64, inputs: &CommitteeInput) -> Option<[u8; 32]> {
        Some(inputs.evidence_root(self.filed_report(attempt)?))
    }
}

pub(super) fn write_rules(w: &mut Writer, rules: &ReportRules) -> Result<(), Error> {
    w.u8(rules.due() as u8)?;
    w.count(rules.reporters().len())?;
    for (name, rule) in rules.reporters() {
        views::write_name(w, name)?;
        w.count(rule.may_propose.len())?;
        for proposal in &rule.may_propose {
            w.u8(*proposal as u8)?;
        }
        w.count(rule.signatures.len())?;
        for known in &rule.signatures {
            w.u64(known.library)?;
            w.u64(known.generation)?;
            w.u64(known.signature)?;
        }
    }
    Ok(())
}

/// `journal::decode` encodes what it has read once more and compares the bytes, so
/// a name or a pattern that occurs twice is refused there.
pub(super) fn read_rules(r: &mut Reader<'_>) -> Result<ReportRules, Error> {
    let tag = r.u8()?;
    let mut all = ReportDue::ALL.into_iter();
    let due = all.find(|due| *due as u8 == tag);
    let mut reporters = BTreeMap::new();
    for _ in 0..r.count(MAX_VOTES)? {
        let name = views::read_name(r)?;
        let mut may_propose = Vec::new();
        for _ in 0..r.count(Consequence::ALL.len())? {
            let tag = r.u8()?;
            let mut all = Consequence::ALL.into_iter();
            let proposal = all.find(|proposal| *proposal as u8 == tag);
            may_propose.push(proposal.ok_or(Error::InvalidInput)?);
        }
        let mut signatures = BTreeSet::new();
        for _ in 0..r.count(MAX_REPORT_SIGNATURES)? {
            signatures.insert(SignatureRef {
                library: r.u64()?,
                generation: r.u64()?,
                signature: r.u64()?,
            });
        }
        let rule = ReporterRule {
            may_propose,
            signatures,
        };
        reporters.insert(name, rule);
    }
    ReportRules::new(due.ok_or(Error::InvalidInput)?, reporters)
}

pub(super) fn read_report(r: &mut Reader<'_>) -> Result<EscalationReport, Error> {
    let bytes = r.blob(MAX_REPORT_BYTES)?;
    EscalationReport::decode(bytes).map_err(|_| Error::InvalidInput)
}
