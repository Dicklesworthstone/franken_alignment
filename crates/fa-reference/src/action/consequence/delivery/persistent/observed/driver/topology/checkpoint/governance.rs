//! Exact source-free intervals for the original Andon and credibility operations.
//! These reducers retain custody; only the original journal operation admits work.
use super::{FileOversight, JournalError, TopologyCheckpoint, check_work, copy};
use crate::Error;
use crate::action::consequence::delivery::persistent::observed::{
    BaseEvent, Event,
    credibility::{CredibilityEvent, FileCredibilityUpdate},
    mediation::FileMediationObserver,
};
use crate::round::review::andon::AndonBudget;
use std::rc::Rc;

enum Interval<'a> {
    Window(AndonBudget),
    Promotion(&'a FileCredibilityUpdate),
}

impl FileMediationObserver {
    /// Retain original source custody across one recovered Andon registration.
    /// The complete saved prefix must be followed by exactly one recovery Fence
    /// and, if registration changed the ledger, one original AndonWindow event
    /// carrying this exact budget. A sole Fence also retains a native refusal or
    /// exact retry; this read does not claim that registration succeeded.
    ///
    /// The same healthy owner's unbound observer is required. Binding consumes
    /// that observer, so no RAM-only source expenditure can disappear. Historical
    /// and current graphs, availability and nonregressing floors are checked.
    /// A previously stopped owner permits only the sole-Fence refusal interval.
    /// Time, assessment, promotion, source work and every other suffix refuse.
    ///
    /// Original documents, spent work and last operation remain unchanged; the
    /// new acknowledged cut records withdrawn coverage and current native floors.
    /// No source, clock, replay, journal mutation or authority is created. Retain
    /// this result and its independent history anchor before releasing the old
    /// pair; native registration receipts remain the evidence of its outcome.
    pub fn registered_andon_window_topology_checkpoint(
        &self,
        host: &FileOversight,
        checkpoint: &TopologyCheckpoint,
        budget: AndonBudget,
    ) -> Result<TopologyCheckpoint, JournalError> {
        check_observer(self, host)?;
        checkpoint.after_governance_recovery(host, Interval::Window(budget))
    }

    /// Retain original source custody across one recovered credibility promotion.
    /// The complete saved prefix must be followed by exactly one recovery Fence,
    /// optionally one Time, then at most one original Credibility::Promote with
    /// this exact request. A promotion requires that single preceding Time. The
    /// sole-Fence and Fence/Time cuts also retain refusals, exact retries and an
    /// acknowledged clock followed by failure; no successful promotion is implied.
    ///
    /// This checks the same healthy owner's unbound observer, exact original
    /// graph and availability, unchanged current graph, withdrawn coverage and
    /// nonregressing native floors. A previously stopped owner permits only the
    /// sole Fence. Assessments, AndonWindow, policy campaigns, additional clocks
    /// or fences, source work and every other suffix refuse.
    ///
    /// Original source documents, work and last operation are copied unchanged.
    /// Original native promotion still validates the labeled cases, joint policy
    /// and expected revisions and performs its own key/authority withdrawals.
    /// This read issues no role and changes neither journal nor source. Retain
    /// the returned cut with its history anchor; report promotion only from the
    /// original native receipt, never from this custody export.
    pub fn promoted_credibility_topology_checkpoint(
        &self,
        host: &FileOversight,
        checkpoint: &TopologyCheckpoint,
        request: &FileCredibilityUpdate,
    ) -> Result<TopologyCheckpoint, JournalError> {
        check_observer(self, host)?;
        checkpoint.after_governance_recovery(host, Interval::Promotion(request))
    }
}

fn check_observer(
    observer: &FileMediationObserver,
    host: &FileOversight,
) -> Result<(), JournalError> {
    if host.storage_failure().is_some() {
        return Err(JournalError::Unavailable);
    }
    if !Rc::ptr_eq(&observer.issuer, &host.issuer) || host.mediation_snapshot()?.accepted.is_some()
    {
        return Err(Error::Binding.into());
    }
    Ok(())
}

impl TopologyCheckpoint {
    fn after_governance_recovery(
        &self,
        host: &FileOversight,
        interval: Interval<'_>,
    ) -> Result<Self, JournalError> {
        check_work(&self.expected, self.work, self.last_operation)?;
        let snapshot = host.inspect();
        if snapshot.control.sequence < self.control_sequence
            || snapshot.control.ledger.epoch < self.authority_epoch
        {
            return Err(Error::Stale.into());
        }
        self.history
            .check(&host.profile, host.store.identity(), &host.events)?;
        let after = usize::try_from(self.history.revision()).map_err(|_| Error::Limit)?;
        let Some((Event::Core(BaseEvent::Fence), events)) = host.events[after..].split_first()
        else {
            return Err(Error::Stale.into());
        };
        let stopped = host.events[..after]
            .iter()
            .rev()
            .find_map(|event| match event {
                Event::Core(BaseEvent::Stop(request)) => Some(*request),
                _ => None,
            });
        if stopped.is_some() && !events.is_empty() {
            return Err(Error::Stale.into());
        }
        if snapshot.stop.as_ref().map(|receipt| receipt.request()) != stopped {
            return Err(Error::Binding.into());
        }
        match (interval, events) {
            (_, []) => {}
            (
                Interval::Window(expected),
                [Event::Credibility(CredibilityEvent::AndonWindow(actual))],
            ) => {
                if *actual != expected {
                    return Err(Error::Binding.into());
                }
            }
            (Interval::Promotion(_), [Event::Core(BaseEvent::Time(_))]) => {}
            (
                Interval::Promotion(expected),
                [
                    Event::Core(BaseEvent::Time(_)),
                    Event::Credibility(CredibilityEvent::Promote(actual)),
                ],
            ) => {
                if actual != expected {
                    return Err(Error::Binding.into());
                }
            }
            _ => return Err(Error::Stale.into()),
        }
        let (graph, available) = super::terminal::topology_at(&host.events[..after])?;
        if graph != self.expected.graph() || available != self.available {
            return Err(Error::Binding.into());
        }
        let current = host.mediation_snapshot()?;
        if current.graph != *self.expected.graph() || current.available {
            return Err(Error::Binding.into());
        }
        Ok(Self {
            history: host.history_anchor()?,
            topology: copy(&self.topology)?,
            inventory: copy(&self.inventory)?,
            expected: self.expected.clone(),
            work: self.work,
            last_operation: self.last_operation,
            available: false,
            control_sequence: snapshot.control.sequence,
            authority_epoch: snapshot.control.ledger.epoch,
        })
    }
}

#[cfg(test)]
mod tests;
