//! Select the original topology custodian for the original learned workflow.
//! No graph parser, cut checker, publication executor or recovery law is copied.
use super::{
    Config, Control, Deadline, ElapsedTick, FileHumanReviewer, FileOversight, FileSupervisedDriver,
    Loaded, RecoveryReserve, debug, fields, recovery, startup_custody,
};
use crate::workflow::continuation::{
    checkpoint::Output,
    creation::topology::Selection as Creation,
    guarded::mediated::profile::{History, Selection as Continuation},
};
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::{
    JournalError,
    observed::{
        driver::topology::FileDriverTopology, governance::campaigns::FilePolicyGovernor,
        guarded::mediated::predictive::FileMediatedPredictor, mediation::FileMediationObserver,
    },
};
use fa_reference::action::consequence::mediation::CutCheck;
use std::path::{Path, PathBuf};

pub(super) enum Selection {
    Create(Creation),
    Recover {
        selection: Continuation,
        history: History,
    },
}

#[derive(Clone, Copy)]
pub(super) enum Mode {
    Create,
    Live,
    Historical,
    Assessment,
}

const FLAG: &str = "--topology-profile";
const INVALID: &str =
    "learned topology requires one explicit --topology-profile PATH after the command inputs";

/// Remove one complete path-valued option; the original mode grammar still owns
/// every remaining flag. A missing path never consumes a neighboring option.
pub(super) fn take_option(args: &[String]) -> Result<(Vec<String>, Option<PathBuf>), String> {
    let mut remaining = Vec::new();
    let mut selected = None;
    let mut at = 0;
    while at < args.len() {
        if args[at] == FLAG {
            if at < 4 || selected.is_some() {
                return Err(INVALID.into());
            }
            let value = args.get(at + 1).ok_or(INVALID)?;
            selected = Some(fields::path(value)?);
            at += 2;
        } else {
            remaining.push(args[at].clone());
            at += 1;
        }
    }
    Ok((remaining, selected))
}

/// Contracts are independently selected before opening the authority owner.
/// Recovery loads only historical expectations here, never the next live files.
pub(super) fn admit(
    config: &Config,
    loaded: &mut Loaded,
    path: Option<&Path>,
    mode: Mode,
) -> Result<(), String> {
    let Some(path) = path else {
        return Ok(());
    };
    if loaded.topology.is_some() {
        return Err("learned topology is already selected".into());
    }
    if !matches!(mode, Mode::Create) && loaded.recovery_anchor.is_none() {
        return Err("learned topology recovery requires an independent history anchor".into());
    }
    Selection::read(config, path, mode)?.install(loaded)
}

impl Selection {
    /// Freeze the profile once. The resident service checks these same source
    /// paths and output against every entry before loading any model assets.
    pub(super) fn read(config: &Config, path: &Path, mode: Mode) -> Result<Self, String> {
        match mode {
            Mode::Create => Ok(Self::Create(Creation::read(path)?)),
            Mode::Live | Mode::Historical | Mode::Assessment => {
                let selection = Continuation::read(path)?;
                if matches!(mode, Mode::Historical) && selection.retention_requested() {
                    return Err(
                        "historical recovery cannot export a fresh topology-source checkpoint"
                            .into(),
                    );
                }
                let history = selection.history(config, &mut || Ok(()))?;
                Ok(Self::Recover { selection, history })
            }
        }
    }

    pub(super) fn install(self, loaded: &mut Loaded) -> Result<(), String> {
        if loaded.topology.is_some() {
            return Err("learned topology is already selected".into());
        }
        if let Self::Recover { history, .. } = &self {
            let anchor = loaded
                .recovery_anchor
                .as_ref()
                .ok_or("learned topology recovery requires an independent history anchor")?;
            loaded.floor = history.minimum(anchor, loaded.floor)?;
        }
        loaded.topology = Some(self);
        Ok(())
    }

    pub(super) fn input_paths(&self) -> Vec<&Path> {
        match self {
            Self::Create(selection) => selection.input_paths().into(),
            Self::Recover { selection, .. } => selection.input_paths(),
        }
    }

    pub(super) fn output_path(&self) -> Option<&Path> {
        match self {
            Self::Create(selection) => selection.acknowledged_output(),
            Self::Recover { selection, .. } => selection.acknowledged_output(),
        }
    }
}

pub(super) fn history(loaded: &Loaded) -> Result<Option<&History>, String> {
    match loaded.topology.as_ref() {
        None => Ok(None),
        Some(Selection::Recover { history, .. }) => Ok(Some(history)),
        Some(Selection::Create(_)) => {
            Err("topology creation inputs cannot reopen a learned history".into())
        }
    }
}

pub(super) struct Started {
    pub custody: recovery::Custody,
    pub source: Option<FileDriverTopology>,
    pub output: Option<Output>,
}

/// Atomic native startup or one fully guarded original recovery. Topology and
/// predictor custody stay separate; a recovered graph is not a fresh cut.
pub(super) fn start<F>(
    config: &Config,
    loaded: &Loaded,
    continuing: bool,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<Started, String>
where
    F: FnMut() -> ElapsedTick,
{
    let Some(selected) = loaded.topology.as_ref() else {
        let custody = if continuing {
            recovery::open_selected_live(config, loaded, control, deadline, time)?
        } else {
            recovery::create_selected(config, loaded)?
        };
        return Ok(Started {
            custody,
            source: None,
            output: None,
        });
    };
    match selected {
        Selection::Create(selection) => start_created(
            config, loaded, selection, continuing, control, deadline, time,
        )
        .map(|(started, _)| started),
        Selection::Recover { selection, history } => start_recovered(
            config,
            loaded,
            (selection, history),
            continuing,
            false,
            control,
            deadline,
            time,
        )
        .map(|(started, _)| started),
    }
}

/// Governed startup retains the governor and selected source from the SAME
/// original role bundle. The existing source intake, retention and native
/// checker still own every mediated request after a policy promotion.
pub(super) fn start_governed<F>(
    config: &Config,
    loaded: &Loaded,
    continuing: bool,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(Started, FilePolicyGovernor), String>
where
    F: FnMut() -> ElapsedTick,
{
    if continuing {
        recovery::check_governed_recovery(loaded)?;
    } else {
        recovery::check_governed_creation(config, loaded)?;
    }
    let Some(selected) = loaded.topology.as_ref() else {
        let (custody, governor) = if continuing {
            recovery::open_governed_live(config, loaded, control, deadline, time)?
        } else {
            recovery::create_governed(config, loaded)?
        };
        return Ok((
            Started {
                custody,
                source: None,
                output: None,
            },
            governor,
        ));
    };
    let (started, governor) = match selected {
        Selection::Create(selection) => start_created(
            config, loaded, selection, continuing, control, deadline, time,
        ),
        Selection::Recover { selection, history } => start_recovered(
            config,
            loaded,
            (selection, history),
            continuing,
            true,
            control,
            deadline,
            time,
        ),
    }?;
    let governor = governor
        .ok_or("original learned topology startup did not provision the selected governor")?;
    Ok((started, governor))
}

// Unselected startup must not reserve stack space for both topology owners.
// The leaf paths preserve the original admission/checkpoint and custody order.
fn start_created<F>(
    config: &Config,
    loaded: &Loaded,
    selection: &Creation,
    continuing: bool,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(Started, Option<FilePolicyGovernor>), String>
where
    F: FnMut() -> ElapsedTick,
{
    if continuing {
        return Err("topology creation cannot replace a recovery contract".into());
    }
    super::recipe::check_creation(config, loaded)?;
    super::credential::check_creation(loaded)?;
    let registration = super::credential::registration(loaded)?;
    let mut checkpoint = || {
        deadline.check(time())?;
        if control.pending_peer()? {
            return Err("learned topology intake interrupted by authenticated stop peer; no durable Stop applied or acknowledged".into());
        }
        Ok(())
    };
    let mut prepared = selection.clone().prepare(config, &mut checkpoint)?;
    let output = prepared.take_output();
    let graph = prepared.loaded().graph().clone();
    let guards = recovery::requirements(config, loaded).guards;
    let predictor = loaded
        .generation
        .required_pre_output_forecast()
        .map(|config| FileMediatedPredictor::Raw(config.clone()))
        .or_else(|| {
            loaded
                .generation
                .required_owned_pre_output_forecast()
                .map(|config| FileMediatedPredictor::Owned(config.clone()))
        });
    let (host, roles) = match predictor {
        Some(predictor) => {
            FileOversight::create_predictive_mediated_guarded_with_learned_generation_reserved(
                &config.store,
                config.profile.clone(),
                &guards,
                registration,
                graph,
                predictor,
                None,
                loaded.generation.clone(),
                RecoveryReserve::terminal(),
            )
        }
        None => FileOversight::create_mediated_guarded_with_learned_generation_reserved(
            &config.store,
            config.profile.clone(),
            &guards,
            registration,
            graph,
            None,
            loaded.generation.clone(),
            RecoveryReserve::terminal(),
        ),
    }
    .map_err(debug)?;
    let source = prepared.bind(&host, roles.topology_observer)?;
    Ok((
        Started {
            custody: (
                host,
                roles.oversight.human,
                roles.consistency_observer,
                roles.oversight.identity_observer,
            ),
            source: Some(source),
            output,
        },
        roles.oversight.policy_governor,
    ))
}

fn start_recovered<F>(
    config: &Config,
    loaded: &Loaded,
    (selection, history): (&Continuation, &History),
    continuing: bool,
    governed: bool,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(Started, Option<FilePolicyGovernor>), String>
where
    F: FnMut() -> ElapsedTick,
{
    if !continuing {
        return Err("topology recovery inputs cannot create a learned history".into());
    }
    let mut retention = startup_custody::FenceRetention::admit(config, loaded, history, selection)?;
    let (custody, governor) = if governed {
        let (custody, governor) =
            recovery::open_governed_live_with_topology(config, loaded, control, deadline, time)?;
        (custody, Some(governor))
    } else {
        (
            recovery::open_selected_live_with_topology(config, loaded, control, deadline, time)?,
            None,
        )
    };
    let ((mut host, human, forecast, identity), observer) = custody;
    retention
        .capture(&host, observer.as_ref())
        .map_err(|error| retention.retain_error(&host, error))?;
    let bound = bind_recovered_source(
        config,
        loaded,
        selection,
        history,
        (&mut host, &human),
        observer,
        &mut retention,
        control,
        deadline,
        time,
    );
    let (source, output) = match bound {
        Ok(bound) => bound,
        Err(error) => return Err(retention.retain_error(&host, error)),
    };
    Ok((
        Started {
            custody: (host, human, forecast, identity),
            source: Some(source),
            output,
        },
        governor,
    ))
}

/// Bind the explicitly selected fresh source through the original observer.
/// Both ordinary and independently evaluated recovery capture their complete
/// acknowledged Fence custody before entering this fallible live-source step.
/// A Stop that arrives here is recorded by this same owner, and `retention` then
/// holds the pair that includes it.
pub(super) fn bind_recovered_source<F>(
    config: &Config,
    loaded: &Loaded,
    selection: &Continuation,
    history: &History,
    (host, human): (&mut FileOversight, &FileHumanReviewer),
    observer: Option<FileMediationObserver>,
    retention: &mut startup_custody::FenceRetention<'_>,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(FileDriverTopology, Option<Output>), String>
where
    F: FnMut() -> ElapsedTick,
{
    match host.request_status(loaded.request) {
        Err(JournalError::Contract(Error::Missing)) => {}
        Ok(_) => {
            return Err(
                "learned request already exists; use --resume for its original receipt".into(),
            );
        }
        Err(error) => return Err(debug(error)),
    }
    let mut stopping = false;
    let mut checkpoint = || {
        stopping = control.recovery_boundary(deadline, time)?;
        if stopping {
            return Err("a stop peer arrived before live source binding".into());
        }
        Ok(())
    };
    let next = selection.next(config, history.clone(), &mut checkpoint);
    if stopping {
        let mut message = control.stop_before_live(host, human, deadline, time);
        if let Err(error) = retention.capture_stopped(host, observer.as_ref()) {
            message.push_str("; terminal topology checkpoint capture failed: ");
            message.push_str(&error);
        }
        return Err(message);
    }
    let observer = observer.ok_or("recovered topology observer custody is missing")?;
    next?.bind(host, observer)
}

/// Install before any fallible preparation so selected custody cannot disappear.
/// The actual original cut is obtained separately after fresh qualification.
pub(super) fn attach(
    driver: &mut FileSupervisedDriver,
    source: Option<FileDriverTopology>,
) -> Result<(), String> {
    if let Some(source) = source {
        let revision = driver.supervisor().host().map_err(debug)?.revision();
        driver.require_topology(revision, source).map_err(debug)?;
    }
    Ok(())
}

pub(super) fn certify<F>(
    driver: &mut FileSupervisedDriver,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    if driver.topology().is_none() {
        return Ok(());
    }
    let before = time();
    deadline.check(before)?;
    {
        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
        let revision = host.revision();
        host.observe_time(revision, before).map_err(debug)?;
    }
    let revision = driver.supervisor().host().map_err(debug)?.revision();
    let result = driver.refresh_topology(revision).map_err(debug)?;
    let after = time();
    deadline.check(after)?;
    {
        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
        let revision = host.revision();
        host.observe_time(revision, after).map_err(debug)?;
    }
    if result.refusal.is_some() || !matches!(result.checked, Some(Ok(CutCheck::Verified(_)))) {
        return Err("initial learned topology was not certified by the native checker".into());
    }
    Ok(())
}

/// Preserve the original source work whenever its native owner remains healthy,
/// including acknowledged refusals and Stop after a service error. Native capture
/// rejects poisoned owners; an error is never evidence of a different history.
/// Retention failure remains separate and never requests another effect send.
pub(super) fn retain(
    output: Option<&Output>,
    driver: &FileSupervisedDriver,
    failure: Option<String>,
) -> Option<String> {
    retain_selected(output, driver, None, failure)
}

/// Preserve a live rebind's exact independently frozen successor declarations,
/// including a revoked/uncertified source after Stop or a failed fresh check.
pub(super) fn retain_selected(
    output: Option<&Output>,
    driver: &FileSupervisedDriver,
    selected: Option<&super::super::operator::Settings>,
    failure: Option<String>,
) -> Option<String> {
    let Some(output) = output else {
        return failure;
    };
    let result = (|| {
        let host = driver.supervisor().host().map_err(debug)?;
        if let Some(source) = driver.topology()
            && let Some(inputs) = selected
                .and_then(|settings| settings.topology_control.as_ref())
                .and_then(|selection| selection.retained_inputs(source.source().expected()))
        {
            return output.retain_with_inputs(&host, source, inputs.0, inputs.1);
        }
        output.retain(&host, driver.topology())
    })();
    match result {
        Ok(()) => failure,
        Err(error) => Some(match failure {
            Some(original) => format!("{original}; {error}"),
            None => error,
        }),
    }
}
