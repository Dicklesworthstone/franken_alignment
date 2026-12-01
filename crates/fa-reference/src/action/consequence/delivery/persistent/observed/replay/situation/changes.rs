//! Compare the two endpoints of an independently anchored history in one replay.
use super::{
    Error, FileSituation, FileSituationAttempt, FileSituationBasis, FileSituationForecast, FileSituationOrigin,
    FileSituationReplay, FileSituationReplayProgress, FileSituationReplayStatus,
    FileSituationSummary, JournalError, MAX_SITUATION_REPLAY_EVENTS,
};
use std::collections::BTreeMap;

/// Observations at two cuts. Intermediate events are not inferred from endpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileSituationAttemptChange {
    pub before: Option<FileSituationAttempt>,
    pub after: Option<FileSituationAttempt>,
}

/// Whole-cut accounting accompanies every comparison, even if no attempt differs.
#[derive(Debug)]
pub struct FileSituationChanges {
    pub before_basis: FileSituationBasis,
    pub after_basis: FileSituationBasis,
    pub before_summary: FileSituationSummary,
    pub after_summary: FileSituationSummary,
    pub before_forecast: Option<FileSituationForecast>,
    pub after_forecast: Option<FileSituationForecast>,
    /// Only differing endpoints, ordered by original attempt ID.
    pub attempts: Vec<FileSituationAttemptChange>,
}

/// Holds the baseline privately until every original suffix event passes replay.
pub struct FileSituationChangesReplay {
    replay: FileSituationReplay,
    anchor_position: usize,
    before: Option<FileSituation>,
}

impl FileSituationReplay {
    /// Select changes before advancing an anchored ordinary or numerical replay.
    /// Uses the same checked journal image and any already bound numerical recipe.
    pub fn changes_since_anchor(self) -> Result<FileSituationChangesReplay, JournalError> {
        if self.position != 0 || self.status == FileSituationReplayStatus::Failed {
            return Err(Error::Stale.into());
        }
        let anchor_position = usize::try_from(self.anchored_through.ok_or(Error::Missing)?)
            .map_err(|_| Error::Limit)?;
        let mut changes = FileSituationChangesReplay {
            replay: self,
            anchor_position,
            before: None,
        };
        changes.capture_baseline()?;
        Ok(changes)
    }
}

impl FileSituationChangesReplay {
    fn capture_baseline(&mut self) -> Result<(), JournalError> {
        if self.before.is_none() && self.replay.position == self.anchor_position {
            let status = self.replay.status;
            self.replay.status = FileSituationReplayStatus::Failed;
            self.before = Some(FileSituation::capture(
                &self.replay.profile,
                &self.replay.machine,
                self.anchor_position,
                FileSituationOrigin::CanonicalImage,
                self.replay.anchored_through,
            )?);
            self.replay.status = status;
        }
        Ok(())
    }

    pub fn progress(&self) -> FileSituationReplayProgress {
        self.replay.progress()
    }

    /// Spend at most the supplied number of original events across both cuts.
    pub fn advance(&mut self, events: usize) -> Result<FileSituationReplayProgress, JournalError> {
        if events > MAX_SITUATION_REPLAY_EVENTS {
            return Err(Error::Limit.into());
        }
        if self.before.is_none() {
            let prefix = events.min(self.anchor_position - self.replay.position);
            self.replay.advance(prefix)?;
            self.capture_baseline()?;
            return self.replay.advance(events - prefix);
        }
        self.replay.advance(events)
    }

    pub fn finish(self) -> Result<FileSituationChanges, JournalError> {
        let after = self.replay.finish()?;
        let before = self.before.ok_or(Error::Incomplete)?;
        let mut endpoints = BTreeMap::new();
        for row in before.attempts {
            endpoints.insert(row.attempt, FileSituationAttemptChange { before: Some(row), after: None });
        }
        for row in after.attempts {
            endpoints.entry(row.attempt)
                .or_insert(FileSituationAttemptChange { before: None, after: None })
                .after = Some(row);
        }
        let attempts = endpoints.into_values().filter(|row| row.before != row.after).collect();
        Ok(FileSituationChanges {
            before_basis: before.basis,
            after_basis: after.basis,
            before_summary: before.summary,
            after_summary: after.summary,
            before_forecast: before.forecast,
            after_forecast: after.forecast,
            attempts,
        })
    }
}
