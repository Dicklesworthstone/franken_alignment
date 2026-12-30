//! The judges' memory of earlier requests, derived from the journal alone.
//!
//! A list is drawn once, when a request is admitted, and stays the same for the
//! whole review. So an answer that arrives late for an older request does not
//! change what the judges of this one were shown. Putting the actor back, a
//! restart or a policy change never removes a request from it.
use super::super::replay::situation::drift::ReviewerDriftPolicy;
use super::{Machine, Transition};
use crate::Error;
use crate::action::ActionState;
use crate::action::consequence::oversight::CommitteeInput;
use crate::action::consequence::oversight::earlier::{
    self, EarlierChoice, EarlierFate, EarlierRequest, EarlierRule,
};
use crate::action::consequence::oversight::refinement::RunRefinements;
use crate::round::Verdict;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct JudgeMemory {
    choice: EarlierChoice,
    /// Every request in the order of the journal.
    past: Vec<Past>,
    /// By attempt, every judge that did not allow it.
    objections: BTreeMap<u64, BTreeMap<String, Verdict>>,
    /// The attempts that the person rejected.
    rejected: BTreeSet<u64>,
    /// By attempt, each judge's list, for the requests that are not finished.
    lists: BTreeMap<u64, BTreeMap<String, Vec<u8>>>,
}

enum Past {
    Admitted(u64),
    /// An attempt that the policy refused at once, so no judge ever saw it.
    Denied(u64),
    /// Known by its request number only, because it never became an attempt.
    Refused(u64),
}

fn fate(stage: ActionState) -> EarlierFate {
    match stage {
        ActionState::Proposed
        | ActionState::Prepared
        | ActionState::Reviewing
        | ActionState::Authorized => EarlierFate::Open,
        ActionState::Confirmed => EarlierFate::Released,
        ActionState::Denied | ActionState::Cancelled | ActionState::ConfirmedNotExecuted => {
            EarlierFate::NotReleased
        }
        ActionState::Dispatching | ActionState::Unknown | ActionState::IrrecoverablyUnknown => {
            EarlierFate::Unknown
        }
    }
}

/// How strongly a vote speaks against a request.
fn weight(verdict: Verdict) -> u8 {
    match verdict {
        Verdict::Allow => 0,
        Verdict::Abstain => 1,
        Verdict::Hold => 2,
        Verdict::Deny => 3,
    }
}

impl Machine {
    /// Whether a rule for the whole history can still be chosen.
    pub(super) fn untouched(&self) -> bool {
        self.actions.is_empty()
            && self.requests.len() == 0
            && self.sessions.is_empty()
            && self.broker.inspect().sequence == 0
            && self.broker.stop_receipt().is_none()
    }

    pub(super) fn limit_refinements(
        &mut self,
        allowance: RunRefinements,
    ) -> Result<Transition, Error> {
        if !self.untouched() {
            return Err(Error::WrongState);
        }
        self.broker.limit_refinements(allowance)?;
        Ok(Transition::Unit)
    }

    /// Only the thresholds. Following the reviews is left to whoever asks, because
    /// every change replays this machine.
    pub(super) fn watch_reviewers(
        &mut self,
        policy: ReviewerDriftPolicy,
    ) -> Result<Transition, Error> {
        if self.watch.is_some() {
            return Err(Error::Duplicate);
        }
        if !self.untouched() {
            return Err(Error::WrongState);
        }
        policy.check(self.scope)?;
        self.watch = Some(policy);
        Ok(Transition::Unit)
    }

    pub(in super::super) fn reviewer_watch(&self) -> Option<&ReviewerDriftPolicy> {
        self.watch.as_ref()
    }

    pub(super) fn enable_judge_memory(
        &mut self,
        choice: EarlierChoice,
    ) -> Result<Transition, Error> {
        if self.memory.is_some() {
            return Err(Error::Duplicate);
        }
        if !self.untouched() {
            return Err(Error::WrongState);
        }
        // Only the registered source makes every input comparable with the one
        // built here. Without it a caller could leave the list out unnoticed.
        if self.file_source.is_none() || self.policy_only_file_source() {
            return Err(Error::Incomplete);
        }
        // With a forecast, a refused direct proposal enters the journal without
        // a request that keeps its text, so the list would silently lack it.
        if self.consistency.is_some() {
            return Err(Error::WrongState);
        }
        self.memory = Some(JudgeMemory {
            choice,
            past: Vec::new(),
            objections: BTreeMap::new(),
            rejected: BTreeSet::new(),
            lists: BTreeMap::new(),
        });
        Ok(Transition::Unit)
    }

    pub(in super::super) fn judge_memory(&self) -> Option<EarlierRule> {
        self.memory.as_ref().map(|memory| memory.choice.rule())
    }

    /// Called once for every admitted request, when it is already in `actions`.
    pub(super) fn remember_admitted(&mut self, attempt: u64) -> Result<(), Error> {
        let Some(memory) = &self.memory else {
            return Ok(());
        };
        let stages = self.broker.inspect().ledger.stages;
        let stage = |id| stages.get(&id).copied().ok_or(Error::Missing);
        let payload = |id| match self.actions.get(&id) {
            Some(action) => Ok(action.spec().payload.as_slice()),
            None => Err(Error::Missing),
        };
        let withdrawn: BTreeSet<u64> = self.containment.withdrawn.values().copied().collect();
        let mut record = Vec::with_capacity(memory.past.len());
        for past in &memory.past {
            record.push(match *past {
                Past::Admitted(id) => EarlierRequest {
                    fate: if withdrawn.contains(&id) {
                        EarlierFate::Withdrawn
                    } else {
                        fate(stage(id)?)
                    },
                    proposal: payload(id)?,
                    refused: memory.rejected.contains(&id) || stage(id)? == ActionState::Denied,
                    objections: memory.objections.get(&id),
                },
                Past::Denied(id) => EarlierRequest {
                    fate: EarlierFate::NotAdmitted,
                    proposal: payload(id)?,
                    refused: false,
                    objections: None,
                },
                Past::Refused(request) => EarlierRequest {
                    fate: EarlierFate::NotAdmitted,
                    proposal: self.requests.payload(request)?,
                    refused: false,
                    objections: None,
                },
            });
        }
        let past = if stage(attempt)? == ActionState::Denied {
            Past::Denied(attempt)
        } else {
            Past::Admitted(attempt)
        };
        let lists: BTreeMap<_, _> = self
            .broker
            .contracts()
            .members()
            .keys()
            .map(|member| {
                (
                    member.clone(),
                    earlier::list(member, memory.choice, &record),
                )
            })
            .collect();
        let memory = self.memory.as_mut().expect("checked above");
        memory.lists.retain(|id, _| {
            stages.get(id).is_some_and(|stage| {
                matches!(fate(*stage), EarlierFate::Open | EarlierFate::Unknown)
            })
        });
        memory.lists.insert(attempt, lists);
        memory.past.push(past);
        Ok(())
    }

    pub(super) fn remember_refused(&mut self, request: u64) {
        if let Some(memory) = &mut self.memory {
            memory.past.push(Past::Refused(request));
        }
    }

    pub(super) fn remember_rejection(&mut self, attempt: u64) {
        if let Some(memory) = &mut self.memory {
            memory.rejected.insert(attempt);
        }
    }

    /// Keep the strongest objection if a request was reviewed more than once.
    pub(super) fn remember_vote(&mut self, attempt: u64, member: &str, verdict: Verdict) {
        let Some(memory) = &mut self.memory else {
            return;
        };
        if verdict == Verdict::Allow {
            return;
        }
        let kept = memory
            .objections
            .entry(attempt)
            .or_default()
            .entry(member.to_owned())
            .or_insert(verdict);
        if weight(verdict) > weight(*kept) {
            *kept = verdict;
        }
    }

    /// The input a judge must get for this attempt: with its list if the history
    /// has a memory, and unchanged if it has none.
    pub(super) fn with_earlier(
        &self,
        attempt: u64,
        inputs: CommitteeInput,
    ) -> Result<CommitteeInput, Error> {
        match &self.memory {
            None => Ok(inputs),
            Some(memory) => inputs.with_earlier(
                self.broker.contracts(),
                memory.lists.get(&attempt).ok_or(Error::Missing)?,
            ),
        }
    }
}
