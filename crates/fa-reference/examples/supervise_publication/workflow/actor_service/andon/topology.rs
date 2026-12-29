//! One ordinary Tower owner retains source mediation and independent accounting.
//! Admission uses the original profile parsers, source custodian and driver.
use super::{
    BoundSocket, Config, Control, CreationOutput, Custody, Deadline, ElapsedTick, FileGuardSet,
    FileGuardedRecoveryStatus, FileOversight, Mode, OwnerStart, PeerProfile, Profile,
    PublicationProfile, RecoveryReserve, Retention, check_deployment, debug, destination, guarded,
    series,
};
use crate::workflow::continuation::{
    checkpoint::{self, AcknowledgedOutput, Output},
    creation::topology::Selection as CreationTopology,
    guarded::mediated::profile::{History, Selection as RecoveryTopology},
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanReviewer,
    credibility::FileIndependentEvaluator,
    driver::{
        FileSupervisedDriver,
        topology::{FileDriverTopology, checkpoint::TopologyCheckpoint},
    },
    guarded::{
        FileOversightRoles, evaluation::andon::FileMediatedAndonRecovery,
        mediated::FileMediatedBootstrap,
    },
    mediation::FileMediationObserver,
};
use fa_reference::{Error, action::consequence::delivery::persistent::JournalError};
use std::{fs, path::Path};

pub(in super::super) enum Selection {
    Create(CreationTopology),
    Existing(RecoveryTopology),
}

impl Selection {
    pub(in super::super) fn read(path: &Path, open: bool) -> Result<Self, String> {
        if open {
            RecoveryTopology::read(path).map(Self::Existing)
        } else {
            CreationTopology::read(path).map(Self::Create)
        }
    }

    pub(super) fn check_mode(&self, mode: &Mode<'_>) -> Result<(), String> {
        match (self, mode) {
            (Self::Create(selected), Mode::Create(_)) if selected.acknowledged_output().is_some() => Ok(()),
            (Self::Existing(selected), Mode::Existing(_))
                if selected.checkpoint_selected() && selected.retention_requested() => Ok(()),
            _ => Err("accounted topology requires fa.mediated-create/2 or independently anchored fa.mediated-submit/2 with a new retain_checkpoint output".into()),
        }
    }

    pub(super) fn input_paths(&self) -> Vec<&Path> {
        match self {
            Self::Create(selected) => selected.input_paths().to_vec(),
            Self::Existing(selected) => selected.input_paths(),
        }
    }

    pub(super) fn admit_output(
        &self,
        config: &Config,
        inputs: &[&Path],
    ) -> Result<AcknowledgedOutput, String> {
        let path = match self {
            Self::Create(selected) => selected.acknowledged_output(),
            Self::Existing(selected) => selected.acknowledged_output(),
        }
        .ok_or("accounted topology requires a new independent source checkpoint output")?;
        let output = AcknowledgedOutput::admit(config, path)?;
        let identity = destination(output.path())?;
        if inputs
            .iter()
            .map(|path| destination(path))
            .collect::<Result<Vec<_>, _>>()?
            .contains(&identity)
        {
            return Err("source checkpoint output must be distinct from every input and the independent history output".into());
        }
        Ok(output)
    }
}

struct Retained {
    history: Retention,
    archive: AcknowledgedOutput,
    capture: Option<Output>,
    reconciled: Option<TopologyCheckpoint>,
}
impl Retained {
    fn retain(
        &self,
        host: &FileOversight,
        source: Option<&FileDriverTopology>,
    ) -> Result<(), String> {
        let history = self.history.retain(host);
        let source = if let Some(capture) = &self.capture {
            capture.retain(host, source)
        } else if let Some(saved) = &self.reconciled {
            match host.history_anchor().map_err(debug) {
                Ok(anchor) if &anchor == saved.history_anchor() => self.archive.retain(saved),
                Ok(_) => Err("source checkpoint retention refused: the owner advanced after reconciliation without retained source custody; keep the earlier pair and use native terminal checkpoint recovery".into()),
                Err(error) => Err(error),
            }
        } else {
            Err("source checkpoint retention unavailable before original source binding; acknowledged history is retained independently".into())
        };
        checkpoint::combine(history, source)
    }

    fn failure(
        &self,
        host: &FileOversight,
        source: Option<&FileDriverTopology>,
        error: String,
    ) -> String {
        let error = match self.retain(host, source) {
            Ok(()) => error,
            Err(retention) => format!("{error}; {retention}"),
        };
        guarded::acknowledged(host.revision(), &error)
    }
}

struct Started {
    host: FileOversight,
    oversight: FileOversightRoles,
    evaluator: FileIndependentEvaluator,
    observer: Option<FileMediationObserver>,
    source: Option<FileDriverTopology>,
    retained: Retained,
    next: Option<(RecoveryTopology, History)>,
    owner_start: OwnerStart,
}

pub(super) fn serve<F>(
    config: Config,
    actor: &Profile,
    reviewer: &PeerProfile,
    publication: Option<&PublicationProfile>,
    selected: super::Selection<'_>,
    topology: Selection,
    creation: Option<CreationOutput>,
    custody: Option<Custody>,
    archive: AcknowledgedOutput,
    socket: BoundSocket,
    mut control: Control,
    deadline: Deadline,
    mut time: F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let super::Selection {
        settings,
        mode,
        requests,
        generation,
        operator,
        governor,
        evaluator,
        prechecks,
        ..
    } = selected;
    let validation = publication
        .map(PublicationProfile::simple_limits)
        .transpose()?;
    let Started {
        host,
        oversight,
        evaluator: evaluator_role,
        mut observer,
        mut source,
        mut retained,
        next,
        owner_start,
    } = match (topology, mode) {
        (Selection::Create(selection), Mode::Create(_)) => {
            let mut prepared = selection.prepare(&config, &mut || deadline.check(time()))?;
            let capture = prepared.take_output().expect("v2 source custody admitted");
            let guards = FileGuardSet {
                stream: None,
                decoder: None,
                decoder_stop: None,
                source: Some(config.source_policy),
                identity: None,
                campaigns: governor.map(|settings| settings.campaign_requirement()),
                credential: None,
                judges: settings.judges(&config),
            };
            deadline.check(time())?;
            let (host, roles) = FileOversight::create_mediated_andon_guarded_reserved(
                &config.store,
                config.profile.clone(),
                &guards,
                None,
                FileMediatedBootstrap {
                    topology: prepared.loaded().graph().clone(),
                    reserve: RecoveryReserve::terminal(),
                    publication: validation,
                },
                settings.protocol.clone(),
                settings.joint,
                &settings.config,
            )
            .map_err(debug)?;
            let retained = Retained {
                history: Retention::Creation(creation.expect("creation custody admitted")),
                archive,
                capture: Some(capture),
                reconciled: None,
            };
            let source = match prepared.bind(&host, roles.topology_observer) {
                Ok(source) => source,
                Err(error) => return Err(retained.failure(&host, None, error)),
            };
            Started {
                host,
                oversight: roles.oversight,
                evaluator: roles.evaluator.expect("original atomic evaluator"),
                observer: None,
                source: Some(source),
                retained,
                next: None,
                owner_start: OwnerStart::Ordinary,
            }
        }
        (Selection::Existing(selection), Mode::Existing(profile)) => {
            let custody = custody.expect("recovery custody admitted");
            let mut pending = false;
            let history = selection.history(&config, &mut || {
                deadline.check(time())?;
                pending |= control.recovery_pending_peer()?;
                Ok(())
            })?;
            let mut base = profile.requirements(&config);
            base.minimum = history.minimum(custody.anchor(), profile.minimum())?;
            let expected = settings.recovery_requirements(base)?;
            let expected = match validation {
                Some(limits) => expected.require_publication(limits).map_err(debug)?,
                None => expected,
            };
            let mut recovery = FileOversight::begin_open_mediated_andon_guarded_anchored(
                &config.store,
                config.profile.clone(),
                &expected,
                &history.requirement,
                &settings.protocol,
                custody.anchor(),
            )
            .and_then(|run| run.require_recovery_reserve(RecoveryReserve::terminal()))
            .map_err(guarded::unconfirmed)?;
            history.check_extent(recovery.progress().total_events)?;
            loop {
                deadline.check(time())?;
                pending |= control.recovery_pending_peer()?;
                let progress = recovery.progress();
                if progress.status == FileGuardedRecoveryStatus::Ready {
                    break;
                }
                recovery
                    .advance(progress.replayed_events, 1)
                    .map_err(guarded::unconfirmed)?;
            }
            if pending {
                return stop_recovery(
                    &config,
                    recovery,
                    &history,
                    &custody,
                    &archive,
                    &mut control,
                    &deadline,
                    &mut time,
                );
            }
            // This live composition always installs a fresh source. A historical
            // receipt-only selection cannot silently spend new source work.
            let mut new_request = false;
            for &request in requests {
                match recovery.recorded_request(request) {
                    Ok(_) => {}
                    Err(JournalError::Contract(Error::Missing)) => new_request = true,
                    Err(error) => return Err(guarded::unconfirmed(error)),
                }
            }
            if !new_request {
                return Err("live accounted topology recovery requires a genuinely new scheduled request; recorded-only history cannot acquire a new source".into());
            }
            let now = time();
            deadline.check(now)?;
            let (recovered, saved) = recovery
                .finish_reconciled_with_checkpoint(
                    history
                        .checkpoint()
                        .expect("exact v2 source checkpoint admitted"),
                    || now,
                )
                .map_err(guarded::unconfirmed)?;
            let retained = Retained {
                history: Retention::Recovery(custody),
                archive,
                capture: None,
                reconciled: Some(saved),
            };
            if let Err(error) =
                guarded::mediated::require_settled(&recovered.owner, &recovered.outcomes)
            {
                return Err(retained.failure(&recovered.owner, None, error));
            }
            Started {
                host: recovered.owner,
                oversight: recovered.roles.oversight,
                evaluator: recovered
                    .roles
                    .evaluator
                    .expect("original recovered evaluator"),
                observer: Some(recovered.roles.topology_observer),
                source: None,
                retained,
                next: Some((selection, history)),
                owner_start: OwnerStart::Reconciled,
            }
        }
        _ => return Err("accounted topology mode changed after admission".into()),
    };
    let acknowledged = host.revision();
    if let Err(error) = check_deployment(&config, &host, publication)
        .and_then(|_| prechecks.map_or(Ok(()), |schedule| schedule.check_reconciled(&host)))
        .and_then(|_| deadline.check(time()))
    {
        return Err(retained.failure(&host, source.as_ref(), error));
    }
    let live_governor =
        match (governor, oversight.policy_governor) {
            (Some(settings), Some(role)) => Some((settings, role)),
            (None, None) => None,
            _ => return Err(retained.failure(
                &host,
                source.as_ref(),
                "native accounted topology returned a different governor inventory than selected"
                    .into(),
            )),
        };
    let (port, mut driver) = host.into_supervised_driver();
    let human = oversight.human;
    let prepared = (|| {
        checkpoint_live(&mut control, &mut driver, &human, &deadline, &mut time)?;
        if let Some((selection, history)) = next {
            if driver
                .supervisor()
                .host()
                .map_err(debug)?
                .inspect()
                .stop
                .is_some()
            {
                return Err("the original domain is terminally stopped".into());
            }
            let next = selection.next(&config, history, &mut || {
                checkpoint_live(&mut control, &mut driver, &human, &deadline, &mut time)
            })?;
            checkpoint_live(&mut control, &mut driver, &human, &deadline, &mut time)?;
            let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
            let (bound, capture) = next.bind(
                &mut host,
                observer.take().expect("original source observer"),
            )?;
            source = Some(bound);
            retained.capture = Some(capture.expect("new source output admitted"));
        }
        Ok(())
    })();
    if let Err(error) = prepared {
        return Err(match driver.supervisor().host() {
            Ok(host) => retained.failure(&host, source.as_ref(), error),
            Err(failure) => guarded::acknowledged(
                acknowledged,
                &format!("{error}; paired retention unavailable: {}", debug(failure)),
            ),
        });
    }
    let result = series::serve_ready_driver_with_evaluator(
        config,
        actor,
        reviewer,
        publication,
        series::Options {
            requests,
            open: owner_start == OwnerStart::Reconciled,
            credibility: None,
        },
        generation,
        operator,
        socket,
        port,
        driver,
        human,
        source,
        owner_start,
        Some(control),
        live_governor,
        evaluator.map(|settings| (settings, evaluator_role)),
        prechecks,
        deadline,
        time,
        |host, source, _| retained.retain(host, source),
    );
    result.map_err(|error| guarded::acknowledged(acknowledged, &error))
}

fn checkpoint_live<F>(
    control: &mut Control,
    driver: &mut FileSupervisedDriver,
    human: &FileHumanReviewer,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    deadline.check(time())?;
    if control.checkpoint(driver, human, deadline, time)? {
        return Err("original native Stop acknowledged before accounted topology intake; no new work admitted".into());
    }
    Ok(())
}

pub(super) fn stop_recovery<F>(
    config: &Config,
    recovery: FileMediatedAndonRecovery,
    history: &History,
    custody: &Custody,
    archive: &AcknowledgedOutput,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    let identity = fs::canonicalize(&config.store).map_err(debug)?;
    let target = recovery
        .into_recovery_stop(control.recovery_operation()?)
        .map_err(debug)?;
    let outcome = control.stop_recovery(target, deadline, time)?;
    let mut message = outcome.terminal_message();
    if let Ok(stopped) = &outcome.application.result {
        let retained_history = custody.retain(stopped.history_anchor());
        let retained_source = history
            .checkpoint()
            .ok_or_else(|| "missing original source custody".to_owned())
            .and_then(|saved| {
                saved
                    .after_admission_stop(&config.profile, &identity, stopped)
                    .map_err(debug)
            })
            .and_then(|saved| archive.retain(&saved));
        if let Err(error) = checkpoint::combine(retained_history, retained_source) {
            message.push_str(&format!("; paired retention failed: {error}; preserve the previous archives; no Stop retry was sent"));
        }
    }
    Err(message)
}
