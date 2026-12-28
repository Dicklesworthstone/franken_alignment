//! Original learned replay, complete guard inventory and receipt-only settlement.
#[path = "recovery/cooperative.rs"]
mod cooperative;
#[path = "recovery/credential.rs"]
pub(super) mod credential;
#[path = "recovery/diagnosis.rs"]
pub(super) mod diagnosis;
#[path = "recovery/live.rs"]
mod live;
#[path = "recovery/policy_promotion.rs"]
pub(super) mod policy_promotion;
#[path = "recovery/policy_replay.rs"]
pub(super) mod policy_replay;
#[path = "recovery/readonly.rs"]
pub(super) mod readonly;
#[path = "recovery/selected.rs"]
mod selected;
#[path = "recovery/stream_checkpoint.rs"]
pub(super) mod stream_checkpoint;
#[path = "recovery/stream_reset.rs"]
pub(super) mod stream_reset;
#[path = "recovery/terminal.rs"]
mod terminal;
use super::{
    ActorWire, Command, Config, Control, Deadline, Duration, ElapsedTick, FileHumanReviewer,
    FileLearnedTextStreamActorPort, FileOversight, FileSupervisedDriver, Instant,
    LearnedTextRelease, Loaded, RecoveryReserve, RunResult, cleanup, debug, encode_command,
};
use cooperative::Progress;
pub(super) use cooperative::finish_replay;
use fa_reference::action::consequence::delivery::persistent::observed::consistency::{
    FileConsistencyConfig, FileConsistencyObserver, learned::FileLearnedConsistencyConfig,
};
use fa_reference::action::consequence::delivery::persistent::observed::governance::campaigns::FilePolicyGovernor;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::{
    FileGuardSet, FileRecoveryRequirements,
};
use fa_reference::action::consequence::delivery::persistent::observed::identity::FileIdentityObserver;
#[cfg(test)]
use fa_reference::action::consequence::delivery::persistent::observed::shutdown::recovery::FileStoppedRecovery;
use fa_reference::action::consequence::delivery::persistent::observed::stream::FileStreamProposal;
use fa_reference::action::consequence::delivery::persistent::{
    JournalError,
    observed::shutdown::recovery::{FileAdmissionStoppedHistory, FileStoppedHistory},
};
pub(super) use live::Retention as StopRetention;

pub(super) type Custody = (
    FileOversight,
    FileHumanReviewer,
    Option<FileConsistencyObserver>,
    Option<FileIdentityObserver>,
);
pub(super) type TopologyCustody = (Custody,
    Option<fa_reference::action::consequence::delivery::persistent::observed::mediation::FileMediationObserver>);
pub(super) type GovernedCustody = (Custody, FilePolicyGovernor);
pub(super) type GovernedTopologyCustody = (TopologyCustody, FilePolicyGovernor);

pub(super) fn create_selected(config: &Config, loaded: &Loaded) -> Result<Custody, String> {
    super::recipe::check_creation(config, loaded)?;
    super::credential::check_creation(loaded)?;
    if loaded
        .generation
        .required_computed_identity_registration()
        .is_some()
        || loaded.generation.required_credential_policy().is_some()
        || loaded.creation_campaigns.is_some()
        || config.refinements.is_some()
    {
        return create_with_guards(config, loaded);
    }
    if loaded.generation.required_pre_output_forecast().is_some()
        || loaded
            .generation
            .required_owned_pre_output_forecast()
            .is_some()
    {
        // The first original stream image pins the predictor AND terminal
        // reserve. Neither an after-creation enable nor a naked role getter can
        // reconstruct this separate observer custody.
        let (host, human, observer) = FileOversight::create_with_pre_output_forecast_with_reserve(
            &config.store,
            config.profile.clone(),
            loaded.generation.clone(),
            RecoveryReserve::terminal(),
        )
        .map_err(debug)?;
        return Ok((host, human, Some(observer), None));
    }
    let (host, human) = create(config, loaded)?;
    Ok((host, human, None, None))
}

/// Keep the original first-image governor only for an explicitly governed new
/// resident run. No getter, late Enable, reopen or saved approval supplies it.
pub(super) fn create_governed(config: &Config, loaded: &Loaded) -> Result<GovernedCustody, String> {
    check_governed_creation(config, loaded)?;
    if loaded.topology.is_some() {
        return Err(
            "mediated learned governance requires original topology startup custody".into(),
        );
    }
    let (custody, governor) = create_guarded_roles(config, loaded)?;
    Ok((
        custody,
        governor.ok_or("original learned bootstrap did not provision the selected governor")?,
    ))
}

/// Direct service callers must present the identical policy-domain contract.
pub(super) fn check_governed_prediction(
    loaded: &Loaded,
    config: Option<&Config>,
) -> Result<(), String> {
    let predictor = loaded
        .generation
        .required_pre_output_forecast()
        .or_else(|| {
            loaded
                .generation
                .required_owned_pre_output_forecast()
                .map(|owned| owned.consistency())
        });
    if let Some(predictor) = predictor {
        super::recipe::check_governed_predictor(
            predictor,
            Some(&loaded.expected_policy),
            config.map(|config| &config.profile.delivery.policy),
        )?;
    }
    Ok(())
}

/// New governed owners may install the original joint baseline, but cannot
/// activate held-out credibility. Predictive owners must pin an exact domain.
/// A mediated owner uses these same first-image campaign guards and its native
/// topology constructor; no observer or authority is enabled after creation.
pub(super) fn check_governed_creation(config: &Config, loaded: &Loaded) -> Result<(), String> {
    super::recipe::check_creation(config, loaded)?;
    super::credential::check_creation(loaded)?;
    if loaded.creation_campaigns.is_none()
        || loaded.recovery_anchor.is_some()
        || matches!(
            loaded.topology.as_ref(),
            Some(super::topology::Selection::Recover { .. })
        )
    {
        return Err("live learned governor requires a new campaign owner".into());
    }
    check_governed_prediction(loaded, Some(config))
}

// Keep mutually exclusive native constructors out of the ordinary startup
// frame. Each path retains its original reserve, guards and separate roles.
fn create_with_guards(config: &Config, loaded: &Loaded) -> Result<Custody, String> {
    create_guarded_roles(config, loaded).map(|(custody, _)| custody)
}

fn create_guarded_roles(
    config: &Config,
    loaded: &Loaded,
) -> Result<(Custody, Option<FilePolicyGovernor>), String> {
    if let Some(prediction) = loaded.generation.required_pre_output_forecast() {
        create_with_raw_guards(config, loaded, prediction)
    } else if let Some(prediction) = loaded.generation.required_owned_pre_output_forecast() {
        create_with_owned_guards(config, loaded, prediction)
    } else {
        create_with_plain_guards(config, loaded)
    }
}

// Each mutually exclusive constructor owns its temporary owner/role bundle in
// its own frame. Recombining these paths reserves all three native bootstrap
// temporaries together in an unoptimized caller's already-deep startup stack.
#[inline(never)]
fn create_with_raw_guards(
    config: &Config,
    loaded: &Loaded,
    prediction: &FileConsistencyConfig,
) -> Result<(Custody, Option<FilePolicyGovernor>), String> {
    let guards = requirements(config, loaded).guards;
    let reserve = RecoveryReserve::terminal();
    let registration = super::credential::registration(loaded)?;
    let (host, roles) = FileOversight::create_predictive_guarded_with_learned_generation_reserved(
        &config.store,
        config.profile.clone(),
        &guards,
        registration,
        prediction.clone(),
        None,
        loaded.generation.clone(),
        reserve,
    )
    .map_err(debug)?;
    Ok((
        (
            host,
            roles.oversight.human,
            Some(roles.consistency_observer),
            roles.oversight.identity_observer,
        ),
        roles.oversight.policy_governor,
    ))
}

#[inline(never)]
fn create_with_owned_guards(
    config: &Config,
    loaded: &Loaded,
    prediction: &FileLearnedConsistencyConfig,
) -> Result<(Custody, Option<FilePolicyGovernor>), String> {
    let guards = requirements(config, loaded).guards;
    let reserve = RecoveryReserve::terminal();
    let registration = super::credential::registration(loaded)?;
    let (host, roles) =
        FileOversight::create_predictive_guarded_with_owned_learned_consistency_reserved(
            &config.store,
            config.profile.clone(),
            &guards,
            registration,
            prediction.clone(),
            None,
            loaded.generation.clone(),
            reserve,
        )
        .map_err(debug)?;
    Ok((
        (
            host,
            roles.oversight.human,
            Some(roles.consistency_observer),
            roles.oversight.identity_observer,
        ),
        roles.oversight.policy_governor,
    ))
}

#[inline(never)]
fn create_with_plain_guards(
    config: &Config,
    loaded: &Loaded,
) -> Result<(Custody, Option<FilePolicyGovernor>), String> {
    let guards = requirements(config, loaded).guards;
    let reserve = RecoveryReserve::terminal();
    let registration = super::credential::registration(loaded)?;
    let (host, roles) = FileOversight::create_guarded_with_learned_generation_reserved(
        &config.store,
        config.profile.clone(),
        &guards,
        registration,
        loaded.generation.clone(),
        reserve,
    )
    .map_err(debug)?;
    Ok((
        (host, roles.human, None, roles.identity_observer),
        roles.policy_governor,
    ))
}
pub(super) fn create(
    config: &Config,
    loaded: &Loaded,
) -> Result<(FileOversight, FileHumanReviewer), String> {
    super::recipe::check_creation(config, loaded)?;
    if loaded.creation_campaigns.is_some() || config.refinements.is_some() {
        let ((host, human, _, _), _) = create_with_plain_guards(config, loaded)?;
        return Ok((host, human));
    }
    // The FIRST original image includes stream, numerical recipe, mandatory
    // learned provenance, policy-only source and terminal recovery reserve.
    // Reserve installation must precede the original learned Enable event.
    FileOversight::create_with_learned_text_stream_with_reserve(
        &config.store,
        config.profile.clone(),
        loaded.generation.clone(),
        RecoveryReserve::terminal(),
    )
    .map_err(debug)
}

#[cfg(test)]
pub(super) fn open(
    config: &Config,
    loaded: &Loaded,
) -> Result<(FileOversight, FileHumanReviewer), String> {
    let (host, human, _, _) = open_selected_with_checkpoints(config, loaded, &mut |_| Ok(()))?;
    Ok((host, human))
}

pub(super) fn requirements(config: &Config, loaded: &Loaded) -> FileRecoveryRequirements {
    FileRecoveryRequirements {
        guards: FileGuardSet {
            stream: Some(loaded.stream),
            decoder: None,
            decoder_stop: None,
            source: Some(config.source_policy),
            identity: loaded
                .generation
                .required_computed_identity_registration()
                .cloned(),
            campaigns: loaded.expected_campaigns,
            credential: loaded.generation.required_credential_policy().cloned(),
            judges: config.judges(),
        },
        effective_policy: loaded.expected_policy.clone(),
        credential_epoch: loaded
            .credential
            .as_ref()
            .map(|credential| credential.epoch),
        minimum: loaded.floor,
    }
}

/// Each executable invocation independently reloads the exact predictor and
/// numerical recipe. Only the original predictive guard can issue a new role
/// after the same validated replay, terminal reserve and single recovery fence.
/// A previously unanswered forecast becomes lost coverage, never a new attempt.
#[cfg(test)]
pub(super) fn open_selected(config: &Config, loaded: &Loaded) -> Result<Custody, String> {
    open_selected_with_checkpoints(config, loaded, &mut |_| Ok(()))
}

/// Recovery shares the active command's original deadline and authenticated
/// stop transport. A pending checked peer selects the original admission Stop
/// at the complete Ready cut, before a recovery Fence or live role is issued.
pub(super) fn open_selected_live<F>(
    config: &Config,
    loaded: &Loaded,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<Custody, String>
where
    F: FnMut() -> ElapsedTick,
{
    live::open(config, loaded, control, deadline, time).map(|(custody, _)| custody)
}

/// Recover the explicitly selected original campaign owner and retain only its
/// freshly issued governor. The SAME anchored replay, event/Ready checkpoints
/// and authenticated Stop branch precede its sole recovery Fence. An old role,
/// report or approval is never a source of recovered authority.
pub(super) fn open_governed_live<F>(
    config: &Config,
    loaded: &Loaded,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<GovernedCustody, String>
where
    F: FnMut() -> ElapsedTick,
{
    if loaded.topology.is_some() {
        return Err(
            "mediated learned governance requires original topology recovery custody".into(),
        );
    }
    live::open_governed(config, loaded, control, deadline, time)
        .map(|((custody, _), governor)| (custody, governor))
}

/// Preserve both independently issued roles from the SAME guarded original
/// replay. The caller must bind the returned observer before any live work.
pub(super) fn open_governed_live_with_topology<F>(
    config: &Config,
    loaded: &Loaded,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<GovernedTopologyCustody, String>
where
    F: FnMut() -> ElapsedTick,
{
    live::open_governed(config, loaded, control, deadline, time)
}

/// This selection narrows the already guarded recovery contract. It cannot
/// discover a campaign inventory from the journal, install one during reopen,
/// or rebind policy-bound predictors after promotion. An independently selected
/// capsule may requalify the original joint guard through its existing native
/// activation; the returned governor itself conveys no such qualification.
pub(super) fn check_governed_recovery(loaded: &Loaded) -> Result<(), String> {
    if loaded.recovery_anchor.is_none()
        || loaded.expected_campaigns.is_none()
        || loaded.creation_campaigns.is_some()
    {
        return Err("governed learned recovery requires an independent history anchor and exact existing campaign limits without a creation guard".into());
    }
    check_governed_prediction(loaded, None)?;
    if let Some(selected) = loaded.topology.as_ref() {
        let super::topology::Selection::Recover { history, .. } = selected else {
            return Err("governed learned recovery cannot install a creation topology".into());
        };
        let saved = history
            .checkpoint()
            .ok_or("governed learned topology recovery requires an exact v2 source checkpoint")?;
        if Some(saved.history_anchor()) != loaded.recovery_anchor.as_ref() {
            return Err(
                "governed learned source checkpoint and history anchor describe different cuts"
                    .into(),
            );
        }
    }
    Ok(())
}

/// Preserve the separately owned topology observer through the SAME one-event
/// guarded replay. No source read or observer is issued before finalization.
pub(super) fn open_selected_live_with_topology<F>(
    config: &Config,
    loaded: &Loaded,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<TopologyCustody, String>
where
    F: FnMut() -> ElapsedTick,
{
    live::open(config, loaded, control, deadline, time)
}

/// Complete the original cursor without a Fence, staging cleanup or role issue.
/// The final Ready checkpoint remains vetoable before any native finalizer.
fn ready_selected_with_checkpoints(
    config: &Config,
    loaded: &Loaded,
    checkpoint: &mut impl FnMut(Option<Progress>) -> Result<(), String>,
) -> Result<selected::Cursor, String> {
    checkpoint(None)?;
    let recovery = selected::Cursor::begin(config, loaded)?;
    finish_replay(
        recovery,
        checkpoint,
        |run| run.progress(),
        |run, done| run.advance(done),
        Ok,
    )
}

/// Keep the campaign-selection proof alongside the original cursor until
/// either its terminal Stop consumer or its fresh-role finalizer is selected.
fn ready_governed_with_checkpoints(
    config: &Config,
    loaded: &Loaded,
    checkpoint: &mut impl FnMut(Option<Progress>) -> Result<(), String>,
) -> Result<selected::GovernedCursor, String> {
    check_governed_recovery(loaded)?;
    checkpoint(None)?;
    let recovery = selected::GovernedCursor::begin(config, loaded)?;
    finish_replay(
        recovery,
        checkpoint,
        |run| run.progress(),
        |run, done| run.advance(done),
        Ok,
    )
}

#[cfg(test)]
pub(super) fn open_governed_with_checkpoints(
    config: &Config,
    loaded: &Loaded,
    checkpoint: &mut impl FnMut(Option<Progress>) -> Result<(), String>,
) -> Result<GovernedCustody, String> {
    ready_governed_with_checkpoints(config, loaded, checkpoint)?
        .finish()
        .map_err(debug)
}

/// The same original guarded Ready cursor completes its pending stream reset
/// before the sole recovery Fence. No unguarded intermediate owner is exposed.
pub(super) fn complete_stream_reset_live<F>(
    config: &Config,
    loaded: &Loaded,
    intent: &fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::checkpoint::FileLearnedResetIntent,
    first_incident_sequence: u64,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<TopologyCustody, String>
where
    F: FnMut() -> ElapsedTick,
{
    live::complete_stream_reset(
        config,
        loaded,
        intent,
        first_incident_sequence,
        control,
        deadline,
        time,
    )
}

fn open_receipt(
    config: &Config,
    loaded: &Loaded,
    after: Option<u64>,
) -> Result<(Custody, FileStreamProposal), String> {
    let started = Instant::now();
    open_selected_receipt_with_elapsed(config, loaded, after, &mut || started.elapsed())
}

/// The actual receipt path: select the original request AFTER complete guarded
/// replay and BEFORE the sole fence. No second read/replay or unchecked owner is
/// used. An invalid key, release kind or finish predecessor consumes no reserve.
pub(super) fn open_selected_receipt_with_elapsed(
    config: &Config,
    loaded: &Loaded,
    after: Option<u64>,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<(Custody, FileStreamProposal), String> {
    receipt_replay(config, loaded, elapsed, |run| {
        let original = run.receipt(loaded.request, after)?;
        Ok((run.finish()?, original))
    })
}

// Existing elapsed-budget tests deliberately recover histories before any
// request exists. Keep that base-finalizer test surface, never use it for --resume.
#[cfg(test)]
pub(super) fn open_receipt_with_elapsed(
    config: &Config,
    loaded: &Loaded,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<Custody, String> {
    receipt_replay(config, loaded, elapsed, |run| run.finish())
}

/// One finite wall budget, without a new logical clock, evidence read or renewed
/// request deadline. Every original event and Ready cut share the same timer.
fn receipt_replay<T>(
    config: &Config,
    loaded: &Loaded,
    elapsed: &mut impl FnMut() -> Duration,
    finish: impl FnOnce(selected::Cursor) -> Result<T, JournalError>,
) -> Result<T, String> {
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = |_: Option<Progress>| {
        if elapsed() >= wall {
            Err("learned receipt recovery replay deadline reached".into())
        } else {
            Ok(())
        }
    };
    checkpoint(None)?;
    let recovery = selected::Cursor::begin(config, loaded)?;
    finish_replay(
        recovery,
        &mut checkpoint,
        |run| run.progress(),
        |run, done| run.advance(done),
        finish,
    )
}

/// Run the SAME guarded owner one original event at a time. None is the
/// pre-open boundary; Some contains historical progress only, never a role or
/// mutable candidate. Checkpoints may veto before any replay event and again
/// after complete verification, before cleanup and the original recovery fence.
/// An error or unwind drops the original exclusive recovery without finishing.
/// One event, framing and final persistence remain synchronous operations.
#[cfg(test)]
pub(super) fn open_selected_with_checkpoints(
    config: &Config,
    loaded: &Loaded,
    checkpoint: &mut impl FnMut(Option<Progress>) -> Result<(), String>,
) -> Result<Custody, String> {
    checkpoint(None)?;
    let recovery = selected::Cursor::begin(config, loaded)?;
    finish_replay(
        recovery,
        checkpoint,
        |run| run.progress(),
        |run, done| run.advance(done),
        |run| run.finish(),
    )
}

/// Validate the exact credential operation on the original Ready cursor before
/// its existing finalizer can clean staging or append the recovery Fence.
/// Only maintenance keeps the host; no actor gateway or source read is created.
pub(super) fn open_selected_credential_with_checkpoints(
    config: &Config,
    loaded: &Loaded,
    request: super::credential_lifecycle::Request,
    checkpoint: &mut impl FnMut(Option<Progress>) -> Result<(), String>,
) -> Result<super::credential_lifecycle::Recovered, String> {
    let recovery = ready_selected_with_checkpoints(config, loaded, checkpoint)?;
    let (current, retry) = recovery.credential_preflight(request).map_err(debug)?;
    let (host, _human, _consistency, _identity) = recovery.finish().map_err(debug)?;
    Ok(super::credential_lifecycle::Recovered {
        host,
        current,
        retry,
    })
}

/// Abandonment retains the sealed native cursor through the same event quantum
/// and Ready checkpoint. It cannot finalize into a live owner or resend an effect.
pub(super) fn abandon_selected_with_checkpoints(
    config: &Config,
    loaded: &Loaded,
    request: fa_reference::action::consequence::delivery::persistent::abandonment::FileAbandonRequest,
    checkpoint: &mut impl FnMut(Option<Progress>) -> Result<(), String>,
) -> Result<fa_reference::action::consequence::delivery::persistent::observed::guarded::recovery::FileAbandonedHistory, String>{
    checkpoint(None)?;
    let recovery = selected::AbandonmentCursor::begin(config, loaded)?;
    finish_replay(
        recovery,
        checkpoint,
        |run| run.progress(),
        |run, done| run.advance(done),
        |run| run.finish(request),
    )
}

/// Offline stop uses the same independently guarded replay and every wall-time
/// checkpoint, including Ready. It never constructs live service custody, reads
/// current helper/source evidence or consults the terminal clock during replay.
#[cfg(test)]
pub(super) fn stop_selected_with_elapsed<F>(
    config: &Config,
    loaded: &Loaded,
    operation: u64,
    clock: F,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<FileStoppedRecovery, String>
where
    F: FnOnce() -> ElapsedTick,
{
    stop_replay(config, loaded, operation, elapsed, |run| {
        run.finish_stopped(operation, clock)
    })
}

/// Capture the exact acknowledged terminal image on the SAME sealed cursor.
/// All original admission, one-event and Ready checkpoints are shared; only
/// the successful native return value additionally carries its private anchor.
#[cfg(test)]
pub(super) fn stop_selected_with_anchor_with_elapsed<F>(
    config: &Config,
    loaded: &Loaded,
    operation: u64,
    clock: F,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<FileStoppedHistory, String>
where
    F: FnOnce() -> ElapsedTick,
{
    stop_replay(config, loaded, operation, elapsed, |run| {
        run.finish_stopped_with_anchor(operation, clock)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StopPhase {
    Combined,
    Admission,
    Drain,
}

pub(super) enum TerminalHistory {
    Admission(FileAdmissionStoppedHistory),
    Completed(FileStoppedHistory),
}

pub(super) const STOP_ACQUISITION_DEADLINE: &str = "learned stop recovery acquisition deadline reached; no additional native completion was acknowledged";

/// All terminal modes consume the SAME complete guarded replay. Admission has
/// no logical-clock dependency. Drain cannot manufacture a missing admission;
/// combined completion stays one atomic native transaction, with no fallback.
pub(super) fn terminal_selected_with_elapsed<F>(
    config: &Config,
    loaded: &Loaded,
    phase: StopPhase,
    operation: u64,
    recover_checkpoint: bool,
    clock: F,
    elapsed: &mut impl FnMut() -> Duration,
) -> Result<TerminalHistory, String>
where
    F: FnOnce() -> Result<ElapsedTick, JournalError>,
{
    if operation == 0 {
        return Err("stop operation must be nonzero".into());
    }
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = |_: Option<Progress>| {
        if elapsed() >= wall {
            Err("learned stop recovery replay deadline reached".into())
        } else {
            Ok(())
        }
    };
    checkpoint(None)?;
    let run = terminal::Cursor::begin(config, loaded, operation, recover_checkpoint)?;
    let run = finish_replay(
        run,
        &mut checkpoint,
        |run| run.progress(),
        |run, done| run.advance(done),
        Ok,
    )?;
    if phase == StopPhase::Admission {
        return run
            .finish_admission_stop()
            .map(TerminalHistory::Admission)
            .map_err(debug);
    }
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut expired = false;
    let clock = || {
        if elapsed() >= wall {
            expired = true;
            return Err(JournalError::Unavailable);
        }
        let tick = clock()?;
        // A slow or stalled clock callback cannot extend the original runtime
        // allowance. Native finalizers have not published any phase yet.
        if elapsed() >= wall {
            expired = true;
            return Err(JournalError::Unavailable);
        }
        Ok(tick)
    };
    let history = match phase {
        StopPhase::Combined => run.try_finish_stopped_with_anchor(clock),
        StopPhase::Drain => run.finish_stopped_drain(clock),
        StopPhase::Admission => unreachable!("admission returned before clock construction"),
    };
    if expired {
        return Err(STOP_ACQUISITION_DEADLINE.into());
    }
    history.map(TerminalHistory::Completed).map_err(debug)
}

#[cfg(test)]
fn stop_replay<T>(
    config: &Config,
    loaded: &Loaded,
    operation: u64,
    elapsed: &mut impl FnMut() -> Duration,
    finish: impl FnOnce(selected::Cursor) -> Result<T, JournalError>,
) -> Result<T, String> {
    if operation == 0 {
        return Err("stop operation must be nonzero".into());
    }
    let wall = Duration::from_millis(config.timing.runtime_ms);
    let mut checkpoint = |_: Option<Progress>| {
        if elapsed() >= wall {
            Err("learned stop recovery replay deadline reached".into())
        } else {
            Ok(())
        }
    };
    checkpoint(None)?;
    let recovery = selected::Cursor::begin(config, loaded)?;
    finish_replay(
        recovery,
        &mut checkpoint,
        |run| run.progress(),
        |run, done| run.advance(done),
        finish,
    )
}

pub(super) fn resume<F>(config: Config, loaded: Loaded, mut time: F) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    // Selection includes policy refusals with no FrozenAction, before fencing.
    let ((host, _reviewer, _observer, _identity), original) = open_receipt(&config, &loaded, None)?;
    resume_original(
        config,
        loaded,
        host,
        LearnedTextRelease::Message,
        original.deadline,
        &mut time,
    )
}

pub(super) fn resume_finish<F>(
    config: Config,
    loaded: Loaded,
    after: u64,
    mut time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    super::finish::check_ids(loaded.request, after)?;
    // A wrong predecessor cannot spend a fence or clean staged bytes.
    let ((host, _reviewer, _observer, _identity), original) =
        open_receipt(&config, &loaded, Some(after))?;
    resume_original(
        config,
        loaded,
        host,
        LearnedTextRelease::Finish,
        original.deadline,
        &mut time,
    )
}

fn resume_original<F>(
    config: Config,
    loaded: Loaded,
    host: FileOversight,
    release: LearnedTextRelease,
    deadline: ElapsedTick,
    time: &mut F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    // The ORIGINAL retained action supplies the old deadline. ttl_ms cannot
    // renew it, and neither new text nor today's target/epoch enters the retry.
    let proposal =
        FileLearnedTextStreamActorPort::encode_release(loaded.request, release, deadline)
            .map_err(debug)?;
    let document = encode_command(&Command::Submit {
        request: loaded.request,
        proposal,
    })
    .map_err(debug)?;
    let revision = host.revision();
    let (port, supervisor) = host
        .into_learned_text_stream_actor_gateway()
        .map_err(debug)?;
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let response = wire.exchange(&document);
    if response.result.is_err() || driver.supervisor().host().map_err(debug)?.revision() != revision
    {
        let failure = super::anchors::retain(
            &loaded,
            &driver,
            Some("original learned receipt ticket refused".into()),
        );
        let cleanup_pending = cleanup(driver, config.timing.cleanup_ms, config.timing.poll_ms);
        return Ok(RunResult {
            response,
            cleanup_pending,
            failure,
        });
    }
    let failure = super::super::super::resume_existing(&mut driver, loaded.request, time).err();
    let response = wire.exchange(
        &encode_command(&Command::Poll {
            request: loaded.request,
        })
        .map_err(debug)?,
    );
    let failure = super::anchors::retain(&loaded, &driver, failure);
    let cleanup_pending = cleanup(driver, config.timing.cleanup_ms, config.timing.poll_ms);
    Ok(RunResult {
        response,
        failure,
        cleanup_pending,
    })
}
