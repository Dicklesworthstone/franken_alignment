//! What the judges wrote with their votes, derived from the journal alone.
//!
//! The journal keeps the bytes that opened each vote, so a restart finds the same
//! reasons there. They are of use only once their round has ended, and only if it
//! did not let the action go on.
use crate::action::consequence::Consequence;
use crate::action::consequence::oversight::escalation::{EscalationReport, Objection};
use crate::action::consequence::oversight::{CommitteeContract, CommitteeInput, ObservedReceipt};
use crate::round::Verdict;
use std::cmp::Reverse;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct WrittenObjections {
    /// By round, while its votes are being opened.
    open: BTreeMap<u64, Vec<EscalationReport>>,
    /// By attempt, from its last review.
    last: BTreeMap<u64, Vec<EscalationReport>>,
}

impl WrittenObjections {
    /// Another review of the same action has begun, so what the last one left can
    /// no longer be filed: that would take away the inputs of the running review.
    pub(super) fn begin(&mut self, attempt: u64) {
        self.last.remove(&attempt);
    }

    /// `shown` is what this round put before its judges, whatever has been recorded
    /// since.
    pub(super) fn keep(
        &mut self,
        contracts: &CommitteeContract,
        shown: &CommitteeInput,
        round: u64,
        member: &str,
        vote: Verdict,
        opening: &[u8],
    ) {
        let written = Objection::read(opening)
            .and_then(|objection| objection.report(contracts, shown, member, vote));
        if let Some(report) = written {
            self.open.entry(round).or_default().push(report);
        }
    }

    pub(super) fn end(&mut self, attempt: u64, round: u64, result: Option<&ObservedReceipt>) {
        let Some(mut written) = self.open.remove(&round) else {
            return;
        };
        // A round that decided nothing, or that let the action go on, calls for no
        // further review.
        let stopped = result.is_some_and(|receipt| {
            receipt.policy.control.decision.consequence != Consequence::Continue
        });
        if stopped {
            // The order in which the votes arrived must not choose the report.
            written.sort_by(|a, b| {
                let grave = Reverse(a.proposed as u8).cmp(&Reverse(b.proposed as u8));
                grave.then_with(|| a.reporter.cmp(&b.reporter))
            });
            self.last.insert(attempt, written);
        }
    }

    pub(super) fn last(&self, attempt: u64) -> &[EscalationReport] {
        self.last.get(&attempt).map_or(&[], Vec::as_slice)
    }

    /// A report was filed, and the inputs these were written about are gone.
    pub(super) fn used(&mut self, attempt: u64) {
        self.last.remove(&attempt);
    }
}
