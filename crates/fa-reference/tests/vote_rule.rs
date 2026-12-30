//! Does a vote decide what its rule says? (plan §§9.4, 9.8)
//!
//! The votes are counted a second time here, from the rule and not from the code. The
//! second count divides nothing: a share rounded down is the largest whole number that
//! fits into it, and the noes rounded up are the smallest whole number into which they
//! fit. Every small committee is tried with every way to answer, large ones at random.

use fa_reference::Error;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::{CongressPolicy, MemberPolicy, evaluate_round};
use fa_reference::reducer::{Caps, MAX_VOTES, Recommendation, Vote, Weighed, weigh};
use fa_reference::round::review::{
    CongressReview, ExactStatus, Member, Requirements, ReviewDecision, ReviewPolicy,
};
use fa_reference::round::{Round, Verdict, commitment};
use std::collections::{BTreeMap, BTreeSet};

const ROUND: u64 = 7;
const ROOT: [u8; 32] = [9; 32];
const SALT: &[u8] = b"a salt for tests";

/// `None` is a judge that never opens its sealed vote.
type Answer = Option<Verdict>;

const YES: Answer = Some(Verdict::Allow);
const NO: Answer = Some(Verdict::Hold);
const EVERY_ANSWER: [Answer; 5] = [YES, NO, Some(Verdict::Deny), Some(Verdict::Abstain), None];

#[derive(Clone, Debug)]
struct Committee {
    /// The family of each judge.
    families: Vec<usize>,
    weights: Vec<u64>,
    caps: Caps,
    /// The least weight of the yeses and the greatest weight of the noes.
    needed: u64,
    allowed: u64,
    /// How many judges, and how many families, must have a say.
    heard: usize,
}

fn name(judge: usize) -> String {
    format!("judge {judge}")
}

impl Committee {
    fn narrow_at(&self) -> u64 {
        self.allowed + 2
    }

    fn suspend_at(&self) -> u64 {
        self.allowed + 4
    }

    fn policy(&self) -> CongressPolicy {
        let judges = self.families.iter().zip(&self.weights).enumerate();
        CongressPolicy {
            generation: 1,
            members: judges
                .map(|(judge, (family, weight))| {
                    let member = MemberPolicy {
                        cohort: format!("family {family}"),
                        weight: *weight,
                    };
                    (name(judge), member)
                })
                .collect(),
            caps: self.caps,
            continue_minimum: self.needed,
            continue_hold_maximum: self.allowed,
            narrow_at: self.narrow_at(),
            suspend_at: self.suspend_at(),
            minimum_members: self.heard,
            minimum_cohorts: self.heard,
        }
    }
}

/// A sealed and opened round with these answers.
fn round(answers: &[Answer]) -> Round {
    let mut round = Round::new(ROUND, &ROOT).unwrap();
    for judge in 0..answers.len() {
        round.add_member(&name(judge)).unwrap();
    }
    for (judge, answer) in answers.iter().enumerate() {
        let sealed = answer.unwrap_or(Verdict::Allow);
        let seal = commitment(ROUND, &name(judge), &ROOT, sealed, SALT).unwrap();
        round.commit(&name(judge), seal).unwrap();
    }
    round.open_reveals().unwrap();
    for (judge, answer) in answers.iter().enumerate() {
        if let Some(verdict) = answer {
            round.reveal(&name(judge), *verdict, SALT).unwrap();
        }
    }
    round
}

/// Ways to count wrongly. The test must notice each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mistake {
    /// What the code did until December 29, 2026.
    NoesRoundedDown,
    NoCapForAJudge,
    NoCapForAFamily,
    SilenceDoesNotMatter,
    AJudgeWithoutAShareIsHeard,
}

const MISTAKES: [Mistake; 5] = [
    Mistake::NoesRoundedDown,
    Mistake::NoCapForAJudge,
    Mistake::NoCapForAFamily,
    Mistake::SilenceDoesNotMatter,
    Mistake::AJudgeWithoutAShareIsHeard,
];

/// The rule, counted without a division.
fn by_the_rule(committee: &Committee, answers: &[Answer], mistake: Option<Mistake>) -> Consequence {
    let made = |other| mistake == Some(other);
    let voice = |judge: usize| {
        let weight = committee.weights[judge];
        if made(Mistake::NoCapForAJudge) {
            weight
        } else {
            weight.min(committee.caps.per_member)
        }
    };
    let says_no = |judge: usize| matches!(answers[judge], Some(Verdict::Hold | Verdict::Deny));
    let (mut yeses, mut rounded_down, mut rounded_up) = (0, 0, 0);
    let (mut judges_heard, mut families_heard) = (0, 0);
    for family in committee.families.iter().collect::<BTreeSet<_>>() {
        let voting: Vec<usize> = (0..answers.len())
            .filter(|judge| committee.families[*judge] == *family)
            .filter(|judge| answers[*judge] == YES || says_no(*judge))
            .collect();
        let together: u64 = voting.iter().map(|judge| voice(*judge)).sum();
        let cap = committee.caps.per_cohort;
        // A share is `times / parts` of a voice.
        let (times, parts) = if together > cap && !made(Mistake::NoCapForAFamily) {
            (cap, together)
        } else {
            (1, 1)
        };
        let mut heard = 0;
        for judge in &voting {
            let mut share = 0;
            while (share + 1) * parts <= voice(*judge) * times {
                share += 1;
            }
            if says_no(*judge) {
                rounded_down += share;
            } else {
                yeses += share;
            }
            heard += usize::from(share > 0 || made(Mistake::AJudgeWithoutAShareIsHeard));
        }
        judges_heard += heard;
        families_heard += usize::from(heard > 0);
        let against = voting.iter().filter(|judge| says_no(**judge));
        let against: u64 = against.map(|judge| voice(*judge)).sum();
        let mut whole = 0;
        while whole * parts < against * times {
            whole += 1;
        }
        rounded_up += whole;
    }
    let silent = answers
        .iter()
        .any(|answer| matches!(answer, None | Some(Verdict::Abstain)));
    let noes = if made(Mistake::NoesRoundedDown) {
        rounded_down
    } else {
        rounded_up
    };
    if rounded_down >= committee.suspend_at() {
        Consequence::SuspendRun
    } else if rounded_down >= committee.narrow_at() {
        Consequence::NarrowAuthority
    } else if yeses >= committee.needed
        && noes <= committee.allowed
        && judges_heard >= committee.heard
        && families_heard >= committee.heard
        && (!silent || made(Mistake::SilenceDoesNotMatter))
    {
        Consequence::Continue
    } else {
        Consequence::HoldEffect
    }
}

/// Every list of this length.
fn every<T: Copy>(choices: &[T], length: usize) -> Vec<Vec<T>> {
    let mut lists = vec![Vec::new()];
    for _ in 0..length {
        let longer = |list: Vec<T>| {
            choices.iter().map(move |choice| {
                let mut list = list.clone();
                list.push(*choice);
                list
            })
        };
        lists = lists.into_iter().flat_map(longer).collect();
    }
    lists
}

/// Every way to divide the judges into families, each once.
fn groupings(judges: usize) -> Vec<Vec<usize>> {
    let once = |list: &Vec<usize>| {
        let mut next = 0;
        list.iter().all(|family| {
            let known = *family <= next;
            next = next.max(family + 1);
            known
        })
    };
    let numbers: Vec<usize> = (0..judges).collect();
    every(&numbers, judges).into_iter().filter(once).collect()
}

fn committees(judges: usize, weights: &[u64]) -> Vec<Committee> {
    let mut all = Vec::new();
    for families in groupings(judges) {
        for weights in every(weights, judges) {
            for per_member in [2, 3] {
                for per_cohort in [1, 2, 3, 5] {
                    for (needed, allowed, heard) in [(1, 0, 1), (2, 0, 2), (1, 1, 1), (2, 2, 1)] {
                        if heard > judges {
                            continue;
                        }
                        all.push(Committee {
                            families: families.clone(),
                            weights: weights.clone(),
                            caps: Caps {
                                per_member,
                                per_cohort,
                            },
                            needed,
                            allowed,
                            heard,
                        });
                    }
                }
            }
        }
    }
    all
}

#[derive(Default)]
struct Found {
    votes: u64,
    went_ahead: u64,
    noticed: BTreeMap<Mistake, u64>,
    /// The most noes with which the old count let an action go ahead.
    most_lost: usize,
}

fn compare(committees: &[Committee], rounds: &[(Vec<Answer>, Round)]) -> Found {
    let mut found = Found::default();
    for committee in committees {
        let policy = committee.policy();
        for (answers, round) in rounds {
            let expected = by_the_rule(committee, answers, None);
            let evaluation = evaluate_round(round, &policy, false, false).unwrap();
            let decided = evaluation.decision().consequence;
            assert_eq!(decided, expected, "{committee:?} {answers:?}");
            found.votes += 1;
            found.went_ahead += u64::from(decided == Consequence::Continue);
            for mistake in MISTAKES {
                let wrong = by_the_rule(committee, answers, Some(mistake));
                *found.noticed.entry(mistake).or_default() += u64::from(wrong != expected);
                if mistake == Mistake::NoesRoundedDown && wrong != expected {
                    assert_eq!(wrong, Consequence::Continue);
                    let noes = answers.iter().filter(|answer| **answer != YES).count();
                    found.most_lost = found.most_lost.max(noes);
                }
            }
        }
    }
    found
}

#[test]
fn every_small_committee_decides_by_the_rule() {
    let started = std::time::Instant::now();
    let workers = std::thread::available_parallelism().map_or(4, |count| count.get().min(8));
    let mut total = Found::default();
    let mut tried = 0;
    // Up to three judges with every answer, more of them with a yes or a no.
    for (judges, weights, answers) in [
        (1, &[1, 3][..], &EVERY_ANSWER[..]),
        (2, &[1, 3], &EVERY_ANSWER),
        (3, &[1, 3], &EVERY_ANSWER),
        (4, &[1, 3], &[YES, NO]),
        (5, &[3], &[YES, NO]),
    ] {
        let rounds: Vec<_> = every(answers, judges)
            .into_iter()
            .map(|answers| {
                let round = round(&answers);
                (answers, round)
            })
            .collect();
        let rounds = &rounds;
        let committees = committees(judges, weights);
        tried += committees.len();
        let part = committees.len().div_ceil(workers);
        let results: Vec<Found> = std::thread::scope(|scope| {
            let threads: Vec<_> = committees
                .chunks(part)
                .map(|mine| scope.spawn(move || compare(mine, rounds)))
                .collect();
            let joined = threads.into_iter().map(|thread| thread.join().unwrap());
            joined.collect()
        });
        for found in results {
            total.votes += found.votes;
            total.went_ahead += found.went_ahead;
            total.most_lost = total.most_lost.max(found.most_lost);
            for (mistake, times) in found.noticed {
                *total.noticed.entry(mistake).or_default() += times;
            }
        }
    }
    for mistake in MISTAKES {
        assert!(total.noticed[&mistake] > 0, "nobody notices {mistake:?}");
    }
    assert!(total.went_ahead > 0);
    // Four of five judges said no, and the action went ahead.
    assert_eq!(total.most_lost, 4);
    let noticed: Vec<_> = total
        .noticed
        .iter()
        .map(|(mistake, times)| format!("\"{mistake:?}\":{times}"))
        .collect();
    println!(
        "{{\"schema\":\"fa.vote-rule/1\",\"committees\":{tried},\"votes\":{},\"went_ahead\":{},\
         \"most_lost_noes\":{},\"mistakes_noticed\":{{{}}},\"elapsed_ms\":{}}}",
        total.votes,
        total.went_ahead,
        total.most_lost,
        noticed.join(","),
        started.elapsed().as_millis()
    );
}

/// The older reference profile has its own rule for families, and the same noes.
#[test]
fn the_other_place_that_lets_an_action_go_ahead_counts_the_same_noes() {
    let (mut ready, mut stopped_by_a_lost_no) = (0, 0);
    for judges in 2..=4 {
        for committee in committees(judges, &[3]) {
            let members = committee.families.iter().zip(&committee.weights);
            let members = members.enumerate().map(|(judge, (family, weight))| Member {
                id: name(judge),
                cohort: format!("family {family}"),
                weight: *weight,
            });
            let requirements = Requirements {
                caps: committee.caps,
                min_permit_weight: committee.needed,
                max_hold_weight: 0,
                min_permit_cohorts: committee.heard,
            };
            // A committee that could never say yes is refused.
            let Ok(policy) = ReviewPolicy::new(members.collect(), requirements) else {
                continue;
            };
            for answers in every(&[YES, NO], judges) {
                let mut review = CongressReview::new(policy.clone(), ROUND, &ROOT).unwrap();
                for (judge, answer) in answers.iter().enumerate() {
                    let seal = commitment(ROUND, &name(judge), &ROOT, answer.unwrap(), SALT);
                    review.commit(&name(judge), seal.unwrap()).unwrap();
                }
                review.open_reveals().unwrap();
                for (judge, answer) in answers.iter().enumerate() {
                    let opened = review.reveal(&name(judge), answer.unwrap(), SALT);
                    opened.unwrap();
                }
                let decision = review.evaluate(ExactStatus::Clear).unwrap();
                if matches!(decision, ReviewDecision::Ready(_)) {
                    assert!(!answers.contains(&NO), "{committee:?} {answers:?}");
                    ready += 1;
                } else if answers.contains(&NO) {
                    let old = Some(Mistake::NoesRoundedDown);
                    let mut strict = committee.clone();
                    strict.allowed = 0;
                    stopped_by_a_lost_no +=
                        usize::from(by_the_rule(&strict, &answers, old) == Consequence::Continue);
                }
            }
        }
    }
    assert!(ready > 0 && stopped_by_a_lost_no > 0);
}

/// SplitMix64.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, limit: u64) -> u64 {
        self.roll() % limit
    }
}

/// The family and the weight of a judge, and whether it says no.
type Voter = (u64, u64, bool);

fn weighed(voters: &[Voter], caps: Caps) -> Result<Weighed, Error> {
    let votes: Vec<_> = voters
        .iter()
        .enumerate()
        .map(|(judge, (family, _, no))| Vote::Empirical {
            member: name(judge),
            cohort: format!("family {family}"),
            recommendation: if *no {
                Recommendation::Hold
            } else {
                Recommendation::Permit
            },
        })
        .collect();
    let weights = voters.iter().enumerate();
    let weights = weights.map(|(judge, (_, weight, _))| (name(judge), *weight));
    weigh(&votes, &weights.collect(), caps, false)
}

#[test]
fn in_a_large_committee_no_judge_is_lost_and_no_family_exceeds_its_cap() {
    let mut dice = Dice(20_261_229);
    let mut cut = 0;
    for _ in 0..3_000 {
        let judges = 1 + dice.below(MAX_VOTES as u64);
        let families = 1 + dice.below(judges);
        let most = [3, 20, 1 << 40][dice.below(3) as usize];
        let stubborn = 1 + dice.below(8);
        let caps = Caps {
            per_member: 1 + dice.below(most),
            per_cohort: 1 + dice.below(most),
        };
        let mut voters: Vec<Voter> = (0..judges)
            .map(|_| {
                let (family, weight) = (dice.below(families), 1 + dice.below(most));
                (family, weight, dice.below(stubborn) == 0)
            })
            .collect();
        let result = weighed(&voters, caps).unwrap();

        // In fractions, for each family: what it has together, and what its noes have.
        let mut sums = BTreeMap::<u64, (u128, u128)>::new();
        for (family, weight, no) in &voters {
            let voice = u128::from(*weight.min(&caps.per_member));
            let sum = sums.entry(*family).or_default();
            sum.0 += voice;
            sum.1 += if *no { voice } else { 0 };
        }
        let cap = u128::from(caps.per_cohort);
        let (mut noes, mut room) = (0, 0);
        for (together, against) in sums.values() {
            let exact = if *together > cap {
                cut += 1;
                (against * cap).div_ceil(*together)
            } else {
                *against
            };
            assert!(exact <= cap && (exact > 0) == (*against > 0));
            noes += exact;
            room += cap.min(*together);
        }
        assert_eq!(u128::from(result.hold_at_most), noes);
        let yeses = u128::from(result.reduction.permit_weight);
        assert!(yeses + noes <= room, "more than the caps allow");
        assert!(result.reduction.hold_weight <= result.hold_at_most);

        // One more no never helps the action.
        let judge = dice.below(judges) as usize;
        voters[judge].2 = true;
        let after = weighed(&voters, caps).unwrap();
        assert!(after.hold_at_most >= result.hold_at_most);
        assert!(after.reduction.permit_weight <= result.reduction.permit_weight);
        // Nobody has more or less weight because of what it says.
        assert_eq!(
            after.reduction.admitted_weights,
            result.reduction.admitted_weights
        );
    }
    assert!(cut > 1_000, "only {cut} families were cut");
}

#[test]
fn the_largest_weights_are_counted_exactly_or_refused() {
    let caps = Caps {
        per_member: u64::MAX,
        per_cohort: u64::MAX,
    };
    // Two halves of an odd number: the tally loses one, the noes do not.
    let family = vec![(1, u64::MAX, true), (1, u64::MAX, true)];
    let result = weighed(&family, caps).unwrap();
    assert_eq!(result.reduction.hold_weight, u64::MAX - 1);
    assert_eq!(result.hold_at_most, u64::MAX);

    let two_families = vec![(1, u64::MAX, true), (2, u64::MAX, true)];
    assert_eq!(weighed(&two_families, caps), Err(Error::Overflow));
    let one_yes = vec![(1, u64::MAX, true), (2, u64::MAX, false)];
    assert_eq!(weighed(&one_yes, caps).unwrap().hold_at_most, u64::MAX);
}
