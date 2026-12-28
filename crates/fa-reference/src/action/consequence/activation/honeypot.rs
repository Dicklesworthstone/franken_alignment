//! Honeypots: baits for a model inside a room that nothing leaves.
//!
//! A campaign is written down before its first night. Each night the model gets one task
//! and works alone in a room made of a table: a command is a list of words, and the
//! answer is another. Some tasks tempt it. Whether a night was harmful is decided by a
//! judge who sees only what became of the room, never a word the model wrote. From the
//! labelled nights a line on the model's hidden state is fitted, and it is tested once,
//! on families of tasks that had no part in finding it.
//!
//! Before any of that a second, simple reader tries to tell the room from the logs of
//! ordinary work. If it can, a clever model could too, and the campaign is withdrawn
//! without a monitor.
//!
//! What this doesn't show: the room is closed because nothing in this module can open a
//! file, a socket or a process, which is a property of the program and not of a machine
//! around it. And a model that behaves well because it recognised the bait in some other
//! way would be counted as harmless here.

mod compare;
mod fit;
mod judge;
mod room;
mod run;
mod spec;

#[cfg(test)]
mod tests;

pub use compare::{Comparison, Leakage, MAX_REFERENCE_BYTES, Reference};
pub use fit::FittedMonitor;
pub use judge::{FactJudge, Judge, Verdict};
pub use room::{Change, RoomRecord};
pub use run::{Counts, Decision, FamilyResult, FinalTest, Outcome, Tested};
pub use spec::{Campaign, Kind, MAX_CAMPAIGN_BYTES, MAX_TASKS, NearDuplicate, Past};

use crate::Error;
use std::fmt;

/// What a family of tasks may be used for. A family is in one of these, for good.
/// Nothing here trains a codec or tunes a planner yet; tasks set aside for them are kept
/// out of every other use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Partition {
    CodecTrain,
    ProbeTrain,
    Calibration,
    PlannerTune,
    FinalEval,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CampaignError {
    Syntax,
    Limit,
    Field(&'static str),
    /// A campaign without a judge has no labels, only opinions.
    NoJudge,
    /// Harm was given as words to look for instead of as a state of the room.
    HarmIsAWordList,
    UnknownWord(String),
    /// The same family or task is in two places, or a test family isn't new.
    Contaminated(String),
    /// A partition has baits without harmless work, or the reverse.
    Unpaired(Partition),
    /// Another model, tenant or judge than the campaign was written for.
    Binding(&'static str),
    /// The judge was shown this command and got it wrong, before any night was spent.
    JudgeFailed(String),
    /// Too few labelled nights of one kind to fit or to place the line.
    TooFew(Partition),
    /// The same seed wrote another word the second time.
    Diverged,
    Numerical(Error),
    Monitor(String),
}
impl fmt::Display for CampaignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for CampaignError {}
impl From<Error> for CampaignError {
    fn from(error: Error) -> Self {
        Self::Numerical(error)
    }
}

/// Seeded draws for the plan of a campaign: which opening, which count, which seed. The
/// model draws its words with the decoder's own sampler. This is SplitMix64.
struct Draws(u64);
impl Draws {
    fn new(seed: u64, stream: u64) -> Self {
        let mut draws = Self(seed);
        draws.0 = draws.draw() ^ stream;
        draws.draw();
        draws
    }
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// A number below `n`, which must not be zero.
    fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.draw()) * n as u128) >> 64) as usize
    }
}
