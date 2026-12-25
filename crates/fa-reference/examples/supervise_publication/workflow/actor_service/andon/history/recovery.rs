//! Historical startup retains an unbound source observer, never a live source.
//! The original native cursor and checkpoint reducer own every semantic check.
use super::super::{
    Config, Control, Custody, Deadline, ElapsedTick, FileOversight, RecoveryReserve, SubmitProfile,
    TopologySelection, debug, guarded, stop_recovery,
};
use crate::workflow::continuation::{
    checkpoint::{self, AcknowledgedOutput},
    guarded::mediated::profile::History,
};
use fa_reference::action::consequence::delivery::{
    persistent::{
        JournalError,
        observed::{
            driver::topology::checkpoint::TopologyCheckpoint,
            guarded::{
                evaluation::{
                    FileEvaluatedOversightRoles,
                    andon::{FileAndonRecovery, FileMediatedAndonRecovery},
                },
                recovery::FileGuardedRecoveryProgress,
            },
            mediation::FileMediationObserver,
        },
        requests::FileRequestStatus,
    },
    publication_gate::PublicationLimits,
};

pub(super) enum Recovery {
    Ordinary(FileAndonRecovery),
    Mediated {
        run: FileMediatedAndonRecovery,
        history: History,
        output: AcknowledgedOutput,
    },
}

impl Recovery {
    pub(super) fn begin<F>(
        config: &Config,
        settings: &super::super::Settings,
        profile: &SubmitProfile,
        validation: Option<PublicationLimits>,
        custody: &Custody,
        topology: Option<(TopologySelection, AcknowledgedOutput)>,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<(Self, bool), String>
    where
        F: FnMut() -> ElapsedTick,
    {
        let mut pending = false;
        let topology = match topology {
            Some((TopologySelection::Existing(selected), output)) => {
                let history = selected.history(config, &mut || {
                    deadline.check(time())?;
                    pending |= control.recovery_pending_peer()?;
                    Ok(())
                })?;
                Some((history, output))
            }
            Some((TopologySelection::Create(_), _)) => {
                return Err("historical topology requires exact retained recovery custody".into());
            }
            None => None,
        };
        let mut base = profile.requirements(config);
        if let Some((history, _)) = &topology {
            base.minimum = history.minimum(custody.anchor(), profile.minimum())?;
        }
        let expected = settings.recovery_requirements(base)?;
        let expected = match validation {
            Some(limits) => expected.require_publication(limits).map_err(debug)?,
            None => expected,
        };
        let recovery = match topology {
            Some((history, output)) => {
                let run = FileOversight::begin_open_mediated_andon_guarded_anchored(
                    &config.store,
                    config.profile.clone(),
                    &expected,
                    &history.requirement,
                    &settings.protocol,
                    custody.anchor(),
                )
                .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
                .map_err(guarded::unconfirmed)?;
                // The complete source cut must cover every original event.
                // An older work budget cannot silently cover a later suffix.
                history.check_extent(run.progress().total_events)?;
                Self::Mediated {
                    run,
                    history,
                    output,
                }
            }
            None => Self::Ordinary(
                FileOversight::begin_open_andon_guarded(
                    &config.store,
                    config.profile.clone(),
                    &expected,
                    &settings.protocol,
                    custody.anchor(),
                )
                .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
                .map_err(guarded::unconfirmed)?,
            ),
        };
        Ok((recovery, pending))
    }

    pub(super) fn progress(&self) -> FileGuardedRecoveryProgress {
        match self {
            Self::Ordinary(run) => run.progress(),
            Self::Mediated { run, .. } => run.progress(),
        }
    }

    pub(super) fn advance(
        &mut self,
        expected_events: usize,
        max_events: usize,
    ) -> Result<FileGuardedRecoveryProgress, JournalError> {
        match self {
            Self::Ordinary(run) => run.advance(expected_events, max_events),
            Self::Mediated { run, .. } => run.advance(expected_events, max_events),
        }
    }

    pub(super) fn recorded_request(&self, request: u64) -> Result<FileRequestStatus, JournalError> {
        match self {
            Self::Ordinary(run) => run.recorded_request(request),
            Self::Mediated { run, .. } => run.recorded_request(request),
        }
    }

    pub(super) fn stop<F>(
        self,
        config: &Config,
        custody: &Custody,
        control: &mut Control,
        deadline: &Deadline,
        time: &mut F,
    ) -> Result<(), String>
    where
        F: FnMut() -> ElapsedTick,
    {
        match self {
            Self::Ordinary(run) => stop_recovery(run, custody, control, deadline, time),
            Self::Mediated {
                run,
                history,
                output,
            } => super::super::topology::stop_recovery(
                config, run, &history, custody, &output, control, deadline, time,
            ),
        }
    }

    pub(super) fn finish(
        self,
    ) -> Result<
        (
            FileOversight,
            FileEvaluatedOversightRoles,
            Option<HistoricalTopology>,
        ),
        JournalError,
    > {
        match self {
            Self::Ordinary(run) => run.finish().map(|(host, roles)| (host, roles, None)),
            Self::Mediated {
                run,
                history,
                output,
            } => {
                let original = history
                    .checkpoint()
                    .expect("v2 source custody admitted")
                    .clone();
                // This is the original Fence only. No clock observation, Sweep,
                // next-source load or source certification can be introduced.
                let (host, roles) = run.finish()?;
                let source = HistoricalTopology {
                    observer: roles.topology_observer,
                    original,
                    output,
                };
                let evaluated = FileEvaluatedOversightRoles {
                    oversight: roles.oversight,
                    evaluator: roles.evaluator.expect("original recovered evaluator"),
                };
                Ok((host, evaluated, Some(source)))
            }
        }
    }
}

pub(super) struct HistoricalTopology {
    observer: FileMediationObserver,
    original: TopologyCheckpoint,
    output: AcknowledgedOutput,
}

pub(super) struct Retention {
    pub(super) history: super::super::Retention,
    pub(super) source: Option<HistoricalTopology>,
}

impl Retention {
    pub(super) fn retain(&self, host: &FileOversight) -> Result<(), String> {
        // Capture before either independent write. Keeping the original unbound
        // observer rules out unjournaled source work throughout this service.
        let source = self
            .source
            .as_ref()
            .map(|source| {
                source
                    .observer
                    .evaluated_topology_checkpoint(host, &source.original)
                    .map_err(debug)
            })
            .transpose();
        let history = self.history.retain(host);
        let source = source.and_then(|saved| match (&self.source, saved) {
            (Some(source), Some(saved)) => source.output.retain(&saved),
            _ => Ok(()),
        });
        checkpoint::combine(history, source)
    }

    pub(super) fn failure(&self, host: &FileOversight, error: String) -> String {
        let error = match self.retain(host) {
            Ok(()) => error,
            Err(retention) => format!("{error}; {retention}"),
        };
        guarded::acknowledged(host.revision(), &error)
    }
}
