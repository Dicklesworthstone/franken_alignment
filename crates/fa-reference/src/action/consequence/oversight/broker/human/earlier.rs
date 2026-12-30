//! What stopped an action before the review that let it pass.
//!
//! A held action may be reviewed again, also on the same evidence, and the actor may ask
//! for the same thing once more. The objections of the last review alone would then show
//! the person an action that nobody opposed.
use super::Objections;
use crate::action::consequence::Consequence;
use std::collections::BTreeSet;
use std::sync::Arc;

/// How many earlier reviews the person sees one by one, the latest. All are counted.
pub const MAX_LISTED_STOPS: usize = 16;

/// A review that did not let the action pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedReview {
    /// The actor may have asked for the same thing as another attempt.
    pub attempt: u64,
    pub round: u64,
    /// The version of the evidence that the helpers judged. Every attempt counts its own.
    /// If a request has the same attempt and the same version, its last review saw
    /// exactly what this one saw.
    pub input_revision: u64,
    pub consequence: Consequence,
    pub objections: Objections,
    /// The helpers that abstained or gave no vote.
    pub silent: BTreeSet<String>,
}

/// Everything that stopped the same action earlier, under whatever attempt number: the
/// same bytes for the same object. If one byte is different, it is another action.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EarlierStops {
    /// The latest of them, in the order in which they ended.
    pub reviews: Vec<Arc<StoppedReview>>,
    pub reviews_in_all: u64,
    /// The requests about this action that the person rejected.
    pub rejected: BTreeSet<u64>,
}

impl EarlierStops {
    pub fn is_empty(&self) -> bool {
        self.reviews_in_all == 0 && self.rejected.is_empty()
    }
}

/// Every review of one broker that stopped an action, in the order in which they ended.
/// A broker begins a limited number of rounds, and each is in here once at most.
#[derive(Debug, Default)]
pub(in super::super) struct StopRecord(Vec<Arc<StoppedReview>>);

impl StopRecord {
    /// A review that led to more evidence and is applied as well counts once.
    pub(in super::super) fn add(&mut self, review: StoppedReview) {
        if self.0.iter().all(|known| known.round != review.round) {
            self.0.push(Arc::new(review));
        }
    }

    /// What stopped any of these attempts.
    pub(super) fn about(&self, attempts: &BTreeSet<u64>) -> EarlierStops {
        let known = self.0.iter();
        let about: Vec<_> = known
            .filter(|review| attempts.contains(&review.attempt))
            .collect();
        let first = about.len().saturating_sub(MAX_LISTED_STOPS);
        EarlierStops {
            reviews: about[first..].iter().copied().cloned().collect(),
            reviews_in_all: about.len() as u64,
            rejected: BTreeSet::new(),
        }
    }
}
