//! Pump the selected original operator at existing native Stop checkpoints.
//! An operator transport failure retires only that sidecar. A granted Fence
//! is observed through the original Stop cleanup before any forward work.

use super::super::evaluator;
use super::super::operator::Service;
use super::{
    Config, Deadline, ElapsedTick, FileHumanReviewer, FileOversight, FileSupervisedDriver,
    PeerProfile,
};
use crate::workflow::control::Control as StopControl;
use fa_reference::action::consequence::delivery::persistent::observed::{
    decoder::checkpoint::stream::FileDecoderStreamCheckpoint, guarded::anchored::FileHistoryAnchor,
    reviewer::peer::control::FileRecoveryStop,
};

pub(super) struct Control {
    stop: StopControl,
    operator: Option<Service>,
    evaluator: Option<evaluator::Service>,
}

impl Control {
    pub(super) fn new(
        config: &Config,
        operation: u64,
        profile: Option<&PeerProfile>,
    ) -> Result<Self, String> {
        Ok(Self {
            stop: StopControl::new(config, operation, profile)?,
            operator: None,
            evaluator: None,
        })
    }

    pub(super) fn install_operator(&mut self, operator: Option<Service>) {
        self.operator = operator;
    }

    pub(super) fn take_operator(&mut self) -> Option<Service> {
        self.operator.take()
    }

    pub(super) fn install_evaluator(&mut self, evaluator: Option<evaluator::Service>) {
        self.evaluator = evaluator;
    }

    pub(super) fn take_evaluator(&mut self) -> Option<evaluator::Service> {
        self.evaluator.take()
    }

    pub(super) fn has_operator(&self) -> bool {
        self.operator.is_some()
    }

    pub(super) fn has_evaluator(&self) -> bool {
        self.evaluator.is_some()
    }

    pub(super) fn has_live_evaluator(&self) -> bool {
        self.evaluator
            .as_ref()
            .is_some_and(|service| !service.is_retired())
    }

    /// Stop accepting labels before terminal-only reply work. The original
    /// service can drain a previously produced response but cannot use a
    /// partially received request to mutate the retained final history.
    pub(super) fn finish_evaluator(&mut self) {
        if let Some(evaluator) = &mut self.evaluator {
            evaluator.finish();
        }
    }

    pub(super) fn checkpoint_evaluator(&mut self, driver: &mut FileSupervisedDriver) {
        // A queued source-control operation owns an exact predecessor until its
        // separate fresh certification turn. Keep the same evaluator quiet.
        if self.operator.as_ref().is_some_and(|service| {
            service.topology_control_boundary().is_some()
                || service.topology_control_open()
                || service.stream_reset_boundary().is_some()
                || service.stream_reset_open()
        }) {
            return;
        }
        if let Some(evaluator) = &mut self.evaluator {
            evaluator.checkpoint_driver(driver);
        }
    }

    /// Enter one explicit opportunity after initial certification and before
    /// native intent, numerical work or actor intake. Only original source
    /// operations run here; deadline observations never stamp the owner.
    pub(super) fn topology_opportunity<F>(
        &mut self,
        driver: &mut FileSupervisedDriver,
        reviewer: &FileHumanReviewer,
        deadline: &Deadline,
        poll_ms: u64,
        frontier: (
            super::sequence::Mode,
            Option<&super::sequence::live_topology::RecoveryBoundary>,
        ),
        time: &mut F,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let Some(boundary) = self
            .operator
            .as_ref()
            .and_then(Service::topology_control_boundary)
        else {
            return Ok(true);
        };
        let (mode, recovered) = frontier;
        if let Some(recovered) = recovered {
            recovered.check_owner(driver, boundary, mode)?;
        } else {
            if mode.is_recovery() {
                return Err(
                    "native recovered topology control lost its original continuation witness"
                        .into(),
                );
            }
            super::sequence::live_topology::check_owner(driver, boundary, mode)?;
        }
        self.operator
            .as_mut()
            .ok_or("native topology operator is missing")?
            .open_topology_control(driver)?;
        loop {
            deadline.check(time())?;
            // The same independent Stop precedes acceptance, rebind and fresh
            // certification. Governor and evaluator work remains deferred.
            if self.checkpoint(driver, reviewer, deadline, time)? {
                return Ok(false);
            }
            let completed = self
                .operator
                .as_mut()
                .ok_or("native topology operator is missing")?
                .advance_topology_control(driver)?;
            if completed {
                // Resume ordinary work only after another independent Stop
                // checkpoint; a Rebound receipt never reaches this branch.
                return self
                    .checkpoint(driver, reviewer, deadline, time)
                    .map(|stopped| !stopped);
            }
            crate::workflow::pause(poll_ms.clamp(1, 50));
        }
    }

    /// Open exactly the selected completed/cancelled native generation cut.
    /// Every replay quantum and the separate finalizer follow original Stop;
    /// source, clock stamps, evaluator and governor writes remain deferred.
    pub(super) fn stream_reset_opportunity<F>(
        &mut self,
        driver: &mut FileSupervisedDriver,
        config: &mut Config,
        saved: &FileDecoderStreamCheckpoint,
        reviewer: &FileHumanReviewer,
        deadline: &Deadline,
        poll_ms: u64,
        time: &mut F,
    ) -> Result<Option<u64>, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let (checkpoint, sampled_draws) = self
            .operator
            .as_ref()
            .and_then(Service::stream_reset_boundary)
            .ok_or("native reset requires its original unconsumed operator opportunity")?;
        if checkpoint != saved.id() {
            return Err("native reset opportunity selects another original checkpoint".into());
        }
        // Recovery withdrew the source and clock. Prepare their original live
        // values while still paused, before freezing the cooperative reset cut.
        deadline.check(time())?;
        if self.quiet_checkpoint(driver, reviewer, deadline, time)? {
            return Ok(None);
        }
        super::refresh(driver, config, time)?;
        deadline.check(time())?;
        if self.quiet_checkpoint(driver, reviewer, deadline, time)? {
            return Ok(None);
        }
        {
            let mut host = driver.supervisor_mut().host_mut().map_err(super::debug)?;
            super::stamp(&mut host, deadline, time)?;
        }
        super::live_reset::check_boundary(driver, saved, sampled_draws)?;
        self.operator
            .as_mut()
            .ok_or("native reset operator is missing")?
            .open_stream_reset(driver.supervisor_mut())?;
        loop {
            deadline.check(time())?;
            if self.quiet_checkpoint(driver, reviewer, deadline, time)? {
                return Ok(None);
            }
            let service = self
                .operator
                .as_mut()
                .ok_or("native reset operator is missing")?;
            if service.advance_stream_reset(driver)? {
                let (acknowledged, operation) = service
                    .completed_stream_reset()
                    .ok_or("native reset lacks its original successful acknowledgment")?;
                if acknowledged != saved.id() || operation == 0 {
                    return Err(
                        "native reset acknowledgment selects another original checkpoint".into(),
                    );
                }
                // Keep the finalizer and the first fresh-generation action on
                // opposite sides of an independent Stop checkpoint.
                if self.quiet_checkpoint(driver, reviewer, deadline, time)? {
                    return Ok(None);
                }
                return Ok(Some(operation));
            }
            crate::workflow::pause(poll_ms.clamp(1, 50));
        }
    }

    /// Service only original Stop and operator traffic. This also protects the
    /// successful reset cut until the rechecked fresh intent has been written.
    pub(super) fn quiet_checkpoint<F>(
        &mut self,
        driver: &mut FileSupervisedDriver,
        reviewer: &FileHumanReviewer,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        if self.stop.checkpoint(driver, reviewer, deadline, time)? {
            if let Some(evaluator) = &mut self.evaluator {
                evaluator.retire();
            }
            return Ok(true);
        }
        if let Some(operator) = &mut self.operator {
            operator.checkpoint();
        }
        if self.stop.native_stop(driver, time)? {
            if let Some(evaluator) = &mut self.evaluator {
                evaluator.retire();
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Pump the retained original operator session after a Stop/drain attempt.
    /// Its selected grants remain independent; this never retries cleanup or
    /// reissues a grant when actor ingress has failed.
    pub(super) fn checkpoint_operator(&mut self) {
        if let Some(operator) = &mut self.operator {
            operator.checkpoint();
        }
    }

    pub(super) fn into_parts(self) -> (StopControl, Option<Service>) {
        (self.stop, self.operator)
    }

    /// Retain the SAME original Stop listener across resident request cycles.
    /// Sharing preserves its credentials, candidate quota and one-use cleanup
    /// outcome; a later review cannot provision another control allowance.
    pub(super) fn share_stop(&self) -> StopControl {
        self.stop.share()
    }

    pub(super) fn checkpoint<F>(
        &mut self,
        driver: &mut FileSupervisedDriver,
        reviewer: &FileHumanReviewer,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        if self.stop.checkpoint(driver, reviewer, deadline, time)? {
            if let Some(evaluator) = &mut self.evaluator {
                evaluator.retire();
            }
            return Ok(true);
        }
        if let Some(operator) = &mut self.operator {
            // Native source control opens immediately after initial source
            // certification. Keep the same governor quiet during Armed as
            // well as Open, preserving its finite service and current roles.
            if operator.topology_control_boundary().is_some()
                || operator.stream_reset_boundary().is_some()
            {
                operator.checkpoint();
            } else {
                operator.checkpoint_driver(driver);
            }
        }
        if self.stop.native_stop(driver, time)? {
            if let Some(evaluator) = &mut self.evaluator {
                evaluator.retire();
            }
            return Ok(true);
        }
        self.checkpoint_evaluator(driver);
        Ok(false)
    }

    pub(super) fn native_stop<F>(
        &mut self,
        driver: &mut FileSupervisedDriver,
        time: &mut F,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        self.stop.native_stop(driver, time)
    }

    /// Record a Stop that arrived after the recovery Fence and before the live source is
    /// bound. The start ends either way; the text says whether the Stop is recorded.
    pub(super) fn stop_before_live<F>(
        &mut self,
        host: &mut FileOversight,
        reviewer: &FileHumanReviewer,
        deadline: &Deadline,
        time: &mut F,
    ) -> String
    where
        F: FnMut() -> ElapsedTick,
    {
        if let Some(evaluator) = &mut self.evaluator {
            evaluator.retire();
        }
        self.stop.stop_before_live(host, reviewer, deadline, time)
    }

    pub(super) fn native_cleanup_started(&self) -> bool {
        self.stop.native_cleanup_started()
    }

    pub(super) fn recovery_boundary<F>(
        &mut self,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<bool, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        self.stop.recovery_boundary(deadline, time)
    }

    pub(super) fn recovery_operation(&self) -> Result<u64, String> {
        self.stop.recovery_operation()
    }

    /// A sealed terminal recovery never returns a live owner, even when the
    /// original admission Stop was acknowledged and its reply was lost.
    pub(super) fn stop_recovery<F>(
        &mut self,
        target: FileRecoveryStop,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<String, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        self.stop_recovery_with_history(target, None, deadline, time)
    }

    /// Preserve an acknowledged terminal cut even if its transport reply or a
    /// post-acknowledgment deadline failed. This never opens another live owner.
    pub(super) fn stop_recovery_with_history<F>(
        &mut self,
        target: FileRecoveryStop,
        history: Option<&super::anchors::Selection>,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<String, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let outcome = self.stop.stop_recovery(target, deadline, time)?;
        let message = outcome.terminal_message();
        if let (Some(selected), Ok(stopped)) = (history, &outcome.application.result) {
            // The same sealed anchored replay supplied this successful native
            // acknowledgment. Its exact successor is safe to retain directly.
            return Ok(
                match selected.finish_capture(Ok(Some(stopped.history_anchor().clone())), Ok(())) {
                    Ok(()) => message,
                    Err(error) => format!("{message}; {error}"),
                },
            );
        }
        Ok(message)
    }

    /// Preserve the already acknowledged original Stop archive even when its
    /// reply or a later budget observation fails. No owner or new replay escapes.
    pub(super) fn stop_recovery_with_anchor<F>(
        &mut self,
        target: FileRecoveryStop,
        deadline: &Deadline,
        time: &mut F,
        retained: &mut Option<FileHistoryAnchor>,
    ) -> Result<String, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let outcome = self.stop.stop_recovery(target, deadline, time)?;
        *retained = outcome
            .application
            .result
            .as_ref()
            .ok()
            .map(|history| history.history_anchor().clone());
        Ok(outcome.terminal_message())
    }

    /// Give paired source/history retention the ORIGINAL acknowledged terminal
    /// result, including when its transport reply or later deadline failed.
    pub(super) fn stop_recovery_retaining<F>(
        &mut self,
        target: FileRecoveryStop,
        deadline: &Deadline,
        time: &mut F,
        retain: impl FnOnce(&fa_reference::action::consequence::delivery::persistent::observed::shutdown::recovery::FileAdmissionStoppedHistory)
            -> Result<(), String>,
    ) -> Result<String, String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let outcome = self.stop.stop_recovery(target, deadline, time)?;
        let mut message = outcome.terminal_message();
        if let Ok(stopped) = &outcome.application.result
            && let Err(error) = retain(stopped)
        {
            message.push_str("; ");
            message.push_str(&error);
        }
        Ok(message)
    }
}
