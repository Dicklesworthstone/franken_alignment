//! Reuse the machine that an earlier step replaced in the ORIGINAL control transactions.
//! No public prepared-event executor, cache constructor or second authority.
//!
//! Without it every step replays the whole history, so a run gets slower with each action.
//! An ordinary owner keeps its predecessor from the first step on. One with numerical work
//! stays cold until learned generation seeds the cache. Opening always replays everything.
use super::{Error, FileLearnedReplayContinuation, FileOversight, JournalError, Machine, Rc};
use crate::action::consequence::delivery::persistent::observed::{Event, Transition};

#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod policy_tests;

impl FileOversight {
    // Call only AFTER the operation's original live preflights. Evidence-loss
    // operations deliberately poison the live owner BEFORE replay; checking its
    // fault flag here would prevent recording that loss. Do not clear the latch.
    // The original transaction still owns encoding, its new-event checks and
    // application, and its existing acknowledgment/failure boundary.
    pub(in crate::action::consequence::delivery::persistent::observed) fn replay_control_candidate(
        &mut self,
    ) -> Result<(Machine, bool), JournalError> {
        let Some(carry) = self.learned_replay.take() else {
            let ordinary = self.machine.ordinary_through(self.events.len());
            return Ok((Machine::replay(&self.profile, &self.events)?, ordinary));
        };
        if !Rc::ptr_eq(&carry.issuer, &self.issuer) || carry.through > self.events.len() {
            return Err(Error::Binding.into());
        }
        let mut candidate = carry.candidate;
        for event in &self.events[carry.through..] {
            candidate.apply(event)?;
        }
        // A replay failure or unwind discards this private candidate. Never
        // retry a cold replay inside the same call or conceal witness divergence.
        Ok((candidate, true))
    }

    // Use ONLY where the live Machine represents all current acknowledged
    // events. In particular generic persist_candidate and recovery must NOT
    // call this: cooperative recovery retires an empty placeholder, not a
    // verified predecessor. A cold NUMERICAL owner stays cold until learned generation
    // explicitly seeds its existing cache; no new per-owner slot is allocated.
    pub(in crate::action::consequence::delivery::persistent::observed) fn persist_control_candidate(
        &mut self,
        event: Event,
        bytes: Vec<u8>,
        candidate: Machine,
        result: Transition,
        retain_replay: bool,
    ) -> Result<Transition, JournalError> {
        if !retain_replay {
            return self.persist_candidate(event, bytes, candidate, result);
        }
        let through = self.events.len();
        let (result, retired) =
            self.persist_candidate_retaining(event, bytes, candidate, result)?;
        self.retain_control_replay(through, retired);
        Ok(result)
    }

    // Only an acknowledged control transaction or fixed publication cut whose
    // replay consumed the existing cache may transfer its actual retired owner.
    // A batch uses its PRE-batch length, never the last event's predecessor.
    pub(in crate::action::consequence::delivery::persistent::observed) fn retain_control_replay(
        &mut self,
        through: usize,
        retired: Machine,
    ) {
        // The first numerical event leaves its ordinary predecessor behind, and a machine
        // that does not hold the whole prefix is no predecessor at all.
        if !retired.numerical() && (self.machine.numerical() || !retired.ordinary_through(through))
        {
            return;
        }
        self.learned_replay = Some(FileLearnedReplayContinuation::new(
            Rc::clone(&self.issuer),
            through,
            retired,
        ));
    }
}
