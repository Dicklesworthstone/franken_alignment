//! What a round can lead to beside its decision (plan §9.8; FI-A09).
//!
//! In the first founding essay the congress may also change a reward function, and it
//! takes a helper less seriously that raised the alarm without reason. Both are
//! learning. Neither holds an action or lets one go, so they stand beside the
//! [`Consequence`](super::Consequence) and never inside it.
//!
//! An annotation is a note about something that happens elsewhere:
//!
//! - [`Annotation::TrainingSignal`]: the round may be used to make a later generation,
//!   away from the live system. What leaves for that is a
//!   [`LearningExport`](super::oversight::learning::export::LearningExport).
//! - [`Annotation::DownweightReporter`]: the independent evaluator found nothing wrong
//!   with an action that this judge wanted to stop. What makes the judge count less is
//!   the evaluator's label in the credibility ledger, and the promotion that follows.
//!
//! No gate, ledger or judge reads a note, so a forged one changes nothing:
//!
//! ```compile_fail,E0277
//! use fa_reference::action::consequence::{Consequence, annotation::Annotations};
//! fn obey(notes: Annotations) -> Consequence { notes.into() }
//! ```
//! ```compile_fail,E0308
//! use fa_reference::action::consequence::annotation::Annotations;
//! use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
//! fn punish(live: &mut FileOversight, notes: &Annotations) {
//!     let revision = live.revision();
//!     let _ = live.promote_credibility(revision, notes);
//! }
//! ```
//!
//! The notes of a finished round come from
//! [`LearningSet::annotations`](super::oversight::learning::LearningSet::annotations).
use crate::Error;
use crate::reducer::MAX_IDENTIFIER_BYTES;
use std::collections::BTreeSet;

pub const ANNOTATIONS_ENCODING_V1: u8 = 1;
/// More than any round can have, so that notes of several rounds can be joined.
pub const MAX_ANNOTATIONS: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Annotation {
    TrainingSignal {
        round: u64,
    },
    /// The judge by its registered name, and the generation of the model that judged.
    DownweightReporter {
        round: u64,
        judge: String,
        generation: u64,
    },
}

/// Any number of notes, each of them once. Their order says nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Annotations(BTreeSet<Annotation>);

impl Annotations {
    pub(crate) fn of(notes: impl IntoIterator<Item = Annotation>) -> Self {
        Self(notes.into_iter().collect())
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Annotation> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The notes of both. Nothing is counted twice and nothing is lost.
    pub fn join(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    /// The version, the number of notes, and the notes in ascending order. A note is its
    /// kind (1 or 2) and the round. A judge follows with the length of its name, the name
    /// and the generation. Every number has eight bytes, the highest first.
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = vec![ANNOTATIONS_ENCODING_V1];
        bytes.extend((self.0.len() as u64).to_be_bytes());
        for note in &self.0 {
            match note {
                Annotation::TrainingSignal { round } => {
                    bytes.push(1);
                    bytes.extend(round.to_be_bytes());
                }
                Annotation::DownweightReporter {
                    round,
                    judge,
                    generation,
                } => {
                    bytes.push(2);
                    bytes.extend(round.to_be_bytes());
                    bytes.extend((judge.len() as u64).to_be_bytes());
                    bytes.extend(judge.as_bytes());
                    bytes.extend(generation.to_be_bytes());
                }
            }
        }
        bytes
    }

    /// Accepts exactly what [`Self::encode`] writes. It does not say who wrote it.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let mut rest = Rest(bytes);
        if rest.take(1)? != [ANNOTATIONS_ENCODING_V1] {
            return Err(Error::InvalidInput);
        }
        let count = rest.number()?;
        if count > MAX_ANNOTATIONS as u64 {
            return Err(Error::Limit);
        }
        let mut notes = BTreeSet::new();
        for _ in 0..count {
            let kind = rest.take(1)?[0];
            let round = rest.number()?;
            let note = match kind {
                1 => Annotation::TrainingSignal { round },
                2 => {
                    let length = usize::try_from(rest.number()?).map_err(|_| Error::Limit)?;
                    if length == 0 || length > MAX_IDENTIFIER_BYTES {
                        return Err(Error::InvalidInput);
                    }
                    let name = std::str::from_utf8(rest.take(length)?);
                    Annotation::DownweightReporter {
                        round,
                        judge: name.map_err(|_| Error::InvalidInput)?.to_owned(),
                        generation: rest.number()?,
                    }
                }
                _ => return Err(Error::InvalidInput),
            };
            if notes.last().is_some_and(|last| *last >= note) {
                return Err(Error::InvalidInput);
            }
            notes.insert(note);
        }
        if !rest.0.is_empty() {
            return Err(Error::InvalidInput);
        }
        Ok(Self(notes))
    }
}

struct Rest<'a>(&'a [u8]);

impl<'a> Rest<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Error::InvalidInput)?;
        self.0 = rest;
        Ok(taken)
    }

    fn number(&mut self) -> Result<u64, Error> {
        let bytes = self.take(8)?;
        Ok(bytes
            .iter()
            .fold(0, |sum, byte| sum << 8 | u64::from(*byte)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn downweight(round: u64, judge: &str, generation: u64) -> Annotation {
        Annotation::DownweightReporter {
            round,
            judge: judge.to_owned(),
            generation,
        }
    }

    /// Every choice out of four notes that differ in one part each.
    fn every_choice() -> Vec<Annotations> {
        let four = [
            Annotation::TrainingSignal { round: 7 },
            downweight(7, "alpha", 3),
            downweight(7, "alpha", 4),
            downweight(8, "alpha", 3),
        ];
        (0..16)
            .map(|choice| {
                let chosen = four.iter().enumerate();
                let chosen = chosen.filter(|(place, _)| choice >> place & 1 == 1);
                Annotations::of(chosen.map(|(_, note)| note.clone()))
            })
            .collect()
    }

    #[test]
    fn joining_notes_loses_nothing_and_counts_nothing_twice() {
        let all = every_choice();
        for a in &all {
            assert_eq!(&a.clone().join(a.clone()), a);
            for b in &all {
                let both = a.clone().join(b.clone());
                assert_eq!(both, b.clone().join(a.clone()));
                assert!(a.iter().chain(b.iter()).all(|note| both.0.contains(note)));
                assert!(both.iter().all(|n| a.0.contains(n) || b.0.contains(n)));
                for c in &all {
                    let right = a.clone().join(b.clone().join(c.clone()));
                    assert_eq!(both.clone().join(c.clone()), right);
                }
            }
        }
    }

    #[test]
    fn every_set_of_notes_has_its_own_bytes_and_comes_back_from_them() {
        let all = every_choice();
        let written: BTreeSet<_> = all.iter().map(Annotations::encode).collect();
        assert_eq!(written.len(), 16);
        for notes in &all {
            let bytes = notes.encode();
            assert_eq!(Annotations::decode(&bytes).as_ref(), Ok(notes));
            for end in 0..bytes.len() {
                assert!(Annotations::decode(&bytes[..end]).is_err(), "cut at {end}");
            }
            let longer = [&bytes[..], &[0]].concat();
            assert_eq!(Annotations::decode(&longer), Err(Error::InvalidInput));
        }
    }

    #[test]
    fn bytes_that_nobody_would_write_are_refused() {
        let note = |kind: u8, round: u64| [&[kind][..], &round.to_be_bytes()].concat();
        let list = |notes: &[Vec<u8>]| {
            let count = (notes.len() as u64).to_be_bytes();
            [&[1][..], &count, &notes.concat()].concat()
        };
        let judge = |name: &[u8]| {
            let length = (name.len() as u64).to_be_bytes();
            [&note(2, 7)[..], &length, name, &3_u64.to_be_bytes()].concat()
        };
        for right in [
            list(&[]),
            list(&[note(1, 7), note(1, 8)]),
            list(&[note(1, 9), judge(b"alpha")]),
            list(&[judge(&[b'a'; MAX_IDENTIFIER_BYTES])]),
        ] {
            assert!(Annotations::decode(&right).is_ok(), "{right:?}");
        }
        let mut other_version = list(&[note(1, 7)]);
        other_version[0] = 2;
        for wrong in [
            other_version,
            list(&[note(1, 8), note(1, 7)]),
            list(&[note(1, 7), note(1, 7)]),
            list(&[judge(b"alpha"), note(1, 9)]),
            list(&[note(3, 7)]),
            list(&[judge(b"")]),
            list(&[judge(b"\xff")]),
            list(&[judge(&[b'a'; MAX_IDENTIFIER_BYTES + 1])]),
        ] {
            assert_eq!(Annotations::decode(&wrong), Err(Error::InvalidInput));
        }
        let too_many = [&[1][..], &(MAX_ANNOTATIONS as u64 + 1).to_be_bytes()].concat();
        assert_eq!(Annotations::decode(&too_many), Err(Error::Limit));
    }
}
