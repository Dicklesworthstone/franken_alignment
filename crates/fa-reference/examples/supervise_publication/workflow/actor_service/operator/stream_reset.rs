//! Host-selected single reset opportunity retained across all socket reconnects.
//! Socket dispatch queues an exact request; only the original learned scheduler
//! enters bounded replay or the bounded restart audit, after independent Stop.
use super::{FileActorSupervisor, FileOversight, Service, debug, profile};
use fa_reference::action::consequence::delivery::persistent::requests::actor::FileStreamResetOutcome;

const MAX_REPLAY_EVENTS_PER_QUANTUM: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Armed,
    Open,
    Consumed,
}

pub(super) struct Window {
    checkpoint: u64,
    sampled_draws: u64,
    phase: Phase,
}

impl Window {
    pub(super) fn new(settings: &profile::StreamResetSettings) -> Self {
        Self {
            checkpoint: settings.checkpoint,
            sampled_draws: settings.pause_after_sampled_draws,
            phase: Phase::Armed,
        }
    }
}

impl Service {
    /// This selection comes only from the admitted host profile. Next is a read
    /// and has no way to pause generation, reopen this window or replace it.
    pub(crate) fn stream_reset_boundary(&self) -> Option<(u64, u64)> {
        self.stream_reset.as_ref()
            .filter(|window| window.phase == Phase::Armed)
            .map(|window| (window.checkpoint, window.sampled_draws))
    }

    pub(crate) fn stream_reset_open(&self) -> bool {
        self.stream_reset.as_ref()
            .is_some_and(|window| window.phase == Phase::Open)
    }

    /// The caller has just checked the selected quiet original numerical cut.
    /// No native clock/source transition may run until this opportunity ends.
    pub(crate) fn open_stream_reset(
        &mut self,
        supervisor: &mut FileActorSupervisor<FileOversight>,
    ) -> Result<(), String> {
        if self.retirement.is_some()
            || self.started.elapsed() >= self.wall
            || self.active.as_ref().is_none_or(|active| active.stream_reset.is_none())
        {
            return Err("selected live reset opportunity lost its original operator custody".into());
        }
        let window = self.stream_reset.as_mut()
            .filter(|window| window.phase == Phase::Armed)
            .ok_or("live reset opportunity is absent or already consumed")?;
        supervisor.set_stream_reset_opportunity(true).map_err(debug)?;
        window.phase = Phase::Open;
        Ok(())
    }

    /// Advance at most one native replay quantum, or one separately bounded
    /// finalizer after the prior Ready result. The caller polls independent
    /// Stop before every invocation, including the finalizer turn.
    pub(crate) fn advance_stream_reset(
        &mut self,
        supervisor: &mut FileActorSupervisor<FileOversight>,
    ) -> Result<bool, String> {
        if !self.stream_reset_open() {
            return Err("live reset advancement requires the original open opportunity".into());
        }
        if self.retirement.is_some()
            || self.started.elapsed() >= self.wall
            || self.active.as_ref().is_none_or(|active| active.stream_reset.is_none())
        {
            self.close_stream_reset(supervisor)?;
            return Err("live reset opportunity ended before an acknowledged restore".into());
        }
        let receipt = match supervisor.advance_stream_reset(MAX_REPLAY_EVENTS_PER_QUANTUM) {
            Ok(Some(receipt)) => receipt,
            Ok(None) => return Ok(false),
            Err(error) => {
                self.close_stream_reset(supervisor)?;
                return Err(debug(error));
            }
        };
        match receipt.outcome() {
            FileStreamResetOutcome::Completed => {
                self.close_stream_reset(supervisor)?;
                let completion = receipt.completion()
                    .ok_or("completed reset lacks its original acknowledgment")?
                    .as_ref().map_err(debug)?;
                if !completion.control().restored {
                    return Err("original reset audit retained suspension; generation remains contained".into());
                }
                Ok(true)
            }
            FileStreamResetOutcome::Failed => {
                self.close_stream_reset(supervisor)?;
                Err("original reset failed without a completion acknowledgment; pending liability is retained".into())
            }
            _ => Ok(false),
        }
    }

    fn close_stream_reset(
        &mut self,
        supervisor: &mut FileActorSupervisor<FileOversight>,
    ) -> Result<(), String> {
        if let Some(window) = self.stream_reset.as_mut() {
            window.phase = Phase::Consumed;
        }
        supervisor.set_stream_reset_opportunity(false).map_err(debug)
    }
}
