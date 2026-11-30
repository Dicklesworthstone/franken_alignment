//! Retain prediction and independent assessment on the same accounted owner.
//! The recipe selects the original raw/owned predictor. Neither the evaluator
//! nor recovery may reconstruct its observer or renew its lifetime allowance.
use super::{
    Config, FileIndependentEvaluator, FileOversight, Loaded, Selection, debug, learned_recovery,
    operator,
};
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::{
    JournalError, RecoveryReserve,
    observed::{
        decoder::learned::FileLearnedRecoveryProgress,
        governance::campaigns::FilePolicyGovernor,
        guarded::{
            anchored::FileHistoryAnchor,
            evaluation::andon::{
                FileAndonRecoveryRequirements,
                learned::{
                    FileAndonLearnedRecovery,
                    predictive::{FileAndonPredictor, FilePredictiveAndonLearnedRecovery},
                },
            },
            predictive::FilePredictiveRoles,
        },
        reviewer::peer::control::FileRecoveryStop,
        stream::FileStreamProposal,
    },
};

pub(super) fn required(loaded: &Loaded) -> bool {
    loaded.generation.required_pre_output_forecast().is_some()
        || loaded.generation.required_owned_pre_output_forecast().is_some()
}

/// These live combinations need their own complete role-preserving boundary.
/// The new nonmediated path cannot silently lose topology or campaign custody.
pub(super) fn check_selection(loaded: &Loaded) -> Result<(), String> {
    if required(loaded)
        && (loaded.topology.is_some()
            || loaded.creation_campaigns.is_some()
            || loaded.expected_campaigns.is_some())
    {
        return Err(
            "predictive learned evaluation requires a nonmediated owner without policy campaigns"
                .into(),
        );
    }
    Ok(())
}

/// The existing helper-weight replay port rejects required prediction. Refuse
/// that selected capability before an accounted owner or listener can escape;
/// successful evaluation cannot manufacture its missing mutation contract.
pub(super) fn check_operator(
    loaded: &Loaded,
    selected: Option<&operator::Selection>,
) -> Result<(), String> {
    check_selection(loaded)?;
    if required(loaded)
        && selected.is_some_and(|selected| selected.settings.credibility_promotion.is_some())
    {
        return Err("predictive learned evaluation does not support credibility promotion".into());
    }
    Ok(())
}

fn prediction(loaded: &Loaded) -> Result<FileAndonPredictor, JournalError> {
    match (
        loaded.generation.required_pre_output_forecast(),
        loaded.generation.required_owned_pre_output_forecast(),
    ) {
        (Some(raw), None) => Ok(FileAndonPredictor::Raw(raw.clone())),
        (None, Some(owned)) => Ok(FileAndonPredictor::Owned(owned.clone())),
        _ => Err(Error::Binding.into()),
    }
}

type Recovered = (
    learned_recovery::Custody,
    Option<FilePolicyGovernor>,
    FileIndependentEvaluator,
);

fn retain_predictive_roles(
    host: FileOversight,
    roles: FilePredictiveRoles,
) -> Result<Recovered, JournalError> {
    // The native accounted constructor/finalizer guarantees this separate role.
    // Do not substitute an observer, getter or newly enabled evaluator on error.
    let evaluator = roles.evaluator.ok_or(Error::Binding)?;
    Ok((
        (
            host,
            roles.oversight.human,
            Some(roles.consistency_observer),
            roles.oversight.identity_observer,
        ),
        roles.oversight.policy_governor,
        evaluator,
    ))
}

impl Selection {
    pub(super) fn create_predictive(
        &self,
        config: &Config,
        loaded: &Loaded,
    ) -> Result<(learned_recovery::Custody, FileIndependentEvaluator), String> {
        check_selection(loaded)?;
        self.settings.creation()?;
        let guards = learned_recovery::requirements(config, loaded).guards;
        let registration = super::super::credential::registration(loaded)?;
        let (host, roles) =
            FileOversight::create_predictive_andon_guarded_with_learned_generation_reserved(
                &config.store,
                config.profile.clone(),
                &guards,
                registration,
                prediction(loaded).map_err(debug)?,
                self.settings.protocol.clone(),
                self.settings.joint,
                &self.settings.config,
                loaded.generation.clone(),
                RecoveryReserve::terminal(),
            )
            .map_err(debug)?;
        let (custody, governor, evaluator) = retain_predictive_roles(host, roles).map_err(debug)?;
        drop(governor);
        Ok((custody, evaluator))
    }
}

/// Select one original cursor before event zero, then reuse the same cooperative
/// replay/Stop driver. Boxing keeps mutually exclusive native candidates out of
/// the already deep unoptimized operator stack.
pub(super) enum Recovery {
    Plain(Box<FileAndonLearnedRecovery>),
    Predictive(Box<FilePredictiveAndonLearnedRecovery>),
}

impl Recovery {
    pub(super) fn begin(
        selected: &Selection,
        config: &Config,
        loaded: &Loaded,
        expected: &FileAndonRecoveryRequirements,
        anchor: &FileHistoryAnchor,
    ) -> Result<Self, JournalError> {
        if required(loaded) {
            let prediction = prediction(loaded)?;
            let recovery =
                FileOversight::begin_open_predictive_andon_guarded_anchored_with_learned_generation(
                    &config.store,
                    config.profile.clone(),
                    expected,
                    &selected.settings.protocol,
                    &prediction,
                    &loaded.generation,
                    anchor,
                )?;
            Ok(Self::Predictive(Box::new(recovery)))
        } else {
            let recovery = FileOversight::begin_open_andon_guarded_anchored_with_learned_generation(
                &config.store,
                config.profile.clone(),
                expected,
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
            Self::Plain(run) => Ok(Self::Plain(Box::new(run.require_recovery_reserve(reserve)?))),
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

    pub(super) fn into_recovery_stop(self, operation: u64) -> Result<FileRecoveryStop, JournalError> {
        match self {
            Self::Plain(run) => run.into_recovery_stop(operation),
            Self::Predictive(run) => run.into_recovery_stop(operation),
        }
    }

    pub(super) fn finish(self) -> Result<Recovered, JournalError> {
        // Each native finalizer rechecks the complete independent contract.
        match self {
            Self::Plain(run) => {
                let (host, roles) = run.finish()?;
                Ok((
                    (
                        host,
                        roles.oversight.human,
                        None,
                        roles.oversight.identity_observer,
                    ),
                    roles.oversight.policy_governor,
                    roles.evaluator,
                ))
            }
            Self::Predictive(run) => {
                let (host, roles) = run.finish()?;
                retain_predictive_roles(host, roles)
            }
        }
    }
}
