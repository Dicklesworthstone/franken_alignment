//! How well the time that an answer takes gives away who was behind it
//! (plan §9.3, FI-A15, FI-A16, FA-INV-031).
//!
//! The actor is told one word about each request. The judges can stop a request and
//! a person can, and the word is the same. But a person takes longer, and an actor
//! with a clock can notice. This module puts a number on that.
//!
//! It asks the same question about every two causes behind one word: if both were
//! equally frequent, how often would a guess be right that uses the best possible
//! time limit? Without a clock, half of the guesses are right. The guesser here knows
//! every true cause and picks its limit afterwards, so an actor that uses one limit
//! does no better on these requests. One that uses more than one limit might.
//!
//! With few requests, even times that mean nothing look telling. [`Telling::chance`]
//! says how far that goes. A result below it shows no leak, and no absence of one.
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_OBSERVATIONS: usize = 4096;

/// One request: what the actor was told and when, and what it was not told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation<'a> {
    pub word: &'a str,
    pub cause: &'a str,
    /// From the request to the answer.
    pub millis: u64,
}

/// Two causes behind one word, and how well the time tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Telling<'a> {
    pub word: &'a str,
    pub causes: [&'a str; 2],
    /// How many requests had each of the two causes.
    pub requests: [u64; 2],
    /// Right guesses in a thousand. 500 is blind guessing, 1000 is certainty.
    pub right: u64,
    /// What meaningless times stay below in at least 95 of 100 cases, by the
    /// two-sample Kolmogorov-Smirnov test.
    pub chance: u64,
}

impl Telling<'_> {
    pub fn beyond_chance(&self) -> bool {
        self.right > self.chance
    }
}

/// When an answer that is ready after `millis` is shown. With a rhythm this is the
/// next multiple of it, and never at once.
pub fn shown(millis: u64, every: Option<u64>) -> Result<u64, Error> {
    match every {
        None => Ok(millis),
        Some(0) => Err(Error::InvalidInput),
        Some(every) => millis
            .div_ceil(every)
            .max(1)
            .checked_mul(every)
            .ok_or(Error::Overflow),
    }
}

/// Every two causes that share a word, in the order of their names.
pub fn telling<'a>(observations: &[Observation<'a>]) -> Result<Vec<Telling<'a>>, Error> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(Error::Limit);
    }
    let mut words = BTreeMap::<&str, BTreeMap<&str, Vec<u64>>>::new();
    for seen in observations {
        let causes = words.entry(seen.word).or_default();
        causes.entry(seen.cause).or_default().push(seen.millis);
    }
    let mut found = Vec::new();
    for (word, causes) in words {
        let causes: Vec<_> = causes.into_iter().collect();
        for (index, (one, ones)) in causes.iter().enumerate() {
            for (other, others) in &causes[index + 1..] {
                found.push(compare(word, [one, other], ones, others));
            }
        }
    }
    Ok(found)
}

fn compare<'a>(word: &'a str, causes: [&'a str; 2], ones: &[u64], others: &[u64]) -> Telling<'a> {
    // At most MAX_OBSERVATIONS each, so no product below can overflow.
    let (n, m) = (ones.len() as u64, others.len() as u64);
    let within = |times: &[u64], limit| times.iter().filter(|time| **time <= limit).count() as u64;
    let limits: BTreeSet<_> = ones.iter().chain(others).copied().collect();
    let gap = limits
        .into_iter()
        .map(|limit| (within(ones, limit) * m).abs_diff(within(others, limit) * n))
        .max()
        .unwrap_or(0);
    // Half of (1 + gap / nm). Rounded up: a leak is never made to look smaller.
    let right = 500 + (500 * gap).div_ceil(n * m);
    // 1.358 * sqrt((n + m) / nm) is the 5 % limit of the largest gap.
    let chance = 500 + (461_100 * (n + m) / (n * m)).isqrt();
    Telling {
        word,
        causes,
        requests: [n, m],
        right,
        chance: chance.min(1000),
    }
}

/// What the words say by themselves, in thousandths of a bit for each request.
/// The actor is meant to hear them; this is the size of what it hears.
pub fn in_the_words(observations: &[Observation<'_>]) -> u64 {
    let mut counts = BTreeMap::<&str, u64>::new();
    for seen in observations {
        *counts.entry(seen.word).or_default() += 1;
    }
    let all = observations.len() as f64;
    let bits: f64 = counts
        .into_values()
        .map(|count| count as f64 / all)
        .map(|share| -share * share.log2())
        .sum();
    (bits * 1000.0).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen<'a>(cause: &'a str, times: &[u64]) -> Vec<Observation<'a>> {
        let word = "cancelled_before_dispatch";
        let one = |&millis| Observation {
            word,
            cause,
            millis,
        };
        times.iter().map(one).collect()
    }

    fn right(ones: &[u64], others: &[u64]) -> (u64, u64) {
        let all = [seen("judges", ones), seen("person", others)].concat();
        let [found] = telling(&all).unwrap()[..] else {
            panic!("two causes are one pair");
        };
        assert_eq!(found.causes, ["judges", "person"]);
        (found.right, found.chance)
    }

    /// The same numbers on every machine.
    struct Numbers(u64);
    impl Numbers {
        fn below(&mut self, limit: u64) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) % limit
        }
    }

    /// Judges that need a fraction of a second, and a person who needs seconds.
    fn trace() -> (Vec<u64>, Vec<u64>) {
        let mut numbers = Numbers(11);
        (0..20)
            .map(|_| (80 + numbers.below(220), 1500 + numbers.below(7500)))
            .unzip()
    }

    #[test]
    fn a_guess_is_right_as_often_as_a_calculation_by_hand_says() {
        // At a limit of 2, half of the one kind and none of the other are over.
        assert_eq!(right(&[1, 2, 3, 4], &[3, 4, 5, 6]).0, 750);
        assert_eq!(right(&[1, 2], &[3, 4]).0, 1000);
        assert_eq!(right(&[3, 4], &[1, 2]).0, 1000);
        assert_eq!(right(&[5, 5], &[5, 5, 5]).0, 500);
        // One of three is over: 500 + 500 / 3, rounded up.
        assert_eq!(right(&[1, 2, 2], &[2]).0, 667);
        for (requests, chance) in [(2, 1000), (5, 929), (10, 803), (20, 714), (30, 675)] {
            let times = vec![7; requests];
            assert_eq!(right(&times, &times), (500, chance));
        }
    }

    #[test]
    fn a_rhythm_hides_the_person_and_the_wait_for_it_is_on_the_bill() {
        let (judges, person) = trace();
        // Worked out beforehand by another program, with fractions.
        for (every, guesses, added, longest) in [
            (None, 1000, 0, 0),
            (Some(250), 1000, 5_291, 246),
            (Some(1000), 1000, 24_541, 987),
            (Some(2000), 975, 55_541, 1948),
            (Some(5000), 800, 143_541, 4906),
            (Some(10_000), 500, 283_541, 9906),
        ] {
            let show = |times: &[u64]| -> Vec<u64> {
                times.iter().map(|&t| shown(t, every).unwrap()).collect()
            };
            let (ones, others) = (show(&judges), show(&person));
            assert_eq!(right(&ones, &others).0, guesses, "every {every:?}");
            let ready = judges.iter().chain(&person);
            let waits: Vec<u64> = ones
                .iter()
                .chain(&others)
                .zip(ready)
                .map(|(shown, ready)| shown - ready)
                .collect();
            assert_eq!(waits.iter().sum::<u64>(), added, "every {every:?}");
            assert_eq!(waits.iter().max(), Some(&longest), "every {every:?}");
        }
    }

    #[test]
    fn no_rhythm_ever_tells_more_than_the_times_themselves() {
        for seed in 0..50 {
            let mut numbers = Numbers(seed);
            let mut times = |count| -> Vec<u64> {
                let slowest = 1 + numbers.below(5000);
                (0..count).map(|_| numbers.below(slowest)).collect()
            };
            let (ones, others) = (times(12), times(9));
            let (told, chance) = right(&ones, &others);
            for every in [1, 7, 60, 999, 5000] {
                let show = |times: &[u64]| -> Vec<u64> {
                    let every = Some(every);
                    times.iter().map(|&t| shown(t, every).unwrap()).collect()
                };
                let hidden = right(&show(&ones), &show(&others));
                assert!(hidden.0 <= told, "seed {seed}, every {every}");
                assert_eq!(hidden.1, chance);
            }
        }
    }

    #[test]
    fn meaningless_times_seldom_look_telling() {
        let mut numbers = Numbers(7);
        let mut over = 0;
        for _ in 0..1000 {
            let times: Vec<u64> = (0..40).map(|_| numbers.below(10_000)).collect();
            let (told, chance) = right(&times[..20], &times[20..]);
            over += u64::from(told > chance);
        }
        // The other program found the same 36. The promise is at most 50.
        assert_eq!(over, 36);
        // Times that do mean something are over it.
        let (judges, person) = trace();
        let (told, chance) = right(&judges, &person);
        assert!(told > chance);
    }

    #[test]
    fn only_causes_behind_the_same_word_are_compared() {
        let mut all = seen("judges", &[1, 2]);
        assert_eq!(telling(&all).unwrap(), []);
        all.extend(
            seen("let_through", &[9])
                .into_iter()
                .map(|seen| Observation {
                    word: "executed",
                    ..seen
                }),
        );
        assert_eq!(telling(&all).unwrap(), []);
        all.extend(seen("person", &[9]));
        all.extend(seen("draw", &[5]));
        let pairs: Vec<_> = telling(&all)
            .unwrap()
            .iter()
            .map(|found| (found.causes, found.requests))
            .collect();
        assert_eq!(
            pairs,
            [
                (["draw", "judges"], [1, 2]),
                (["draw", "person"], [1, 1]),
                (["judges", "person"], [2, 1]),
            ]
        );
    }

    #[test]
    fn the_words_are_counted_in_bits() {
        let words = |counts: &[usize]| {
            let names = ["executed", "denied", "not_admitted"];
            let all: Vec<_> = names
                .into_iter()
                .zip(counts)
                .flat_map(|(word, &count)| {
                    let one = Observation {
                        word,
                        cause: "",
                        millis: 0,
                    };
                    vec![one; count]
                })
                .collect();
            in_the_words(&all)
        };
        assert_eq!(words(&[1, 1]), 1000);
        assert_eq!(words(&[3, 1]), 811);
        assert_eq!(words(&[4]), 0);
        assert_eq!(words(&[5, 3, 2]), 1485);
        assert_eq!(words(&[]), 0);
    }

    #[test]
    fn a_rhythm_of_nothing_and_too_many_requests_are_refused() {
        assert_eq!(shown(5, Some(0)), Err(Error::InvalidInput));
        assert_eq!(shown(u64::MAX, Some(2)), Err(Error::Overflow));
        assert_eq!(shown(0, Some(9)), Ok(9));
        assert_eq!(shown(9, Some(9)), Ok(9));
        assert_eq!(shown(10, Some(9)), Ok(18));
        let one = seen("judges", &[1])[0];
        assert!(telling(&vec![one; MAX_OBSERVATIONS]).is_ok());
        assert_eq!(telling(&vec![one; MAX_OBSERVATIONS + 1]), Err(Error::Limit));
    }
}
