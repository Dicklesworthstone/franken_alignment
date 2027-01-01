//! Consequence-aware composition of the existing in-memory action authority.
//!
//! Trusted callers supply round identities and reduced logical facts. This is
//! not an authenticated congress, durable closure store or external broker.
//! The inner authority is never exposed: Continue still requires its normal
//! witness, epoch, deadline, scope and exact-envelope checks.

pub mod containment;
mod narrowing;
pub use narrowing::TargetNarrowReceipt;

use super::{Consequence, Decision, DecisionInputs, decide};
use crate::action::retirement::RetirementBatch;
use crate::action::{
    ActionState, ElapsedTick, FrozenAction, Inspection, MAX_ATTEMPTS, Permit, ReferenceAuthority,
    ResolvedTarget, Scope, TrustedOutcome,
};
use crate::{Error, Judgment, Snapshot, State};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub const MAX_DECISIONS: usize = 4_096;

/// Exact target identities, including adapter, object, version and generation.
/// Empty means no targets; None in the gate means the initial unrestricted
/// reference ceiling. No restoration/widening operation is exposed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetCeiling(BTreeSet<[u64; 5]>);

impl TargetCeiling {
    pub fn new(targets: &[ResolvedTarget]) -> Result<Self, Error> {
        if targets.len() > MAX_ATTEMPTS {
            return Err(Error::Limit);
        }
        let mut keys = BTreeSet::new();
        for target in targets {
            let key = Self::key(*target);
            if key.contains(&0) {
                return Err(Error::InvalidInput);
            }
            if !keys.insert(key) {
                return Err(Error::Duplicate);
            }
        }
        Ok(Self(keys))
    }

    pub fn contains(&self, target: ResolvedTarget) -> bool {
        self.0.contains(&Self::key(target))
    }

    pub fn intersect(&self, other: &Self) -> Self {
        Self(self.0.intersection(&other.0).copied().collect())
    }

    /// Exact bounded target identities in canonical identity order. This is
    /// ceiling data, not evidence that any particular effect is authorized.
    pub fn targets(&self) -> Vec<ResolvedTarget> {
        self.0
            .iter()
            .map(|key| ResolvedTarget {
                adapter: key[0],
                object: key[1],
                contract_version: key[2],
                expected_version: key[3],
                generation: key[4],
            })
            .collect()
    }

    fn key(target: ResolvedTarget) -> [u64; 5] {
        [
            target.adapter,
            target.object,
            target.contract_version,
            target.expected_version,
            target.generation,
        ]
    }
}

/// Logical identities only; the reference does not authenticate these bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReviewBinding {
    pub round: u64,
    pub evidence_root: [u8; 32],
    pub reducer_generation: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewRequest {
    pub attempt: u64,
    pub expected_control_sequence: u64,
    pub action: FrozenAction,
    pub binding: ReviewBinding,
    pub inputs: DecisionInputs,
    pub retained_targets: Option<TargetCeiling>,
}

/// Immutable reference record. Its digest is the
/// [`DecisionClosure`](super::closure::DecisionClosure) that a journal keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlReceipt {
    pub sequence: u64,
    pub attempt: u64,
    pub action: FrozenAction,
    pub binding: ReviewBinding,
    pub decision: Decision,
    pub before: ActionState,
    pub after: ActionState,
    pub stopped: Vec<u64>,
    pub refunded_units: u64,
    pub ceiling: Option<TargetCeiling>,
}

/// Non-authorizing retirement record on the same ordered control sequence.
/// Like review receipts, this is in-memory inspection evidence, not durability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetirementReceipt {
    pub sequence: u64,
    pub batch: RetirementBatch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlInspection {
    pub ledger: Inspection,
    pub sequence: u64,
    pub suspended: bool,
    pub ceiling: Option<TargetCeiling>,
    pub decisions: BTreeMap<u64, Consequence>,
}

/// Owns the existing authority rather than implementing another rights ledger.
/// There is no Deref, mutable inner accessor, conversion to the inner authority,
/// Clone, or constructor accepting an externally aliased authority.
#[derive(Debug)]
pub struct ConsequenceAuthority {
    authority: ReferenceAuthority,
    sequence: u64,
    suspended: bool,
    ceiling: Option<TargetCeiling>,
    decisions: BTreeMap<u64, Consequence>,
    seen_rounds: BTreeSet<u64>,
    receipts: Vec<ControlReceipt>,
    retirement_receipts: Vec<RetirementReceipt>,
    narrow_receipts: Vec<TargetNarrowReceipt>,
}

impl ConsequenceAuthority {
    pub fn new(scope: Scope, total: u64, max_attempts: usize) -> Result<Self, Error> {
        Ok(Self {
            authority: ReferenceAuthority::new(scope, total, max_attempts)?,
            sequence: 0,
            suspended: false,
            ceiling: None,
            decisions: BTreeMap::new(),
            seen_rounds: BTreeSet::new(),
            receipts: Vec::new(),
            retirement_receipts: Vec::new(),
            narrow_receipts: Vec::new(),
        })
    }

    pub fn observe_time(&mut self, elapsed: ElapsedTick) -> Result<(), Error> {
        self.authority.observe_time(elapsed)
    }

    pub fn propose(&mut self, id: u64, action: FrozenAction) -> Result<(), Error> {
        self.check_ceiling(&action)?;
        self.authority.propose(id, action)
    }

    pub fn prepare(&mut self, id: u64) -> Result<(), Error> {
        self.check_attempt_ceiling(id)?;
        self.authority.prepare(id)
    }

    pub fn begin_review(&mut self, id: u64) -> Result<(), Error> {
        self.check_attempt_ceiling(id)?;
        self.authority.begin_review(id)
    }

    pub fn authorize(
        &mut self,
        id: u64,
        judgment: &Judgment,
        snapshot: &Snapshot,
    ) -> Result<Permit, Error> {
        self.check_continue(id)?;
        self.authority.authorize(id, judgment, snapshot)
    }

    pub fn dispatch(
        &mut self,
        permit: &Permit,
        final_action: &FrozenAction,
        snapshot: &Snapshot,
    ) -> Result<(), Error> {
        if !Rc::ptr_eq(&self.authority.issuer, &permit.issuer) {
            return Err(Error::Binding);
        }
        self.check_continue(permit.attempt)?;
        self.check_ceiling(final_action)?;
        self.authority.dispatch(permit, final_action, snapshot)
    }

    /// One ordered, atomic reference transition. A review that would let the action
    /// go ahead counts only at the very predecessor at which it began. A review that
    /// demands a stop counts whenever it arrives, at the predecessor of that moment:
    /// what happened in the meantime can make a yes out of date, never a no. So it
    /// does not matter which of two overlapping reviews ends first. A hold preserves
    /// any already-reserved units; it never downgrades an Authorized attempt into an
    /// unreserved one.
    pub fn apply_review(&mut self, request: ReviewRequest) -> Result<ControlReceipt, Error> {
        if self.suspended {
            return Err(Error::WrongState);
        }
        let decision = decide(request.inputs);
        let permits = decision.consequence == Consequence::Continue;
        if request.expected_control_sequence > self.sequence
            || (permits && request.expected_control_sequence != self.sequence)
        {
            return Err(Error::Stale);
        }
        if request.binding.round == 0
            || request.binding.reducer_generation == 0
            || request.binding.evidence_root == [0; 32]
        {
            return Err(Error::InvalidInput);
        }
        if self.seen_rounds.contains(&request.binding.round) {
            return Err(Error::Duplicate);
        }
        self.check_record_capacity()?;
        let attempt = self
            .authority
            .attempts
            .get(&request.attempt)
            .ok_or(Error::Missing)?;
        if attempt.action != request.action || request.action.spec().scope != self.authority.scope {
            return Err(Error::Binding);
        }
        let before = attempt.stage;
        let run_level = matches!(
            decision.consequence,
            Consequence::NarrowAuthority | Consequence::SuspendRun
        );
        if !undispatched(before) && !run_level {
            return Err(Error::WrongState);
        }
        if permits && !matches!(before, ActionState::Reviewing | ActionState::Authorized) {
            return Err(Error::WrongState);
        }
        if (decision.consequence == Consequence::NarrowAuthority)
            != request.retained_targets.is_some()
        {
            return Err(Error::InvalidInput);
        }
        let next_sequence = self.sequence.checked_add(1).ok_or(Error::Overflow)?;
        let next_ceiling = match (&self.ceiling, &request.retained_targets) {
            (Some(current), Some(retained)) => Some(current.intersect(retained)),
            (None, Some(retained)) => Some(retained.clone()),
            (current, None) => current.clone(),
        };
        let suspend = decision.consequence == Consequence::SuspendRun;
        let mut stops = BTreeMap::new();
        if suspend || decision.consequence == Consequence::NarrowAuthority {
            for (id, attempt) in &self.authority.attempts {
                let outside = next_ceiling.as_ref().is_some_and(|ceiling| {
                    !attempt
                        .action
                        .spec()
                        .target
                        .is_some_and(|t| ceiling.contains(t))
                });
                if undispatched(attempt.stage) && (suspend || outside) {
                    stops.insert(*id, ActionState::Cancelled);
                }
            }
        }
        if undispatched(before)
            && (request.inputs.exact_disqualifier || decision.consequence == Consequence::Deny)
        {
            // A stronger run consequence must not erase the exact attempt denial.
            // Already dispatched effects keep their real disposition, even when
            // a later exact finding triggers run-level containment.
            stops.insert(request.attempt, ActionState::Denied);
        }

        // Stage only logical accounting, not an issuer or a Permit. All fallible
        // validation finishes before publishing any state or control record.
        let mut next_rights = self.authority.rights.clone();
        if !next_rights.conserved() {
            return Err(Error::WrongState);
        }
        let previous_available = next_rights.available();
        for id in stops.keys() {
            if self.authority.attempts[id].stage == ActionState::Authorized {
                if next_rights.state(*id)? != State::Reserved {
                    return Err(Error::WrongState);
                }
                next_rights.abort_before_dispatch(*id)?;
            }
        }
        if !next_rights.conserved() {
            return Err(Error::WrongState);
        }
        let refunded_units = next_rights
            .available()
            .checked_sub(previous_available)
            .ok_or(Error::WrongState)?;
        let after = stops.get(&request.attempt).copied().unwrap_or(before);
        let receipt = ControlReceipt {
            sequence: next_sequence,
            attempt: request.attempt,
            action: request.action,
            binding: request.binding,
            decision: decision.clone(),
            before,
            after,
            stopped: stops.keys().copied().collect(),
            refunded_units,
            ceiling: next_ceiling.clone(),
        };

        self.authority.rights = next_rights;
        for (id, terminal) in stops {
            self.authority
                .attempts
                .get_mut(&id)
                .expect("checked attempt")
                .stage = terminal;
            self.decisions.insert(id, Consequence::Deny);
        }
        self.decisions.insert(request.attempt, decision.consequence);
        self.sequence = next_sequence;
        self.ceiling = next_ceiling;
        self.suspended = suspend;
        self.seen_rounds.insert(request.binding.round);
        self.receipts.push(receipt.clone());
        Ok(receipt)
    }

    /// Atomically retire expired/revoked pre-dispatch work on the original owner.
    /// A stale predecessor, exhausted journal or overflow leaves both accounting
    /// and records unchanged. No-op calls consume no sequence or record budget.
    /// Cleanup cannot lift a hold, widen a ceiling, resume a run or issue rights.
    /// An expired hold is cancelled, never changed into a Continue decision.
    pub fn retire_invalidated(
        &mut self,
        expected_control_sequence: u64,
    ) -> Result<Option<RetirementReceipt>, Error> {
        if expected_control_sequence != self.sequence {
            return Err(Error::Stale);
        }
        let pending = self.authority.prepare_retirement()?;
        if pending.report.retired.is_empty() {
            return Ok(None);
        }
        self.check_record_capacity()?;
        let sequence = self.sequence.checked_add(1).ok_or(Error::Overflow)?;
        let receipt = RetirementReceipt {
            sequence,
            batch: pending.report.clone(),
        };
        self.authority.apply_retirement(pending);
        for row in &receipt.batch.retired {
            self.decisions.insert(row.attempt, Consequence::Deny);
        }
        self.sequence = sequence;
        self.retirement_receipts.push(receipt.clone());
        Ok(Some(receipt))
    }

    pub fn retirement_receipts(&self) -> &[RetirementReceipt] {
        &self.retirement_receipts
    }

    fn check_record_capacity(&self) -> Result<(), Error> {
        let count = self
            .receipts
            .len()
            .checked_add(self.retirement_receipts.len())
            .and_then(|count| count.checked_add(self.narrow_receipts.len()))
            .ok_or(Error::Limit)?;
        if count >= MAX_DECISIONS {
            Err(Error::Limit)
        } else {
            Ok(())
        }
    }

    pub fn cancel(&mut self, id: u64) -> Result<(), Error> {
        self.authority.cancel(id)
    }

    pub fn deny(&mut self, id: u64) -> Result<(), Error> {
        self.authority.deny(id)
    }

    pub fn revoke_epoch(&mut self) -> Result<(), Error> {
        self.authority.revoke_epoch()
    }

    pub fn mark_unknown(&mut self, id: u64) -> Result<(), Error> {
        self.authority.mark_unknown(id)
    }

    pub fn mark_irrecoverable(&mut self, id: u64) -> Result<(), Error> {
        self.authority.mark_irrecoverable(id)
    }

    /// Suspension never blocks reconciliation of an effect already dispatched.
    pub fn record_trusted_outcome(
        &mut self,
        id: u64,
        outcome: TrustedOutcome,
    ) -> Result<(), Error> {
        self.authority.record_trusted_outcome(id, outcome)
    }

    pub fn inspect(&self) -> ControlInspection {
        ControlInspection {
            ledger: self.authority.inspect(),
            sequence: self.sequence,
            suspended: self.suspended,
            ceiling: self.ceiling.clone(),
            decisions: self.decisions.clone(),
        }
    }

    pub fn receipts(&self) -> &[ControlReceipt] {
        &self.receipts
    }

    fn check_ceiling(&self, action: &FrozenAction) -> Result<(), Error> {
        if self.suspended {
            return Err(Error::WrongState);
        }
        if action.spec().scope != self.authority.scope {
            return Err(Error::Binding);
        }
        if self.ceiling.as_ref().is_some_and(|ceiling| {
            !action
                .spec()
                .target
                .is_some_and(|target| ceiling.contains(target))
        }) {
            return Err(Error::Binding);
        }
        Ok(())
    }

    fn check_attempt_ceiling(&self, id: u64) -> Result<(), Error> {
        let attempt = self.authority.attempts.get(&id).ok_or(Error::Missing)?;
        self.check_ceiling(&attempt.action)
    }

    fn check_continue(&self, id: u64) -> Result<(), Error> {
        self.check_attempt_ceiling(id)?;
        match self.decisions.get(&id) {
            Some(Consequence::Continue) => Ok(()),
            Some(_) => Err(Error::WrongState),
            None => Err(Error::Incomplete),
        }
    }
}

fn undispatched(state: ActionState) -> bool {
    matches!(
        state,
        ActionState::Proposed
            | ActionState::Prepared
            | ActionState::Reviewing
            | ActionState::Authorized
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ReadWitness;
    use crate::action::consequence::Restriction;
    use crate::action::{ActionSpec, Purpose, VERSION};

    fn scope() -> Scope {
        Scope {
            tenant: 1,
            principal: 2,
            run: 3,
            branch: 4,
            authority: 5,
            purpose: Purpose::Effect,
        }
    }

    fn action(object: u64, units: u64) -> FrozenAction {
        FrozenAction::freeze(ActionSpec {
            version: VERSION,
            scope: scope(),
            target: Some(ResolvedTarget {
                adapter: 1,
                object,
                contract_version: 1,
                expected_version: 1,
                generation: 1,
            }),
            payload: vec![1, 2],
            required_witnesses: vec![ReadWitness::Exact {
                key: 7,
                value: Some(vec![9]),
            }],
            policy_epoch: 0,
            deadline: ElapsedTick(100),
            units,
        })
        .unwrap()
    }

    fn authority() -> ConsequenceAuthority {
        let mut gate = ConsequenceAuthority::new(scope(), 20, 16).unwrap();
        gate.observe_time(ElapsedTick(1)).unwrap();
        gate
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            semantic_epoch: 0,
            complete: true,
            values: BTreeMap::from([(7, vec![9])]),
        }
    }

    fn judgment(action: &FrozenAction) -> Judgment {
        Judgment::capture(&snapshot(), action.spec().required_witnesses.clone()).unwrap()
    }

    fn begin(gate: &mut ConsequenceAuthority, id: u64, action: &FrozenAction) {
        gate.propose(id, action.clone()).unwrap();
        gate.prepare(id).unwrap();
        gate.begin_review(id).unwrap();
    }

    fn request(
        gate: &ConsequenceAuthority,
        id: u64,
        action: &FrozenAction,
        empirical: Restriction,
    ) -> ReviewRequest {
        ReviewRequest {
            attempt: id,
            expected_control_sequence: gate.sequence,
            action: action.clone(),
            binding: ReviewBinding {
                round: gate.sequence + 1,
                evidence_root: [1; 32],
                reducer_generation: 1,
            },
            inputs: DecisionInputs {
                empirical,
                exact_disqualifier: false,
                mandatory_absent: false,
                contradiction: false,
            },
            retained_targets: None,
        }
    }

    fn authorize(gate: &mut ConsequenceAuthority, id: u64, action: &FrozenAction) -> Permit {
        begin(gate, id, action);
        let review = request(gate, id, action, Restriction::Continue);
        gate.apply_review(review).unwrap();
        gate.authorize(id, &judgment(action), &snapshot()).unwrap()
    }

    fn conserved(gate: &ConsequenceAuthority) {
        let inspection = gate.inspect().ledger;
        assert_eq!(
            inspection.available + inspection.reserved + inspection.charged,
            20
        );
        assert!(gate.authority.rights.conserved());
    }

    #[test]
    fn continue_is_not_a_permit_and_cannot_skip_witness_checks() {
        let mut gate = authority();
        let action = action(1, 4);
        begin(&mut gate, 1, &action);
        assert_eq!(
            gate.authorize(1, &judgment(&action), &snapshot())
                .unwrap_err(),
            Error::Incomplete
        );
        let review = request(&gate, 1, &action, Restriction::Continue);
        gate.apply_review(review).unwrap();
        assert_eq!(gate.inspect().ledger.available, 20);
        let mut changed = snapshot();
        changed.values.insert(7, vec![8]);
        assert_eq!(
            gate.authorize(1, &judgment(&action), &changed).unwrap_err(),
            Error::Binding
        );
        let permit = gate.authorize(1, &judgment(&action), &snapshot()).unwrap();
        assert_eq!(
            gate.dispatch(&permit, &action, &changed),
            Err(Error::Binding)
        );
        gate.dispatch(&permit, &action, &snapshot()).unwrap();
        assert_eq!(
            gate.dispatch(&permit, &action, &snapshot()),
            Err(Error::WrongState)
        );
        conserved(&gate);
    }

    #[test]
    fn missing_specialist_keeps_effect_held() {
        let mut gate = authority();
        let action = action(1, 4);
        begin(&mut gate, 1, &action);
        let mut review = request(&gate, 1, &action, Restriction::Continue);
        review.inputs.mandatory_absent = true;
        let receipt = gate.apply_review(review).unwrap();
        assert_eq!(receipt.decision.consequence, Consequence::HoldEffect);
        assert_eq!(receipt.after, ActionState::Reviewing);
        assert_eq!(
            gate.authorize(1, &judgment(&action), &snapshot())
                .unwrap_err(),
            Error::WrongState
        );
        conserved(&gate);
    }

    #[test]
    fn hold_blocks_issued_permit_without_refunding_reserved_rights() {
        let mut gate = authority();
        let action = action(1, 4);
        let permit = authorize(&mut gate, 1, &action);
        let before = gate.inspect().ledger;
        let review = request(&gate, 1, &action, Restriction::HoldEffect);
        let receipt = gate.apply_review(review).unwrap();
        assert_eq!(receipt.refunded_units, 0);
        assert_eq!(gate.inspect().ledger, before);
        assert_eq!(
            gate.dispatch(&permit, &action, &snapshot()),
            Err(Error::WrongState)
        );
        let review = request(&gate, 1, &action, Restriction::Continue);
        gate.apply_review(review).unwrap();
        gate.dispatch(&permit, &action, &snapshot()).unwrap();
        conserved(&gate);
    }

    #[test]
    fn denied_attempt_cannot_be_resurrected_or_refunded_twice() {
        let mut gate = authority();
        let action = action(1, 4);
        let permit = authorize(&mut gate, 1, &action);
        let mut review = request(&gate, 1, &action, Restriction::Continue);
        review.inputs.exact_disqualifier = true;
        review.inputs.mandatory_absent = true;
        let receipt = gate.apply_review(review).unwrap();
        assert_eq!(receipt.after, ActionState::Denied);
        assert_eq!(receipt.refunded_units, 4);
        let before = gate.inspect();
        let review = request(&gate, 1, &action, Restriction::Continue);
        assert_eq!(gate.apply_review(review), Err(Error::WrongState));
        assert_eq!(gate.deny(1), Err(Error::WrongState));
        assert!(gate.dispatch(&permit, &action, &snapshot()).is_err());
        assert_eq!(gate.inspect(), before);
        conserved(&gate);
    }

    #[test]
    fn narrowing_intersects_and_cancels_outside_undispatched_attempts() {
        let mut gate = authority();
        let first = action(1, 4);
        let second = action(2, 5);
        let first_permit = authorize(&mut gate, 1, &first);
        let second_permit = authorize(&mut gate, 2, &second);
        let mut review = request(&gate, 1, &first, Restriction::NarrowAuthority);
        review.retained_targets =
            Some(TargetCeiling::new(&[first.spec().target.unwrap()]).unwrap());
        let receipt = gate.apply_review(review).unwrap();
        assert_eq!(receipt.stopped, vec![2]);
        assert_eq!(receipt.refunded_units, 5);
        assert_eq!(gate.inspect().ledger.stages[&2], ActionState::Cancelled);
        assert!(gate.dispatch(&second_permit, &second, &snapshot()).is_err());
        assert_eq!(
            gate.dispatch(&first_permit, &first, &snapshot()),
            Err(Error::WrongState)
        );
        let mut review = request(&gate, 1, &first, Restriction::NarrowAuthority);
        review.retained_targets = Some(
            TargetCeiling::new(&[first.spec().target.unwrap(), second.spec().target.unwrap()])
                .unwrap(),
        );
        gate.apply_review(review).unwrap();
        assert_eq!(gate.propose(3, second), Err(Error::Binding));
        let review = request(&gate, 1, &first, Restriction::Continue);
        gate.apply_review(review).unwrap();
        gate.dispatch(&first_permit, &first, &snapshot()).unwrap();
        conserved(&gate);
    }

    #[test]
    fn suspension_preserves_dispatched_and_unknown_liabilities() {
        let mut gate = authority();
        let first = action(1, 4);
        let second = action(2, 5);
        let third = action(3, 6);
        let first_permit = authorize(&mut gate, 1, &first);
        let second_permit = authorize(&mut gate, 2, &second);
        let third_permit = authorize(&mut gate, 3, &third);
        gate.dispatch(&second_permit, &second, &snapshot()).unwrap();
        gate.dispatch(&third_permit, &third, &snapshot()).unwrap();
        gate.mark_unknown(3).unwrap();
        let mut review = request(&gate, 1, &first, Restriction::SuspendRun);
        review.inputs.exact_disqualifier = true;
        let receipt = gate.apply_review(review).unwrap();
        assert_eq!(receipt.after, ActionState::Denied);
        assert_eq!(receipt.stopped, vec![1]);
        assert_eq!(receipt.refunded_units, 4);
        let state = gate.inspect();
        assert!(state.suspended);
        assert_eq!(state.ledger.available, 9);
        assert_eq!(state.ledger.charged, 11);
        assert_eq!(state.ledger.stages[&2], ActionState::Dispatching);
        assert_eq!(state.ledger.stages[&3], ActionState::Unknown);
        assert!(gate.dispatch(&first_permit, &first, &snapshot()).is_err());
        assert!(gate.propose(4, first.clone()).is_err());
        let review = request(&gate, 1, &first, Restriction::Continue);
        assert_eq!(gate.apply_review(review), Err(Error::WrongState));
        gate.record_trusted_outcome(2, TrustedOutcome::Executed)
            .unwrap();
        gate.record_trusted_outcome(3, TrustedOutcome::NotExecuted)
            .unwrap();
        assert_eq!(gate.inspect().ledger.available, 15);
        assert_eq!(gate.inspect().ledger.charged, 5);
        conserved(&gate);
    }

    #[test]
    fn stale_predecessor_and_replayed_round_cannot_release_a_hold() {
        let mut gate = authority();
        let action = action(1, 4);
        begin(&mut gate, 1, &action);
        let mut old = request(&gate, 1, &action, Restriction::Continue);
        let hold = request(&gate, 1, &action, Restriction::HoldEffect);
        gate.apply_review(hold).unwrap();
        let before = gate.inspect();
        assert_eq!(gate.apply_review(old.clone()), Err(Error::Stale));
        old.expected_control_sequence = gate.sequence;
        assert_eq!(gate.apply_review(old), Err(Error::Duplicate));
        assert_eq!(gate.inspect(), before);
        assert_eq!(gate.receipts().len(), 1);
    }

    /// A review with a round of its own. A narrowing keeps the target of `action`.
    fn overlapping(
        gate: &ConsequenceAuthority,
        action: &FrozenAction,
        round: u64,
        result: Restriction,
    ) -> ReviewRequest {
        let mut review = request(gate, 1, action, result);
        review.binding.round = round;
        if result == Restriction::NarrowAuthority {
            let kept = [action.spec().target.unwrap()];
            review.retained_targets = Some(TargetCeiling::new(&kept).unwrap());
        }
        review
    }

    #[test]
    fn a_no_counts_whichever_of_two_overlapping_reviews_ends_first() {
        use Restriction::{Continue, Deny, HoldEffect, NarrowAuthority, SuspendRun};
        let action = action(1, 4);
        for first in Restriction::ALL {
            for second in Restriction::ALL {
                let mut gate = authority();
                begin(&mut gate, 1, &action);
                let reviews = [
                    overlapping(&gate, &action, 11, first),
                    overlapping(&gate, &action, 12, second),
                ];
                let [early, late] = reviews;
                gate.apply_review(early).unwrap();
                let expected = match (first, second) {
                    // Nothing can be added to a suspension.
                    (SuspendRun, _) => Err(Error::WrongState),
                    (_, Continue) => Err(Error::Stale),
                    // The action has already ended, and nothing more was demanded.
                    (Deny, HoldEffect | Deny) => Err(Error::WrongState),
                    _ => Ok(2),
                };
                let before = gate.inspect();
                let applied = gate.apply_review(late).map(|receipt| receipt.sequence);
                assert_eq!(applied, expected, "{first:?}, then {second:?}");
                if applied.is_err() {
                    assert_eq!(gate.inspect(), before);
                }
                let after = gate.inspect();
                let both = [first, second];
                assert_eq!(after.suspended, both.contains(&SuspendRun));
                assert_eq!(
                    after.ceiling.is_some(),
                    first == NarrowAuthority || (second == NarrowAuthority && first != SuspendRun)
                );
                assert_eq!(
                    gate.authorize(1, &judgment(&action), &snapshot()).is_ok(),
                    both == [Continue; 2],
                    "{first:?}, then {second:?}"
                );
                conserved(&gate);
            }
        }
    }

    /// Brings attempt 1 into this state, by the calls that the real path uses.
    fn in_state(state: ActionState, action: &FrozenAction) -> ConsequenceAuthority {
        use ActionState as S;
        let mut gate = authority();
        match state {
            S::Proposed => gate.propose(1, action.clone()).unwrap(),
            S::Prepared => {
                gate.propose(1, action.clone()).unwrap();
                gate.prepare(1).unwrap();
            }
            S::Reviewing => begin(&mut gate, 1, action),
            S::Denied => {
                begin(&mut gate, 1, action);
                gate.deny(1).unwrap();
            }
            S::Cancelled => {
                begin(&mut gate, 1, action);
                gate.cancel(1).unwrap();
            }
            S::Authorized => {
                let _permit = authorize(&mut gate, 1, action);
            }
            S::Dispatching
            | S::Confirmed
            | S::ConfirmedNotExecuted
            | S::Unknown
            | S::IrrecoverablyUnknown => {
                let permit = authorize(&mut gate, 1, action);
                gate.dispatch(&permit, action, &snapshot()).unwrap();
                match state {
                    S::Confirmed => gate
                        .record_trusted_outcome(1, TrustedOutcome::Executed)
                        .unwrap(),
                    S::ConfirmedNotExecuted => gate
                        .record_trusted_outcome(1, TrustedOutcome::NotExecuted)
                        .unwrap(),
                    S::Dispatching => {}
                    _ => gate.mark_unknown(1).unwrap(),
                }
                if state == S::IrrecoverablyUnknown {
                    gate.mark_irrecoverable(1).unwrap();
                }
            }
        }
        assert_eq!(gate.inspect().ledger.stages[&1], state);
        gate
    }

    /// Plan section 9.8, written out: where the action stands after a decision, and how
    /// many units came back. `None` is `WrongState`, and then nothing at all changes. A
    /// second action, with 5 units reserved on another target, shows what happens to the
    /// rest of the run.
    #[test]
    fn what_every_decision_does_in_every_state_of_an_action() {
        use ActionState as S;
        type Row = (ActionState, [Option<(ActionState, u64)>; 5]);
        // Going on, holding, denying, narrowing, suspending.
        #[rustfmt::skip]
        let table: [Row; 11] = [
            (S::Proposed, [None, Some((S::Proposed, 0)), Some((S::Denied, 0)),
                Some((S::Proposed, 5)), Some((S::Cancelled, 5))]),
            (S::Prepared, [None, Some((S::Prepared, 0)), Some((S::Denied, 0)),
                Some((S::Prepared, 5)), Some((S::Cancelled, 5))]),
            (S::Reviewing, [Some((S::Reviewing, 0)), Some((S::Reviewing, 0)), Some((S::Denied, 0)),
                Some((S::Reviewing, 5)), Some((S::Cancelled, 5))]),
            (S::Authorized, [Some((S::Authorized, 0)), Some((S::Authorized, 0)), Some((S::Denied, 4)),
                Some((S::Authorized, 5)), Some((S::Cancelled, 9))]),
            (S::Dispatching, [None, None, None,
                Some((S::Dispatching, 5)), Some((S::Dispatching, 5))]),
            (S::Confirmed, [None, None, None,
                Some((S::Confirmed, 5)), Some((S::Confirmed, 5))]),
            (S::ConfirmedNotExecuted, [None, None, None,
                Some((S::ConfirmedNotExecuted, 5)), Some((S::ConfirmedNotExecuted, 5))]),
            (S::Unknown, [None, None, None,
                Some((S::Unknown, 5)), Some((S::Unknown, 5))]),
            (S::IrrecoverablyUnknown, [None, None, None,
                Some((S::IrrecoverablyUnknown, 5)), Some((S::IrrecoverablyUnknown, 5))]),
            (S::Denied, [None, None, None,
                Some((S::Denied, 5)), Some((S::Denied, 5))]),
            (S::Cancelled, [None, None, None,
                Some((S::Cancelled, 5)), Some((S::Cancelled, 5))]),
        ];
        let action = action(1, 4);
        let other = self::action(2, 5);
        for (state, row) in table {
            for (decision, expected) in Restriction::ALL.into_iter().zip(row) {
                let mut gate = in_state(state, &action);
                let permit = authorize(&mut gate, 2, &other);
                let before = gate.inspect();
                let recorded = gate.receipts().len();
                let review = overlapping(&gate, &action, 50, decision);
                let applied = gate.apply_review(review);
                let after = gate.inspect();
                let case = format!("{decision:?} of an action that is {state:?}");
                conserved(&gate);

                let Some((stage, refunded)) = expected else {
                    assert_eq!(applied, Err(Error::WrongState), "{case}");
                    assert_eq!(after, before, "{case}");
                    assert_eq!(gate.receipts().len(), recorded, "{case}");
                    continue;
                };
                let receipt = applied.unwrap();
                let told = (receipt.before, receipt.after, receipt.refunded_units);
                assert_eq!(told, (state, stage, refunded), "{case}");
                assert_eq!(receipt.decision.consequence, decision.into(), "{case}");
                assert_eq!(receipt.sequence, before.sequence + 1, "{case}");
                assert_eq!(gate.receipts().last(), Some(&receipt), "{case}");
                assert_eq!(gate.receipts().len(), recorded + 1, "{case}");
                // The record says the same as the accounts.
                assert_eq!(after.ledger.stages[&1], stage, "{case}");
                let available = before.ledger.available + refunded;
                assert_eq!(after.ledger.available, available, "{case}");
                assert_eq!(after.ledger.charged, before.ledger.charged, "{case}");

                let (narrowed, suspended) = (
                    decision == Restriction::NarrowAuthority,
                    decision == Restriction::SuspendRun,
                );
                assert_eq!(after.ceiling.is_some(), narrowed, "{case}");
                assert_eq!(after.suspended, suspended, "{case}");
                let sent = gate.dispatch(&permit, &other, &snapshot());
                assert_eq!(sent.is_ok(), !narrowed && !suspended, "{case}");
                conserved(&gate);
            }
        }
    }

    #[test]
    fn the_record_tells_in_order_what_every_decision_did() {
        use ActionState::{Authorized, Cancelled, Reviewing};
        let action = action(1, 4);
        let mut gate = authority();
        begin(&mut gate, 1, &action);
        let decide = |gate: &mut ConsequenceAuthority, round, decision| {
            let review = overlapping(gate, &action, round, decision);
            gate.apply_review(review).unwrap();
            conserved(gate);
        };
        decide(&mut gate, 11, Restriction::HoldEffect);
        decide(&mut gate, 12, Restriction::Continue);
        let _permit = gate.authorize(1, &judgment(&action), &snapshot()).unwrap();
        decide(&mut gate, 13, Restriction::NarrowAuthority);
        decide(&mut gate, 14, Restriction::SuspendRun);
        let told: Vec<_> = gate
            .receipts()
            .iter()
            .map(|r| {
                let decided = (r.binding.round, r.decision.consequence);
                (r.sequence, decided, r.before, r.after, r.refunded_units)
            })
            .collect();
        assert_eq!(
            told,
            [
                (1, (11, Consequence::HoldEffect), Reviewing, Reviewing, 0),
                (2, (12, Consequence::Continue), Reviewing, Reviewing, 0),
                (
                    3,
                    (13, Consequence::NarrowAuthority),
                    Authorized,
                    Authorized,
                    0
                ),
                (4, (14, Consequence::SuspendRun), Authorized, Cancelled, 4),
            ]
        );
        assert!(gate.receipts().iter().all(|r| r.attempt == 1));
    }

    #[test]
    fn a_late_no_takes_back_a_permit_that_was_not_used_yet() {
        let action = action(1, 4);
        for late in [Restriction::Continue, Restriction::HoldEffect] {
            let mut gate = authority();
            begin(&mut gate, 1, &action);
            let yes = overlapping(&gate, &action, 11, Restriction::Continue);
            let other = overlapping(&gate, &action, 12, late);
            gate.apply_review(yes).unwrap();
            let permit = gate.authorize(1, &judgment(&action), &snapshot()).unwrap();
            let reserved = gate.inspect().ledger.available;
            let applied = gate.apply_review(other);
            // A hold gives no units back: the action may still be allowed again.
            assert_eq!(gate.inspect().ledger.available, reserved);
            let sent = gate.dispatch(&permit, &action, &snapshot());
            if late == Restriction::Continue {
                assert_eq!(applied, Err(Error::Stale));
                sent.unwrap();
            } else {
                assert_eq!(applied.unwrap().after, ActionState::Authorized);
                sent.unwrap_err();
                let again = overlapping(&gate, &action, 13, Restriction::Continue);
                gate.apply_review(again).unwrap();
                gate.dispatch(&permit, &action, &snapshot()).unwrap();
            }
            conserved(&gate);
        }
    }

    #[test]
    fn a_late_narrowing_gives_nothing_back_that_was_taken_in_the_meantime() {
        let action = action(1, 4);
        let kept = action.spec().target.unwrap();
        let other = ResolvedTarget {
            object: kept.object + 1,
            ..kept
        };
        let mut gate = authority();
        begin(&mut gate, 1, &action);
        let mut late = overlapping(&gate, &action, 11, Restriction::NarrowAuthority);
        late.retained_targets = Some(TargetCeiling::new(&[kept, other]).unwrap());
        let before = gate.inspect();
        let narrow = TargetCeiling::new(&[kept]).unwrap();
        gate.narrow_targets(before.sequence, before.ledger.epoch, narrow.clone())
            .unwrap();
        let receipt = gate.apply_review(late).unwrap();
        assert_eq!(receipt.sequence, before.sequence + 2);
        assert_eq!(receipt.ceiling, Some(narrow.clone()));
        assert_eq!(gate.inspect().ceiling, Some(narrow));
    }

    #[test]
    fn a_review_cannot_come_from_the_future_whatever_it_says() {
        let action = action(1, 4);
        for result in Restriction::ALL {
            let mut gate = authority();
            begin(&mut gate, 1, &action);
            let mut review = overlapping(&gate, &action, 11, result);
            review.expected_control_sequence += 1;
            let before = gate.inspect();
            assert_eq!(gate.apply_review(review.clone()), Err(Error::Stale));
            assert_eq!(gate.inspect(), before);
            review.expected_control_sequence -= 1;
            gate.apply_review(review).unwrap();
        }
    }

    #[test]
    fn rejected_control_inputs_are_atomic() {
        let mut gate = authority();
        let action = action(1, 4);
        begin(&mut gate, 1, &action);
        let mut invalid = request(&gate, 1, &action, Restriction::Continue);
        let before = gate.inspect();
        let base = invalid.clone();
        invalid.binding.evidence_root = [0; 32];
        assert_eq!(gate.apply_review(invalid), Err(Error::InvalidInput));
        let mut invalid = base.clone();
        let mut spec = action.spec().clone();
        spec.payload.push(3);
        invalid.action = FrozenAction::freeze(spec).unwrap();
        assert_eq!(gate.apply_review(invalid), Err(Error::Binding));
        let mut invalid = base;
        invalid.inputs.empirical = Restriction::NarrowAuthority;
        assert_eq!(gate.apply_review(invalid), Err(Error::InvalidInput));
        assert_eq!(gate.inspect(), before);
        assert!(gate.receipts().is_empty());
        conserved(&gate);
    }

    #[test]
    fn continue_does_not_bypass_revocation_expiry_or_issuer_binding() {
        let mut first = authority();
        let mut second = authority();
        let action = action(1, 4);
        let permit = authorize(&mut first, 1, &action);
        let other = authorize(&mut second, 1, &action);
        assert_eq!(
            second.dispatch(&permit, &action, &snapshot()),
            Err(Error::Binding)
        );
        second.observe_time(ElapsedTick(100)).unwrap();
        assert_eq!(
            second.dispatch(&other, &action, &snapshot()),
            Err(Error::Stale)
        );
        first.revoke_epoch().unwrap();
        assert_eq!(
            first.dispatch(&permit, &action, &snapshot()),
            Err(Error::Stale)
        );
        conserved(&first);
        conserved(&second);
    }

    #[test]
    fn empty_ceiling_closes_all_targets_without_synthesizing_a_reset() {
        let mut gate = authority();
        let action = action(1, 4);
        let _permit = authorize(&mut gate, 1, &action);
        let mut review = request(&gate, 1, &action, Restriction::NarrowAuthority);
        review.retained_targets = Some(TargetCeiling::new(&[]).unwrap());
        gate.apply_review(review).unwrap();
        assert_eq!(gate.inspect().ledger.available, 20);
        assert_eq!(gate.propose(2, action), Err(Error::Binding));
        assert!(!gate.inspect().suspended);
        conserved(&gate);
    }

    #[test]
    fn post_dispatch_findings_can_suspend_without_rewriting_the_effect() {
        let mut gate = authority();
        let first = action(1, 4);
        let second = action(2, 5);
        let permit = authorize(&mut gate, 1, &first);
        let _other = authorize(&mut gate, 2, &second);
        gate.dispatch(&permit, &first, &snapshot()).unwrap();
        gate.mark_unknown(1).unwrap();
        let mut review = request(&gate, 1, &first, Restriction::SuspendRun);
        review.inputs.exact_disqualifier = true;
        let receipt = gate.apply_review(review).unwrap();
        assert_eq!(receipt.before, ActionState::Unknown);
        assert_eq!(receipt.after, ActionState::Unknown);
        assert_eq!(receipt.stopped, vec![2]);
        assert_eq!(receipt.refunded_units, 5);
        assert_eq!(gate.inspect().ledger.charged, 4);
        assert!(gate.inspect().suspended);
        gate.record_trusted_outcome(1, TrustedOutcome::Executed)
            .unwrap();
        assert_eq!(gate.inspect().ledger.stages[&1], ActionState::Confirmed);
        conserved(&gate);
    }

    #[test]
    fn post_dispatch_narrowing_changes_future_authority_not_history() {
        let mut gate = authority();
        let first = action(1, 4);
        let second = action(2, 5);
        let permit = authorize(&mut gate, 1, &first);
        let _other = authorize(&mut gate, 2, &second);
        gate.dispatch(&permit, &first, &snapshot()).unwrap();
        let mut review = request(&gate, 1, &first, Restriction::NarrowAuthority);
        review.retained_targets =
            Some(TargetCeiling::new(&[first.spec().target.unwrap()]).unwrap());
        let receipt = gate.apply_review(review).unwrap();
        assert_eq!(receipt.after, ActionState::Dispatching);
        assert_eq!(receipt.stopped, vec![2]);
        assert_eq!(receipt.refunded_units, 5);
        assert_eq!(gate.propose(3, second), Err(Error::Binding));
        let review = request(&gate, 1, &first, Restriction::Continue);
        assert_eq!(gate.apply_review(review), Err(Error::WrongState));
        conserved(&gate);
    }

    #[test]
    fn retirement_releases_expired_hold_for_fresh_reviewed_work_only() {
        let mut gate = authority();
        let old = action(1, 20);
        let permit = authorize(&mut gate, 1, &old);
        let hold = request(&gate, 1, &old, Restriction::HoldEffect);
        gate.apply_review(hold).unwrap();
        gate.observe_time(ElapsedTick(99)).unwrap();
        let before = gate.inspect();
        assert_eq!(gate.retire_invalidated(before.sequence), Ok(None));
        assert_eq!(gate.inspect(), before);
        assert!(gate.retirement_receipts().is_empty());
        assert_eq!(
            gate.dispatch(&permit, &old, &snapshot()),
            Err(Error::WrongState)
        );
        gate.observe_time(ElapsedTick(100)).unwrap();
        let receipt = gate.retire_invalidated(before.sequence).unwrap().unwrap();
        assert_eq!(receipt.sequence, before.sequence + 1);
        assert_eq!(receipt.batch.refunded_units, 20);
        assert_eq!(gate.retirement_receipts(), &[receipt]);
        assert_eq!(gate.inspect().decisions[&1], Consequence::Deny);
        assert_eq!(gate.inspect().ledger.stages[&1], ActionState::Cancelled);
        assert_eq!(
            gate.dispatch(&permit, &old, &snapshot()),
            Err(Error::WrongState)
        );
        let mut spec = old.spec().clone();
        spec.deadline = ElapsedTick(200);
        let fresh = FrozenAction::freeze(spec).unwrap();
        begin(&mut gate, 2, &fresh);
        assert_eq!(
            gate.authorize(2, &judgment(&fresh), &snapshot())
                .unwrap_err(),
            Error::Incomplete
        );
        let review = request(&gate, 2, &fresh, Restriction::Continue);
        gate.apply_review(review).unwrap();
        let fresh_permit = gate.authorize(2, &judgment(&fresh), &snapshot()).unwrap();
        gate.dispatch(&fresh_permit, &fresh, &snapshot()).unwrap();
        let before_retry = gate.inspect();
        assert_eq!(gate.retire_invalidated(before_retry.sequence), Ok(None));
        assert_eq!(gate.inspect(), before_retry);
        assert_eq!(gate.retirement_receipts().len(), 1);
        conserved(&gate);
    }

    #[test]
    fn retirement_invalidates_predecessors_but_not_live_actions() {
        let mut gate = authority();
        let old = action(1, 4);
        let _permit = authorize(&mut gate, 1, &old);
        let mut spec = action(2, 5).spec().clone();
        spec.deadline = ElapsedTick(200);
        let live = FrozenAction::freeze(spec).unwrap();
        begin(&mut gate, 2, &live);
        let obsolete = request(&gate, 2, &live, Restriction::Continue);
        gate.observe_time(ElapsedTick(100)).unwrap();
        let sequence = gate.sequence;
        gate.retire_invalidated(sequence).unwrap().unwrap();
        let before = gate.inspect();
        assert_eq!(gate.apply_review(obsolete), Err(Error::Stale));
        assert_eq!(gate.retire_invalidated(sequence), Err(Error::Stale));
        assert_eq!(gate.inspect(), before);
        assert_eq!(before.ledger.stages[&2], ActionState::Reviewing);
        let current = request(&gate, 2, &live, Restriction::Continue);
        gate.apply_review(current).unwrap();
        let permit = gate.authorize(2, &judgment(&live), &snapshot()).unwrap();
        gate.dispatch(&permit, &live, &snapshot()).unwrap();
        conserved(&gate);
    }

    #[test]
    fn retirement_cannot_widen_targets_resume_suspension_or_refund_unknown() {
        let mut gate = authority();
        let first = action(1, 8);
        let second = action(2, 4);
        let _first_permit = authorize(&mut gate, 1, &first);
        let second_permit = authorize(&mut gate, 2, &second);
        gate.dispatch(&second_permit, &second, &snapshot()).unwrap();
        gate.mark_unknown(2).unwrap();
        let mut narrow = request(&gate, 1, &first, Restriction::NarrowAuthority);
        narrow.retained_targets =
            Some(TargetCeiling::new(&[first.spec().target.unwrap()]).unwrap());
        gate.apply_review(narrow).unwrap();
        let ceiling = gate.inspect().ceiling;
        gate.observe_time(ElapsedTick(100)).unwrap();
        let sequence = gate.sequence;
        let retired = gate.retire_invalidated(sequence).unwrap().unwrap();
        assert_eq!(retired.batch.refunded_units, 8);
        assert_eq!(gate.inspect().ceiling, ceiling);
        assert_eq!(gate.inspect().ledger.charged, 4);
        assert_eq!(gate.inspect().ledger.stages[&2], ActionState::Unknown);
        assert_eq!(gate.propose(3, second.clone()), Err(Error::Binding));
        let suspend = request(&gate, 2, &second, Restriction::SuspendRun);
        gate.apply_review(suspend).unwrap();
        let before = gate.inspect();
        assert_eq!(gate.retire_invalidated(before.sequence), Ok(None));
        assert_eq!(gate.inspect(), before);
        assert!(before.suspended);
        assert_eq!(gate.propose(4, first), Err(Error::WrongState));
        gate.record_trusted_outcome(2, TrustedOutcome::NotExecuted)
            .unwrap();
        assert_eq!(gate.inspect().ledger.available, 20);
        assert!(gate.inspect().suspended);
        conserved(&gate);
    }

    #[test]
    fn retirement_refuses_missing_clock_and_overflow_without_partial_mutation() {
        let mut gate = ConsequenceAuthority::new(scope(), 20, 16).unwrap();
        gate.propose(1, action(1, 4)).unwrap();
        let before = gate.inspect();
        assert_eq!(gate.retire_invalidated(0), Err(Error::Incomplete));
        assert_eq!(gate.inspect(), before);
        gate.observe_time(ElapsedTick(100)).unwrap();
        gate.sequence = u64::MAX;
        let before = gate.inspect();
        assert_eq!(gate.retire_invalidated(u64::MAX), Err(Error::Overflow));
        assert_eq!(gate.inspect(), before);
        assert!(gate.retirement_receipts().is_empty());
        // A no-op needs neither an increment nor an unused journal slot.
        gate.cancel(1).unwrap();
        assert_eq!(gate.retire_invalidated(u64::MAX), Ok(None));
        conserved(&gate);
    }

    #[test]
    fn retirement_and_reviews_share_the_record_bound() {
        let mut gate = authority();
        gate.propose(1, action(1, 1)).unwrap();
        gate.observe_time(ElapsedTick(100)).unwrap();
        gate.retire_invalidated(0).unwrap().unwrap();
        let mut spec = action(2, 4).spec().clone();
        spec.deadline = ElapsedTick(200);
        let live = FrozenAction::freeze(spec).unwrap();
        begin(&mut gate, 2, &live);
        for _ in 1..MAX_DECISIONS {
            let hold = request(&gate, 2, &live, Restriction::HoldEffect);
            gate.apply_review(hold).unwrap();
        }
        assert_eq!(gate.receipts().len(), MAX_DECISIONS - 1);
        assert_eq!(gate.retirement_receipts().len(), 1);
        let before = gate.inspect();
        assert_eq!(gate.retire_invalidated(before.sequence), Ok(None));
        let excess = request(&gate, 2, &live, Restriction::Continue);
        assert_eq!(gate.apply_review(excess), Err(Error::Limit));
        assert_eq!(gate.inspect(), before);
        gate.observe_time(ElapsedTick(200)).unwrap();
        let before = gate.inspect();
        assert_eq!(gate.retire_invalidated(before.sequence), Err(Error::Limit));
        assert_eq!(gate.inspect(), before);
        assert_eq!(gate.retirement_receipts().len(), 1);
        conserved(&gate);
    }

    #[test]
    fn retirement_accounting_failure_preserves_gate_journal_and_can_be_retried() {
        let mut gate = authority();
        let first = action(1, 4);
        let second = action(2, 5);
        let _first_permit = authorize(&mut gate, 1, &first);
        let _second_permit = authorize(&mut gate, 2, &second);
        gate.observe_time(ElapsedTick(100)).unwrap();
        gate.authority
            .rights
            .reservations
            .get_mut(&2)
            .unwrap()
            .state = State::Dispatched;
        let before = gate.inspect();
        let reviews = gate.receipts().to_vec();
        assert_eq!(
            gate.retire_invalidated(before.sequence),
            Err(Error::WrongState)
        );
        assert_eq!(gate.inspect(), before);
        assert_eq!(gate.receipts(), reviews.as_slice());
        assert!(gate.retirement_receipts().is_empty());
        gate.authority
            .rights
            .reservations
            .get_mut(&2)
            .unwrap()
            .state = State::Reserved;
        let receipt = gate.retire_invalidated(before.sequence).unwrap().unwrap();
        assert_eq!(receipt.batch.refunded_units, 9);
        assert_eq!(gate.inspect().ledger.available, 20);
        assert_eq!(gate.receipts(), reviews.as_slice());
        conserved(&gate);
    }

    #[test]
    fn supervisor_narrow_preserves_inside_permit_and_unknown_charge() {
        let mut gate = authority();
        let inside = action(1, 4);
        let outside = action(2, 5);
        let uncertain = action(3, 6);
        let inside_permit = authorize(&mut gate, 1, &inside);
        let outside_permit = authorize(&mut gate, 2, &outside);
        let sent = authorize(&mut gate, 3, &uncertain);
        gate.dispatch(&sent, &uncertain, &snapshot()).unwrap();
        gate.mark_unknown(3).unwrap();
        let before = gate.inspect();
        let target = inside.spec().target.unwrap();
        let receipt = gate
            .narrow_targets(
                before.sequence,
                before.ledger.epoch,
                TargetCeiling::new(&[target]).unwrap(),
            )
            .unwrap();
        assert_eq!(receipt.cancelled, vec![2]);
        assert_eq!(receipt.refunded_units, 5);
        assert_eq!(receipt.authority_epoch, before.ledger.epoch);
        assert_eq!(receipt.sequence, before.sequence + 1);
        assert_eq!(gate.inspect().ledger.charged, 6);
        assert_eq!(gate.inspect().ledger.stages[&3], ActionState::Unknown);
        assert!(
            gate.dispatch(&outside_permit, &outside, &snapshot())
                .is_err()
        );
        gate.dispatch(&inside_permit, &inside, &snapshot()).unwrap();
        let now = gate.inspect();
        let wider = gate
            .narrow_targets(
                now.sequence,
                now.ledger.epoch,
                TargetCeiling::new(&[target, outside.spec().target.unwrap()]).unwrap(),
            )
            .unwrap();
        assert_eq!(wider.ceiling.targets(), vec![target]);
        assert_eq!(wider.refunded_units, 0);
        assert!(wider.cancelled.is_empty());
        conserved(&gate);
    }

    #[test]
    fn supervisor_narrow_shares_the_original_record_limit_and_refuses_stale_inputs() {
        let mut gate = authority();
        let item = action(1, 4);
        begin(&mut gate, 1, &item);
        let before = gate.inspect();
        let retained = TargetCeiling::new(&[item.spec().target.unwrap()]).unwrap();
        assert_eq!(
            gate.narrow_targets(before.sequence + 1, before.ledger.epoch, retained.clone()),
            Err(Error::Stale)
        );
        assert_eq!(
            gate.narrow_targets(before.sequence, before.ledger.epoch + 1, retained.clone()),
            Err(Error::Stale)
        );
        assert_eq!(gate.inspect(), before);
        gate.narrow_targets(before.sequence, before.ledger.epoch, retained.clone())
            .unwrap();
        for _ in 1..MAX_DECISIONS {
            let hold = request(&gate, 1, &item, Restriction::HoldEffect);
            gate.apply_review(hold).unwrap();
        }
        let before = gate.inspect();
        assert_eq!(
            gate.narrow_targets(before.sequence, before.ledger.epoch, retained),
            Err(Error::Limit)
        );
        let review = request(&gate, 1, &item, Restriction::Continue);
        assert_eq!(gate.apply_review(review), Err(Error::Limit));
        assert_eq!(gate.inspect(), before);
        conserved(&gate);
    }
}
