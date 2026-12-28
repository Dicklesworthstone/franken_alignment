//! Imported learned K/V generation, original native sidecar review and two keys.
//! Complete messages within one finite generation and explicit stream finish;
//! all numerical and effect transitions belong to the existing original owners.
#[path = "learned/abandonment.rs"]
mod abandonment;
#[path = "learned/anchors.rs"]
pub(super) mod anchors;
#[path = "learned/audit.rs"]
mod audit;
#[path = "learned/campaigns.rs"]
mod campaigns;
#[path = "learned/checked.rs"]
mod checked;
#[path = "learned/checkpoint_on_generation.rs"]
mod checkpoint_on_generation;
#[path = "learned/checkpoint_prepare.rs"]
mod checkpoint_prepare;
#[path = "learned/continuation.rs"]
mod continuation;
#[path = "learned/credential.rs"]
mod credential;
#[path = "learned/credential_lifecycle.rs"]
mod credential_lifecycle;
#[path = "learned/evaluation.rs"]
mod evaluation;
#[path = "learned/fields.rs"]
mod fields;
#[path = "learned/finish.rs"]
mod finish;
#[path = "learned/fit.rs"]
mod fit;
#[path = "learned/fleet.rs"]
mod fleet;
#[path = "learned/forecast.rs"]
mod forecast;
#[path = "learned/generation.rs"]
mod generation;
#[path = "learned/identity.rs"]
mod identity;
#[path = "learned/ingress.rs"]
mod ingress;
#[path = "learned/live_reset.rs"]
mod live_reset;
#[path = "learned/live_topology.rs"]
mod live_topology;
#[path = "learned/monitor.rs"]
mod monitor;
#[path = "learned/native.rs"]
mod native;
#[path = "learned/operator.rs"]
mod operator;
#[path = "learned/policy_promotion.rs"]
mod policy_promotion;
#[path = "learned/precheck.rs"]
mod precheck;
#[path = "learned/prediction.rs"]
mod prediction;
#[path = "learned/process.rs"]
mod process;
#[path = "learned/prompt_counterfactual.rs"]
mod prompt_counterfactual;
#[path = "learned/qualification.rs"]
mod qualification;
#[path = "learned/recipe.rs"]
mod recipe;
#[path = "learned/recovery.rs"]
mod recovery;
#[path = "learned/review.rs"]
mod review;
#[path = "learned/sequence.rs"]
mod sequence;
#[path = "learned/startup_custody.rs"]
mod startup_custody;
#[path = "learned/stopped.rs"]
mod stopped;
#[path = "learned/stream_checkpoint.rs"]
mod stream_checkpoint;
#[path = "learned/stream_reset.rs"]
mod stream_reset;
#[path = "learned/topology.rs"]
mod topology;
use super::super::{
    Config, Deadline, Duration, ElapsedTick, FileDriverEvent, FileDriverPhase, FileHumanReviewer,
    FileOversight, FileSupervisedDriver, Instant, LiveControl, PeerProfile, RecoveryReserve,
    RunResult, cancel_unspent, cleanup, clock, control::Control, debug, plus, review_session,
    stop_and_explain,
};
use fa_reference::Error;
use fa_reference::action::ActionState;
use fa_reference::action::consequence::activation::tensor::kv::decoder::sampling::monitored::{
    GenerationStatus, GenerationStop,
};
use fa_reference::action::consequence::delivery::persistent::{
    JournalError,
    requests::{
        FileRequestDisposition,
        actor::{FileLearnedTextStreamActorPort, LearnedTextRelease},
    },
};
use fa_reference::action::consequence::oversight::{
    actor::{ActorOutcome, Knowledge},
    actor_wire::{ActorWire, Command, encode_command},
    evidence_source::EvidenceSnapshot,
};
use recipe::Loaded;
use std::{io::Write, path::Path, rc::Rc};

const USAGE: &str = "create-learned-generated CONFIG LEARNED_RECIPE REVIEWER_PROFILE [--continue-generation | --after-message PREVIOUS_REQUEST | --finish-after-message PREVIOUS_REQUEST] [--actor-profile ACTOR_PROFILE [--precheck-profile PRECHECK_PROFILE] [--operator-profile OPERATOR_PROFILE --tower-generation GENERATION] [--andon ANDON_PROFILE --evaluator-profile EVALUATOR_PROFILE --retain-history-anchor NEW_OUTPUT]] [--campaign-profile PATH] [--checkpoint-before-generation PROFILE] [--credibility-activation CAPSULE] [--topology-profile PATH] [--history-anchor INPUT] [--retain-history-anchor NEW_OUTPUT] | create-learned-generated CONFIG LEARNED_RECIPE REVIEWER_PROFILE --evaluate-only --actor-profile ACTOR_PROFILE --andon ANDON_PROFILE --evaluator-profile EVALUATOR_PROFILE --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--finish-after-message PREVIOUS_REQUEST] | create-learned-generated CONFIG LEARNED_RECIPE --resume [--finish-after-message PREVIOUS_REQUEST] [--topology-profile PATH] [--history-anchor INPUT] [--retain-history-anchor NEW_OUTPUT] | create-learned-generated CONFIG LEARNED_RECIPE (--recover-stop | --stop-admission | --drain-stopped) OPERATION [--topology-profile PATH] [--history-anchor INPUT] [--retain-history-anchor OUTPUT] [--retain-topology-checkpoint NEW_OUTPUT] [--recover-terminal-checkpoint] | create-learned-generated CONFIG LEARNED_RECIPE --audit-review ROUND HISTORY_ANCHOR | create-learned-generated CONFIG LEARNED_RECIPE --resume (--receipts-only | --reconcile-receipts) [--finish-after-message PREVIOUS_REQUEST] [--topology-profile PATH] [--history-anchor INPUT] | create-learned-generated CONFIG LEARNED_RECIPE --prepare-stream-checkpoint CHECKPOINT_PROFILE --retain-history-anchor NEW_OUTPUT [--campaign-profile PATH] [--topology-profile CREATE_PROFILE]";

/// The shared fleet coordinator owns the complete create/recover/resume grammar.
pub(super) fn fleet_command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    fleet::command(args, output)
}

/// Offline accounting uses the complete original numerical and guard recipe.
pub(super) fn maintenance_command(args: &[String], output: &mut impl Write) -> Result<(), String> {
    evaluation::maintenance::command(args, output)
}

/// Independent experiment assets never enter the live owner/recovery grammar.
pub(super) fn prompt_counterfactual_command(
    args: &[String],
    output: &mut impl Write,
) -> Result<(), String> {
    prompt_counterfactual::command(args, output)
}

pub(super) fn sequence_command(args: &[String], credibility: Option<&Path>) -> Result<(), String> {
    sequence::command(args, credibility)
}

pub(super) fn command(args: &[String], credibility: Option<&Path>) -> Result<(), String> {
    command_with_clock(args, credibility, clock)
}

/// The offline and historical modes, for a caller that keeps their report.
pub(super) fn command_with_output(args: &[String], output: &mut impl Write) -> Result<(), String> {
    dispatch(args, None, clock, output)
}

// The command and its admission tests use the same complete parser, artifact
// selection and workflow; a test clock supplies no publication or reviewer key.
fn command_with_clock<F>(args: &[String], credibility: Option<&Path>, time: F) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    dispatch(args, credibility, time, &mut std::io::stdout())
}

fn dispatch<F>(
    args: &[String],
    credibility: Option<&Path>,
    time: F,
    output: &mut impl Write,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    // Independent evaluation owns its complete create/recover grammar first.
    let (args, evaluation_options) = evaluation::take_options(args, credibility)?;
    let evaluation_options = match evaluation_options {
        Some(options) if options.evaluate_only => {
            return evaluation::history::command(&args, options, time);
        }
        options => options,
    };
    let args = args.as_slice();
    // Operator selection owns the whole argv before an offline mode or another
    // option parser can discard it and silently omit its endpoint.
    let (args, operator_path) = operator::take_option(args)?;
    let args = args.as_slice();
    // Preparation owns its complete fresh-only grammar before live option
    // extraction can discard an incompatible selection.
    if args.iter().any(|arg| arg == "--prepare-stream-checkpoint") {
        return checkpoint_prepare::command(args, credibility, time, output);
    }
    let (args, checkpoint_path) = checkpoint_on_generation::take_option(args)?;
    // An optional disclosure owns the complete live grammar before another
    // mode can consume it. Without the option the original argv is unchanged.
    let (args, precheck_path) = precheck::take_option(&args)?;
    let args = args.as_slice();
    // These independent historical and maintenance modes own the complete argv.
    // No live option stripper may remove an incompatible mode or output first.
    if args.iter().any(|arg| arg == "--promote-policy") {
        return policy_promotion::command(args, credibility, output);
    }
    if args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--capture-stream-checkpoint" | "--narrow-stream-checkpoint" | "--begin-stream-reset"
        )
    }) {
        return stream_checkpoint::command(args, credibility, time, output);
    }
    if args
        .iter()
        .any(|arg| arg == "--recover-stopped-stream-reset")
    {
        return stream_reset::terminal::command(args, credibility, time, output);
    }
    if args.iter().any(|arg| arg == "--complete-stream-reset") {
        return stream_reset::command(args, credibility, time, output);
    }
    if args.iter().any(|arg| arg == "--policy-replay") {
        return recovery::policy_replay::command(args, credibility, output);
    }
    if args.iter().any(|arg| arg == "--explain-proposal") {
        return recovery::diagnosis::command(args, credibility, output);
    }
    if args.iter().any(|arg| arg == "--abandon-unknown") {
        return abandonment::command(args, credibility, output);
    }
    if args.iter().any(|arg| credential_lifecycle::is_option(arg)) {
        return credential_lifecycle::command(args, credibility, output);
    }
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--receipts-only" | "--reconcile-receipts"))
    {
        return recovery::readonly::command(args, credibility, output);
    }
    if args.iter().any(|arg| arg == "--audit-review") {
        if credibility.is_some() {
            return Err("historical audit cannot activate credibility".into());
        }
        return audit::command(args, output);
    }
    if args.iter().any(|arg| stopped::is_option(arg)) {
        // Offline Stop owns the original argv too: a live actor option cannot
        // be stripped into a valid terminal command. Only a stray capsule is
        // ignored, unread: a Stop must not fail over evidence it never uses.
        let mut args = args.to_vec();
        crate::qualification::take_option(&mut args)?;
        let (args, anchors) = anchors::take_options(&args)?;
        return stopped::command(&args, anchors, output);
    }
    let (args, campaign_profile) = campaigns::take_option(args)?;
    let (args, actor_path) = ingress::take_option(&args)?;
    let (args, anchors) = anchors::take_options(&args)?;
    let (args, topology_path) = topology::take_option(&args)?;
    let (args, after_message) = continuation::take_option(&args)?;
    let (args, finishing) = finish::take_option(args)?;
    if !matches!(args.len(), 4 | 5)
        || args[0] != "create-learned-generated"
        || (after_message.is_some() && finishing.is_some())
    {
        return Err(USAGE.into());
    }
    let continuing = args.len() == 5;
    if continuing && (args[4] != "--continue-generation" || args[3].starts_with("--")) {
        return Err(USAGE.into());
    }
    if args[3].starts_with("--") && args[3] != "--resume" {
        return Err(USAGE.into());
    }
    let live_continuation = continuing || after_message.is_some() || finishing.is_some();
    if credibility.is_some() && !live_continuation && args[3] != "--resume" {
        return Err(USAGE.into());
    }
    // Closed option, fit, probe and real model admission precede durable startup.
    let config = if live_continuation || args[3] == "--resume" {
        // An explicit recovery mode still has to bind the original numerical
        // history before any live role or receipt is available. Creation below
        // uses the scoped learned-creation reader below.
        Config::read_learned_recovery(Path::new(&args[1]))?
    } else {
        Config::read_learned_generation(Path::new(&args[1]))?
    };
    if args[3] == "--resume" {
        if campaign_profile.is_some() {
            return Err("campaign provisioning requires fresh learned creation".into());
        }
        // Receipt recovery never reads a current helper-evidence capsule. An
        // optional capsule cannot turn historical outcome lookup into live work.
        let mut loaded = recipe::load(Path::new(&args[2]), &config, false)?;
        anchors.admit(&config, &mut loaded, true)?;
        topology::admit(
            &config,
            &mut loaded,
            topology_path.as_deref(),
            topology::Mode::Historical,
        )?;
        let result = match finishing {
            Some(after) => recovery::resume_finish(config, loaded, after, time)?,
            None => recovery::resume(config, loaded, time)?,
        };
        return emit(result, output);
    }
    let peers = PeerProfile::read(Path::new(&args[3]))?;
    peers.check_host(&config)?;
    let actor = actor_path.map(super::Profile::read).transpose()?;
    if let Some(actor) = actor.as_ref() {
        actor.check_host(&config)?;
    }
    let precheck = precheck_path.map(precheck::Settings::read).transpose()?;
    if let Some(settings) = precheck.as_ref() {
        precheck::check(settings, &config, actor.as_ref(), &peers)?;
    }
    let mut loaded = recipe::load(Path::new(&args[2]), &config, true)?;
    campaigns::admit(
        &config,
        &mut loaded,
        campaign_profile.as_deref(),
        live_continuation,
    )?;
    anchors.admit(&config, &mut loaded, live_continuation)?;
    topology::admit(
        &config,
        &mut loaded,
        topology_path.as_deref(),
        if live_continuation {
            topology::Mode::Live
        } else {
            topology::Mode::Create
        },
    )?;
    loaded.checkpoint_on_generation = checkpoint_path
        .map(checkpoint_on_generation::Selection::read)
        .transpose()?;
    let operator = operator_path
        .map(|(path, generation)| operator::Selection::read(&path, generation))
        .transpose()?;
    let evaluation = evaluation_options
        .map(evaluation::Options::read)
        .transpose()?;
    if let Some(selected) = evaluation.as_ref() {
        selected.check_inputs(
            &loaded,
            &[
                Path::new(&args[1]),
                Path::new(&args[2]),
                Path::new(&args[3]),
            ],
        )?;
    }
    let result = if let Some(evaluation) = evaluation.as_ref() {
        run_with_actor_services_evaluated(
            config,
            loaded,
            &peers,
            live_continuation,
            finishing,
            after_message,
            credibility,
            actor.as_ref(),
            precheck.as_ref(),
            operator.as_ref(),
            Some(evaluation),
            time,
        )?
    } else if let Some(operator) = operator.as_ref() {
        run_with_actor_services(
            config,
            loaded,
            &peers,
            live_continuation,
            finishing,
            after_message,
            credibility,
            actor.as_ref(),
            precheck.as_ref(),
            Some(operator),
            time,
        )?
    } else {
        match actor.as_ref() {
            Some(actor) => run_with_actor_precheck(
                config,
                loaded,
                &peers,
                live_continuation,
                finishing,
                after_message,
                credibility,
                Some(actor),
                precheck.as_ref(),
                time,
            )?,
            None => run_qualified(
                config,
                loaded,
                &peers,
                live_continuation,
                finishing,
                after_message,
                credibility,
                time,
            )?,
        }
    };
    emit(result, output)
}

// Only the original restricted actor response reaches stdout. A failed output
// never causes a second effect, another native review or a new human approval.
fn emit(result: RunResult, output: &mut impl Write) -> Result<(), String> {
    output
        .write_all(&result.response.encode())
        .and_then(|()| output.write_all(b"\n"))
        .and_then(|()| output.flush())
        .map_err(|error| {
            format!("original response output failed: {error}; no effect retry was sent")
        })?;
    if let Some(error) = result.failure {
        return Err(error);
    }
    if result.cleanup_pending != 0 {
        return Err(format!(
            "{} direct helper children lack reaping confirmation",
            result.cleanup_pending
        ));
    }
    if !matches!(
        result.response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    ) {
        return Err("learned publication is not confirmed; inspect the original response".into());
    }
    Ok(())
}

#[cfg(test)]
fn run<F>(
    config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_selected(config, loaded, peers, continuing, None, time)
}

#[cfg(test)]
fn run_selected<F>(
    config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    finishing: Option<u64>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_selected_message(config, loaded, peers, continuing, finishing, None, time)
}

#[cfg(test)]
fn run_selected_message<F>(
    config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    finishing: Option<u64>,
    after_message: Option<u64>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_qualified(
        config,
        loaded,
        peers,
        continuing,
        finishing,
        after_message,
        None,
        time,
    )
}

fn run_qualified<F>(
    config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    finishing: Option<u64>,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_actor(
        config,
        loaded,
        peers,
        continuing,
        finishing,
        after_message,
        credibility,
        None,
        time,
    )
}

fn run_with_actor<F>(
    config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    finishing: Option<u64>,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    actor: Option<&super::Profile>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_actor_precheck(
        config,
        loaded,
        peers,
        continuing,
        finishing,
        after_message,
        credibility,
        actor,
        None,
        time,
    )
}

fn run_with_actor_precheck<F>(
    config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    finishing: Option<u64>,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    actor: Option<&super::Profile>,
    precheck: Option<&precheck::Settings>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_actor_services(
        config,
        loaded,
        peers,
        continuing,
        finishing,
        after_message,
        credibility,
        actor,
        precheck,
        None,
        time,
    )
}

fn run_with_actor_services<F>(
    config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    finishing: Option<u64>,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    actor: Option<&super::Profile>,
    precheck: Option<&precheck::Settings>,
    selected_operator: Option<&operator::Selection>,
    time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    run_with_actor_services_evaluated(
        config,
        loaded,
        peers,
        continuing,
        finishing,
        after_message,
        credibility,
        actor,
        precheck,
        selected_operator,
        None,
        time,
    )
}

fn run_with_actor_services_evaluated<F>(
    mut config: Config,
    loaded: Loaded,
    peers: &PeerProfile,
    continuing: bool,
    finishing: Option<u64>,
    after_message: Option<u64>,
    credibility: Option<&Path>,
    actor: Option<&super::Profile>,
    precheck: Option<&precheck::Settings>,
    selected_operator: Option<&operator::Selection>,
    selected_evaluation: Option<&evaluation::Selection>,
    mut time: F,
) -> Result<RunResult, String>
where
    F: FnMut() -> ElapsedTick,
{
    if credibility.is_some() && !continuing {
        return Err(
            "credibility activation requires explicit learned continuation or finish".into(),
        );
    }
    peers.check_host(&config)?;
    if let Some(actor) = actor {
        ingress::check(&config, &loaded, peers, actor)?;
    }
    if let Some(settings) = precheck {
        precheck::check(settings, &config, actor, peers)?;
    }
    if let Some(selected) = selected_operator {
        selected.check(
            &config,
            &loaded,
            actor.ok_or("learned operator observation requires an actor profile")?,
            peers,
            precheck,
        )?;
    }
    if let Some(selected) = loaded.checkpoint_on_generation {
        if finishing.is_some() {
            return Err("Finish cannot capture an active numerical checkpoint".into());
        }
        selected.check(&config, &loaded)?;
    }
    if let Some(after) = finishing {
        finish::check_ids(loaded.request, after)?;
    }
    if let Some(after) = after_message {
        continuation::check_ids(loaded.request, after)?;
        if !loaded.generation.allows_text_stream_continuation() {
            return Err(
                "learned continuation requires the explicitly admitted finite-message recipe"
                    .into(),
            );
        }
    }
    checked::check_selection(&config, &loaded)?;
    if let Some(selected) = selected_evaluation {
        selected.check(
            &config,
            &loaded,
            actor,
            peers,
            (selected_operator, precheck),
            continuing,
            finishing,
            after_message,
            credibility,
        )?;
    }
    let start = time();
    let lifetime = loaded.ttl_ms.min(config.timing.runtime_ms);
    let lifetime = actor.map_or(lifetime, |actor| lifetime.min(actor.runtime_ms));
    let mut deadline = Deadline {
        logical: plus(start, lifetime)?,
        started: Instant::now(),
        wall: Duration::from_millis(lifetime),
    };
    deadline.check(start)?;
    // Missing/mismatched independent secrets cannot leave a new owner or consume
    // a recovery fence. The same original deadline bounds these finite reads.
    let mut credential = credential::prepare(&loaded, continuing, &deadline, &mut time)?;
    // Claim the real authenticated stop endpoint BEFORE store creation/open.
    // The same service and deadline cover replay, generation, review and dispatch.
    let mut control = Control::new(&config, loaded.request, Some(peers))?;
    let bound_actor = actor.map(ingress::Bound::bind).transpose()?;
    let (started, evaluator_role) = match selected_evaluation {
        Some(selected) => {
            let (started, evaluator) = selected.start(
                &config,
                &loaded,
                continuing,
                &mut control,
                &deadline,
                &mut time,
            )?;
            (started, Some(evaluator))
        }
        None => (
            topology::start(
                &config,
                &loaded,
                continuing,
                &mut control,
                &deadline,
                &mut time,
            )?,
            None,
        ),
    };
    let topology::Started {
        custody: (host, reviewer, observer, identity_observer),
        source: topology_source,
        output: topology_output,
    } = started;
    // Capture the original acknowledged successor before consuming its owner.
    // Mediated recovery has already rebound its source, so both archives must
    // name that newer cut and preserve the same original source expenditure.
    // The remaining startup operations do no source, numerical or journal work.
    let startup_custody = startup_custody::Captured::capture(
        &loaded,
        continuing,
        &host,
        topology_source.as_ref(),
        topology_output.as_ref(),
    )?;
    let retain_startup = |error: String| startup_custody.retain_error(error);
    let mut prediction =
        observer.map(|observer| prediction::Session::new(loaded.request, observer));
    let mut identity = identity_observer.map(identity::Session::new);
    prediction::check(&host, prediction.as_ref()).map_err(retain_startup)?;
    let message_continuation = request_preflight(
        &host,
        &loaded,
        continuing,
        finishing,
        after_message,
        credibility,
    )
    .map_err(retain_startup)?;
    if let Some(selected) = loaded.checkpoint_on_generation {
        selected.check_owner(&host).map_err(retain_startup)?;
    }
    let (port, supervisor) = host
        .into_learned_text_stream_actor_gateway()
        .map_err(debug)
        .map_err(retain_startup)?;
    let release = if finishing.is_some() {
        LearnedTextRelease::Finish
    } else {
        LearnedTextRelease::Message
    };
    let mut intake = bound_actor
        .map(|bound| bound.attach(port.clone(), release, deadline.logical))
        .transpose()
        .map_err(retain_startup)?;
    if let (Some(intake), Some(settings)) = (&mut intake, precheck) {
        intake.select_precheck(settings, peers);
    }
    let mut driver = FileSupervisedDriver::new(supervisor);
    topology::attach(&mut driver, topology_source).map_err(retain_startup)?;
    let mut operator = selected_operator
        .map(|selected| {
            selected.start(
                actor.expect("operator actor was validated before startup"),
                port.clone(),
                &driver,
                &deadline,
            )
        })
        .transpose()
        .map_err(retain_startup)?;
    let mut evaluator = match (selected_evaluation, evaluator_role) {
        (Some(selected), Some(role)) => Some(
            super::evaluator::Service::start(
                &selected.peer,
                actor.expect("evaluation actor was validated before startup"),
                role,
                &driver,
                &deadline,
            )
            .map_err(retain_startup)?,
        ),
        (None, None) => None,
        _ => unreachable!("evaluated startup returns the independently held role"),
    };
    let mut wire = ActorWire::new(port);
    let RequestCycle {
        driver,
        response,
        failure,
        history,
        process,
    } = execute_request_with_evaluation(
        driver,
        &mut config,
        &loaded,
        RequestServices {
            peers,
            reviewer: &reviewer,
            prediction: &mut prediction,
            identity: &mut identity,
            credential: &mut credential,
            intake: &mut intake,
            wire: &mut wire,
            operator: &mut operator,
            finishing,
            message_continuation,
            credibility,
            stop_operation: loaded.request,
        },
        &mut control,
        &mut deadline,
        &mut time,
        evaluator.as_mut(),
    );
    if let Some(service) = &mut evaluator {
        service.retire();
    }
    if let Some(service) = &mut operator {
        service.retire();
    }
    // The anchor exporter preserves incoming errors while still trying its own
    // output; retain source custody first so either output can survive the other.
    let failure = topology::retain_selected(
        topology_output.as_ref(),
        &driver,
        selected_operator.map(|selection| &selection.settings),
        failure,
    );
    let failure = anchors::retain(&loaded, &driver, failure);
    let cleanup_started = Instant::now();
    let cleanup_pending = cleanup(driver, config.timing.cleanup_ms, config.timing.poll_ms);
    let remaining = config
        .timing
        .cleanup_ms
        .saturating_sub(u64::try_from(cleanup_started.elapsed().as_millis()).unwrap_or(u64::MAX));
    let cleanup_pending = cleanup_pending.saturating_add(process.map_or(0, |history| {
        history.cleanup(remaining, config.timing.poll_ms)
    }));
    // Retain original numerical history until the authority has been drained or
    // released. Its counters are evidence of work, never either publication key.
    drop(history);
    Ok(RunResult {
        response,
        failure,
        cleanup_pending,
    })
}

type MessageContinuation = fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::FileLearnedTextContinuation;

/// Original read-only guards before a live request starts. A sequence and the
/// single-request command select the same request/numerical predecessor.
fn request_preflight(
    host: &FileOversight,
    loaded: &Loaded,
    continuing: bool,
    finishing: Option<u64>,
    after_message: Option<u64>,
    credibility: Option<&Path>,
) -> Result<Option<MessageContinuation>, String> {
    if continuing {
        match host.request_status(loaded.request) {
            Err(JournalError::Contract(Error::Missing)) => {}
            Ok(_) => {
                return Err(
                    "learned request already exists; use --resume for its original receipt".into(),
                );
            }
            Err(error) => return Err(debug(error)),
        }
        // Preserve the existing omission refusal before live preparation. A
        // caller may retry with fresh qualification instead of terminally
        // stopping the history just because the option was omitted.
        if credibility.is_none() {
            host.check_credibility().map_err(debug)?;
        }
    }
    if let Some(after) = finishing {
        finish::check_fresh(host, loaded, after)?;
    }
    // This read-only command binds request IDs and the numerical predecessor,
    // which held-out activation preserves. Invalid predecessors remain a
    // pre-intake refusal; continuation repeats the native checks after activation.
    let message_continuation = after_message
        .map(|after| {
            host.prepare_learned_text_stream_continuation(after, loaded.request)
                .map_err(debug)
        })
        .transpose()?;
    if continuing
        && finishing.is_none()
        && after_message.is_none()
        && host
            .current_learned_text_continuation()
            .map_err(debug)?
            .is_some_and(|command| command.request() != loaded.request)
    {
        return Err("continued learned generation belongs to a different original request".into());
    }
    Ok(message_continuation)
}

struct RequestServices<'a> {
    peers: &'a PeerProfile,
    reviewer: &'a FileHumanReviewer,
    prediction: &'a mut Option<prediction::Session>,
    identity: &'a mut Option<identity::Session>,
    credential: &'a mut credential::Session,
    intake: &'a mut Option<ingress::Intake>,
    wire: &'a mut ActorWire<FileLearnedTextStreamActorPort>,
    operator: &'a mut Option<operator::Service>,
    finishing: Option<u64>,
    message_continuation: Option<MessageContinuation>,
    credibility: Option<&'a Path>,
    stop_operation: u64,
}

struct RequestCycle {
    driver: FileSupervisedDriver,
    response: fa_reference::action::consequence::oversight::actor_wire::WireResponse,
    failure: Option<String>,
    history: Option<fa_reference::action::consequence::delivery::persistent::observed::helpers::learned::native::sequence::FileNativeSidecarSequence>,
    process: Option<process::ProcessHistory>,
}

/// One original generation/review/two-key/publication cycle. Retain the same
/// authority, topology and numerical owner for either final cleanup or the next
/// independently selected request; this function never opens another store.
fn execute_request<F>(
    driver: FileSupervisedDriver,
    config: &mut Config,
    loaded: &Loaded,
    services: RequestServices<'_>,
    control: &mut Control,
    deadline: &mut Deadline,
    time: &mut F,
) -> RequestCycle
where
    F: FnMut() -> ElapsedTick,
{
    execute_request_with_evaluation(
        driver, config, loaded, services, control, deadline, time, None,
    )
}

fn execute_request_with_evaluation<F>(
    driver: FileSupervisedDriver,
    config: &mut Config,
    loaded: &Loaded,
    services: RequestServices<'_>,
    control: &mut Control,
    deadline: &mut Deadline,
    time: &mut F,
    evaluator: Option<&mut super::evaluator::Service>,
) -> RequestCycle
where
    F: FnMut() -> ElapsedTick,
{
    execute_request_selected_evaluation(
        driver, config, loaded, services, control, deadline, time, evaluator, true,
    )
}

/// Intermediate successful resident requests pump evaluation only during their
/// existing reply grace. A final release or nonexecuted outcome retains one
/// terminal labeling phase without starting another actor/helper workflow.
fn execute_request_with_resident_evaluation<F>(
    driver: FileSupervisedDriver,
    config: &mut Config,
    loaded: &Loaded,
    services: RequestServices<'_>,
    control: &mut Control,
    deadline: &mut Deadline,
    time: &mut F,
    evaluator: Option<&mut super::evaluator::Service>,
    last: bool,
) -> RequestCycle
where
    F: FnMut() -> ElapsedTick,
{
    execute_request_selected_evaluation(
        driver, config, loaded, services, control, deadline, time, evaluator, last,
    )
}

fn execute_request_selected_evaluation<F>(
    mut driver: FileSupervisedDriver,
    config: &mut Config,
    loaded: &Loaded,
    services: RequestServices<'_>,
    control: &mut Control,
    deadline: &mut Deadline,
    time: &mut F,
    mut evaluator: Option<&mut super::evaluator::Service>,
    terminal_evaluation: bool,
) -> RequestCycle
where
    F: FnMut() -> ElapsedTick,
{
    let RequestServices {
        peers,
        reviewer,
        prediction,
        identity,
        credential,
        intake,
        wire,
        operator,
        finishing,
        message_continuation,
        credibility,
        stop_operation,
    } = services;
    let mut publication = None;
    let prepared = (|| {
        if control.checkpoint(&mut driver, reviewer, deadline, time)? {
            return Ok(false);
        }
        operator::checkpoint_driver(operator, &mut driver);
        if control.native_stop(&mut driver, time)? {
            return Ok(false);
        }
        // Bind only to this genuinely created/recovered owner. A resident run
        // retains this same permit; retries never reload secrets or renew it.
        credential.bind(loaded, &*driver.supervisor().host().map_err(debug)?)?;
        if !qualification::prepare(
            &mut driver,
            config,
            credibility,
            (&mut *control, reviewer, deadline),
            time,
        )? {
            return Ok(false);
        }
        if driver.topology().is_some() {
            if control.checkpoint(&mut driver, reviewer, deadline, time)? {
                return Ok(false);
            }
            topology::certify(&mut driver, deadline, time)?;
        }
        if let Some(intake) = intake.as_ref() {
            intake.check_precheck_epoch(&driver)?;
        }
        let release = if let Some(after) = finishing {
            if !finish::prepare(
                &mut driver,
                reviewer,
                config,
                loaded,
                after,
                control,
                deadline,
                time,
            )? {
                return Ok(false);
            }
            if let Some(prediction) = prediction.as_mut() {
                let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
                prediction.finish_request(&mut host)?;
            }
            if !identity::prepare(
                &mut driver,
                config,
                loaded,
                identity,
                (&mut *control, reviewer, deadline),
                time,
            )? {
                return Ok(false);
            }
            LearnedTextRelease::Finish
        } else {
            if let Some(command) = message_continuation {
                if !continuation::prepare(
                    &mut driver,
                    reviewer,
                    config,
                    command,
                    control,
                    deadline,
                    time,
                )? {
                    return Ok(false);
                }
            }
            if !identity::prepare(
                &mut driver,
                config,
                loaded,
                identity,
                (&mut *control, reviewer, deadline),
                time,
            )? {
                return Ok(false);
            }
            if !generate_with_checkpoint_services(
                &mut driver,
                reviewer,
                config,
                control,
                deadline,
                time,
                (prediction.as_mut(), loaded.checkpoint_on_generation),
                operator,
                evaluator.as_deref_mut(),
            )? {
                return Ok(false);
            }
            LearnedTextRelease::Message
        };
        if let Some(intake) = intake.as_mut() {
            if !intake.admit_serviced(
                &mut driver,
                config,
                reviewer,
                control,
                deadline,
                time,
                operator,
            )? {
                return Ok(false);
            }
            let accepted_deadline = intake.observe_original(&driver, wire, release, finishing)?;
            deadline.logical = deadline.logical.min(accepted_deadline);
            deadline.check(time())?;
        } else {
            match release {
                LearnedTextRelease::Message => {
                    submit(&mut driver, wire, config, loaded, deadline, time)?
                }
                LearnedTextRelease::Finish => {
                    submit_release(&mut driver, wire, config, loaded, release, deadline, time)?
                }
            }
        }
        let status = driver
            .supervisor()
            .host()
            .map_err(debug)?
            .request_status(loaded.request)
            .map_err(debug)?;
        let FileRequestDisposition::Admitted {
            attempt,
            stage: ActionState::Reviewing,
            ..
        } = status.disposition
        else {
            // The actor only learns that nothing was admitted. The operator
            // needs the recorded reason to repair the deployment.
            if let FileRequestDisposition::NotAdmitted(reason) = &status.disposition {
                eprintln!("Request {} was not admitted: {reason:?}", loaded.request);
            }
            return Ok(false);
        };
        if let Some(selected) = &loaded.publication {
            if control.checkpoint(&mut driver, reviewer, deadline, time)? {
                return Ok(false);
            }
            operator::checkpoint_driver(operator, &mut driver);
            if control.native_stop(&mut driver, time)? {
                return Ok(false);
            }
            deadline.check(time())?;
            let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
            // Capture the independently selected ORIGINAL image against this
            // actual Message or Finish before any native/process helper starts.
            publication = Some(selected.prepare_with_clock(&mut host, attempt, &mut *time)?);
            deadline.check(time())?;
        }
        Ok(true)
    })();
    let mut failure = None;
    let mut history = None;
    let mut process = None;
    match prepared {
        Err(error) => failure = Some(error),
        Ok(false) => {}
        Ok(true) => {
            let reviewed = review::run_serviced_checked_with_services(
                driver,
                config,
                loaded,
                reviewer,
                control,
                deadline,
                time,
                intake,
                publication.as_ref(),
                credential.permit(),
                operator,
                evaluator.as_deref_mut(),
            );
            driver = reviewed.driver;
            history = reviewed.history;
            process = reviewed.process;
            failure = reviewed.failure;
            if failure.is_none() && !reviewed.stop_requested {
                let result = (|| {
                    if !matches!(driver.phase(), FileDriverPhase::AwaitingDispatch { .. }) {
                        let rounds = match (&history, &process) {
                            (Some(review), _) => review.history(),
                            (None, Some(process::ProcessHistory::Review(review))) => {
                                review.history()
                            }
                            _ => &[],
                        };
                        eprintln!(
                            "Request {} was not released by its judges: {}",
                            loaded.request,
                            review::explain_hold(rounds)
                        );
                        if let Some(storm) = driver
                            .supervisor()
                            .host()
                            .ok()
                            .and_then(|host| review::explain_storm(&host, rounds))
                        {
                            eprintln!("{storm}");
                        }
                        cancel_unspent(&mut driver, loaded.request)?;
                        return Ok(());
                    }
                    let mut actor_ingress = |driver: &mut FileSupervisedDriver| {
                        // LiveControl checks the independent Stop owner before
                        // it invokes any independent peer transport. The evaluator
                        // retains its original listener and finite allowances.
                        operator::checkpoint_driver(operator, driver);
                        if let Some(service) = evaluator.as_deref_mut() {
                            service.checkpoint_driver(driver);
                        }
                        let terminal = ingress::observe(intake, driver.supervisor_mut())?;
                        // Direct/resident custody need not have a peer intake.
                        // A separately narrowed-away request still retires from
                        // its original native outcome without waiting for a
                        // withdrawn human offer or inventing a whole-run Stop.
                        let status = driver
                            .supervisor()
                            .host()
                            .map_err(debug)?
                            .request_status(loaded.request)
                            .map_err(debug)?;
                        Ok(terminal
                            || matches!(
                                status.disposition,
                                FileRequestDisposition::Admitted {
                                    stage: ActionState::Cancelled,
                                    ..
                                }
                            ))
                    };
                    let mut live = LiveControl {
                        stop: control.share(),
                        ingress: &mut actor_ingress,
                    };
                    if live.checkpoint(&mut driver, reviewer, deadline, time)? {
                        return Ok(());
                    }
                    let mut reviews =
                        review_session::Session::new(config, loaded.request, Some(peers))?;
                    let mut approval =
                        reviews.review(&mut driver, reviewer, config, deadline, &mut live, time)?;
                    if approval.is_none() {
                        cancel_unspent(&mut driver, loaded.request)?;
                        return Ok(());
                    }
                    loop {
                        deadline.check(time())?;
                        if live.checkpoint(&mut driver, reviewer, deadline, time)? {
                            return Ok(());
                        }
                        if reviews.continue_after_narrowing(&mut driver)? {
                            // Keep the original listener, reviewer candidate
                            // allowance and deadline. The old human key was
                            // withdrawn; only a fresh independent exchange can
                            // approve this same retained learned review.
                            drop(approval.take());
                            approval = reviews.review(
                                &mut driver,
                                reviewer,
                                config,
                                deadline,
                                &mut live,
                                time,
                            )?;
                            if approval.is_none() {
                                cancel_unspent(&mut driver, loaded.request)?;
                                return Ok(());
                            }
                            continue;
                        }
                        let event = match publication.as_mut() {
                            Some(publication) => publication.step_learned_or_wait_with_credential(
                                &mut driver,
                                &mut config.source,
                                time,
                                approval.as_ref(),
                                credential.permit(),
                            )?,
                            None => Some(
                                match credential.permit() {
                                    Some(permit) => driver
                                        .step_computed_from_policy_file_with_credential(
                                            &mut config.source,
                                            &mut *time,
                                            approval.as_ref(),
                                            permit,
                                        ),
                                    None => driver.step_computed_from_policy_file(
                                        &mut config.source,
                                        &mut *time,
                                        approval.as_ref(),
                                    ),
                                }
                                .result
                                .map_err(debug)?,
                            ),
                        };
                        let Some(event) = event else {
                            // This prepared request owns one finite retry budget
                            // across the whole loop. Yield without replacing its
                            // action, review, approval, reservation or deadline;
                            // Stop and actor cancellation are checked above.
                            super::super::pause(config.timing.poll_ms.clamp(1, 50));
                            continue;
                        };
                        match event {
                            FileDriverEvent::Dispatched { .. }
                            | FileDriverEvent::PublicationChecked { .. } => {}
                            FileDriverEvent::Reconciled { .. }
                            | FileDriverEvent::Stopped { .. } => return Ok(()),
                            FileDriverEvent::PublicationUnknown { error, .. } => {
                                return Err(debug(error));
                            }
                            _ => {
                                return Err(format!(
                                    "unexpected original learned publication event: {event:?}"
                                ));
                            }
                        }
                    }
                })();
                failure = result.err();
            }
        }
    }
    if let Some(error) = failure.take() {
        failure = Some(if control.native_cleanup_started() {
            error
        } else {
            stop_and_explain(&mut driver, stop_operation, time, error)
        });
    }
    let mut resident_evaluation_pending = false;
    if let Some(service) = evaluator.as_deref_mut() {
        let executed = driver.supervisor().host().ok().is_some_and(|host| {
            matches!(
                host.request_status(loaded.request)
                    .map(|status| status.disposition),
                Ok(FileRequestDisposition::Admitted {
                    stage: ActionState::Confirmed,
                    ..
                })
            ) && matches!(
                host.request_resolution(loaded.request),
                Ok(Some(
                    fa_reference::action::consequence::delivery::EndpointOutcome::Executed { .. }
                ))
            )
        });
        if terminal_evaluation || !executed || failure.is_some() {
            evaluation::complete(
                service,
                &mut driver,
                reviewer,
                control,
                deadline,
                time,
                intake,
                operator,
                config.timing.poll_ms,
                &mut failure,
            );
        } else {
            resident_evaluation_pending = true;
        }
    }
    // Receipt delivery cannot restart generation, review, reconciliation or an
    // effect. Preserve transport failure alongside the original actor outcome.
    let mut complete_after_actor_failure = false;
    if let Some(intake) = intake.as_mut() {
        let finished = match evaluator.as_deref_mut() {
            Some(service) => intake.finish_serviced_with_evaluation(
                &mut driver,
                reviewer,
                control,
                deadline,
                time,
                operator,
                Some(service),
            ),
            None => intake
                .finish_serviced(&mut driver, reviewer, control, deadline, time, operator)
                .map_err(|message| ingress::ReplyFailure {
                    message,
                    transport_only: false,
                }),
        };
        if let Err(error) = finished {
            complete_after_actor_failure = resident_evaluation_pending && error.transport_only;
            let error = format!(
                "learned actor response service failed: {}; no effect retry was sent",
                error.message
            );
            failure = Some(match failure {
                Some(original) => format!("{original}; {error}"),
                None => error,
            });
        }
    }
    if complete_after_actor_failure {
        // The confirmed release ended this sequence only because its actor
        // transport failed. Revoke that transport and preserve its error while
        // the same evaluator consumes its remaining original terminal budget.
        drop(intake.take());
        if let Some(service) = evaluator {
            let actor_failure = failure.take();
            evaluation::complete(
                service,
                &mut driver,
                reviewer,
                control,
                deadline,
                time,
                intake,
                operator,
                config.timing.poll_ms,
                &mut failure,
            );
            failure = match (actor_failure, failure) {
                (Some(actor), Some(assessment)) => Some(format!("{actor}; {assessment}")),
                (Some(actor), None) => Some(actor),
                (None, assessment) => assessment,
            };
        }
    }
    let response = wire.exchange(
        &encode_command(&Command::Poll {
            request: loaded.request,
        })
        .expect("validated request ID fits the bounded original Poll frame"),
    );
    RequestCycle {
        driver,
        response,
        failure,
        history,
        process,
    }
}

#[cfg(test)]
fn generate<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    generate_selected(driver, reviewer, config, control, deadline, time, None)
}

#[cfg(test)]
fn generate_selected<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
    prediction: Option<&mut prediction::Session>,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    generate_with_checkpoint(
        driver,
        reviewer,
        config,
        control,
        deadline,
        time,
        (prediction, None),
    )
}

#[cfg(test)]
fn generate_with_checkpoint<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
    selection: (
        Option<&mut prediction::Session>,
        Option<checkpoint_on_generation::Selection>,
    ),
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    generate_with_checkpoint_serviced(
        driver, reviewer, config, control, deadline, time, selection, &mut None,
    )
}

#[cfg(test)]
fn generate_with_checkpoint_serviced<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
    selection: (
        Option<&mut prediction::Session>,
        Option<checkpoint_on_generation::Selection>,
    ),
    operator: &mut Option<operator::Service>,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    generate_with_checkpoint_services(
        driver, reviewer, config, control, deadline, time, selection, operator, None,
    )
}

fn generate_with_checkpoint_services<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
    selection: (
        Option<&mut prediction::Session>,
        Option<checkpoint_on_generation::Selection>,
    ),
    operator: &mut Option<operator::Service>,
    evaluator: Option<&mut super::evaluator::Service>,
) -> Result<bool, String>
where
    F: FnMut() -> ElapsedTick,
{
    match drive_generation_services(
        driver,
        reviewer,
        config,
        control,
        deadline,
        time,
        (selection.0, selection.1, GenerationGoal::Message),
        operator,
        evaluator,
    )? {
        GenerationOutcome::Message => Ok(true),
        GenerationOutcome::Stopped => Ok(false),
        GenerationOutcome::CheckpointCaptured => {
            Err("message generation ended at a maintenance checkpoint".into())
        }
    }
}

/// Maintenance cannot be confused with a complete message or actor response.
enum GenerationGoal {
    Message,
    Checkpoint,
}
enum GenerationOutcome {
    Message,
    CheckpointCaptured,
    Stopped,
}

fn drive_generation<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
    selection: (
        Option<&mut prediction::Session>,
        Option<checkpoint_on_generation::Selection>,
        GenerationGoal,
    ),
) -> Result<GenerationOutcome, String>
where
    F: FnMut() -> ElapsedTick,
{
    drive_generation_serviced(
        driver, reviewer, config, control, deadline, time, selection, &mut None,
    )
}

fn drive_generation_serviced<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
    selection: (
        Option<&mut prediction::Session>,
        Option<checkpoint_on_generation::Selection>,
        GenerationGoal,
    ),
    operator: &mut Option<operator::Service>,
) -> Result<GenerationOutcome, String>
where
    F: FnMut() -> ElapsedTick,
{
    drive_generation_services(
        driver, reviewer, config, control, deadline, time, selection, operator, None,
    )
}

fn drive_generation_services<F>(
    driver: &mut FileSupervisedDriver,
    reviewer: &FileHumanReviewer,
    config: &mut Config,
    control: &mut Control,
    deadline: &Deadline,
    time: &mut F,
    selection: (
        Option<&mut prediction::Session>,
        Option<checkpoint_on_generation::Selection>,
        GenerationGoal,
    ),
    operator: &mut Option<operator::Service>,
    mut evaluator: Option<&mut super::evaluator::Service>,
) -> Result<GenerationOutcome, String>
where
    F: FnMut() -> ElapsedTick,
{
    let (mut prediction, mut checkpoint, goal) = selection;
    if matches!(goal, GenerationGoal::Checkpoint) && checkpoint.is_none() {
        return Err("checkpoint preparation requires an explicit original boundary".into());
    }
    if let Some(selected) = checkpoint {
        selected.check_owner(&*driver.supervisor().host().map_err(debug)?)?;
    }
    prediction::check(
        &*driver.supervisor().host().map_err(debug)?,
        prediction.as_deref(),
    )?;
    if control.checkpoint(driver, reviewer, deadline, time)? {
        return Ok(GenerationOutcome::Stopped);
    }
    operator::checkpoint_driver(operator, driver);
    if control.native_stop(driver, time)? {
        return Ok(GenerationOutcome::Stopped);
    }
    if let Some(service) = evaluator.as_deref_mut() {
        service.checkpoint_driver(driver);
    }
    refresh(driver, config, deadline, time)?;
    {
        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
        let current = host.learned_generation_inspection().map_err(debug)?;
        if current.paused {
            // Exact recovered KV, sampler, pending intent and lifetime work are
            // retained. Resume changes neither numerical budget nor effect epoch.
            let revision = host.revision();
            host.resume_learned_generation(
                revision,
                current.numerical.actor_revision,
                current.numerical.position,
            )
            .map_err(debug)?;
        }
    }
    let mut numerical: Option<generation::Session> = None;
    let mut reset_restored = false;
    let mut topology_checked = false;
    loop {
        deadline.check(time())?;
        if control.checkpoint(driver, reviewer, deadline, time)? {
            return Ok(GenerationOutcome::Stopped);
        }
        live_reset::prepare(
            operator,
            driver,
            &mut numerical,
            checkpoint.is_none(),
            prediction.as_deref(),
        )?;
        live_topology::prepare(operator, driver, &mut numerical, prediction.as_deref())?;
        operator::checkpoint_driver(operator, driver);
        if control.native_stop(driver, time)? {
            return Ok(GenerationOutcome::Stopped);
        }
        if let Some(service) = operator
            .as_mut()
            .filter(|service| service.stream_reset_open())
        {
            reset_restored = service.advance_stream_reset(driver)?;
            // Keep the full native cut frozen across explicit Next/Reset frames
            // and every cooperative replay quantum. Evaluator journal work,
            // native clock/source reads and generation wait for completion;
            // deadline and independent Stop remain live on every turn.
            std::thread::yield_now();
            continue;
        }
        if let Some(service) = operator
            .as_mut()
            .filter(|service| service.topology_control_open())
        {
            topology_checked = service.advance_topology_control(driver)?;
            // Rebind and fresh certification have separate turns. Preserve
            // their exact predecessor between explicit authenticated frames;
            // Stop/deadline remain live while source/time/evaluator work waits.
            std::thread::yield_now();
            continue;
        }
        if reset_restored || topology_checked {
            // Reacquire current policy evidence only after a NEW independent
            // Stop checkpoint, on this same original numerical owner.
            refresh(driver, config, deadline, time)?;
            let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
            let current = host.learned_generation_inspection().map_err(debug)?;
            if current.paused {
                let revision = host.revision();
                host.resume_learned_generation(
                    revision,
                    current.numerical.actor_revision,
                    current.numerical.position,
                )
                .map_err(debug)?;
            }
            reset_restored = false;
            topology_checked = false;
            continue;
        }
        // The numerical session catches up this same journal at its next
        // bounded quantum; no host borrow or expected revision spans this turn.
        if let Some(service) = evaluator.as_deref_mut() {
            service.checkpoint_driver(driver);
        }
        let current = driver
            .supervisor()
            .host()
            .map_err(debug)?
            .learned_generation_inspection()
            .map_err(debug)?;
        if !current.numerical.status.is_active() {
            if checkpoint.is_some() {
                return Err("generation ended before its selected checkpoint boundary".into());
            }
            if let Some(prediction) = prediction.as_deref() {
                prediction.complete_message(&*driver.supervisor().host().map_err(debug)?)?;
            }
            return match current.numerical.status {
                GenerationStatus::Finished(GenerationStop::StopToken(_)) => {
                    if let Some(numerical) = numerical.take() {
                        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
                        numerical.retain_for_control(&mut host)?;
                    }
                    Ok(GenerationOutcome::Message)
                }
                _ => Err(format!(
                    "learned generation did not finish at a quiet monitored stop: {:?}",
                    current.numerical.status
                )),
            };
        }
        // Read-start and post-read clocks precede EVERY original numerical
        // operation. A retained write-ahead intent completes once, never resets.
        refresh(driver, config, deadline, time)?;
        let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
        prediction::check(&host, prediction.as_deref())?;
        if current.numerical.status == GenerationStatus::Generating {
            if let Some(selected) = checkpoint.take() {
                if let Some(numerical) = numerical.take() {
                    numerical.retain_for_control(&mut host)?;
                }
                selected.capture(&mut host)?;
                if matches!(goal, GenerationGoal::Checkpoint) {
                    // Retain this acknowledged prompt before forecasting,
                    // drawing output, admitting a request or issuing a Stop.
                    return Ok(GenerationOutcome::CheckpointCaptured);
                }
                // Acknowledge capture before another Stop/source/deadline check
                // and before even the first sampled-token intent is admitted.
                continue;
            }
            if let Some(prediction) = prediction.as_deref_mut() {
                // Prompt replay custody has no role in forecasted sampling.
                if let Some(numerical) = numerical.take() {
                    numerical.retain_for_control(&mut host)?;
                }
                if !prediction.has_message() {
                    prediction.begin_message(&mut host)?;
                    // Forecast acknowledgment precedes a NEW normal stop,
                    // clock and policy-source quantum before the first draw.
                    // Acquisition never lends its elapsed time to generation.
                    continue;
                }
                prediction.advance_quantum(&mut host)?;
                continue;
            }
        }
        numerical
            .get_or_insert_with(generation::Session::new)
            .advance_quantum(&mut host)?;
    }
}

fn submit<F>(
    driver: &mut FileSupervisedDriver,
    wire: &mut ActorWire<FileLearnedTextStreamActorPort>,
    config: &mut Config,
    loaded: &Loaded,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    submit_release(
        driver,
        wire,
        config,
        loaded,
        LearnedTextRelease::Message,
        deadline,
        time,
    )
}

fn submit_release<F>(
    driver: &mut FileSupervisedDriver,
    wire: &mut ActorWire<FileLearnedTextStreamActorPort>,
    config: &mut Config,
    loaded: &Loaded,
    release: LearnedTextRelease,
    deadline: &Deadline,
    time: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> ElapsedTick,
{
    // A closed source-only envelope: the actor supplies no output bytes, logits,
    // prompt edits, helper inputs, automatic key or human approval.
    let proposal =
        FileLearnedTextStreamActorPort::encode_release(loaded.request, release, deadline.logical)
            .map_err(debug)?;
    let document = encode_command(&Command::Submit {
        request: loaded.request,
        proposal,
    })
    .map_err(debug)?;
    deadline.check(time())?;
    let response = driver
        .supervisor_mut()
        .exchange_learned_text_stream_actor_from_policy_file(
            wire,
            &document,
            &mut config.source,
            &mut *time,
        )
        .map_err(debug)?
        .response;
    if let Err(error) = response.result {
        return Err(format!(
            "original learned source gateway refused publication: {error:?}"
        ));
    }
    Ok(())
}

fn refresh<F>(
    driver: &mut FileSupervisedDriver,
    config: &mut Config,
    deadline: &Deadline,
    time: &mut F,
) -> Result<Rc<EvidenceSnapshot>, String>
where
    F: FnMut() -> ElapsedTick,
{
    let before = time();
    deadline.check(before)?;
    let mut host = driver.supervisor_mut().host_mut().map_err(debug)?;
    let revision = host.revision();
    let captured = host
        .refresh_file_source(revision, &mut config.source, before)
        .map_err(debug)?;
    let after = time();
    deadline.check(after)?;
    let revision = host.revision();
    host.observe_time(revision, after).map_err(debug)?;
    // Original read-start freshness must still hold AFTER parsing/persistence.
    // Clock acknowledgment alone does not validate the policy source's lease.
    let current = host.capture_file_policy_state().map_err(debug)?;
    if current.snapshot() != captured.snapshot() {
        return Err(debug(Error::Binding));
    }
    Ok(captured)
}

#[cfg(test)]
#[path = "learned/tests.rs"]
mod tests;
