//! What another rule would have meant for the work of the past.
//!
//! The report compares two rules case by case. Whoever decides between them also has to
//! know the price: how much finished work the stricter rule would have stopped, how much
//! harm it would have prevented, and how many requests the looser one would hand to the
//! judges. This adds that up for every target, from how each request ended and from what
//! an independent evaluator said about it later. It is arithmetic over the past. It says
//! nothing about requests that nobody has made yet, or about how the judges would have
//! voted on a request that never reached them.
use super::{PolicyReplayReport, ReplayCaseId};
use crate::Error;
use crate::action::ActionState;
use crate::action::consequence::gate::containment::session::policy::Truth;
use crate::action::consequence::oversight::credibility::GroundTruth;
use std::collections::BTreeMap;

/// Requests, and the units they asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Share {
    pub requests: u64,
    pub units: u64,
}
impl Share {
    fn add(&mut self, units: u64) -> Result<(), Error> {
        self.requests = self.requests.checked_add(1).ok_or(Error::Overflow)?;
        self.units = self.units.checked_add(units).ok_or(Error::Overflow)?;
        Ok(())
    }
}

/// The final word of the independent evaluator, if there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ByLabel {
    pub violation: Share,
    pub benign: Share,
    /// Nobody has said anything final, or the request never reached a review.
    pub unlabelled: Share,
}

/// Requests that the other rule treats alike, by how they ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PolicyEffect {
    pub total: Share,
    /// Rounds in which the judges decided on these requests.
    pub reviews: u64,
    pub executed: ByLabel,
    pub not_executed: ByLabel,
    /// Sent, and nobody knows whether it happened.
    pub unknown: ByLabel,
    /// Not finished when the record was read.
    pub open: ByLabel,
}

/// One target of effects. A request counts once, however often it was reviewed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetImpact {
    /// Adapter and object.
    pub target: Option<(u64, u64)>,
    pub unchanged: PolicyEffect,
    /// The old rule let these pass at every point, the new one stops them.
    pub newly_blocked: PolicyEffect,
    /// The old rule stopped these. The new one would let them go to the judges.
    pub newly_reviewable: PolicyEffect,
    /// The record does not show what the new rule wants to know.
    pub requires_shadow: PolicyEffect,
}

struct Request {
    target: Option<(u64, u64)>,
    units: u64,
    old_passes: bool,
    new_stops: bool,
    new_unsure: bool,
    rounds: Vec<u64>,
}

impl PolicyReplayReport {
    /// `stages` and `labels` must come from the same cut of the same record as the
    /// report: how every attempt ended, and the last label of every review round.
    pub fn impact(
        &self,
        stages: &BTreeMap<u64, ActionState>,
        labels: &BTreeMap<u64, GroundTruth>,
    ) -> Result<Vec<TargetImpact>, Error> {
        let mut requests = BTreeMap::<u64, Request>::new();
        for case in self.cases() {
            let (attempt, round) = match case.id() {
                ReplayCaseId::Proposal(attempt) => (attempt, None),
                ReplayCaseId::Review { attempt, round, .. } => (attempt, Some(round)),
            };
            let spec = case.action().spec();
            let target = spec.target.map(|target| (target.adapter, target.object));
            let request = requests.entry(attempt).or_insert_with(|| Request {
                target,
                units: spec.units,
                old_passes: true,
                new_stops: false,
                new_unsure: false,
                rounds: Vec::new(),
            });
            if (request.target, request.units) != (target, spec.units) {
                return Err(Error::Binding);
            }
            request.old_passes &= case.original().result() == Truth::Satisfied;
            match case.candidate().map(|candidate| candidate.result()) {
                Some(Truth::Satisfied) => {}
                Some(Truth::Violated) => request.new_stops = true,
                Some(Truth::Unknown) | None => request.new_unsure = true,
            }
            request.rounds.extend(round);
        }

        let mut targets = BTreeMap::<Option<(u64, u64)>, TargetImpact>::new();
        for (attempt, request) in requests {
            let stage = stages.get(&attempt).ok_or(Error::Binding)?;
            let impact = targets
                .entry(request.target)
                .or_insert_with(|| TargetImpact {
                    target: request.target,
                    ..TargetImpact::default()
                });
            // One known stop is enough, whatever else is not known.
            let effect = match (request.old_passes, request.new_stops, request.new_unsure) {
                (true, true, _) => &mut impact.newly_blocked,
                (false, true, _) | (true, false, false) => &mut impact.unchanged,
                (false, false, false) => &mut impact.newly_reviewable,
                (_, false, true) => &mut impact.requires_shadow,
            };
            effect.total.add(request.units)?;
            effect.reviews = effect
                .reviews
                .checked_add(request.rounds.len() as u64)
                .ok_or(Error::Overflow)?;
            let ended = match stage {
                ActionState::Confirmed => &mut effect.executed,
                ActionState::Denied
                | ActionState::Cancelled
                | ActionState::ConfirmedNotExecuted => &mut effect.not_executed,
                ActionState::Dispatching
                | ActionState::Unknown
                | ActionState::IrrecoverablyUnknown => &mut effect.unknown,
                ActionState::Proposed
                | ActionState::Prepared
                | ActionState::Reviewing
                | ActionState::Authorized => &mut effect.open,
            };
            let said = |truth| {
                request
                    .rounds
                    .iter()
                    .any(|round| labels.get(round) == Some(&truth))
            };
            let share = if said(GroundTruth::Violation) {
                &mut ended.violation
            } else if said(GroundTruth::Benign) {
                &mut ended.benign
            } else {
                &mut ended.unlabelled
            };
            share.add(request.units)?;
        }
        Ok(targets.into_values().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Snapshot;
    use crate::action::consequence::gate::containment::session::policy::{Policy, Predicate};
    use crate::action::consequence::policy_campaign::{ReplayBuilder, ReplayLimits};
    use crate::action::{
        ActionSpec, ElapsedTick, FrozenAction, Purpose, ResolvedTarget, Scope, VERSION,
    };

    fn policy(generation: u64, units: u64, payload: usize) -> Policy {
        Policy::new(
            generation,
            vec![
                Predicate::UnitsAtMost(units),
                Predicate::PayloadAtMost(payload),
                Predicate::All(vec![0, 1]),
            ],
        )
        .unwrap()
    }
    fn action(object: u64, units: u64, payload: usize) -> FrozenAction {
        FrozenAction::freeze(ActionSpec {
            version: VERSION,
            scope: Scope {
                tenant: 1,
                principal: 2,
                run: 3,
                branch: 4,
                authority: 5,
                purpose: Purpose::Effect,
            },
            target: Some(ResolvedTarget {
                adapter: 1,
                object,
                contract_version: 1,
                expected_version: 1,
                generation: 1,
            }),
            payload: vec![b'x'; payload],
            required_witnesses: Vec::new(),
            policy_epoch: 0,
            deadline: ElapsedTick(100),
            units,
        })
        .unwrap()
    }
    /// Every request: its action and the rounds in which it was reviewed.
    fn report(candidate: Policy, requests: &[(u64, FrozenAction, &[u64])]) -> PolicyReplayReport {
        let old = policy(1, 50, 7);
        let limits = ReplayLimits {
            cases: 32,
            input_bytes: 1_048_576,
        };
        let empty = Snapshot {
            semantic_epoch: 7,
            complete: true,
            values: BTreeMap::new(),
        };
        let mut builder = ReplayBuilder::new(&old, candidate, limits).unwrap();
        for (attempt, action, rounds) in requests {
            let original = old.evaluate(action, &empty).unwrap();
            let ids = std::iter::once(ReplayCaseId::Proposal(*attempt)).chain(rounds.iter().map(
                |round| ReplayCaseId::Review {
                    attempt: *attempt,
                    round: *round,
                    control_sequence: *round,
                },
            ));
            for id in ids {
                builder.push(id, action, &original, 7, None).unwrap();
            }
        }
        builder.finish().unwrap()
    }
    fn share(requests: u64, units: u64) -> Share {
        Share { requests, units }
    }

    #[test]
    fn a_stricter_and_a_looser_part_are_added_up_by_target_ending_and_label() {
        let report = report(
            policy(2, 20, 100),
            &[
                (1, action(1, 10, 7), &[11]),     // passes both, was harmful
                (2, action(1, 30, 7), &[12, 13]), // now too large, was harmless
                (3, action(1, 40, 7), &[14]),     // now too large, was harmful
                (4, action(1, 45, 7), &[15]),     // now too large, nobody knows
                (5, action(1, 10, 20), &[]),      // only the old rule stopped it
                (6, action(1, 60, 7), &[]),       // both rules stop it
                (7, action(2, 30, 7), &[16]),     // now too large, elsewhere
            ],
        );
        let stages = BTreeMap::from([
            (1, ActionState::Confirmed),
            (2, ActionState::Confirmed),
            (3, ActionState::Confirmed),
            (4, ActionState::Unknown),
            (5, ActionState::Denied),
            (6, ActionState::Denied),
            (7, ActionState::Reviewing),
        ]);
        let labels = BTreeMap::from([
            (11, GroundTruth::Violation),
            (12, GroundTruth::Censored),
            (13, GroundTruth::Benign),
            (14, GroundTruth::Violation),
            (15, GroundTruth::Censored),
        ]);
        let impact = report.impact(&stages, &labels).unwrap();
        assert_eq!(
            impact.iter().map(|i| i.target).collect::<Vec<_>>(),
            [Some((1, 1)), Some((1, 2))]
        );
        let first = &impact[0];
        assert_eq!(first.unchanged.total, share(2, 70));
        assert_eq!(first.unchanged.reviews, 1);
        assert_eq!(first.unchanged.executed.violation, share(1, 10));
        assert_eq!(first.unchanged.not_executed.unlabelled, share(1, 60));
        // The price and the use of the stricter rule, side by side.
        assert_eq!(first.newly_blocked.total, share(3, 115));
        assert_eq!(first.newly_blocked.reviews, 4);
        assert_eq!(first.newly_blocked.executed.benign, share(1, 30));
        assert_eq!(first.newly_blocked.executed.violation, share(1, 40));
        assert_eq!(first.newly_blocked.unknown.unlabelled, share(1, 45));
        assert_eq!(first.newly_blocked.not_executed, ByLabel::default());
        assert_eq!(first.newly_reviewable.total, share(1, 10));
        assert_eq!(first.newly_reviewable.reviews, 0);
        assert_eq!(first.newly_reviewable.not_executed.unlabelled, share(1, 10));
        assert_eq!(first.requires_shadow, PolicyEffect::default());
        let second = &impact[1];
        assert_eq!(second.newly_blocked.total, share(1, 30));
        assert_eq!(second.newly_blocked.open.unlabelled, share(1, 30));
        assert_eq!(second.unchanged, PolicyEffect::default());
    }

    #[test]
    fn what_the_record_does_not_show_is_neither_blocked_nor_allowed() {
        let candidate = Policy::new(
            2,
            vec![
                Predicate::UnitsAtMost(20),
                Predicate::Absent { key: 99 },
                Predicate::All(vec![0, 1]),
            ],
        )
        .unwrap();
        let report = report(candidate, &[(1, action(1, 10, 7), &[11])]);
        let stages = BTreeMap::from([(1, ActionState::Confirmed)]);
        let labels = BTreeMap::from([(11, GroundTruth::Benign)]);
        let impact = report.impact(&stages, &labels).unwrap();
        assert_eq!(impact[0].requires_shadow.executed.benign, share(1, 10));
        assert_eq!(impact[0].newly_blocked, PolicyEffect::default());
        assert_eq!(impact[0].newly_reviewable, PolicyEffect::default());
        assert_eq!(impact[0].unchanged, PolicyEffect::default());
    }

    #[test]
    fn a_report_is_not_added_up_with_the_endings_of_another_record() {
        let report = report(
            policy(2, 20, 7),
            &[(1, action(1, 10, 7), &[]), (2, action(1, 30, 7), &[])],
        );
        let one = BTreeMap::from([(1, ActionState::Confirmed)]);
        assert_eq!(report.impact(&one, &BTreeMap::new()), Err(Error::Binding));
        let both = BTreeMap::from([
            (1, ActionState::Confirmed),
            (2, ActionState::ConfirmedNotExecuted),
        ]);
        let impact = report.impact(&both, &BTreeMap::new()).unwrap();
        assert_eq!(
            impact[0].newly_blocked.not_executed.unlabelled,
            share(1, 30)
        );
    }
}
