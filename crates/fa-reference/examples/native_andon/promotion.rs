//! Original deterministic promotion only; never caller-supplied weights or truth.
#[path = "promotion/transition.rs"]
mod transition;
pub(super) use transition::{apply, report};

#[cfg(test)]
use super::{ElapsedTick, FileCredibilityUpdate, FileOversight};
#[cfg(test)]
use std::io::Write;
#[cfg(test)]
#[path = "promotion_tests.rs"]
mod tests;
