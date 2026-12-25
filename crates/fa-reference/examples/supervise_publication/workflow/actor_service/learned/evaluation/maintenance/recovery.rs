//! One complete numerical replay with exact independent accounting and guards.
use super::{Config, Loaded, Settings, debug, topology};
use fa_reference::action::consequence::delivery::persistent::{
    JournalError, RecoveryReserve, observed::{
        FileOversight, decoder::learned::FileLearnedRecoveryProgress,
        guarded::evaluation::andon::{FileAndonRecoveryRequirements,
            learned::{FileAndonLearnedRecovery, FileMediatedAndonLearnedRecovery,
                FilePredictiveMediatedAndonLearnedRecovery,
                predictive::FilePredictiveAndonLearnedRecovery}},
        mediation::FileMediationObserver,
    },
};
pub(super) use fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::FileLearnedRecoveryStatus as Status;

pub(super) enum Recovery {
    Plain(Box<FileAndonLearnedRecovery>),
    Mediated(Box<FileMediatedAndonLearnedRecovery>),
    Predictive(Box<FilePredictiveAndonLearnedRecovery>),
    PredictiveMediated(Box<FilePredictiveMediatedAndonLearnedRecovery>),
}

impl Recovery {
    pub(super) fn begin(
        config: &Config,
        loaded: &Loaded,
        settings: &Settings,
        expected: &FileAndonRecoveryRequirements,
    ) -> Result<Self, String> {
        let anchor = loaded
            .recovery_anchor
            .as_ref()
            .ok_or("maintenance requires an independent history anchor")?;
        let prediction = if super::super::predictive::required(loaded) {
            Some(super::super::predictive::prediction(loaded).map_err(debug)?)
        } else {
            None
        };
        if let Some(history) = topology::history(loaded)? {
            if let Some(prediction) = prediction.as_ref() {
                let run = FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
                    &config.store, config.profile.clone(), expected, &history.requirement,
                    &settings.protocol, prediction, &loaded.generation, anchor,
                ).and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal())).map_err(debug)?;
                history.check_extent(run.progress().total_events)?;
                return Ok(Self::PredictiveMediated(Box::new(run)));
            }
            let run =
                FileOversight::begin_open_mediated_andon_guarded_anchored_with_learned_generation(
                    &config.store,
                    config.profile.clone(),
                    expected,
                    &history.requirement,
                    &settings.protocol,
                    &loaded.generation,
                    anchor,
                )
                .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
                .map_err(debug)?;
            // A paired source cut must cover this complete canonical history,
            // not merely a valid prefix. Refuse a stale cut before any replay,
            // recovery Fence, or accounting mutation can be acknowledged.
            history.check_extent(run.progress().total_events)?;
            Ok(Self::Mediated(Box::new(run)))
        } else {
            if let Some(prediction) = prediction.as_ref() {
                let run = FileOversight::begin_open_predictive_andon_guarded_anchored_with_learned_generation(
                    &config.store, config.profile.clone(), expected, &settings.protocol,
                    prediction, &loaded.generation, anchor,
                ).and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal())).map_err(debug)?;
                return Ok(Self::Predictive(Box::new(run)));
            }
            let run = FileOversight::begin_open_andon_guarded_anchored_with_learned_generation(
                &config.store,
                config.profile.clone(),
                expected,
                &settings.protocol,
                &loaded.generation,
                anchor,
            )
            .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
            .map_err(debug)?;
            Ok(Self::Plain(Box::new(run)))
        }
    }

    pub(super) fn progress(&self) -> FileLearnedRecoveryProgress {
        match self {
            Self::Plain(run) => run.progress(),
            Self::Mediated(run) => run.progress(),
            Self::Predictive(run) => run.progress(),
            Self::PredictiveMediated(run) => run.progress(),
        }
    }

    pub(super) fn advance(
        &mut self,
        completed: usize,
    ) -> Result<FileLearnedRecoveryProgress, JournalError> {
        match self {
            Self::Plain(run) => run.advance(completed, 1),
            Self::Mediated(run) => run.advance(completed, 1),
            Self::Predictive(run) => run.advance(completed, 1),
            Self::PredictiveMediated(run) => run.advance(completed, 1),
        }
    }

    pub(super) fn finish(
        self,
    ) -> Result<(FileOversight, Option<FileMediationObserver>), JournalError> {
        match self {
            Self::Plain(run) => {
                let (host, roles) = run.finish()?;
                drop(roles);
                Ok((host, None))
            }
            Self::Mediated(run) => {
                let (host, roles) = run.finish()?;
                // Keep the original observer unbound. Drop every human,
                // evaluator, governor and identity role without issuing a port.
                Ok((host, Some(roles.topology_observer)))
            }
            Self::Predictive(run) => {
                let (host, roles) = run.finish()?;
                // The predictor remains in the original owner; no observer,
                // evaluator or publication role is used by offline maintenance.
                drop(roles);
                Ok((host, None))
            }
            Self::PredictiveMediated(run) => {
                let (host, roles) = run.finish()?;
                Ok((host, Some(roles.topology_observer)))
            }
        }
    }
}
