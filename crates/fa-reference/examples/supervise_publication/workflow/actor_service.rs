//! Bounded live actor intake driving the SAME helper/human/publication workflow.
//! Single or explicitly scheduled requests; no concurrent congress or new authority.
#[path = "actor_service/andon.rs"]
mod andon;
#[path = "../../native_andon/settings.rs"]
mod andon_settings;
#[path = "actor_service/client.rs"]
mod client;
#[path = "actor_service/durable.rs"]
mod durable;
#[path = "actor_service/evaluator.rs"]
mod evaluator;
#[path = "actor_service/generated.rs"]
mod generated;
#[path = "actor_service/governor.rs"]
mod governor;
#[path = "actor_service/learned.rs"]
mod learned;
#[path = "actor_service/multi.rs"]
mod multi;
#[path = "actor_service/native.rs"]
mod native;
pub(crate) use native::{
    NativePolicyReplay, abandonment::command as abandon_native_unknown,
    reconciliation::command as reconcile_native_receipts,
};
#[path = "actor_service/operator.rs"]
mod operator;
#[path = "actor_service/perimeter.rs"]
mod perimeter;
#[path = "actor_service/policy_recovery.rs"]
mod policy_recovery;
#[path = "actor_service/precheck.rs"]
mod precheck;
#[path = "actor_service/profile.rs"]
mod profile;
#[path = "actor_service/qualification.rs"]
mod qualification;
#[path = "actor_service/receipts.rs"]
mod receipts;
#[path = "actor_service/rewind.rs"]
mod rewind;
#[path = "actor_service/series.rs"]
mod series;
#[path = "actor_service/tokenizer.rs"]
mod tokenizer;
#[path = "actor_service/topology.rs"]
mod topology;
#[path = "actor_service/tower.rs"]
mod tower;
use super::CLOCK_DOMAIN;
use super::{
    ActionState, ActorWire, BoundSocket, Config, Deadline, Duration, ElapsedTick, ExecuteServices,
    FileOversight, FileRequestDisposition, FileSupervisedDriver, Instant, PeerProfile,
    PublicationProfile, RecoveryReserve, cleanup, debug, execute_serviced, io, pause, plus,
    resume_existing, stop_and_explain,
};
use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::driver::topology::FileDriverTopology;
use fa_reference::action::consequence::delivery::persistent::requests::actor::FileActorPort;
use fa_reference::action::consequence::oversight::actor_peer::{PeerRefusal, PeerSession};
use fa_reference::action::consequence::oversight::actor_transport::DriveBudget;
use profile::Profile;
use std::path::Path;

type Port = FileActorPort<FileOversight>;
const USAGE: &str = "serve-create|serve-open CONFIG ACTOR_PROFILE REVIEWER_PROFILE; serve-create-checked|serve-open-checked CONFIG ACTOR_PROFILE REVIEWER_PROFILE WITNESS_PROFILE; actor-submit ACTOR_PROFILE SUBMIT_JSON [SUBMIT_JSON ...]; serve-open and serve-open-checked also accept --credibility-activation EVIDENCE_FILE; ordinary native serve modes accept a final --requests 7,8,9 option OR --peers ACTOR_PROFILE [ACTOR_PROFILE ...]; ordinary Tower serve modes accept --tower-generation GENERATION and optional --requests KEYS OR --precheck-profile PRECHECK_PROFILE in either option order after all positionals; ordinary Tower services also accept --operator-profile OPERATOR_PROFILE; Tower create services accept --topology-profile TOPOLOGY_PROFILE with optional --requests KEYS or single-request --precheck-profile PRECHECK_PROFILE; ordinary Tower open services accept --guarded GUARDED_SUBMIT_V1_PROFILE --requests KEYS with optional --operator-profile OPERATOR_PROFILE; topology-enforced Tower open services accept --guarded RECOVERY_PROFILE --topology-profile MEDIATED_SUBMIT_V2_PROFILE, with optional --requests KEYS and --operator-profile OPERATOR_PROFILE; ordinary single-request native serve modes alternatively accept --precheck-profile PRECHECK_PROFILE; plain and simple-witness checked scheduled Tower modes also accept --governor-profile GOVERNOR_PROFILE with an independent promotion operator; governed open additionally requires --guarded GUARDED_SUBMIT_V2_PROFILE with independent effective-policy and campaign expectations; ordinary Tower plain/simple-witness Andon creation requires --andon ANDON_PROFILE --retain-history-anchor NEW_FILE and permits --requests KEYS; Andon recovery requires --andon ANDON_PROFILE --guarded GUARDED_SUBMIT_V1_PROFILE --requests KEYS with a new retain_history_anchor in that profile; both permit --operator-profile OPERATOR_PROFILE, --evaluator-profile EVALUATOR_PROFILE and --precheck-schedule SCHEDULE with explicit --requests, but reject governor, topology, standalone prechecks and credibility activation; ordinary Andon open modes accept --evaluate-only with an independent evaluator, explicit recorded requests and guarded input/output history; single native create modes accept --native-text RECIPE --andon ANDON_PROFILE --evaluator-profile EVALUATOR_PROFILE --retain-history-anchor NEW_OUTPUT; evaluator-assess EVALUATOR_PROFILE ASSESSMENT_JSON; evaluator-case EVALUATOR_PROFILE ROUND | evaluator-case EVALUATOR_PROFILE --list LIMIT [--after ROUND --at-journal REV --at-evaluation REV] | evaluator-case EVALUATOR_PROFILE --pending [--evaluation-revision REVISION --after-round ROUND]";

// Own the complete opt-in grammar before a different service can consume an
// option and silently omit the requested disclosure boundary. No file is read
// until the mode, position and exact ordinary-service arity have been checked.
fn take_precheck_option(args: &[String]) -> Result<(&[String], Option<&Path>), String> {
    let mut positions = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| *arg == "--precheck-profile");
    let Some((index, _)) = positions.next() else {
        return Ok((args, None));
    };
    if positions.next().is_some() || index + 2 != args.len() {
        return Err("--precheck-profile requires exactly one final profile path".into());
    }
    let expected = match args.first().map(String::as_str) {
        Some("serve-create" | "serve-open") => 4,
        Some("serve-create-checked" | "serve-open-checked") => 5,
        _ => {
            return Err(
                "precheck disclosure is supported only by ordinary single-request serve modes"
                    .into(),
            );
        }
    };
    if index != expected
        || args[1..index].iter().any(|value| value.starts_with("--"))
        || args[index + 1].is_empty()
        || args[index + 1].starts_with("--")
    {
        return Err("precheck disclosure cannot be combined with sequence, multi-peer, receipt, topology or generated service modes".into());
    }
    Ok((&args[..index], Some(Path::new(&args[index + 1]))))
}

pub(crate) fn shutdown_fleet(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    learned::fleet_command(args, output)
}

pub(crate) fn maintain_learned_andon_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    learned::maintenance_command(args, output)
}

/// The experiment owns its entire argv before any production option is removed.
pub(crate) fn prompt_counterfactual_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    learned::prompt_counterfactual_command(args, output)
}

/// Offline and historical modes of a learned publication. Their report goes to
/// the caller's output, which for the operator command is stdout.
pub(crate) fn learned_history_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    learned::command_with_output(args, output)
}

pub(crate) fn perimeter_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    perimeter::command(args, output)
}

pub(crate) fn work_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    client::work::command(args, output)
}

// The actor-only command owns its grammar before shared supervisor options are
// stripped. It never opens Config or routes through ordinary Submit dispatch.
pub(crate) fn precheck_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    precheck::client::command(args, output)
}

pub(crate) fn tower_request_command(
    operator: bool,
    profile: &std::path::Path,
    request: fa_reference::tower::TowerRequest,
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    tower::client::request_command(operator, profile, request, output)
}

pub(crate) fn tower_exchange_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    tower::client::command(args, output)
}

pub(crate) fn tower_operator_exchange_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    tower::client::operator_command(args, output)
}

pub(crate) fn tower_situation_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    tower::client::situation_command(args, output)
}

pub(crate) fn tower_tail_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    tower::client::journal_tail_command(args, output)
}

pub(crate) fn tower_policy_replay_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    tower::client::policy_replay_command(args, output)
}

pub(crate) fn policy_governor_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    governor::client::command(args, output)
}

pub(crate) fn evaluator_command(
    args: &[String],
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    evaluator::client::command(args, output)
}

pub(crate) fn command(args: &[String], credibility: Option<&Path>) -> Result<(), String> {
    // Resident and learned services own their complete grammar, including any
    // selected Tower endpoint. Ordinary option parsers cannot consume it.
    match args.first().map(String::as_str) {
        Some("serve-native-generated") => return native::sequence_command(args, credibility),
        Some("serve-learned-generated") => return learned::sequence_command(args, credibility),
        Some("create-learned-generated") => return learned::command(args, credibility),
        _ => {}
    }
    // Native text retains its source-only actor wire. Its independently
    // selected Tower operator must not redirect it into ordinary Tower intake.
    if args.iter().any(|arg| arg == "--native-text")
        && args.iter().any(|arg| {
            matches!(
                arg.as_str(),
                "--operator-profile"
                    | "--tower-generation"
                    | "--precheck-profile"
                    | "--andon"
                    | "--evaluator-profile"
                    | "--topology-profile"
            )
        })
    {
        return native::command(args, credibility);
    }
    // The selected wire format owns its complete ordinary-service grammar.
    // No other profile can consume this option and silently run actor JSON.
    if args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--tower-generation" | "--operator-profile" | "--governor-profile" | "--evaluate-only"
        )
    }) {
        return tower::command(args, credibility);
    }
    let (args, precheck_path) = take_precheck_option(args)?;
    if args.iter().any(|arg| arg == "--topology-profile") {
        return topology::command(args, credibility);
    }
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--receipts-only" | "--reconcile-receipts"))
    {
        return receipts::command(args, credibility);
    }
    // A durable actor invocation owns its complete argument grammar before
    // native-text, multi-peer or sequence options can consume any input.
    if args.first().is_some_and(|mode| mode == "actor-submit")
        && args.iter().any(|arg| arg == "--durable")
    {
        return durable::command(args, credibility, &mut std::io::stdout().lock());
    }
    if args.first().is_some_and(|mode| mode == "create-generated") {
        return generated::command(args, credibility);
    }
    if args.iter().any(|arg| arg == "--native-text") {
        return native::command(args, credibility);
    }
    if args.iter().any(|arg| arg == "--peers") {
        return multi::command(args, credibility);
    }
    let (args, requests) = series::take_option(args)?;
    let mode = args.first().map(String::as_str).ok_or(USAGE)?;
    if mode == "actor-submit" {
        if args.len() < 3
            || args.len() > client::MAX_SEQUENCE_DOCUMENTS + 2
            || credibility.is_some()
        {
            return Err(USAGE.into());
        }
        let profile = Profile::read(Path::new(&args[1]))?;
        if args.len() == 3 {
            return client::submit(&profile, Path::new(&args[2]), &mut std::io::stdout().lock());
        }
        let documents: Vec<_> = args[2..]
            .iter()
            .map(|path| Path::new(path.as_str()))
            .collect();
        return client::submit_sequence(&profile, &documents, &mut std::io::stdout().lock());
    }
    let (existing, checked) = match mode {
        "serve-create" => (false, false),
        "serve-open" => (true, false),
        "serve-create-checked" => (false, true),
        "serve-open-checked" => (true, true),
        _ => return Err(USAGE.into()),
    };
    if args.len() != if checked { 5 } else { 4 } {
        return Err(USAGE.into());
    }
    if !existing && credibility.is_some() {
        return Err("live credibility activation requires an existing journal".into());
    }
    let config = Config::read_rewinding(Path::new(&args[1]))?;
    if config.judges_report.is_some() {
        return Err("judges_report is for a service with --operator-profile, because only an operator can ask for a further review".into());
    }
    if (config.rewind.is_some() || config.judges_remember.is_some())
        && (requests.is_none() || precheck_path.is_some() || credibility.is_some())
    {
        return Err("a run that puts the actor back or whose judges remember needs --requests, and has no precheck profile and no credibility activation".into());
    }
    let actor = Profile::read(Path::new(&args[2]))?;
    let reviewer = PeerProfile::read(Path::new(&args[3]))?;
    let publication = if checked {
        Some(PublicationProfile::read(Path::new(&args[4]))?)
    } else {
        None
    };
    let precheck = precheck_path.map(precheck::Settings::read).transpose()?;
    if let Some(settings) = precheck.as_ref() {
        return serve_selected_with_precheck(
            config,
            &actor,
            &reviewer,
            publication.as_ref(),
            existing,
            credibility,
            None,
            Some(settings),
            super::clock,
        );
    }
    if let Some(requests) = requests {
        return series::serve(
            config,
            &actor,
            &reviewer,
            publication.as_ref(),
            series::Options {
                requests: &requests,
                open: existing,
                credibility,
            },
            super::clock,
        );
    }
    match credibility {
        Some(path) => serve_with_credibility(
            config,
            &actor,
            &reviewer,
            publication.as_ref(),
            existing,
            Some(path),
            super::clock,
        ),
        None => serve(
            config,
            &actor,
            &reviewer,
            publication.as_ref(),
            existing,
            super::clock,
        ),
    }
}

fn serve<F>(
    config: Config,
    actor: &Profile,
    reviewer_profile: &PeerProfile,
    publication: Option<&PublicationProfile>,
    open: bool,
    time: F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    serve_with_credibility(
        config,
        actor,
        reviewer_profile,
        publication,
        open,
        None,
        time,
    )
}

/// Qualification belongs to this operator-owned lifetime, not an actor frame.
/// Recorded requests remain observation/reconciliation-only, even with a path.
fn serve_with_credibility<F>(
    config: Config,
    actor: &Profile,
    reviewer_profile: &PeerProfile,
    publication: Option<&PublicationProfile>,
    open: bool,
    credibility: Option<&Path>,
    time: F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    serve_selected(
        config,
        actor,
        reviewer_profile,
        publication,
        open,
        credibility,
        None,
        time,
    )
}

pub(super) fn serve_selected<F>(
    config: Config,
    actor: &Profile,
    reviewer_profile: &PeerProfile,
    publication: Option<&PublicationProfile>,
    open: bool,
    credibility: Option<&Path>,
    topology: Option<super::continuation::creation::topology::Selection>,
    time: F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    serve_selected_with_precheck(
        config,
        actor,
        reviewer_profile,
        publication,
        open,
        credibility,
        topology,
        None,
        time,
    )
}

fn serve_selected_with_precheck<F>(
    config: Config,
    actor: &Profile,
    reviewer_profile: &PeerProfile,
    publication: Option<&PublicationProfile>,
    open: bool,
    credibility: Option<&Path>,
    topology: Option<super::continuation::creation::topology::Selection>,
    precheck_settings: Option<&precheck::Settings>,
    time: F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    serve_selected_ingress(
        config,
        actor,
        reviewer_profile,
        publication,
        open,
        credibility,
        topology,
        precheck_settings,
        None,
        None,
        time,
    )
}

fn serve_selected_ingress<F>(
    config: Config,
    actor: &Profile,
    reviewer_profile: &PeerProfile,
    publication: Option<&PublicationProfile>,
    open: bool,
    credibility: Option<&Path>,
    topology: Option<super::continuation::creation::topology::Selection>,
    precheck_settings: Option<&precheck::Settings>,
    tower_generation: Option<u64>,
    operator_settings: Option<&operator::Settings>,
    mut time: F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    if tower_generation.is_some_and(|generation| generation == 0)
        || (operator_settings.is_some() && tower_generation.is_none())
    {
        return Err("Tower ingress requires an explicit nonzero generation and the ordinary single-request profile".into());
    }
    // A selected precheck service keeps its independent native listener,
    // original disclosure custody and existing Stop-first lifecycle below.
    // Tower shares only that explicitly selected exact-predicate port. Neither
    // protocol can renew its source lease, query allowance or disclosure scope.
    if !open && credibility.is_some() {
        return Err("live credibility activation requires an existing journal".into());
    }
    if topology.is_some() && open {
        return Err("topology-supervised live service requires an explicit create mode".into());
    }
    if precheck_settings.is_some() && topology.is_some() && tower_generation.is_none() {
        return Err(
            "topology precheck requires the explicit single-request Tower creation profile".into(),
        );
    }
    // The native mediated bootstrap currently composes plain witness limits.
    // Feed, waiting, snapshot and joint contracts must never be reduced to those
    // limits. Refuse them before clock, topology reads, socket or Store creation.
    let topology_publication = if topology.is_some() {
        publication.map(|profile| profile.simple_limits().map_err(|_|
            "topology-supervised checked creation requires the plain witness profile; feed, wait, snapshot and joint contracts are not downgraded".to_owned())).transpose()?
    } else {
        None
    };
    actor.check_host(&config)?;
    reviewer_profile.check_host(&config)?;
    if let Some(settings) = precheck_settings {
        settings.check_host(&config, actor, reviewer_profile)?;
    }
    if let Some(settings) = operator_settings {
        let additional: Vec<_> = precheck_settings
            .into_iter()
            .map(|settings| settings.socket_path())
            .collect();
        settings.check_host(&config, actor, reviewer_profile, &additional)?;
        if let Some(path) = topology
            .as_ref()
            .and_then(|selection| selection.acknowledged_output())
        {
            // Retiring the read sidecar unlinks its endpoint before checkpoint
            // retention. The original create-new archive admission must not
            // turn that endpoint into a file, including through a parent alias.
            let output = super::continuation::checkpoint::AcknowledgedOutput::admit(&config, path)?;
            let parent = std::fs::canonicalize(
                settings
                    .socket
                    .parent()
                    .ok_or("missing operator socket directory")?,
            )
            .map_err(debug)?;
            let socket = parent.join(
                settings
                    .socket
                    .file_name()
                    .ok_or("missing operator socket filename")?,
            );
            if output.path() == socket.as_path() {
                return Err("topology checkpoint and operator socket must be distinct".into());
            }
        }
    }
    if actor.socket == reviewer_profile.socket(actor.request)
        || actor.socket == super::control::socket_path(reviewer_profile, actor.request)
    {
        return Err("actor, human-review and stop sockets must be distinct".into());
    }
    if let Some(path) = topology
        .as_ref()
        .and_then(|selection| selection.acknowledged_output())
    {
        let output = super::continuation::checkpoint::AcknowledgedOutput::admit(&config, path)?;
        if let Some(settings) = precheck_settings {
            let socket = settings.socket_path();
            let parent =
                std::fs::canonicalize(socket.parent().ok_or("missing precheck socket directory")?)
                    .map_err(debug)?;
            let socket = parent.join(
                socket
                    .file_name()
                    .ok_or("missing precheck socket filename")?,
            );
            if output.path() == socket.as_path() {
                return Err("topology checkpoint and precheck socket must be distinct".into());
            }
        }
        for socket in [
            &actor.socket,
            &reviewer_profile.socket(actor.request),
            &super::control::socket_path(reviewer_profile, actor.request),
        ] {
            let parent =
                std::fs::canonicalize(socket.parent().ok_or("missing service socket directory")?)
                    .map_err(debug)?;
            let socket = parent.join(
                socket
                    .file_name()
                    .ok_or("missing service socket filename")?,
            );
            if output.path() == socket.as_path() {
                return Err(
                    "topology checkpoint and actor, human-review or Stop sockets must be distinct"
                        .into(),
                );
            }
        }
    }
    let start = time();
    let runtime = actor.runtime_ms.min(config.timing.runtime_ms);
    let deadline = Deadline {
        logical: plus(start, runtime)?,
        started: Instant::now(),
        wall: Duration::from_millis(runtime),
    };
    let mut prepared_topology = match topology {
        Some(selection) => Some(selection.prepare(&config, &mut || deadline.check(time()))?),
        None => None,
    };
    // Claim only this new socket. Existing/stale paths are never unlinked. No
    // untrusted frame can run before the native owner and all guards are ready.
    let socket = actor.bind()?;
    let (host, reviewer, topology, topology_output) = match prepared_topology.as_mut() {
        Some(prepared) => {
            let output = prepared.take_output();
            let prepared = prepared_topology.take().expect("selected topology");
            // Both controls belong in the FIRST canonical image. A checked
            // request cannot fall back to plain publication under topology.
            let (host, reviewer, topology) = prepared.create(&config, topology_publication)?;
            check_deployment(&config, &host, publication)?;
            (host, reviewer, Some(topology), output)
        }
        None => {
            let (host, reviewer) = prepare_host(&config, publication, open)?;
            (host, reviewer, None, None)
        }
    };
    serve_ready_ingress(
        config,
        actor,
        reviewer_profile,
        publication,
        credibility,
        precheck_settings,
        tower_generation,
        operator_settings,
        socket,
        host,
        reviewer,
        topology,
        OwnerStart::Ordinary,
        deadline,
        time,
        |host, topology, _succeeded| {
            // A failed service can already contain acknowledged source work or
            // a charged effect. Retain that SAME healthy owner/source cut before
            // cleanup, including native source refusals. The original capture
            // reads only retained documents and never retries or certifies an
            // effect. Failed capture/export is combined with the work error by
            // the common lifecycle; an unhealthy owner cannot supply a cut.
            topology_output
                .as_ref()
                .map_or(Ok(()), |output| output.retain(host, topology))
        },
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OwnerStart {
    Ordinary,
    // Original native Fence/Time/Sweep has completed and every liability was
    // checked settled. Historical actor traffic may observe only; an explicit
    // independently authenticated Stop still reaches the same original owner.
    Reconciled,
}

/// Continue an ORIGINAL admitted owner through the common source, actor,
/// helper, human, publication, Stop and cleanup lifecycle. Recovery supplies a
/// separate retention callback so acknowledged failed work cannot lose custody.
fn serve_ready_ingress<F, R>(
    config: Config,
    actor: &Profile,
    reviewer_profile: &PeerProfile,
    publication: Option<&PublicationProfile>,
    credibility: Option<&Path>,
    precheck_settings: Option<&precheck::Settings>,
    tower_generation: Option<u64>,
    operator_settings: Option<&operator::Settings>,
    socket: BoundSocket,
    host: FileOversight,
    reviewer: super::FileHumanReviewer,
    topology: Option<FileDriverTopology>,
    owner_start: OwnerStart,
    deadline: Deadline,
    time: F,
    retain: R,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
    R: FnOnce(&FileOversight, Option<&FileDriverTopology>, bool) -> Result<(), String>,
{
    let (port, driver) = host.into_supervised_driver();
    serve_ready_driver(
        config,
        actor,
        reviewer_profile,
        publication,
        credibility,
        precheck_settings,
        tower_generation,
        operator_settings,
        socket,
        port,
        driver,
        reviewer,
        topology,
        owner_start,
        None,
        deadline,
        time,
        retain,
    )
}

/// Retain the original gateway and authenticated Stop session from recovery
/// through current-source acquisition and the ordinary actor lifecycle.
fn serve_ready_driver<F, R>(
    mut config: Config,
    actor: &Profile,
    reviewer_profile: &PeerProfile,
    publication: Option<&PublicationProfile>,
    credibility: Option<&Path>,
    precheck_settings: Option<&precheck::Settings>,
    tower_generation: Option<u64>,
    operator_settings: Option<&operator::Settings>,
    socket: BoundSocket,
    port: Port,
    mut driver: FileSupervisedDriver,
    reviewer: super::FileHumanReviewer,
    topology: Option<FileDriverTopology>,
    owner_start: OwnerStart,
    mut early_control: Option<super::control::Control>,
    deadline: Deadline,
    mut time: F,
    retain: R,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
    R: FnOnce(&FileOversight, Option<&FileDriverTopology>, bool) -> Result<(), String>,
{
    // Every early exit retains this same owner/source, including initial
    // qualification failure or an authenticated Stop before actor admission.
    let result = (|| {
        if let Some(topology) = topology {
            let revision = driver.supervisor().host().map_err(debug)?.revision();
            driver.require_topology(revision, topology).map_err(debug)?;
        }
        if let Some(control) = &mut early_control {
            if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                return Ok(());
            }
        }
        let recorded = {
            let host = driver.supervisor().host().map_err(debug)?;
            match host.request_status(actor.request) {
                Ok(_) => true,
                Err(JournalError::Contract(Error::Missing)) => false,
                Err(error) => return Err(debug(error)),
            }
        };
        if recorded && precheck_settings.is_some() {
            return Err("recorded requests are observation-only and cannot acquire a new precheck disclosure".into());
        }
        if !recorded {
            if let Some(path) = credibility {
                deadline.check(time())?;
                if let Some(control) = &mut early_control {
                    if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                        return Ok(());
                    }
                }
                {
                    let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
                    qualification::activate(&mut host, &config, path)?;
                }
                deadline.check(time())?;
                if let Some(control) = &mut early_control {
                    if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                        return Ok(());
                    }
                }
            }
            // Never fall back to unqualified weights after recovery. This check is
            // read-only, and a never-qualified legacy journal retains its semantics.
            driver
                .supervisor()
                .host()
                .map_err(debug)?
                .check_credibility()
                .map_err(debug)?;
        }
        if driver.topology().is_some() {
            deadline.check(time())?;
            if let Some(control) = &mut early_control {
                if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                    return Ok(());
                }
            }
            let revision = driver.supervisor().host().map_err(debug)?.revision();
            let refreshed = driver.refresh_topology(revision).map_err(debug)?;
            if refreshed.refusal.is_some()
                || !matches!(
                    refreshed.checked,
                    Some(Ok(
                        fa_reference::action::consequence::mediation::CutCheck::Verified(_)
                    ))
                )
            {
                return Err(
                    "initial live-service topology was not certified by the native checker".into(),
                );
            }
            let now = time();
            deadline.check(now)?;
            if let Some(control) = &mut early_control {
                if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                    return Ok(());
                }
            }
            let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
            let revision = host.revision();
            host.observe_time(revision, now).map_err(debug)?;
        }
        // Carry the SAME recovery transport, including pending peer, original
        // candidate budget and session deadline. Ordinary services bind once here.
        if early_control.is_none() {
            early_control = Some(super::control::Control::new(
                &config,
                actor.request,
                if recorded && owner_start == OwnerStart::Ordinary {
                    None
                } else {
                    Some(reviewer_profile)
                },
            )?);
        }
        let mut precheck: Option<precheck::Service> = None;
        // This separate session owns only independently selected supervisor
        // grants, including an optional one-use native admission Fence. It keeps
        // the same original owner through review and reply grace; actor intake
        // and publication still require their original separate authority.
        let mut operator = operator_settings
            .map(|settings| {
                operator::Service::start(
                    settings,
                    actor,
                    port.clone(),
                    &driver,
                    tower_generation.expect("operator selection checked above"),
                    &deadline,
                )
            })
            .transpose()?;
        let mut ingress = tower::SelectedIngress::new(socket, port, actor, tower_generation)?;
        eprintln!(
            "Live actor endpoint ready: {:?}; request={}",
            actor.socket, actor.request
        );
        let work = (|| {
            if recorded && owner_start == OwnerStart::Ordinary {
                // Opening fenced any old keys. Receipt reconciliation never launches
                // helpers or treats the old request as a new admission.
                resume_existing(&mut driver, actor.request, &mut time)?;
            }
            if let Some(settings) = precheck_settings {
                // Independent stop wins before the one supervisor-owned bootstrap,
                // just as it does before ordinary actor-triggered source acquisition.
                deadline.check(time())?;
                if let Some(control) = &mut early_control {
                    if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                        return Ok(());
                    }
                }
                precheck = Some(precheck::Service::start(
                    settings,
                    actor,
                    reviewer_profile,
                    &mut config,
                    &mut driver,
                    &deadline,
                    &mut time,
                )?);
                // The same optional grant serves both authenticated protocols.
                // The sidecar retains its sole custodian, finite source cut and
                // cumulative query allowance; retirement revokes every clone.
                ingress.set_precheck(precheck.as_ref().and_then(precheck::Service::port))?;
            }
            loop {
                deadline.check(time())?;
                if let Some(control) = &mut early_control {
                    // Independent stop wins before source acquisition or actor I/O.
                    if control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)? {
                        return Ok(());
                    }
                }
                if let Some(service) = &mut operator {
                    service.checkpoint();
                }
                if early_control
                    .as_mut()
                    .expect("original control")
                    .native_stop(&mut driver, &mut time)?
                {
                    return Ok(());
                }
                if let Some(service) = &mut precheck {
                    // Precheck transport faults retire this sidecar only. They must
                    // not enter stop(), mutate the journal or cancel ordinary work.
                    service.checkpoint(&driver, time());
                }
                if recorded {
                    // Do not spend the reply grace before an actor has connected.
                    // Even malformed first frames remain subject to the original
                    // codec/ticket checks; no canonical data is pushed unsolicited.
                    if ingress.observe(&mut driver)? != 0 {
                        return Ok(());
                    }
                    pause(actor.poll_ms);
                    continue;
                }
                ingress.admit(&mut driver, &mut config.source, &mut time)?;
                match driver
                    .supervisor()
                    .host()
                    .map_err(debug)?
                    .request_status(actor.request)
                {
                    Ok(_) => break,
                    Err(JournalError::Contract(Error::Missing)) => {}
                    Err(error) => return Err(debug(error)),
                }
                pause(actor.poll_ms);
            }
            if let Some(service) = &mut precheck {
                service.retire();
            }
            let status = driver
                .supervisor()
                .host()
                .map_err(debug)?
                .request_status(actor.request)
                .map_err(debug)?;
            if !matches!(
                status.disposition,
                FileRequestDisposition::Admitted {
                    stage: ActionState::Reviewing,
                    ..
                }
            ) {
                return Ok(());
            }
            let expires = driver
                .supervisor()
                .host()
                .map_err(debug)?
                .request_action(actor.request)
                .map_err(debug)?
                .spec()
                .deadline;
            let active = Deadline {
                logical: expires.min(deadline.logical),
                started: deadline.started,
                wall: deadline.wall,
            };
            let mut pump = |driver: &mut FileSupervisedDriver| {
                // LiveControl has already serviced independent Stop before this
                // cooperative ingress checkpoint. Read-side faults retire only it.
                if let Some(service) = &mut operator {
                    service.checkpoint();
                }
                ingress.observe(driver)?;
                let status = driver
                    .supervisor()
                    .host()
                    .map_err(debug)?
                    .request_status(actor.request)
                    .map_err(debug)?;
                Ok(matches!(
                    status.disposition,
                    FileRequestDisposition::Admitted {
                        stage: ActionState::Cancelled
                            | ActionState::Denied
                            | ActionState::Confirmed
                            | ActionState::ConfirmedNotExecuted
                            | ActionState::IrrecoverablyUnknown,
                        ..
                    }
                ))
            };
            execute_serviced(
                &mut driver,
                &reviewer,
                &mut config,
                actor.request,
                &active,
                ExecuteServices {
                    withdraw: None,
                    peers: Some(reviewer_profile),
                    publication,
                    ingress: &mut pump,
                    stop: early_control.as_ref().map(|control| control.share()),
                },
                &mut time,
            )
        })();
        // Neither helper execution nor terminal reply grace can keep the original
        // admission-time disclosure alive. Every early/failed exit closes it too.
        if let Some(service) = &mut precheck {
            service.retire();
        }
        let mut automatic_cleanup_attempted = false;
        let mut failure = match work {
            Ok(()) => None,
            // A settled recorded query has no live admission to withdraw. Preserve
            // its exact sealed recovery cut even after a disconnect or deadline;
            // legacy open paths keep their original reconciliation/stop behavior.
            Err(error) if recorded && owner_start == OwnerStart::Reconciled => Some(error),
            Err(error)
                if early_control
                    .as_ref()
                    .is_some_and(|control| control.native_cleanup_started()) =>
            {
                Some(error)
            }
            Err(error) => {
                automatic_cleanup_attempted = true;
                Some(stop_and_explain(
                    &mut driver,
                    actor.request,
                    &mut time,
                    error,
                ))
            }
        };
        if automatic_cleanup_attempted {
            // The fallback already attempted the original Stop and drain.
            // Preserve finite operator replies without re-entering a failed
            // sweep through this handle's unused native-outcome cache.
            drop(early_control.take());
        }
        // Read-free grace for terminal polls and same-session reconnects. The only
        // replies are original ActorWire responses to actual actor commands. Neither
        // disconnection nor a failed output proves nonexecution or requests a resend.
        let started = Instant::now();
        let mut actor_transport_failed = false;
        while started.elapsed() < Duration::from_millis(actor.reply_ms) {
            if owner_start == OwnerStart::Reconciled {
                if let Some(control) = &mut early_control {
                    if let Err(error) =
                        control.checkpoint(&mut driver, &reviewer, &deadline, &mut time)
                    {
                        // Preserve the already produced native reply throughout
                        // this finite grace, including a failed cleanup.
                        failure.get_or_insert(error);
                    }
                }
            }
            if let Some(service) = &mut operator {
                service.checkpoint();
            }
            if let Some(control) = &mut early_control {
                if let Err(error) = control.native_stop(&mut driver, &mut time) {
                    failure.get_or_insert(error);
                }
            }
            if !actor_transport_failed {
                if let Err(error) = ingress.observe(&mut driver) {
                    failure.get_or_insert(error);
                    actor_transport_failed = true;
                    // The actor transport does not own the independent
                    // operator's remaining original terminal reply grace.
                    ingress.revoke();
                }
            }
            pause(actor.poll_ms);
        }
        if let Some(service) = &mut operator {
            service.retire();
        }
        ingress.revoke();
        failure.map_or(Ok(()), Err)
    })();
    let mut failure = result.err();
    let retained = match driver.supervisor().host() {
        Ok(host) => retain(&host, driver.topology(), failure.is_none()),
        Err(error) => Err(debug(error)),
    };
    if let Err(error) = retained {
        failure = Some(match failure {
            Some(failure) => format!("{failure}; {error}"),
            None => error,
        });
    }
    let pending = cleanup(driver, config.timing.cleanup_ms, config.timing.poll_ms);
    if let Some(error) = failure {
        return Err(format!("{error}; helper cleanup pending={pending}"));
    }
    if pending != 0 {
        return Err(format!(
            "{pending} direct helper children lack reaping confirmation"
        ));
    }
    Ok(())
}

fn drive_budget() -> DriveBudget {
    DriveBudget {
        frames: 1,
        ..DriveBudget::default()
    }
}
struct Intake {
    socket: BoundSocket,
    session: PeerSession<Port>,
    selected: u64,
    attempted: u64,
    maximum: u64,
}
impl Intake {
    fn accept(&mut self) -> Result<(), String> {
        if self.session.status().active.is_some() {
            return Ok(());
        }
        let stream = match self.socket.listener.accept() {
            Ok((stream, _)) => stream,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) =>
            {
                return Ok(());
            }
            Err(error) => return Err(debug(error)),
        };
        if self.attempted == self.maximum {
            return Err("actor candidate quota exhausted".into());
        }
        self.attempted += 1;
        match self.session.attach(stream) {
            Ok(_) => Ok(()),
            Err(PeerRefusal::CredentialsRejected) if self.attempted < self.maximum => {
                eprintln!(
                    "Rejected actor process credentials; candidate={}",
                    self.attempted
                );
                Ok(())
            }
            Err(error) => Err(debug(error)),
        }
    }
    fn observe(&mut self, driver: &mut FileSupervisedDriver) -> Result<usize, String> {
        self.accept()?;
        if self.session.status().active.is_some() {
            let report = driver
                .drive_peer_request_observe(&mut self.session, self.selected, drive_budget())
                .map_err(debug)?;
            if report.status.closed() {
                self.session.disconnect();
            }
            return Ok(report.progress.frames);
        }
        Ok(0)
    }
}

#[cfg(test)]
#[path = "actor_service/qualified_tests.rs"]
mod qualified_tests;
#[cfg(test)]
#[path = "actor_service/tests.rs"]
mod tests;

// One shared bootstrap and deployment check for single and sequential service.
fn prepare_host(
    config: &Config,
    publication: Option<&PublicationProfile>,
    open: bool,
) -> Result<(FileOversight, super::FileHumanReviewer), String> {
    let (mut host, reviewer) = match (open, publication) {
        (false, None) => FileOversight::create(&config.store, config.profile.clone()),
        (false, Some(profile)) => profile.create(&config.store, config.profile.clone()),
        (true, None) => FileOversight::open(&config.store, config.profile.clone()),
        (true, Some(profile)) => profile.open(&config.store, config.profile.clone()),
    }
    .map_err(debug)?;
    if !open {
        host.enable_recovery_reserve(host.revision(), RecoveryReserve::terminal())
            .map_err(debug)?;
        host.enable_file_source(host.revision(), config.source_policy)
            .map_err(debug)?;
        if let Some(rule) = config.judges_remember {
            host.enable_judge_memory(host.revision(), rule)
                .map_err(debug)?;
        }
        if let Some(rules) = &config.judges_report {
            host.require_reports(host.revision(), rules.clone())
                .map_err(debug)?;
        }
    }
    check_deployment(config, &host, publication)?;
    Ok((host, reviewer))
}

// Exact deployment equality applies to ordinary AND mediated bootstraps. This
// is an immutable check; it cannot install a missing guard or renew a reserve.
fn check_deployment(
    config: &Config,
    host: &FileOversight,
    publication: Option<&PublicationProfile>,
) -> Result<(), String> {
    if host.publication_validation_profile().map_err(debug)? != publication.map(|p| p.limits)
        || host.file_source_status().map(|s| s.policy) != Some(config.source_policy)
        || host.journal_capacity().map_err(debug)?.reserve() != Some(RecoveryReserve::terminal())
        || !host.publication_guard_required()
        || config.profile.delivery.clock_domain != CLOCK_DOMAIN
    {
        return Err("stored deployment does not match the explicit live service profile".into());
    }
    config.check_judges(host)
}
