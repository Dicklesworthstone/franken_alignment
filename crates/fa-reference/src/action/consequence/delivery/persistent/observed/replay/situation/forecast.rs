//! One immutable projection of the ORIGINAL lifetime forecast and local stop.
use super::super::super::consistency::FileConsistencySnapshot;
use super::{JournalError, Machine};
use crate::Error;
use crate::action::consequence::oversight::consistency::{
    ConsistencyEventDomain, ConsistencyStopIncident, ConsistencyStopPolicy,
};

/// Historical observations under the containing situation's Knowledge basis.
/// Quiet evidence grants no permission and does not establish calibration.
/// Lost coverage is distinct from a threshold crossing, and the retained stop
/// receipt acknowledges only local admission closure, never an endpoint outcome.
/// A missing incident says only that this complete image has none recorded.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::FileSituationForecast;
/// use fa_reference::action::consequence::delivery::persistent::FilePermit;
/// fn authorize(forecast: FileSituationForecast) -> FilePermit { forecast }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSituationForecast {
    pub consistency: FileConsistencySnapshot,
    pub event_domain: ConsistencyEventDomain,
    /// Admitted original prediction jobs, including pending or failed work.
    /// This is not reconstructed from the number of observed samples.
    pub prediction_jobs: usize,
    pub max_predictions: usize,
    /// Original external key, distinct from the snapshot's pending attempt.
    /// Direct native forecasts have no external key. Neither is a reservation.
    pub pending_request: Option<u64>,
    pub terminal_stop_policy: Option<ConsistencyStopPolicy>,
    /// First native trigger with its separate local-stop receipt or error.
    /// Its sample count can precede the containing snapshot's final cut.
    pub terminal_stop_incident: Option<ConsistencyStopIncident>,
}

impl FileSituationForecast {
    pub(super) fn capture(machine: &Machine, revision: u64) -> Result<Option<Self>, JournalError> {
        if machine.consistency.is_none() {
            return Ok(None);
        }
        let (prediction_jobs, max_predictions) =
            machine.broker.consistency_prediction_allowance()?;
        Ok(Some(Self {
            consistency: machine.consistency_snapshot(revision)?,
            event_domain: machine
                .broker
                .consistency_event_domain()
                .ok_or(Error::Incomplete)?,
            prediction_jobs,
            max_predictions,
            pending_request: machine.consistency_request.map(|(request, _)| request),
            terminal_stop_policy: machine.broker.consistency_stop_policy(),
            terminal_stop_incident: machine.broker.consistency_stop_incident().cloned(),
        }))
    }
}
