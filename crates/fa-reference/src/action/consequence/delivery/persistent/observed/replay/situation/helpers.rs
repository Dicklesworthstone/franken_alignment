//! What a stored history knows about its helpers: what every campaign said about
//! them, which changes were refused, and which live cases the next campaign has to
//! contain. Reading it changes nothing and allows nothing.
use super::{
    FileSituation, FileSituationBasis, FileSituationOrigin, FileSituationReplay,
    FileSituationReplayStatus, JournalError,
};
use crate::Error;
use crate::action::consequence::oversight::credibility::{CredibilityReport, SharedMisses};
use crate::round::review::andon::WindowAccounting;
use std::collections::BTreeMap;

/// A service that takes its weights from the labels of its own reviews has this
/// instead of campaigns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveLabels {
    pub report: CredibilityReport,
    /// Whether the families are the ones that fail together.
    pub shared_misses: SharedMisses,
    pub weight_changes: usize,
    /// The accounted false stops, if the service has an andon budget per period.
    pub false_stops: Option<BTreeMap<u64, WindowAccounting>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelperHistory {
    pub basis: FileSituationBasis,
    /// The authority's own report as a JSON object.
    pub report: String,
    pub live: Option<LiveLabels>,
}

impl FileSituationReplay {
    /// The answer comes from the completely replayed history, never from a part.
    pub fn finish_helpers(self) -> Result<HelperHistory, JournalError> {
        match self.status {
            FileSituationReplayStatus::Ready => {}
            FileSituationReplayStatus::Reading => return Err(Error::Incomplete.into()),
            FileSituationReplayStatus::Failed => return Err(JournalError::Unavailable),
        }
        let basis = FileSituation::capture(
            &self.profile,
            &self.machine,
            self.events.len(),
            FileSituationOrigin::CanonicalImage,
            self.anchored_through,
        )?
        .basis;
        let broker = &self.machine.broker;
        // Only a service without live labels has no such report.
        let live = match broker.credibility_report() {
            Err(Error::Incomplete) => None,
            Err(error) => return Err(error.into()),
            Ok(report) => Some(LiveLabels {
                report,
                shared_misses: broker.shared_misses()?,
                weight_changes: broker.credibility_promotions()?.len(),
                false_stops: match broker.andon_ledger() {
                    Err(Error::Incomplete) => None,
                    Err(error) => return Err(error.into()),
                    Ok(ledger) => Some(ledger.windows().clone()),
                },
            }),
        };
        Ok(HelperHistory {
            basis,
            report: broker.helper_report()?,
            live,
        })
    }
}
