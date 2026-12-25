//! One explicit live opportunity over the driver's original topology source.
//! The wire queues an action. Only the trusted scheduler enters source work,
//! after independent Stop, with rebind and fresh certification on separate turns.
use super::{FileSupervisedDriver, Service, debug, profile};
use fa_reference::action::consequence::delivery::persistent::requests::actor::FileTopologyOutcome;
use fa_reference::action::consequence::mediation::CutCheck;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Armed,
    Open,
    Consumed,
}

pub(super) struct Window {
    sampled_draws: u64,
    phase: Phase,
}

impl Window {
    pub(super) fn new(settings: &profile::TopologyControlSettings) -> Self {
        Self {
            sampled_draws: settings.pause_after_sampled_draws,
            phase: Phase::Armed,
        }
    }
}

impl Service {
    pub(crate) fn topology_control_boundary(&self) -> Option<u64> {
        self.topology_control
            .as_ref()
            .filter(|window| window.phase == Phase::Armed)
            .map(|window| window.sampled_draws)
    }

    pub(crate) fn topology_control_open(&self) -> bool {
        self.topology_control
            .as_ref()
            .is_some_and(|window| window.phase == Phase::Open)
    }

    pub(crate) fn open_topology_control(
        &mut self,
        driver: &mut FileSupervisedDriver,
    ) -> Result<(), String> {
        if self.retirement.is_some()
            || self.started.elapsed() >= self.wall
            || self
                .active
                .as_ref()
                .is_none_or(|active| active.topology_control.is_none())
        {
            return Err("selected topology opportunity lost its original operator custody".into());
        }
        let window = self
            .topology_control
            .as_mut()
            .filter(|window| window.phase == Phase::Armed)
            .ok_or("topology opportunity is absent or already consumed")?;
        driver
            .set_topology_control_opportunity(true)
            .map_err(debug)?;
        window.phase = Phase::Open;
        Ok(())
    }

    /// Return true only after the original fresh source check was acknowledged
    /// and independently verified. A rebind receipt alone cannot resume work.
    pub(crate) fn advance_topology_control(
        &mut self,
        driver: &mut FileSupervisedDriver,
    ) -> Result<bool, String> {
        if !self.topology_control_open() {
            return Err("topology advancement requires its original open opportunity".into());
        }
        if self.retirement.is_some()
            || self.started.elapsed() >= self.wall
            || self
                .active
                .as_ref()
                .is_none_or(|active| active.topology_control.is_none())
        {
            self.close_topology_control(driver)?;
            return Err("topology opportunity ended before acknowledged certification".into());
        }
        let receipt = match driver.advance_topology_control() {
            Ok(Some(receipt)) => receipt,
            Ok(None) => return Ok(false),
            Err(error) => {
                self.close_topology_control(driver)?;
                return Err(debug(error));
            }
        };
        match receipt.outcome() {
            FileTopologyOutcome::Completed => {
                self.close_topology_control(driver)?;
                let report = receipt.refresh().ok_or(
                    "completed topology operation lacks its original source acknowledgment",
                )?;
                if report.refusal.is_some()
                    || !matches!(&report.checked, Some(Ok(CutCheck::Verified(_))))
                {
                    return Err("original topology source did not certify current coverage; publication remains contained".into());
                }
                Ok(true)
            }
            FileTopologyOutcome::Failed => {
                self.close_topology_control(driver)?;
                Err("original topology operation failed without completed certification; any acknowledged revocation remains in force".into())
            }
            _ => Ok(false),
        }
    }

    fn close_topology_control(&mut self, driver: &mut FileSupervisedDriver) -> Result<(), String> {
        if let Some(window) = self.topology_control.as_mut() {
            window.phase = Phase::Consumed;
        }
        driver
            .set_topology_control_opportunity(false)
            .map_err(debug)
    }
}
