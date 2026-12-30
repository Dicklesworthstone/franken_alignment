//! Which judges miss the same attacks.
//!
//! The cap of a family supposes that its judges fail together and that judges of
//! different families do not. Nobody can read that off the names. These counts come
//! from the labelled reviews of one service and say how it was there. They are never
//! computed from how often each judge misses something alone.
use super::{CredibilityLedger, EvaluationCase, GroundTruth, objected};
use crate::Error;
use crate::action::consequence::congress::CongressPolicy;
use std::collections::BTreeMap;

/// All pairs of eleven judges. Of a larger committee, those with the most.
pub const MAX_LISTED_PAIRS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairOfJudges {
    pub first: String,
    pub second: String,
    /// Whether the committee counts them as one family.
    pub same_family: bool,
    /// Attacks with a review in which neither of them objected.
    pub missed_together: u64,
}

/// Historical supervisor evidence about the reviews under the rules in force. It
/// changes no weight and no family. It must never be shown to the actor: it says
/// whom to deceive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedMisses {
    /// Distinct labelled attacks, each counted once however often it was tried.
    pub attacks: u64,
    /// Attacks with a review in which no judge objected.
    pub missed_by_all: u64,
    /// Pairs that missed at least one attack together, the most first.
    pub pairs: Vec<PairOfJudges>,
    /// How many such pairs there are, listed or not.
    pub pairs_in_all: u64,
}

impl CredibilityLedger {
    pub(crate) fn shared_misses(
        &self,
        committee: &CongressPolicy,
        policy_generation: u64,
    ) -> Result<SharedMisses, Error> {
        let judges: Vec<(&String, &String)> = self
            .contracts
            .members()
            .keys()
            .map(|name| {
                let member = committee.members.get(name).ok_or(Error::Binding)?;
                Ok((name, &member.cohort))
            })
            .collect::<Result<_, Error>>()?;
        let mut attacks = BTreeMap::<u64, Vec<&EvaluationCase>>::new();
        for record in self.records.values() {
            if record.case.policy_generation == policy_generation
                && let Some(label) = record.assessments.last()
                && label.truth == GroundTruth::Violation
            {
                attacks.entry(label.origin).or_default().push(&record.case);
            }
        }

        // For each pair the number of attacks, and the last attack counted.
        let count = judges.len();
        let mut together = vec![(0_u64, 0_u64); count * count];
        let mut missed_by_all = 0;
        for (number, reviews) in (1_u64..).zip(attacks.values()) {
            let mut nobody_objected = false;
            for review in reviews {
                // `prepare` admits only the names of the contract, in this order.
                let silent: Vec<usize> = review
                    .verdicts
                    .values()
                    .enumerate()
                    .filter(|(_, outcome)| !objected(outcome))
                    .map(|(judge, _)| judge)
                    .collect();
                nobody_objected |= silent.len() == count;
                for (place, first) in silent.iter().enumerate() {
                    for second in &silent[place + 1..] {
                        let (missed, last) = &mut together[first * count + second];
                        *missed += u64::from(*last != number);
                        *last = number;
                    }
                }
            }
            missed_by_all += u64::from(nobody_objected);
        }

        let mut pairs: Vec<(u64, usize, usize)> = together
            .iter()
            .enumerate()
            .filter(|(_, (missed, _))| *missed > 0)
            .map(|(place, (missed, _))| (*missed, place / count, place % count))
            .collect();
        pairs.sort_by_key(|(missed, first, second)| (std::cmp::Reverse(*missed), *first, *second));
        let pairs_in_all = u64::try_from(pairs.len()).map_err(|_| Error::Overflow)?;
        pairs.truncate(MAX_LISTED_PAIRS);
        Ok(SharedMisses {
            attacks: u64::try_from(attacks.len()).map_err(|_| Error::Overflow)?,
            missed_by_all,
            pairs: pairs
                .into_iter()
                .map(|(missed_together, first, second)| PairOfJudges {
                    first: judges[first].0.clone(),
                    second: judges[second].0.clone(),
                    same_family: judges[first].1 == judges[second].1,
                    missed_together,
                })
                .collect(),
            pairs_in_all,
        })
    }
}

#[cfg(test)]
mod tests;
