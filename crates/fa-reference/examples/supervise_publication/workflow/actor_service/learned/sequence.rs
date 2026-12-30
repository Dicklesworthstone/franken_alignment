//! A finite resident sequence using the original learned publication owners.
//! The plan selects every request and actor before startup. Each successor still
//! needs its own original forecast, native/process congress and human permit.
#[path = "sequence/precheck.rs"]
mod disclosure;
#[path = "sequence/governor.rs"]
mod governor;
#[path = "sequence/profile.rs"]
mod profile;
use super::super::Profile;
use super::{
    ActorOutcome, ActorWire, Config, Control, Deadline, Duration, ElapsedTick, FileHumanReviewer,
    FileSupervisedDriver, Instant, Knowledge, LearnedTextRelease, Loaded, MessageContinuation,
    PeerProfile, RequestCycle, RequestServices, anchors, campaigns, checkpoint_on_generation,
    cleanup, clock, debug, evaluation, execute_request, execute_request_with_resident_evaluation,
    identity, ingress, operator, plus, prediction, process, request_preflight, stop_and_explain,
    topology,
};
use fa_reference::action::consequence::oversight::actor_wire::WireResponse;
use fa_reference::action::{
    ActionState,
    consequence::delivery::{EndpointOutcome, persistent::requests::FileRequestDisposition},
};
use std::{collections::BTreeSet, io::Write, path::Path};

pub(super) const MAX_ENTRIES: usize = 16;

/// Explicit recovery selection for the original remaining sequence. Creation
/// keeps the ordinary minimum; an exact receipt predecessor can also close a
/// final singleton Finish without manufacturing another Message.
#[derive(Clone, Copy)]
pub(super) enum Recovery {
    Generation,
    AfterMessage(u64),
}

impl Recovery {
    pub(super) fn selected(continuing: bool, after_message: Option<u64>) -> Option<Self> {
        continuing.then_some(match after_message {
            Some(after) => Self::AfterMessage(after),
            None => Self::Generation,
        })
    }
}

const USAGE: &str = "serve-learned-generated CONFIG SEQUENCE_PROFILE REVIEWER_PROFILE [--continue-generation | --after-message PREVIOUS_REQUEST] [--campaign-profile PATH] [--checkpoint-before-generation PROFILE] [--credibility-activation CAPSULE] [--topology-profile PATH] [--history-anchor INPUT] [--retain-history-anchor NEW_OUTPUT] [--operator-profile OPERATOR_PROFILE --tower-generation GENERATION]; explicitly anchored recovery may select a single remaining Message or an explicit --after-message Finish; nonpredictive sequences and required predictors with predeclared exact policy domains accept --governor-profile PATH with explicit numerical operator promotion allowance; creation requires --campaign-profile and at least two Messages, recovery requires --history-anchor and complete independent policy/campaign expectations in every recipe, and governed topology recovery requires its exact paired v2 source checkpoint; governed recovery may independently activate one credibility capsule under the original held-out joint policy, while single-policy predictors and creation activation remain unsupported; nonpredictive sequences and predictors with that exact domain may retain independently selected --andon/--evaluator-profile accounting through original policy governance";

pub(super) struct Entry {
    pub loaded: Loaded,
    pub actor: Profile,
    pub release: LearnedTextRelease,
    pub precheck: Option<super::precheck::Settings>,
}

pub(super) struct SequenceResult {
    pub responses: Vec<WireResponse>,
    pub failure: Option<String>,
    pub cleanup_pending: usize,
}

pub(super) fn command(args: &[String], credibility: Option<&Path>) -> Result<(), String> {
    command_with_clock(args, credibility, clock)
}

pub(super) fn command_with_clock<F>(
    args: &[String],
    credibility: Option<&Path>,
    time: F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    // The entire opted-in accounting grammar precedes every option stripper.
    // A recovery or governor request cannot turn into unaccounted creation.
    let (args, evaluation_options) = evaluation::take_sequence_options(args, credibility)?;
    let mut selected_inputs = args
        .iter()
        .skip(1)
        .take(3)
        .map(std::path::PathBuf::from)
        .collect::<Vec<_>>();
    let evaluated_history = if evaluation_options.is_some() {
        for pair in args[4..].windows(2) {
            if matches!(
                pair[0].as_str(),
                "--operator-profile"
                    | "--history-anchor"
                    | "--governor-profile"
                    | "--campaign-profile"
            ) {
                selected_inputs.push(std::path::PathBuf::from(&pair[1]));
            }
        }
        let selected = args[4..]
            .windows(2)
            .find(|pair| pair[0] == "--retain-history-anchor")
            .expect("evaluation grammar requires its retained output");
        Some(super::fields::path(&selected[1])?)
    } else {
        None
    };
    let evaluation = evaluation_options
        .map(evaluation::Options::read)
        .transpose()?;
    if let (Some(selected), Some(history)) = (evaluation.as_ref(), evaluated_history.as_deref()) {
        selected.check_sequence_inputs(
            history,
            &selected_inputs
                .iter()
                .map(std::path::PathBuf::as_path)
                .collect::<Vec<_>>(),
        )?;
    }
    let (args, governor_path) = governor::take_option(&args)?;
    // The operator pair owns the complete live grammar before another option
    // parser can erase an incompatible historical or maintenance selection.
    let (args, operator_path) = operator::take_option(&args)?;
    let (args, checkpoint_path) = checkpoint_on_generation::take_option(&args)?;
    let (args, campaign_path) = campaigns::take_option(&args)?;
    let (args, anchors) = anchors::take_options(&args)?;
    let (args, topology_path) = topology::take_option(&args)?;
    let (continuing, after) = options(&args)?;
    if credibility.is_some() && !continuing {
        return Err("sequence credibility activation requires explicit live recovery".into());
    }
    if campaign_path.is_some() && continuing {
        return Err("--campaign-profile is only for new learned histories".into());
    }
    let config = if continuing {
        Config::read_learned_recovery(Path::new(&args[1]))?
    } else {
        Config::read_learned_generation(Path::new(&args[1]))?
    };
    let peers = PeerProfile::read(Path::new(&args[3]))?;
    let operator = operator_path
        .map(|(path, generation)| {
            if governor_path.is_some() {
                operator::Selection::read_governed(&path, generation)
            } else {
                operator::Selection::read(&path, generation)
            }
        })
        .transpose()?;
    let governor = governor_path
        .as_deref()
        .map(governor::Settings::read)
        .transpose()?;
    if let (Some(governor), Some(credibility)) = (governor.as_ref(), credibility) {
        // The independently selected capsule remains an input. A later
        // governor listener must never acquire its canonical pathname, even
        // when the file has not yet been provisioned.
        governor.check_custody_paths(&[credibility])?;
    }
    let campaign = campaign_path
        .as_deref()
        .map(|path| campaigns::read(&config, path))
        .transpose()?;
    governor::check_selection(governor.as_ref(), operator.as_ref(), campaign, continuing)?;
    let recovery = if anchors.has_input() {
        Recovery::selected(continuing, after)
    } else {
        None
    };
    let topology_mode = if continuing {
        topology::Mode::Live
    } else {
        topology::Mode::Create
    };
    let selected_topology = topology_path
        .as_deref()
        .filter(|_| evaluation.is_some())
        .map(|path| topology::Selection::read(&config, path, topology_mode))
        .transpose()?;
    let mut entries = if let Some(selected) = evaluation.as_ref() {
        let history = evaluated_history
            .as_deref()
            .expect("explicit evaluation output");
        if let Some(governor) = governor.as_ref() {
            profile::load_evaluated_governed(
                Path::new(&args[2]),
                &config,
                &peers,
                operator
                    .as_ref()
                    .expect("paired governor operator checked above"),
                selected,
                recovery,
                history,
                &selected_inputs,
                selected_topology.as_ref(),
                governor,
            )?
        } else {
            profile::load_evaluated(
                Path::new(&args[2]),
                &config,
                &peers,
                operator.as_ref(),
                selected,
                recovery,
                history,
                &selected_inputs,
                selected_topology.as_ref(),
            )?
        }
    } else if let Some(governor) = governor.as_ref() {
        profile::load_governed(
            Path::new(&args[2]),
            &config,
            governor,
            operator
                .as_ref()
                .expect("complete governor operator selection checked above"),
            &peers,
            recovery,
            checkpoint_path.is_some(),
        )?
    } else {
        profile::load(
            Path::new(&args[2]),
            &config,
            recovery,
            checkpoint_path.is_some(),
        )?
    };
    if recovery.is_some() {
        validate_entries(&config, &entries, &peers, recovery)?;
    } else {
        validate(&config, &entries, &peers)?;
    }
    // First compare every independently supplied recovery inventory. A creation
    // selection cannot erase a different later requirement. Then install ONE
    // original first-image guard and carry its expected inventory through the
    // resident entries; only entry one holds the creation selection.
    if let Some(campaign) = campaign {
        campaigns::admit_selected(&mut entries[0].loaded, campaign)?;
    }
    if let Some(selected) = entries[0].loaded.creation_campaigns {
        for entry in &mut entries[1..] {
            entry.loaded.expected_campaigns = Some(selected);
        }
    }
    entries[0].loaded.checkpoint_on_generation = checkpoint_path
        .map(checkpoint_on_generation::Selection::read)
        .transpose()?;
    anchors.admit(&config, &mut entries[0].loaded, continuing)?;
    if let Some(selected) = selected_topology {
        selected.install(&mut entries[0].loaded)?;
    } else {
        topology::admit(
            &config,
            &mut entries[0].loaded,
            topology_path.as_deref(),
            topology_mode,
        )?;
    }
    let result = run_with_selected_services(
        config,
        entries,
        &peers,
        continuing,
        after,
        credibility,
        operator.as_ref(),
        governor.as_ref(),
        evaluation.as_ref(),
        time,
    )?;
    emit(result, &mut std::io::stdout().lock())
}

fn options(args: &[String]) -> Result<(bool, Option<u64>), String> {
    if !(4..=6).contains(&args.len())
        || args[0] != "serve-learned-generated"
        || args[1..4]
            .iter()
            .any(|value| value.is_empty() || value.starts_with("--"))
    {
        return Err(USAGE.into());
    }
    match args.len() {
        4 => Ok((false, None)),
        5 if args[4] == "--continue-generation" => Ok((true, None)),
        6 if args[4] == "--after-message" => {
            if args[5].is_empty() || !args[5].bytes().all(|value| value.is_ascii_digit()) {
                return Err(USAGE.into());
            }
            let after = args[5].parse::<u64>().map_err(|_| USAGE.to_owned())?;
            if after == 0 {
                return Err(USAGE.into());
            }
            Ok((true, Some(after)))
        }
        _ => Err(USAGE.into()),
    }
}

/// No role, time observation or store access occurs during plan admission.
/// Future entries cannot introduce another source custodian or recovery floor.
fn validate(config: &Config, entries: &[Entry], peers: &PeerProfile) -> Result<(), String> {
    validate_entries(config, entries, peers, None)
}

/// Only explicitly anchored recovery can admit a singleton remaining release.
/// Keep the same validation for direct callers as for the closed manifest;
/// neither a small manifest nor a recorded predecessor grants live authority.
fn validate_entries(
    config: &Config,
    entries: &[Entry],
    peers: &PeerProfile,
    recovery: Option<Recovery>,
) -> Result<(), String> {
    if matches!(recovery, Some(Recovery::AfterMessage(0))) {
        return Err(
            "anchored learned recovery requires a nonzero original message predecessor".into(),
        );
    }
    let minimum = if recovery.is_some() { 1 } else { 2 };
    if !(minimum..=MAX_ENTRIES).contains(&entries.len()) {
        return Err(if recovery.is_some() {
            "anchored learned recovery requires 1..=16 independently selected remaining entries"
                .into()
        } else {
            "a learned sequence requires 2..=16 independently selected entries".into()
        });
    }
    peers.check_host(config)?;
    let original = &entries[0].loaded;
    let mut requests = BTreeSet::new();
    let mut objects = BTreeSet::new();
    let mut rounds = BTreeSet::new();
    let mut sockets = BTreeSet::new();
    let mut identity_checks = BTreeSet::new();
    let mut identity_sequence = 0;
    if original
        .generation
        .required_computed_identity_registration()
        .is_some_and(|registration| entries.len() > registration.policy.max_checks)
    {
        return Err("sequence exceeds the original identity check allowance".into());
    }
    for (index, entry) in entries.iter().enumerate() {
        let loaded = &entry.loaded;
        super::checked::check_selection(config, loaded)?;
        ingress::check(config, loaded, peers, &entry.actor)?;
        if !loaded.generation.allows_text_stream_continuation()
            || loaded.generation != original.generation
            || loaded.stream != original.stream
        {
            return Err(
                "every sequence entry must retain the exact original finite generation and stream"
                    .into(),
            );
        }
        if loaded.expected_policy != original.expected_policy {
            return Err(
                "every sequence entry must retain the independently selected effective policy"
                    .into(),
            );
        }
        if loaded.expected_campaigns != original.expected_campaigns {
            return Err(
                "every sequence entry must retain the independently selected campaign guard".into(),
            );
        }
        if let Some(selected) = loaded.checkpoint_on_generation {
            selected.check(config, loaded)?;
        }
        let same_credential = match (&original.credential, &loaded.credential) {
            (None, None) => true,
            (Some(original), Some(selected)) => original.same_resident_selection(selected),
            _ => false,
        };
        if !same_credential {
            return Err("every sequence entry must retain the original credential policy, epoch and independent inputs".into());
        }
        if let Some(identity) = &loaded.identity {
            if !identity_checks.insert(identity.check)
                || identity.measurement_sequence <= identity_sequence
            {
                return Err("sequence identity checks must be distinct with increasing measurement sequences".into());
            }
            identity_sequence = identity.measurement_sequence;
        }
        if loaded.request == 0
            || !requests.insert(loaded.request)
            || loaded.sidecar.object_id == 0
            || !objects.insert(loaded.sidecar.object_id)
            || loaded.rounds.is_empty()
            || loaded.rounds.iter().any(|round| !rounds.insert(*round))
        {
            return Err(
                "sequence requests, sidecar objects and review rounds must be distinct and nonzero"
                    .into(),
            );
        }
        if loaded.rounds.contains(&0) || loaded.native.is_some() == loaded.process.is_some() {
            return Err(
                "each sequence entry requires one original native or process review schedule"
                    .into(),
            );
        }
        if !sockets.insert(entry.actor.socket.clone()) {
            return Err("sequence actor socket paths must be distinct".into());
        }
        if matches!(entry.release, LearnedTextRelease::Finish) {
            if index + 1 != entries.len()
                || (index == 0 && !matches!(recovery, Some(Recovery::AfterMessage(_))))
            {
                return Err(
                    "sequence Finish is permitted only as the last entry after a Message".into(),
                );
            }
            if index == 0 && loaded.checkpoint_on_generation.is_some() {
                return Err(
                    "a remaining Finish cannot select a checkpoint before generation".into(),
                );
            }
        }
        if index != 0
            && (loaded.recovery_anchor.is_some()
                || loaded.anchor_output.is_some()
                || loaded.topology.is_some()
                || loaded.floor.journal_revision != 0
                || loaded.floor.control_sequence != 0
                || loaded.floor.authority_epoch != 0
                || loaded.creation_campaigns.is_some()
                || loaded.checkpoint_on_generation.is_some())
        {
            return Err("only the first sequence entry selects recovery, topology, creation guards, checkpoint capture and retained outputs".into());
        }
        for other in entries {
            if entry.actor.socket == peers.socket(other.loaded.request)
                || entry.actor.socket
                    == crate::workflow::control::socket_path(peers, other.loaded.request)
            {
                return Err("sequence actor, review and stop socket namespaces overlap".into());
            }
        }
    }
    disclosure::check(config, entries, peers)?;
    Ok(())
}

fn entry_deadline(global: &Deadline, entry: &Entry, now: ElapsedTick) -> Result<Deadline, String> {
    global.check(now)?;
    let lifetime = entry.loaded.ttl_ms.min(entry.actor.runtime_ms);
    let logical = global.logical.min(plus(now, lifetime)?);
    // Retain the run's original wall origin, while bounding this request even
    // when the logical clock stalls. No entry can extend the global deadline.
    let wall = global.wall.min(
        global
            .started
            .elapsed()
            .saturating_add(Duration::from_millis(lifetime)),
    );
    let deadline = Deadline {
        logical,
        started: global.started,
        wall,
    };
    deadline.check(now)?;
    Ok(deadline)
}

fn confirmed(
    driver: &FileSupervisedDriver,
    request: u64,
    response: &WireResponse,
) -> Result<bool, String> {
    if !matches!(
        response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    ) {
        return Ok(false);
    }
    let host = driver.supervisor().host().map_err(debug)?;
    if !matches!(
        host.request_status(request).map_err(debug)?.disposition,
        FileRequestDisposition::Admitted {
            stage: ActionState::Confirmed,
            ..
        }
    ) || !matches!(
        host.request_resolution(request).map_err(debug)?,
        Some(EndpointOutcome::Executed { .. })
    ) {
        return Err("original sequence response has no confirmed Executed receipt".into());
    }
    Ok(true)
}

/// Retain both original child owners while polling. A failed or interrupted
/// cleanup can be stopped and reported; it never grants the next cohort a slot.
fn retire<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    process: &mut Option<process::ProcessHistory>,
    request: u64,
    config: &Config,
    control: &mut Control,
    deadline: &Deadline,
    operator: &mut Option<operator::Service>,
    mut evaluator: Option<&mut super::super::evaluator::Service>,
    actor: &Profile,
    time: &mut F,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    let started = Instant::now();
    loop {
        deadline.check(time())?;
        if control.checkpoint(driver, reviewer, deadline, time)? {
            return Ok(false);
        }
        operator::checkpoint_driver(operator, driver);
        let stopping = control.native_stop(driver, time);
        if !matches!(&stopping, Ok(false)) {
            // A Fence may arrive between completed requests, after the prior
            // actor session has ended. Keep only this original operator's
            // finite reply opportunity; no successor source or cohort starts.
            let reply = Instant::now();
            let window = Duration::from_millis(actor.reply_ms);
            while reply.elapsed() < window && deadline.check(time()).is_ok() {
                operator::checkpoint_driver(operator, driver);
                if let Some(history) = process.as_mut() {
                    history.reap();
                }
                let remaining = window.saturating_sub(reply.elapsed());
                let pause = actor
                    .poll_ms
                    .min(50)
                    .min(u64::try_from(remaining.as_millis()).unwrap_or(u64::MAX));
                if pause == 0 {
                    break;
                }
                crate::workflow::pause(pause);
            }
            return stopping.map(|_| false);
        }
        // A handoff is still part of the same finite service. Stop and any
        // newly acknowledged operator Fence win before a labeling quantum.
        if let Some(service) = evaluator.as_deref_mut() {
            service.checkpoint_driver(driver);
        }
        if let Some(history) = process.as_mut() {
            history.reap();
        }
        let direct = driver.retire_completed_request(request).map_err(debug)?;
        if direct
            && process
                .as_ref()
                .is_none_or(|history| history.pending() == 0)
        {
            *process = None;
            return Ok(true);
        }
        if started.elapsed() >= Duration::from_millis(config.timing.cleanup_ms) {
            return Err(
                "previous learned helper cohort is not confirmed reaped; no successor admitted"
                    .into(),
            );
        }
        crate::workflow::pause(config.timing.poll_ms.clamp(1, 50));
    }
}

#[cfg(test)]
pub(super) fn run<F>(
    config: Config,
    entries: Vec<Entry>,
    peers: &PeerProfile,
    continuing: bool,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    time: F,
) -> Result<SequenceResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_operator(
        config,
        entries,
        peers,
        continuing,
        after_message,
        credibility,
        None,
        time,
    )
}

/// One independently provisioned operator session follows the original owner,
/// including every helper handoff. New messages never reissue its grants or
/// replenish its query, connection, framing or elapsed allowance.
#[cfg(test)]
pub(super) fn run_with_operator<F>(
    config: Config,
    entries: Vec<Entry>,
    peers: &PeerProfile,
    continuing: bool,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    selected_operator: Option<&operator::Selection>,
    time: F,
) -> Result<SequenceResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_services(
        config,
        entries,
        peers,
        continuing,
        after_message,
        credibility,
        selected_operator,
        None,
        time,
    )
}

/// Retain the same explicitly issued governor and numerical operator for every
/// message in the original finite sequence; no later entry can provision one.
#[cfg(test)]
pub(super) fn run_with_services<F>(
    config: Config,
    entries: Vec<Entry>,
    peers: &PeerProfile,
    continuing: bool,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    selected_operator: Option<&operator::Selection>,
    selected_governor: Option<&governor::Settings>,
    time: F,
) -> Result<SequenceResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_selected_services(
        config,
        entries,
        peers,
        continuing,
        after_message,
        credibility,
        selected_operator,
        selected_governor,
        None,
        time,
    )
}

/// Explicit fresh accounting binds one evaluator to the same resident owner.
/// No later entry may provision a replacement role or service allowance.
#[cfg(test)]
pub(super) fn run_with_evaluation<F>(
    config: Config,
    entries: Vec<Entry>,
    peers: &PeerProfile,
    selected_operator: Option<&operator::Selection>,
    selected_evaluation: &evaluation::Selection,
    time: F,
) -> Result<SequenceResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_selected_services(
        config,
        entries,
        peers,
        false,
        None,
        None,
        selected_operator,
        None,
        Some(selected_evaluation),
        time,
    )
}

fn run_with_selected_services<F>(
    mut config: Config,
    entries: Vec<Entry>,
    peers: &PeerProfile,
    continuing: bool,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    selected_operator: Option<&operator::Selection>,
    selected_governor: Option<&governor::Settings>,
    selected_evaluation: Option<&evaluation::Selection>,
    mut time: F,
) -> Result<SequenceResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    let recovery = if selected_governor.is_some()
        || entries
            .first()
            .is_some_and(|entry| entry.loaded.recovery_anchor.is_some())
    {
        Recovery::selected(continuing, after_message)
    } else {
        None
    };
    if recovery.is_some() {
        validate_entries(&config, &entries, peers, recovery)?;
    } else {
        validate(&config, &entries, peers)?;
    }
    if let Some(selected) = selected_evaluation {
        if continuing != selected.history_input.is_some() || credibility.is_some() {
            return Err(
                "resident learned recovery requires explicit anchored evaluator custody".into(),
            );
        }
        if let Some(governor) = selected_governor {
            selected.check_governed_sequence(
                &config,
                &entries,
                peers,
                selected_operator.ok_or("governed evaluation requires its paired operator")?,
                governor,
            )?;
        } else {
            selected.check_sequence(&config, &entries, peers, selected_operator)?;
        }
    }
    governor::check_selection(
        selected_governor,
        selected_operator,
        entries[0].loaded.creation_campaigns,
        continuing,
    )?;
    if let Some(governor) = selected_governor {
        governor::check(
            governor,
            selected_operator.expect("paired selection checked above"),
            &config,
            &entries,
            peers,
            continuing,
            credibility,
        )?;
    }
    if let Some(selected) = selected_operator {
        // The first entry owns retained outputs; every entry contributes its
        // independently selected actor, human-review and Stop socket names.
        // Admit all of them before sampling time or creating any owner/listener.
        for (index, entry) in entries.iter().enumerate() {
            if selected_governor.is_some() && index == 0 {
                selected.check_governed(
                    &config,
                    &entry.loaded,
                    &entry.actor,
                    peers,
                    entry.precheck.as_ref(),
                )?;
            } else if selected_governor.is_some() {
                selected.check_governed_resident_successor(
                    &config,
                    &entry.loaded,
                    &entry.actor,
                    peers,
                    entry.precheck.as_ref(),
                )?;
            } else if index == 0 {
                selected.check(
                    &config,
                    &entry.loaded,
                    &entry.actor,
                    peers,
                    entry.precheck.as_ref(),
                )?;
            } else {
                selected.check_resident_successor(
                    &config,
                    &entry.loaded,
                    &entry.actor,
                    peers,
                    entry.precheck.as_ref(),
                )?;
            }
        }
    }
    if !continuing && (after_message.is_some() || credibility.is_some()) {
        return Err(
            "sequence predecessor and credibility activation require explicit live recovery".into(),
        );
    }
    if continuing && entries[0].loaded.creation_campaigns.is_some() {
        return Err("resident recovery cannot install a creation campaign guard".into());
    }
    if !continuing {
        super::recipe::check_creation(&config, &entries[0].loaded)?;
    }
    if let Some(after) = after_message {
        super::continuation::check_ids(entries[0].loaded.request, after)?;
    }
    let start = time();
    let lifetime = entries
        .iter()
        .map(|entry| entry.actor.runtime_ms)
        .min()
        .unwrap()
        .min(config.timing.runtime_ms);
    let global = Deadline {
        logical: plus(start, lifetime)?,
        started: Instant::now(),
        wall: Duration::from_millis(lifetime),
    };
    let first = &entries[0];
    let deadline = entry_deadline(&global, first, start)?;
    // The whole fixed sequence retains ONE original credential capability.
    // Preflight its independent inputs before any socket/store/recovery work.
    let mut credential =
        super::credential::prepare(&first.loaded, continuing, &deadline, &mut time)?;
    // Only this fixed operation names the authenticated stop endpoint. Sharing
    // it with each request preserves one socket, candidate quota and outcome.
    let mut control = Control::new(&config, first.loaded.request, Some(peers))?;
    let mut initial_actor = Some(ingress::Bound::bind(&first.actor)?);
    let (started, governor_role, evaluator_role) = if let Some(selected) = selected_evaluation {
        if selected_governor.is_some() {
            let (started, governor, evaluator) = selected.start_governed(
                &config,
                &first.loaded,
                continuing,
                &mut control,
                &deadline,
                &mut time,
            )?;
            (started, Some(governor), Some(evaluator))
        } else {
            let (started, evaluator) = selected.start(
                &config,
                &first.loaded,
                continuing,
                &mut control,
                &deadline,
                &mut time,
            )?;
            (started, None, Some(evaluator))
        }
    } else if selected_governor.is_some() {
        let (started, role) = topology::start_governed(
            &config,
            &first.loaded,
            continuing,
            &mut control,
            &deadline,
            &mut time,
        )?;
        (started, Some(role), None)
    } else {
        (
            topology::start(
                &config,
                &first.loaded,
                continuing,
                &mut control,
                &deadline,
                &mut time,
            )?,
            None,
            None,
        )
    };
    let topology::Started {
        custody: (host, reviewer, observer, identity_observer),
        source,
        output,
    } = started;
    // Preserve the actual acknowledged startup cut before consuming the owner.
    // A mediated source has already rebound, and its checkpoint must advance
    // with history. These local startup checks cannot refresh or spend it.
    let startup_custody = super::startup_custody::Captured::capture(
        &first.loaded,
        continuing,
        &host,
        source.as_ref(),
        output.as_ref(),
    )?;
    let startup = (|| {
        if let Some(selected) = first.loaded.checkpoint_on_generation {
            selected.check_owner(&host)?;
        }
        let prediction =
            observer.map(|observer| prediction::Session::new(first.loaded.request, observer));
        let identity = identity_observer.map(identity::Session::new);
        prediction::check(&host, prediction.as_ref())?;
        // A sole remaining Finish names the original confirmed Message. It
        // checks that receipt directly and never prepares another numerical
        // continuation, which may already have exhausted the finite source.
        let finishing = if first.release == LearnedTextRelease::Finish {
            after_message
        } else {
            None
        };
        let continuation = request_preflight(
            &host,
            &first.loaded,
            continuing,
            finishing,
            if finishing.is_some() {
                None
            } else {
                after_message
            },
            credibility,
        )?;
        if continuing {
            super::precheck::check_restart(first.precheck.as_ref(), &host, credibility.is_some())?;
        }
        if continuing && selected_governor.is_some() {
            super::live_topology::check_recovered_boundary(
                selected_operator,
                &host,
                first.release,
                continuation.as_ref(),
            )?;
        }
        let (port, supervisor) = host
            .into_learned_text_stream_actor_gateway()
            .map_err(debug)?;
        let mut driver = FileSupervisedDriver::new(supervisor);
        topology::attach(&mut driver, source)?;
        // Own every later fixed round before exposing the operator. An explicit
        // held successor may choose a fresh ID, never consume a future entry's
        // already selected native/process schedule or force it to be renamed.
        let review_rounds: Vec<_> = entries
            .iter()
            .flat_map(|entry| {
                entry
                    .loaded
                    .rounds
                    .iter()
                    .map(|round| (entry.loaded.request, *round))
            })
            .collect();
        driver
            .supervisor()
            .reserve_review_rounds(&review_rounds)
            .map_err(debug)?;
        let mut operator = selected_operator
            .map(|selected| {
                if selected_governor.is_some() {
                    selected.start_governed(&first.actor, port.clone(), &driver, &global)
                } else {
                    selected.start(&first.actor, port.clone(), &driver, &global)
                }
            })
            .transpose()?;
        if let Some((settings, role)) = selected_governor.zip(governor_role) {
            let service = crate::workflow::actor_service::governor::Service::start(
                settings,
                &first.actor,
                role,
                &global,
            )?;
            operator
                .as_mut()
                .ok_or("learned governor has no original promotion operator")?
                .attach_governor(service)?;
        }
        let evaluator = match (selected_evaluation, evaluator_role) {
            (Some(selected), Some(role)) => Some(super::super::evaluator::Service::start(
                &selected.peer,
                &first.actor,
                role,
                &driver,
                &global,
            )?),
            (None, None) => None,
            _ => {
                return Err(
                    "resident learned service lost its independent evaluator custody".into(),
                );
            }
        };
        Ok::<_, String>((
            reviewer,
            prediction,
            identity,
            continuation,
            port,
            driver,
            operator,
            evaluator,
        ))
    })();
    let (
        reviewer,
        mut prediction,
        mut identity,
        mut initial_continuation,
        port,
        mut driver,
        mut operator,
        mut evaluator,
    ) = match startup {
        Ok(started) => started,
        Err(error) => return Err(startup_custody.retain_error(error)),
    };
    let mut initial_deadline = Some(deadline);
    let mut wire = ActorWire::new(port.clone());
    let mut responses = Vec::with_capacity(entries.len());
    let mut histories = Vec::with_capacity(entries.len());
    let mut process = None;
    let mut failure = None;
    let mut terminal = None;
    let mut previous = after_message;
    for (index, entry) in entries.iter().enumerate() {
        if index != 0 {
            match retire(
                &mut driver,
                &reviewer,
                &mut process,
                previous.unwrap(),
                &config,
                &mut control,
                &global,
                &mut operator,
                evaluator.as_mut(),
                &entries[index - 1].actor,
                &mut time,
            ) {
                Ok(true) => {}
                Ok(false) => {
                    terminal = Some("learned sequence stopped before its next request".into());
                    break;
                }
                Err(error) => {
                    failure = Some(error);
                    break;
                }
            }
        }
        let finishing = if matches!(entry.release, LearnedTextRelease::Finish) {
            previous
        } else {
            None
        };
        let prepared = (|| {
            let now = time();
            let deadline = match initial_deadline.take() {
                Some(deadline) => {
                    deadline.check(now)?;
                    deadline
                }
                None => entry_deadline(&global, entry, now)?,
            };
            let continuation: Option<MessageContinuation> = if index == 0 {
                initial_continuation.take()
            } else {
                let host = driver.supervisor().host().map_err(debug)?;
                let command = request_preflight(
                    &host,
                    &entry.loaded,
                    true,
                    finishing,
                    if finishing.is_none() { previous } else { None },
                    None,
                )?;
                if let Some(prediction) = prediction.as_mut() {
                    prediction.select_request(&host, entry.loaded.request)?;
                }
                command
            };
            // Bind only this independently selected actor, after the previous
            // complete receipt and BOTH original helper cleanup owners permit it.
            let bound = match initial_actor.take() {
                Some(bound) => bound,
                None => ingress::Bound::bind(&entry.actor)?,
            };
            let mut intake = bound.attach(port.clone(), entry.release, deadline.logical)?;
            if let Some(settings) = entry.precheck.as_ref() {
                intake.select_precheck(settings, peers);
            }
            let intake = Some(intake);
            Ok::<_, String>((deadline, continuation, intake))
        })();
        let (mut deadline, message_continuation, mut intake) = match prepared {
            Ok(value) => value,
            Err(error) => {
                failure = Some(error);
                break;
            }
        };
        let services = RequestServices {
            peers,
            reviewer: &reviewer,
            prediction: &mut prediction,
            identity: &mut identity,
            credential: &mut credential,
            intake: &mut intake,
            operator: &mut operator,
            wire: &mut wire,
            finishing,
            message_continuation,
            credibility: if index == 0 { credibility } else { None },
            stop_operation: first.loaded.request,
        };
        let cycle = if evaluator.is_some() {
            execute_request_with_resident_evaluation(
                driver,
                &mut config,
                &entry.loaded,
                services,
                &mut control,
                &mut deadline,
                &mut time,
                evaluator.as_mut(),
                index + 1 == entries.len(),
            )
        } else {
            execute_request(
                driver,
                &mut config,
                &entry.loaded,
                services,
                &mut control,
                &mut deadline,
                &mut time,
            )
        };
        let RequestCycle {
            driver: current,
            response,
            failure: failed,
            history,
            process: cohort,
        } = cycle;
        driver = current;
        process = cohort;
        if let Some(history) = history {
            histories.push(history);
        }
        let accepted = confirmed(&driver, entry.loaded.request, &response);
        responses.push(response);
        // The response service is already closed. Its old credentials and
        // request selection cannot flow into a successor admission.
        drop(intake);
        if let Some(error) = failed {
            failure = Some(error);
            break;
        }
        match accepted {
            Ok(true) => {}
            Ok(false) => {
                terminal = Some(format!(
                    "learned sequence ended at request {} without an Executed receipt",
                    entry.loaded.request
                ));
                break;
            }
            Err(error) => {
                failure = Some(error);
                break;
            }
        }
        previous = Some(entry.loaded.request);
    }
    // The observational endpoint ends with this finite service. Retirement
    // revokes its original custodians, not publication rights or receipts.
    if let Some(service) = evaluator.as_mut() {
        service.finish();
        service.retire();
    }
    if let Some(service) = operator.as_mut() {
        service.retire();
    }
    if let Some(error) = failure.take() {
        let already_stopped = driver
            .supervisor()
            .host()
            .ok()
            .is_some_and(|host| host.inspect().stop.is_some());
        failure = Some(if already_stopped {
            error
        } else {
            stop_and_explain(&mut driver, first.loaded.request, &mut time, error)
        });
    }
    // A request-local refusal may leave a healthy retained source. Preserve its
    // checkpoint before reporting the incomplete sequence; no new work follows.
    let failure = topology::retain_selected(
        output.as_ref(),
        &driver,
        selected_operator.map(|selection| &selection.settings),
        failure,
    );
    let failure = anchors::retain(&first.loaded, &driver, failure);
    let failure = match (failure, terminal) {
        (Some(error), Some(terminal)) => Some(format!("{error}; {terminal}")),
        (None, Some(terminal)) => Some(terminal),
        (failure, None) => failure,
    };
    let started = Instant::now();
    let cleanup_pending = cleanup(driver, config.timing.cleanup_ms, config.timing.poll_ms);
    let remaining = config
        .timing
        .cleanup_ms
        .saturating_sub(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX));
    let cleanup_pending = cleanup_pending.saturating_add(process.map_or(0, |history| {
        history.cleanup(remaining, config.timing.poll_ms)
    }));
    drop(histories);
    Ok(SequenceResult {
        responses,
        failure,
        cleanup_pending,
    })
}

fn emit(result: SequenceResult, output: &mut impl Write) -> Result<(), String> {
    for response in &result.responses {
        output
            .write_all(&response.encode())
            .and_then(|()| output.write_all(b"\n"))
            .and_then(|()| output.flush())
            .map_err(|error| {
                format!(
                    "original sequence response output failed: {error}; no effect retry was sent"
                )
            })?;
    }
    if let Some(error) = result.failure {
        return Err(error);
    }
    if result.cleanup_pending != 0 {
        return Err(format!(
            "{} direct learned helper children lack reaping confirmation",
            result.cleanup_pending
        ));
    }
    if result.responses.iter().any(|response| {
        !matches!(
            response.result,
            Ok(Knowledge::Known {
                value: ActorOutcome::Executed,
                ..
            })
        )
    }) {
        return Err("learned sequence is not confirmed; inspect its original responses".into());
    }
    Ok(())
}
