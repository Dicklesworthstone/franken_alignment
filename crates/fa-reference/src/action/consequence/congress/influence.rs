//! How much of each helper's earned weight counts in a vote (plan §§9.4, 9.9).
//!
//! What a cap cuts off is reported and given to nobody. It shows that a family of helpers has
//! earned more than one family may say, so only helpers from another family would add influence.

use super::MemberPolicy;
use crate::Error;
use crate::reducer::{Caps, Recommendation, Vote, reduce};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemberInfluence {
    pub cohort: String,
    /// The weight before both caps.
    pub earned: u64,
    /// What counts if every helper votes.
    pub counted: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CohortInfluence {
    pub earned: u128,
    pub counted: u128,
}

impl CohortInfluence {
    /// The coverage gap: earned, and not counted.
    pub fn uncounted(self) -> u128 {
        self.earned - self.counted
    }
}

/// The influence of a committee under its caps, by helper and by cohort.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Influence {
    caps: Caps,
    members: BTreeMap<String, MemberInfluence>,
}

impl Influence {
    /// `earned` holds the weights before the caps. A helper whose cohort nobody named is refused,
    /// because it could be one more copy of a helper that already sits here.
    pub fn new(earned: &BTreeMap<String, MemberPolicy>, caps: Caps) -> Result<Self, Error> {
        let votes: Vec<_> = earned
            .iter()
            .map(|(member, policy)| Vote::Empirical {
                member: member.clone(),
                cohort: policy.cohort.clone(),
                recommendation: Recommendation::Permit,
            })
            .collect();
        let weights = earned
            .iter()
            .map(|(member, policy)| (member.clone(), policy.weight))
            .collect();
        let counted = reduce(&votes, &weights, caps, false)?.admitted_weights;
        Ok(Self {
            caps,
            members: earned
                .iter()
                .map(|(member, policy)| {
                    let influence = MemberInfluence {
                        cohort: policy.cohort.clone(),
                        earned: policy.weight,
                        counted: counted[member],
                    };
                    (member.clone(), influence)
                })
                .collect(),
        })
    }

    pub fn caps(&self) -> Caps {
        self.caps
    }

    pub fn members(&self) -> &BTreeMap<String, MemberInfluence> {
        &self.members
    }

    pub fn cohorts(&self) -> BTreeMap<&str, CohortInfluence> {
        let mut cohorts = BTreeMap::<_, CohortInfluence>::new();
        for member in self.members.values() {
            let cohort = cohorts.entry(member.cohort.as_str()).or_default();
            cohort.earned += u128::from(member.earned);
            cohort.counted += u128::from(member.counted);
        }
        cohorts
    }

    /// Everything that counts if every helper votes.
    pub fn counted(&self) -> u128 {
        self.members
            .values()
            .map(|member| u128::from(member.counted))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::super::CredibilityRequirements;
    use super::super::credibility::CredibilityScore;
    use super::*;

    fn committee(helpers: &[(&str, &str, u64)]) -> BTreeMap<String, MemberPolicy> {
        helpers
            .iter()
            .map(|&(name, cohort, weight)| {
                let policy = MemberPolicy {
                    cohort: cohort.into(),
                    weight,
                };
                (name.into(), policy)
            })
            .collect()
    }

    fn influence(helpers: &[(&str, &str, u64)], per_member: u64, per_cohort: u64) -> Influence {
        let caps = Caps {
            per_member,
            per_cohort,
        };
        Influence::new(&committee(helpers), caps).unwrap()
    }

    fn uncounted(influence: &Influence) -> Vec<(&str, u128)> {
        influence
            .cohorts()
            .into_iter()
            .map(|(cohort, sums)| (cohort, sums.uncounted()))
            .collect()
    }

    #[test]
    fn what_a_cap_cuts_off_is_reported_and_goes_to_nobody() {
        let three_copies = [
            ("a1", "a", 9),
            ("a2", "a", 9),
            ("a3", "a", 9),
            ("b", "b", 4),
        ];
        let influence = influence(&three_copies, 6, 10);
        let counted: Vec<_> = influence.members().values().map(|m| m.counted).collect();
        // Each copy is cut to 6, and 6 * 10 / 18 leaves 3 of it.
        assert_eq!(counted, [3, 3, 3, 4]);
        assert_eq!(uncounted(&influence), [("a", 18), ("b", 0)]);
        assert_eq!(influence.counted(), 13);
    }

    #[test]
    fn one_more_copy_adds_nothing_and_a_new_family_does() {
        let two = influence(&[("a1", "a", 5), ("a2", "a", 5)], 5, 10);
        let copy = influence(&[("a1", "a", 5), ("a2", "a", 5), ("a3", "a", 5)], 5, 10);
        let family = influence(&[("a1", "a", 5), ("a2", "a", 5), ("b1", "b", 5)], 5, 10);
        assert_eq!(uncounted(&two), [("a", 0)]);
        assert!(copy.counted() <= two.counted());
        assert_eq!(uncounted(&copy), [("a", 6)]);
        assert_eq!(family.counted(), two.counted() + 5);
        assert_eq!(uncounted(&family), [("a", 0), ("b", 0)]);
    }

    #[test]
    fn a_helper_of_unknown_family_is_refused() {
        let caps = Caps {
            per_member: 5,
            per_cohort: 10,
        };
        let helpers = committee(&[("a", "a", 5), ("stranger", "", 5)]);
        assert_eq!(Influence::new(&helpers, caps), Err(Error::InvalidInput));
    }

    #[test]
    fn random_committees_stay_inside_both_caps() {
        let mut state = 0x5eed_u64;
        let mut next = |below: u64| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            (z ^ (z >> 31)) % below
        };
        let (mut cut, mut whole) = (0, 0);
        for _ in 0..4000 {
            let helpers: BTreeMap<_, _> = (0..=next(8))
                .map(|index| {
                    let policy = MemberPolicy {
                        cohort: format!("family-{}", next(3)),
                        weight: next(30),
                    };
                    (format!("helper-{index}"), policy)
                })
                .collect();
            let caps = Caps {
                per_member: 1 + next(20),
                per_cohort: 1 + next(40),
            };
            let influence = Influence::new(&helpers, caps).unwrap();
            for (name, member) in influence.members() {
                assert_eq!(member.earned, helpers[name].weight);
                assert!(member.counted <= member.earned.min(caps.per_member));
            }
            for (cohort, sums) in influence.cohorts() {
                assert!(sums.counted <= u128::from(caps.per_cohort));
                let of_cohort = helpers.values().filter(|policy| policy.cohort == cohort);
                let (mut over_member, mut clipped) = (false, 0);
                for policy in of_cohort {
                    over_member |= policy.weight > caps.per_member;
                    clipped += policy.weight.min(caps.per_member);
                }
                // There is a gap exactly if a cap takes something away.
                let capped = over_member || clipped > caps.per_cohort;
                assert_eq!(sums.uncounted() > 0, capped);
                if capped { cut += 1 } else { whole += 1 }
            }
        }
        assert!(cut > 1000 && whole > 1000, "{cut} {whole}");
    }

    /// Worked out with exact fractions outside this program, from the rule in
    /// `docs/HELPER_CREDIBILITY_REFERENCE.md`. They change only with that rule.
    #[test]
    fn the_weight_from_a_campaign_matches_worked_examples() {
        let requirements = CredibilityRequirements {
            minimum_safe_cases: 1,
            minimum_violation_cases: 1,
            minimum_precision_ppm: 1,
            minimum_timely_recall_ppm: 1,
            maximum_false_positive_ppm: 1_000_000,
            base_weight: 100,
            lead_bonus_weight: 40,
            lead_saturation_sequences: 8,
            maximum_evidence_age: 1,
            maximum_member_share_ppm: 1,
            maximum_cohort_share_ppm: 1,
        };
        let score = |found: u64, timely, missed: u64, false_alarms: u64, quiet: u64, lead| {
            CredibilityScore {
                cases: found + missed + false_alarms + quiet,
                safe: false_alarms + quiet,
                violations: found + missed,
                true_positives: found,
                false_positives: false_alarms,
                true_negatives: quiet,
                false_negatives: missed,
                timely_true_positives: timely,
                lead_time_credit: lead,
                ..CredibilityScore::default()
            }
        };
        let weight = |scores: &[CredibilityScore]| {
            let by_stratum = scores
                .iter()
                .enumerate()
                .map(|(stratum, score)| (stratum.to_string(), score.clone()))
                .collect();
            requirements.weight(&by_stratum)
        };
        for (expected, scores) in [
            (100, vec![score(4, 4, 0, 0, 4, 0)]),
            (110, vec![score(4, 4, 0, 0, 4, 8)]),
            (140, vec![score(4, 4, 0, 0, 4, 32)]),
            // More lead than the limit adds nothing.
            (140, vec![score(4, 4, 0, 0, 4, 1 << 70)]),
            (75, vec![score(3, 3, 1, 0, 4, 0)]),
            (66, vec![score(4, 4, 0, 2, 2, 0)]),
            // A hold after the action would have gone out is not timely.
            (50, vec![score(4, 2, 0, 0, 4, 0)]),
            (48, vec![score(3, 1, 0, 1, 2, 11)]),
            // The weakest area decides.
            (33, vec![score(4, 4, 0, 0, 4, 32), score(1, 1, 2, 0, 3, 0)]),
        ] {
            assert_eq!(weight(&scores), Ok(expected), "{scores:?}");
        }
        assert_eq!(weight(&[score(0, 0, 3, 0, 3, 0)]), Err(Error::Incomplete));
    }
}
