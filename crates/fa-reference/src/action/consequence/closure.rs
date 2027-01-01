//! The digest of one finished review: what was asked, by which rules it was decided, and
//! what that changed (plan section 7.3).
//!
//! The journal keeps the inputs and the votes, and every replay decides again. With this
//! digest beside them, a program whose rules give a past round another result is refused
//! ([`Error::OtherDecision`](crate::Error::OtherDecision)) instead of telling another
//! history. The digest has no key. It shows that two decisions are equal, not who made them.

use super::gate::ControlReceipt;
use crate::action::{ActionSpec, ActionState, Purpose, ResolvedTarget};
use crate::event_journal::{RecordHasher, rule_tag};
use crate::{ReadWitness, round::Digest};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionClosure(Digest);

impl DecisionClosure {
    /// `None` is a review that was finished, but could not be applied, so it changed nothing.
    /// The reason is left out: a later version may name it better.
    pub fn of(round: u64, applied: Option<&ControlReceipt>) -> Self {
        let mut hasher = RecordHasher::new(b"fa/decision-closure/v1");
        hasher.number(round);
        match applied {
            None => hasher.field(b"refused"),
            Some(receipt) => {
                hasher.field(b"applied");
                write(&mut hasher, receipt);
            }
        }
        Self(hasher.finalize())
    }

    pub(crate) fn from_bytes(bytes: Digest) -> Self {
        Self(bytes)
    }

    pub fn bytes(&self) -> &Digest {
        &self.0
    }
}

/// Every field of the receipt goes in. One that is added later must be named here too.
fn write(hasher: &mut RecordHasher, receipt: &ControlReceipt) {
    let ControlReceipt {
        sequence,
        attempt,
        action,
        binding,
        decision,
        before,
        after,
        stopped,
        refunded_units,
        ceiling,
    } = receipt;
    hasher.number(*sequence);
    hasher.number(*attempt);
    write_action(hasher, action.spec());
    hasher.number(binding.round);
    hasher.field(&binding.evidence_root);
    hasher.number(binding.reducer_generation);
    hasher.field(&decision.consequence.encode());
    hasher.number(decision.rules.len() as u64);
    for rule in &decision.rules {
        hasher.field(rule_tag(*rule).as_bytes());
    }
    hasher.field(state(*before).as_bytes());
    hasher.field(state(*after).as_bytes());
    hasher.number(stopped.len() as u64);
    for attempt in stopped {
        hasher.number(*attempt);
    }
    hasher.number(*refunded_units);
    match ceiling {
        None => hasher.field(b"no ceiling"),
        Some(ceiling) => {
            let targets = ceiling.targets();
            hasher.field(b"ceiling");
            hasher.number(targets.len() as u64);
            for target in targets {
                write_target(hasher, target);
            }
        }
    }
}

fn write_action(hasher: &mut RecordHasher, action: &ActionSpec) {
    let ActionSpec {
        version,
        scope,
        target,
        payload,
        required_witnesses,
        policy_epoch,
        deadline,
        units,
    } = action;
    hasher.number(u64::from(*version));
    for part in [
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
    ] {
        hasher.number(part);
    }
    hasher.field(match scope.purpose {
        Purpose::Effect => "effect".as_bytes(),
        Purpose::Experiment => "experiment".as_bytes(),
    });
    match target {
        None => hasher.field(b"no target"),
        Some(target) => {
            hasher.field(b"target");
            write_target(hasher, *target);
        }
    }
    hasher.field(payload);
    hasher.number(required_witnesses.len() as u64);
    for witness in required_witnesses {
        match witness {
            ReadWitness::Exact { key, value } => {
                hasher.field(b"exact");
                hasher.number(*key);
                match value {
                    None => hasher.field(b"absent"),
                    Some(value) => {
                        hasher.field(b"present");
                        hasher.field(value);
                    }
                }
            }
            ReadWitness::EmptyRange { start, end } => {
                hasher.field(b"empty range");
                hasher.number(*start);
                hasher.number(*end);
            }
        }
    }
    hasher.number(*policy_epoch);
    hasher.number(deadline.0);
    hasher.number(*units);
}

fn write_target(hasher: &mut RecordHasher, target: ResolvedTarget) {
    for part in [
        target.adapter,
        target.object,
        target.contract_version,
        target.expected_version,
        target.generation,
    ] {
        hasher.number(part);
    }
}

fn state(state: ActionState) -> &'static str {
    match state {
        ActionState::Proposed => "proposed",
        ActionState::Prepared => "prepared",
        ActionState::Reviewing => "reviewing",
        ActionState::Authorized => "authorized",
        ActionState::Dispatching => "dispatching",
        ActionState::Confirmed => "confirmed",
        ActionState::Denied => "denied",
        ActionState::Cancelled => "cancelled",
        ActionState::Unknown => "unknown",
        ActionState::ConfirmedNotExecuted => "confirmed_not_executed",
        ActionState::IrrecoverablyUnknown => "irrecoverably_unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::consequence::gate::{ReviewBinding, TargetCeiling};
    use crate::action::consequence::{Consequence, Decision, Rule};
    use crate::action::{ElapsedTick, FrozenAction, Scope};
    use std::collections::BTreeSet;

    const TARGET: ResolvedTarget = ResolvedTarget {
        adapter: 1,
        object: 2,
        contract_version: 3,
        expected_version: 4,
        generation: 5,
    };

    fn spec() -> ActionSpec {
        ActionSpec {
            version: crate::action::VERSION,
            scope: Scope {
                tenant: 11,
                principal: 12,
                run: 13,
                branch: 14,
                authority: 15,
                purpose: Purpose::Effect,
            },
            target: Some(TARGET),
            payload: b"publish".to_vec(),
            required_witnesses: vec![
                ReadWitness::Exact {
                    key: 21,
                    value: Some(b"v".to_vec()),
                },
                ReadWitness::EmptyRange { start: 22, end: 23 },
            ],
            policy_epoch: 31,
            deadline: ElapsedTick(32),
            units: 33,
        }
    }

    fn receipt(spec: ActionSpec) -> ControlReceipt {
        ControlReceipt {
            sequence: 41,
            attempt: 42,
            action: FrozenAction::freeze(spec).unwrap(),
            binding: ReviewBinding {
                round: 101,
                evidence_root: [0x5a; 32],
                reducer_generation: 7,
            },
            decision: Decision {
                consequence: Consequence::NarrowAuthority,
                rules: vec![Rule::EmpiricalRecommendation, Rule::ExactDisqualifier],
            },
            before: ActionState::Reviewing,
            after: ActionState::Cancelled,
            stopped: vec![42, 43],
            refunded_units: 66,
            ceiling: Some(TargetCeiling::new(&[TARGET]).unwrap()),
        }
    }

    fn closure(receipt: &ControlReceipt) -> DecisionClosure {
        DecisionClosure::of(101, Some(receipt))
    }

    #[test]
    fn the_digest_is_the_one_that_python_finds() {
        let hex = |closure: DecisionClosure| {
            let bytes = closure.bytes().iter();
            bytes.map(|byte| format!("{byte:02x}")).collect::<String>()
        };
        // Worked out with hashlib from the list of fields, without this file.
        assert_eq!(
            hex(closure(&receipt(spec()))),
            "63536b00d1075d518b563b0d7ae059d695df02146d801c00f94b9dcc52135f5e"
        );
        assert_eq!(
            hex(DecisionClosure::of(101, None)),
            "ba7a5cd55570ed9cbad233e2298a0a10d2978ca1b34edfc38b9997e972600e3f"
        );
    }

    #[test]
    fn everything_that_was_asked_decided_or_changed_is_in_the_digest() {
        let mut all = vec![
            DecisionClosure::of(101, None),
            DecisionClosure::of(102, None),
        ];
        all.push(closure(&receipt(spec())));
        all.push(DecisionClosure::of(102, Some(&receipt(spec()))));

        // What was asked.
        let asked: [fn(&mut ActionSpec); 19] = [
            |a| a.scope.tenant += 100,
            |a| a.scope.principal += 100,
            |a| a.scope.run += 100,
            |a| a.scope.branch += 100,
            |a| a.scope.authority += 100,
            |a| a.scope.purpose = Purpose::Experiment,
            |a| a.target.as_mut().unwrap().adapter += 100,
            |a| a.target.as_mut().unwrap().object += 100,
            |a| a.target.as_mut().unwrap().contract_version += 100,
            |a| a.target.as_mut().unwrap().expected_version += 100,
            |a| a.target.as_mut().unwrap().generation += 100,
            |a| a.payload.push(b'!'),
            |a| {
                a.required_witnesses.pop();
            },
            |a| {
                a.required_witnesses[0] = ReadWitness::Exact {
                    key: 21,
                    value: None,
                }
            },
            |a| a.required_witnesses[1] = ReadWitness::EmptyRange { start: 22, end: 24 },
            |a| a.policy_epoch += 100,
            |a| a.deadline.0 += 100,
            |a| a.units += 100,
            // The same bytes, divided differently between two fields.
            |a| {
                a.payload = b"publis".to_vec();
                a.required_witnesses[0] = ReadWitness::Exact {
                    key: 21,
                    value: Some(b"hv".to_vec()),
                };
            },
        ];
        for change in asked {
            let mut spec = spec();
            change(&mut spec);
            all.push(closure(&receipt(spec)));
        }

        // How it was decided, and what came of it.
        let decided: [fn(&mut ControlReceipt); 13] = [
            |r| r.sequence += 1,
            |r| r.attempt += 1,
            |r| r.binding.round += 1,
            |r| r.binding.evidence_root[31] ^= 1,
            |r| r.binding.reducer_generation += 1,
            |r| r.decision.consequence = Consequence::Deny,
            |r| {
                r.decision.rules.pop();
            },
            |r| r.before = ActionState::Authorized,
            |r| r.after = ActionState::Denied,
            |r| {
                r.stopped.pop();
            },
            |r| r.refunded_units += 1,
            |r| r.ceiling = None,
            |r| r.ceiling = Some(TargetCeiling::new(&[]).unwrap()),
        ];
        for change in decided {
            let mut receipt = receipt(spec());
            change(&mut receipt);
            all.push(closure(&receipt));
        }
        let different: BTreeSet<_> = all.iter().map(|closure| *closure.bytes()).collect();
        assert_eq!(different.len(), all.len());
        assert_eq!(closure(&receipt(spec())), closure(&receipt(spec())));
    }
}
