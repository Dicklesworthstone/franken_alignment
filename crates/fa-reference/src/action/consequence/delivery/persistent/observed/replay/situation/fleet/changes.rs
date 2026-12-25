//! Independent anchor comparisons over the same bounded fleet replay scheduler.
use super::super::changes::{
    FileSituationChanges, FileSituationChangesBasis, FileSituationChangesPage,
};
use super::{
    Error, FileSituationFleetCoverage, FileSituationFleetLimits, FileSituationFleetProgress,
    FileSituationFleetReplay, FileSituationFleetReplayStatus, FileSituationReadFailure,
    FileSituationReplay, JournalError, Knowledge, MAX_SITUATION_PAGE_ATTEMPTS,
    MAX_SITUATION_REPLAY_EVENTS, MemberCapture,
};
use crate::action::consequence::oversight::actor::UnknownReason;
use std::{fmt, rc::Rc};

/// A complete declared roster of separately anchored comparisons. Every admitted
/// event runs once. No before-cut escapes until the member's entire suffix is
/// checked; failed or unanchored members remain explicit Unknown slots.
pub struct FileSituationFleetChangesReplay {
    replay: FileSituationFleetReplay,
}
impl fmt::Debug for FileSituationFleetChangesReplay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSituationFleetChangesReplay")
            .field("progress", &self.progress())
            .finish_non_exhaustive()
    }
}
impl FileSituationFleetChangesReplay {
    /// Original ordinary/raw/owned numerical readers must already bind their
    /// independent configuration and anchor. A None or unanchored input is
    /// unavailable, never compared with an invented empty baseline.
    pub fn new(
        inputs: Vec<(u64, Option<FileSituationReplay>)>,
        limits: FileSituationFleetLimits,
    ) -> Result<Self, JournalError> {
        Ok(Self {
            replay: FileSituationFleetReplay::admit(inputs, limits, true)?,
        })
    }
    pub fn progress(&self) -> FileSituationFleetProgress {
        self.replay.progress()
    }
    pub fn advance(&mut self, events: usize) -> Result<FileSituationFleetProgress, JournalError> {
        self.replay.advance(events)
    }
    pub fn finish(self) -> Result<FileSituationFleetChanges, JournalError> {
        let (captures, coverage) = self.replay.finish_members()?;
        let mut members = Vec::with_capacity(captures.len());
        for (id, result) in captures {
            let result = match result {
                Ok(MemberCapture::Changes(changes)) => Ok(changes),
                Ok(MemberCapture::Situation(_)) => return Err(Error::Binding.into()),
                Err(reason) => Err(reason),
            };
            members.push((id, result));
        }
        Ok(FileSituationFleetChanges {
            capture: Rc::new(()),
            members,
            coverage,
        })
    }
    pub fn complete(mut self) -> Result<FileSituationFleetChanges, JournalError> {
        while self.progress().status == FileSituationFleetReplayStatus::Reading {
            self.advance(MAX_SITUATION_REPLAY_EVENTS)?;
        }
        self.finish()
    }
}

/// Historical comparisons; independent revisions, clocks and balances remain
/// separate. Empty differences still carry both cuts and original forecast state.
pub struct FileSituationFleetChanges {
    capture: Rc<()>,
    members: Vec<(u64, Result<FileSituationChanges, FileSituationReadFailure>)>,
    coverage: FileSituationFleetCoverage,
}
impl fmt::Debug for FileSituationFleetChanges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSituationFleetChanges")
            .field("coverage", &self.coverage)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct FileSituationFleetChangesPageToken {
    capture: Rc<()>,
    member: usize,
    offset: usize,
}
impl fmt::Debug for FileSituationFleetChangesPageToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileSituationFleetChangesPageToken")
            .field("member", &self.member)
            .field("offset", &self.offset)
            .finish_non_exhaustive()
    }
}
#[derive(Debug)]
pub struct FileSituationFleetChangesPage {
    pub coverage: FileSituationFleetCoverage,
    pub member: u64,
    pub observation: Knowledge<FileSituationChangesPage, FileSituationChangesBasis>,
    pub failure: Option<FileSituationReadFailure>,
    /// None completes the declared roster even when some members remain Unknown.
    pub next: Option<FileSituationFleetChangesPageToken>,
}
impl FileSituationFleetChanges {
    pub fn coverage(&self) -> FileSituationFleetCoverage {
        self.coverage
    }

    /// One bounded member comparison or its explicit Unknown observation.
    /// Complete enumeration includes unchanged, empty and unavailable members.
    pub fn page(
        &self,
        continuation: Option<&FileSituationFleetChangesPageToken>,
        limit: usize,
    ) -> Result<FileSituationFleetChangesPage, JournalError> {
        if limit == 0 {
            return Err(Error::InvalidInput.into());
        }
        if limit > MAX_SITUATION_PAGE_ATTEMPTS {
            return Err(Error::Limit.into());
        }
        let (index, offset) = match continuation {
            Some(token) if Rc::ptr_eq(&token.capture, &self.capture) => {
                (token.member, token.offset)
            }
            Some(_) => return Err(Error::Binding.into()),
            None => (0, 0),
        };
        let (id, changes) = self.members.get(index).ok_or(Error::Binding)?;
        let (observation, failure, next_offset) = match changes {
            Ok(changes) => {
                let observation = changes.page(offset, limit)?;
                let next_offset = match &observation {
                    Knowledge::Known { value, .. } if !value.enumeration_complete => {
                        Some(value.offset + value.changes.len())
                    }
                    Knowledge::Known { .. } => None,
                    _ => return Err(Error::Binding.into()),
                };
                (observation, None, next_offset)
            }
            Err(reason) => {
                if offset != 0 {
                    return Err(Error::Binding.into());
                }
                (
                    Knowledge::Unknown {
                        reason: UnknownReason::ControllerUnavailable,
                    },
                    Some(*reason),
                    None,
                )
            }
        };
        let next = if let Some(offset) = next_offset {
            Some(FileSituationFleetChangesPageToken {
                capture: Rc::clone(&self.capture),
                member: index,
                offset,
            })
        } else if index + 1 < self.members.len() {
            Some(FileSituationFleetChangesPageToken {
                capture: Rc::clone(&self.capture),
                member: index + 1,
                offset: 0,
            })
        } else {
            None
        };
        Ok(FileSituationFleetChangesPage {
            coverage: self.coverage,
            member: *id,
            observation,
            failure,
            next,
        })
    }
}
