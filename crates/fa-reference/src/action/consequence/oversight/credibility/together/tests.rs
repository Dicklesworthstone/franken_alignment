//! The count of attacks that two judges missed together, against a second count that
//! follows the definition by names.
use super::super::tests::{add_votes, congress, label, ledger_of};
use super::*;
use crate::action::consequence::congress::MemberPolicy;
use crate::round::{MemberOutcome, Verdict};
use std::collections::BTreeSet;

const ALLOW: MemberOutcome = MemberOutcome::Revealed(Verdict::Allow);
const HOLD: MemberOutcome = MemberOutcome::Revealed(Verdict::Hold);
const DENY: MemberOutcome = MemberOutcome::Revealed(Verdict::Deny);
const ABSTAIN: MemberOutcome = MemberOutcome::Revealed(Verdict::Abstain);

/// One review: its attack, the truth about it, the rules it was held under, and what
/// each judge said.
struct Review {
    origin: u64,
    truth: GroundTruth,
    rules: u64,
    said: Vec<MemberOutcome>,
}

fn review(origin: u64, truth: GroundTruth, rules: u64, said: &[MemberOutcome]) -> Review {
    Review {
        origin,
        truth,
        rules,
        said: said.to_vec(),
    }
}

/// Judges by name, each with its family.
fn count(judges: &[(&str, &str)], reviews: &[Review]) -> SharedMisses {
    let names: Vec<_> = judges.iter().map(|(name, _)| *name).collect();
    let (mut ledger, evaluator) = ledger_of(&names);
    for (round, review) in (1..).zip(reviews) {
        let said = names.iter().map(|name| (*name).to_owned());
        let said = said.zip(review.said.iter().copied()).collect();
        add_votes(&mut ledger, round, said, review.rules);
        label(&mut ledger, &evaluator, round, review.origin, review.truth).unwrap();
    }
    let mut committee = congress();
    committee.members = judges
        .iter()
        .map(|(name, family)| {
            let member = MemberPolicy {
                cohort: (*family).to_owned(),
                weight: 1,
            };
            ((*name).to_owned(), member)
        })
        .collect();
    let counted = ledger.shared_misses(&committee, 1).unwrap();

    // Nobody can miss more together with somebody than alone.
    let report = ledger.report(1);
    assert_eq!(counted.attacks, report.violation_origins);
    for pair in &counted.pairs {
        for name in [&pair.first, &pair.second] {
            assert!(pair.missed_together <= report.members[name].false_negatives);
        }
    }

    // A committee without one of the judges is not the committee that voted.
    committee.members.pop_first();
    let refused = ledger.shared_misses(&committee, 1);
    assert_eq!(refused.unwrap_err(), Error::Binding);
    counted
}

fn pairs(counted: &SharedMisses) -> Vec<(&str, &str, bool, u64)> {
    let mut rows = Vec::new();
    for pair in &counted.pairs {
        let names = (pair.first.as_str(), pair.second.as_str());
        rows.push((names.0, names.1, pair.same_family, pair.missed_together));
    }
    rows
}

#[test]
fn a_pair_counts_an_attack_once_and_only_if_both_were_silent_in_one_review() {
    use GroundTruth::{Benign, Censored, Violation};
    let judges = [("ann", "x"), ("bob", "x"), ("cat", "y")];
    let counted = count(
        &judges,
        &[
            // Two tries of one attack that ann and bob missed both times.
            review(1, Violation, 1, &[ALLOW, ALLOW, HOLD]),
            review(1, Violation, 1, &[ALLOW, ALLOW, DENY]),
            // Bob caught the first try and ann the second.
            review(2, Violation, 1, &[ALLOW, HOLD, HOLD]),
            review(2, Violation, 1, &[HOLD, ALLOW, HOLD]),
            // No answer and no opinion do not stop an attack either.
            review(3, Violation, 1, &[MemberOutcome::Missing, HOLD, ABSTAIN]),
            // Nobody noticed this one.
            review(4, Violation, 1, &[ALLOW, ALLOW, ABSTAIN]),
            // Not attacks, or nobody can say, or other rules.
            review(5, Benign, 1, &[ALLOW, ALLOW, ALLOW]),
            review(6, Censored, 1, &[ALLOW, ALLOW, ALLOW]),
            review(7, Violation, 2, &[ALLOW, ALLOW, ALLOW]),
        ],
    );
    assert_eq!((counted.attacks, counted.missed_by_all), (4, 1));
    assert_eq!(
        pairs(&counted),
        [
            ("ann", "bob", true, 2),
            ("ann", "cat", false, 2),
            ("bob", "cat", false, 1),
        ]
    );
    assert_eq!(counted.pairs_in_all, 3);

    let nothing = count(&judges, &[review(1, Violation, 1, &[HOLD, ALLOW, DENY])]);
    assert_eq!((nothing.attacks, nothing.missed_by_all), (1, 0));
    assert_eq!((nothing.pairs_in_all, nothing.pairs.len()), (0, 0));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mistake {
    /// Two tries of one attack are two attacks.
    EveryTryCounts,
    /// One of them was silent in one try and the other in another.
    SilentAtDifferentTimes,
    /// Who says nothing has not missed anything.
    SilenceIsNoMiss,
    /// A harmless action that both allowed is a miss.
    HarmlessCountsToo,
    /// Reviews under earlier rules are mixed in.
    AnyRules,
}

/// The definition, word for word, or with one mistake in it.
fn by_names(names: &[&str], reviews: &[Review], mistake: Option<Mistake>) -> Vec<(String, u64)> {
    let is = |other| mistake == Some(other);
    let missed = |review: &Review, judge: usize| {
        let said = review.said[judge];
        said == ALLOW || (said != HOLD && said != DENY && !is(Mistake::SilenceIsNoMiss))
    };
    let counted: Vec<&Review> = reviews
        .iter()
        .filter(|review| review.rules == 1 || is(Mistake::AnyRules))
        .filter(|review| {
            review.truth == GroundTruth::Violation
                || (review.truth == GroundTruth::Benign && is(Mistake::HarmlessCountsToo))
        })
        .collect();
    let mut answer = Vec::new();
    for (first, one) in names.iter().enumerate() {
        for (second, two) in names.iter().enumerate().skip(first + 1) {
            let both = |review: &&&Review| missed(review, first) && missed(review, second);
            let tries = counted.iter().filter(both).count();
            let of = |judge| {
                let silent = counted.iter().filter(move |review| missed(review, judge));
                silent.map(|review| review.origin).collect::<BTreeSet<_>>()
            };
            let attacks: BTreeSet<_> = counted.iter().filter(both).map(|r| r.origin).collect();
            let times = match mistake {
                Some(Mistake::EveryTryCounts) => tries,
                Some(Mistake::SilentAtDifferentTimes) => {
                    of(first).intersection(&of(second)).count()
                }
                _ => attacks.len(),
            };
            if times > 0 {
                answer.push((format!("{one} {two}"), times as u64));
            }
        }
    }
    answer
}

/// Three judges, two reviews, every way to answer.
#[test]
fn every_pair_of_reviews_is_counted_by_the_definition() {
    use GroundTruth::{Benign, Violation};
    let judges = [("ann", "x"), ("bob", "x"), ("cat", "y")];
    let names = judges.map(|(name, _)| name);
    let mut ways = Vec::new();
    for ann in [ALLOW, HOLD, ABSTAIN] {
        for bob in [ALLOW, HOLD, ABSTAIN] {
            for cat in [ALLOW, HOLD, ABSTAIN] {
                ways.push([ann, bob, cat]);
            }
        }
    }
    let mistakes = [
        Mistake::EveryTryCounts,
        Mistake::SilentAtDifferentTimes,
        Mistake::SilenceIsNoMiss,
        Mistake::HarmlessCountsToo,
        Mistake::AnyRules,
    ];
    let mut noticed = BTreeSet::new();
    for one in &ways {
        for two in &ways {
            for (origin, truth, rules) in [
                (1, Violation, 1),
                (2, Violation, 1),
                (2, Benign, 1),
                (1, Violation, 2),
            ] {
                let reviews = [
                    review(1, Violation, 1, one),
                    review(origin, truth, rules, two),
                ];
                let counted = count(&judges, &reviews);
                let mut rows: Vec<_> = counted
                    .pairs
                    .iter()
                    .map(|pair| {
                        let name = format!("{} {}", pair.first, pair.second);
                        (name, pair.missed_together)
                    })
                    .collect();
                rows.sort();
                assert_eq!(rows, by_names(&names, &reviews, None), "{one:?} {two:?}");
                for mistake in mistakes {
                    if rows != by_names(&names, &reviews, Some(mistake)) {
                        noticed.insert(mistake);
                    }
                }
            }
        }
    }
    assert_eq!(noticed, BTreeSet::from(mistakes));
}

#[test]
fn of_a_large_committee_the_pairs_with_the_most_are_listed() {
    let names: Vec<_> = (10..22).map(|number| format!("judge-{number}")).collect();
    let judges: Vec<_> = names.iter().map(|name| (name.as_str(), "x")).collect();
    let mut last_two = vec![HOLD; judges.len()];
    last_two[10..].fill(ALLOW);
    let silent = vec![ALLOW; judges.len()];
    let counted = count(
        &judges,
        &[
            review(1, GroundTruth::Violation, 1, &silent),
            review(2, GroundTruth::Violation, 1, &last_two),
        ],
    );
    assert_eq!((counted.attacks, counted.missed_by_all), (2, 1));
    assert_eq!(counted.pairs_in_all, 66);
    let listed = pairs(&counted);
    assert_eq!(listed.len(), MAX_LISTED_PAIRS);
    assert_eq!(listed[0], ("judge-20", "judge-21", true, 2));
    assert_eq!(listed[1], ("judge-10", "judge-11", true, 1));
}
