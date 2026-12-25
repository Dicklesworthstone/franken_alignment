//! Choose the complete original mediated/accounted recovery before event zero.
//! Both variants retain one numerical cursor and return the original role bundle.
use super::super::predictive;
use super::{Config, FileOversight, Loaded, Selection};
use fa_reference::action::consequence::delivery::persistent::{
    JournalError, RecoveryReserve,
    observed::{
        decoder::learned::FileLearnedRecoveryProgress,
        guarded::{
            anchored::FileHistoryAnchor,
            evaluation::andon::{
                FileAndonRecoveryRequirements,
                learned::{
                    FileMediatedAndonLearnedRecovery, FilePredictiveMediatedAndonLearnedRecovery,
                },
            },
            mediated::{FileMediatedRoles, FileTopologyRequirement},
        },
        reviewer::peer::control::FileRecoveryStop,
        stream::FileStreamProposal,
    },
};

/// Boxing keeps mutually exclusive complete cursors out of the live stack.
/// No inner recovery or partial role is exposed to the service.
pub(super) enum Recovery {
    Plain(Box<FileMediatedAndonLearnedRecovery>),
    Predictive(Box<FilePredictiveMediatedAndonLearnedRecovery>),
}

impl Recovery {
    pub(super) fn begin(
        selected: &Selection,
        config: &Config,
        loaded: &Loaded,
        expected: &FileAndonRecoveryRequirements,
        topology: &FileTopologyRequirement,
        anchor: &FileHistoryAnchor,
    ) -> Result<Self, JournalError> {
        if predictive::required(loaded) {
            let prediction = predictive::prediction(loaded)?;
            let recovery = FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
                &config.store,
                config.profile.clone(),
                expected,
                topology,
                &selected.settings.protocol,
                &prediction,
                &loaded.generation,
                anchor,
            )?;
            Ok(Self::Predictive(Box::new(recovery)))
        } else {
            let recovery =
                FileOversight::begin_open_mediated_andon_guarded_anchored_with_learned_generation(
                    &config.store,
                    config.profile.clone(),
                    expected,
                    topology,
                    &selected.settings.protocol,
                    &loaded.generation,
                    anchor,
                )?;
            Ok(Self::Plain(Box::new(recovery)))
        }
    }

    pub(super) fn require_recovery_reserve(
        self,
        reserve: RecoveryReserve,
    ) -> Result<Self, JournalError> {
        match self {
            Self::Plain(run) => Ok(Self::Plain(Box::new(
                run.require_recovery_reserve(reserve)?,
            ))),
            Self::Predictive(run) => Ok(Self::Predictive(Box::new(
                run.require_recovery_reserve(reserve)?,
            ))),
        }
    }

    pub(super) fn progress(&self) -> FileLearnedRecoveryProgress {
        match self {
            Self::Plain(run) => run.progress(),
            Self::Predictive(run) => run.progress(),
        }
    }

    pub(super) fn advance(
        &mut self,
        completed: usize,
        max_events: usize,
    ) -> Result<FileLearnedRecoveryProgress, JournalError> {
        match self {
            Self::Plain(run) => run.advance(completed, max_events),
            Self::Predictive(run) => run.advance(completed, max_events),
        }
    }

    pub(super) fn learned_text_stream_message_request(
        &self,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        match self {
            Self::Plain(run) => run.learned_text_stream_message_request(request),
            Self::Predictive(run) => run.learned_text_stream_message_request(request),
        }
    }

    pub(super) fn learned_text_stream_finish_request(
        &self,
        after: u64,
        request: u64,
    ) -> Result<FileStreamProposal, JournalError> {
        match self {
            Self::Plain(run) => run.learned_text_stream_finish_request(after, request),
            Self::Predictive(run) => run.learned_text_stream_finish_request(after, request),
        }
    }

    pub(super) fn into_recovery_stop(
        self,
        operation: u64,
    ) -> Result<FileRecoveryStop, JournalError> {
        match self {
            Self::Plain(run) => run.into_recovery_stop(operation),
            Self::Predictive(run) => run.into_recovery_stop(operation),
        }
    }

    pub(super) fn finish(self) -> Result<(FileOversight, FileMediatedRoles), JournalError> {
        match self {
            Self::Plain(run) => run.finish(),
            Self::Predictive(run) => run.finish(),
        }
    }
}
