//! Runnable Unix reference publication and independent human-review commands.
//! All policy, input, helper, approval, publication and reconciliation decisions
//! come from the existing fa-reference owners, not this command's orchestration.
#![forbid(unsafe_code)]
#[cfg(all(test, unix))]
#[path = "../tests/support/actor_surfaces.rs"]
mod actor_surfaces;
#[cfg(unix)]
#[path = "supervise_publication/agent.rs"]
mod agent;
#[cfg(unix)]
#[path = "supervise_publication/ask.rs"]
mod ask;
#[cfg(unix)]
#[path = "supervise_publication/carry.rs"]
mod carry;
#[cfg(unix)]
#[path = "supervise_publication/config.rs"]
mod config;
#[cfg(unix)]
#[path = "risk_theater/consequence_oracle.rs"]
mod consequence_oracle;
#[cfg(unix)]
#[path = "supervise_publication/console.rs"]
mod console;
#[cfg(unix)]
#[path = "supervise_publication/demo.rs"]
mod demo;
#[cfg(unix)]
#[path = "supervise_publication/diagnosis.rs"]
mod diagnosis;
#[cfg(unix)]
#[path = "supervise_publication/doctor.rs"]
mod doctor;
#[cfg(unix)]
#[path = "supervise_publication/drill.rs"]
mod drill;
#[cfg(target_os = "linux")]
#[allow(dead_code)] // shared with the `shutdown_fleet` example, which has other entry points
#[path = "shutdown_fleet/operator.rs"]
mod fleet_shutdown;
#[cfg(unix)]
#[path = "supervise_publication/guarded_resume.rs"]
mod guarded_resume;
#[cfg(all(test, unix))]
#[path = "risk_theater/input.rs"]
mod input;
#[cfg(unix)]
#[path = "supervise_publication/observe.rs"]
mod observe;
#[cfg(unix)]
#[path = "supervise_publication/peers.rs"]
mod peers;
#[cfg(unix)]
#[path = "supervise_publication/policy_replay.rs"]
mod policy_replay;
#[cfg(unix)]
#[path = "supervise_publication/program.rs"]
mod program;
#[cfg(unix)]
#[path = "supervise_publication/proposal.rs"]
mod proposal;
#[cfg(unix)]
#[path = "supervise_publication/publication.rs"]
mod publication;
#[cfg(all(test, unix))]
#[path = "supervise_publication/publication_tests.rs"]
mod publication_tests;
#[cfg(unix)]
#[path = "supervise_publication/qualification.rs"]
mod qualification;
#[cfg(unix)]
#[path = "supervise_publication/recover_stop.rs"]
mod recover_stop;
#[cfg(unix)]
#[path = "supervise_publication/review_export.rs"]
mod review_export;
#[cfg(unix)]
#[path = "supervise_publication/situation.rs"]
mod situation;
#[cfg(all(test, unix))]
#[path = "supervise_publication/test_directory.rs"]
mod test_directory;
#[cfg(all(test, unix))]
#[path = "supervise_publication/test_sockets.rs"]
mod test_sockets;
#[cfg(all(test, unix))]
#[path = "supervise_publication/tests.rs"]
mod tests;
#[cfg(unix)]
#[path = "supervise_publication/workflow.rs"]
mod workflow;

#[cfg(unix)]
fn main() {
    if let Err(error) = command(std::env::args().skip(1).collect()) {
        eprintln!("supervise_publication: {error}");
        std::process::exit(1);
    }
}
#[cfg(not(unix))]
fn main() {
    eprintln!("supervise_publication requires the Unix reference profile");
    std::process::exit(1);
}

#[cfg(unix)]
fn command(args: Vec<String>) -> Result<(), String> {
    command_with_output(args, &mut std::io::stdout())
}

#[cfg(unix)]
fn command_with_output(
    mut args: Vec<String>,
    output: &mut impl std::io::Write,
) -> Result<(), String> {
    use config::{Config, debug, read_regular};
    use fa_reference::action::MAX_PAYLOAD_BYTES;
    use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
    use fa_reference::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
    use fa_reference::action::consequence::oversight::actor_wire::MAX_FRAME_BYTES;
    use peers::PeerProfile;
    use std::path::Path;
    let usage = "usage: supervise_publication demo NEW_DIRECTORY [TEXT]\n       supervise_publication drill CONFIG REVIEWER_JSON NEW_DIRECTORY REQUEST TEXT_FILE\n       supervise_publication create CONFIG SUBMIT_JSON [--retain-history-anchor OUTPUT] [--reviewer-profile REVIEWER_JSON]\n       supervise_publication submit CONFIG SUBMIT_JSON [--guarded RECOVERY_PROFILE] [--reviewer-profile REVIEWER_JSON] [--credibility-activation EVIDENCE_FILE]\n       supervise_publication resume CONFIG SUBMIT_JSON [--guarded RECOVERY_PROFILE]\n       supervise_publication create-checked CONFIG SUBMIT_JSON WITNESS_PROFILE [--retain-history-anchor OUTPUT] [--reviewer-profile REVIEWER_JSON]\n       supervise_publication submit-checked CONFIG SUBMIT_JSON WITNESS_PROFILE [--reviewer-profile REVIEWER_JSON] [--credibility-activation EVIDENCE_FILE]\n       supervise_publication resume-checked CONFIG SUBMIT_JSON WITNESS_PROFILE\n       supervise_publication review CONFIG REQUEST_ID\n       supervise_publication review-peer REVIEWER_JSON REQUEST_ID\n       supervise_publication review-peer REVIEWER_JSON REQUEST_ID... --wait\n       supervise_publication stop-peer REVIEWER_JSON REQUEST_ID\n       supervise_publication stop-fleet FLEET_JSON\n       supervise_publication proposal CONFIG REQUEST_ID PAYLOAD_FILE TTL_MS\n       supervise_publication proposal-next CONFIG REQUEST_ID PAYLOAD_FILE TTL_MS [--credibility-activation EVIDENCE_FILE]\n       supervise_publication recover-stop CONFIG OPERATION [--guarded RECOVERY_PROFILE]\n       supervise_publication stop-admission CONFIG OPERATION [--retain-history-anchor NEW_FILE]\n       supervise_publication drain-stopped CONFIG OPERATION [--retain-history-anchor NEW_FILE]\n       supervise_publication inspect CONFIG\n       supervise_publication situation CONFIG [--history-anchor INPUT | --changes-since INPUT] [--page-size 1..64] [--learned-recipe RECIPE]\n       supervise_publication situation --fleet FLEET_PROFILE\n       supervise_publication reviewer-drift CONFIG POLICY [--history-anchor INPUT] [--learned-recipe RECIPE]\n       supervise_publication helpers CONFIG [--history-anchor INPUT] [--learned-recipe RECIPE]\n       supervise_publication actor-leakage CONFIG WORK_RESULT... [--every MILLISECONDS]... [--history-anchor INPUT] [--learned-recipe RECIPE]\n       supervise_publication export-review CONFIG ROUND HISTORY_ANCHOR NEW_DIRECTORY [--learned-recipe RECIPE]\n       supervise_publication export-learning CONFIG SELECTION PERMISSION HISTORY_ANCHOR NEW_FILE [--learned-recipe RECIPE]\n       supervise_publication policy-replay CONFIG CANDIDATE_JSON [--native-text RECIPE --history-anchor INPUT [--publication-profile PROFILE] [--topology-profile V2_PROFILE | --recovery-requirements CAMPAIGN_REQUIREMENTS] [--andon PROFILE --evaluation-recovery FLOORS]]\n       supervise_publication policy-governor-exchange GOVERNOR_PROFILE REQUEST_JSON\n       supervise_publication evaluator-case EVALUATOR_PROFILE ROUND | evaluator-case EVALUATOR_PROFILE --list LIMIT [--after ROUND --at-journal REV --at-evaluation REV | --max-pages 1..512] | evaluator-case EVALUATOR_PROFILE --pending [--evaluation-revision REVISION --after-round ROUND | --max-pages 1..32]\n       supervise_publication evaluator-assess EVALUATOR_PROFILE ASSESSMENT_JSON\n       supervise_publication compare-learned-prompt PLAN\n       supervise_publication reconcile-receipts CONFIG REQUEST_ID --native-text RECIPE --topology-profile V2_PROFILE --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--publication-profile PROFILE] [--andon PROFILE --evaluation-recovery FLOORS] [--recovery-requirements REQUIREMENTS] [--finish-after-message PREVIOUS_REQUEST] [--recover-receipt-checkpoint]\n       supervise_publication abandon-unknown CONFIG REQUEST_JSON --guarded RECOVERY_PROFILE\n       supervise_publication abandon-unknown CONFIG REQUEST_JSON --native-text RECIPE [--topology-profile V2_PROFILE | --recovery-requirements REQUIREMENTS] --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--publication-profile PROFILE] [--andon PROFILE --evaluation-recovery FLOORS]\n       supervise_publication actor-precheck ACTOR_PROFILE PRECHECK_PROFILE PRECHECK_JSON\n       supervise_publication actor-precheck --batch|--first-pass ACTOR_PROFILE PRECHECK_PROFILE PRECHECK_JSON [PRECHECK_JSON ...]\n       supervise_publication actor-precheck --capabilities|--policy ACTOR_PROFILE PRECHECK_PROFILE QUERY\n       supervise_publication shutdown-fleet reconcile FLEET_PROFILE [--coordinator-anchor INPUT] [--retain-coordinator-anchor OUTPUT]\n       supervise_publication shutdown-fleet prepare-plan FLEET_PROFILE NEW_ARCHIVE\n       supervise_publication shutdown-fleet create|recover|resume FLEET_PROFILE [--terminal-clocks | --admission-only | --drain-only] [--coordinator-anchor INPUT] [--retain-coordinator-anchor OUTPUT]\n       supervise_publication explain-proposal CONFIG REQUEST_ID RECOVERY_PROFILE [--payload REPLACEMENT_FILE]\n       supervise_publication serve-create CONFIG ACTOR_PROFILE REVIEWER_PROFILE [--tower-generation GENERATION] [--requests KEYS | --precheck-profile PRECHECK_PROFILE | --topology-profile TOPOLOGY_PROFILE] [--operator-profile OPERATOR_PROFILE] [--governor-profile GOVERNOR_PROFILE]\n       supervise_publication serve-open CONFIG ACTOR_PROFILE REVIEWER_PROFILE [--tower-generation GENERATION] [--requests KEYS | --precheck-profile PRECHECK_PROFILE] [--guarded RECOVERY_PROFILE] [--topology-profile MEDIATED_SUBMIT_V2_PROFILE] [--operator-profile OPERATOR_PROFILE] [--governor-profile GOVERNOR_PROFILE] [--credibility-activation EVIDENCE_FILE]\n       supervise_publication serve-create-checked CONFIG ACTOR_PROFILE REVIEWER_PROFILE WITNESS_PROFILE [--tower-generation GENERATION] [--requests KEYS | --precheck-profile PRECHECK_PROFILE | --topology-profile TOPOLOGY_PROFILE] [--operator-profile OPERATOR_PROFILE] [--governor-profile GOVERNOR_PROFILE]\n       supervise_publication serve-open-checked CONFIG ACTOR_PROFILE REVIEWER_PROFILE WITNESS_PROFILE [--tower-generation GENERATION] [--requests KEYS | --precheck-profile PRECHECK_PROFILE] [--guarded RECOVERY_PROFILE] [--topology-profile MEDIATED_SUBMIT_V2_PROFILE] [--operator-profile OPERATOR_PROFILE] [--governor-profile GOVERNOR_PROFILE] [--credibility-activation EVIDENCE_FILE]\n       supervise_publication serve-open CONFIG ACTOR_PROFILE --receipts-only [--requests KEYS]\n       supervise_publication serve-open-checked CONFIG ACTOR_PROFILE WITNESS_PROFILE --receipts-only [--requests KEYS]\n       ordinary scheduled Tower services additionally accept --andon ANDON_PROFILE [--evaluator-profile EVALUATOR_PROFILE], with --retain-history-anchor NEW_OUTPUT on create or --guarded RECOVERY_PROFILE on open\n       supervise_publication actor-submit ACTOR_PROFILE SUBMIT_JSON\n       supervise_publication work ACTOR_PROFILE WORK_PROFILE\n       supervise_publication perimeter CONFIG ACTOR_PROFILE REVIEWER_PROFILE [--groups none|GID[,GID...]] [--runner RUNNER_PROFILE] [--observer OBSERVER_PROFILE] [--operator OPERATOR_PROFILE] [--governor GOVERNOR_PROFILE] [--evaluator EVALUATOR_PROFILE] [--protect PATH]...\n       supervise_publication observe CONFIG OBSERVER_PROFILE\n       supervise_publication carry CONFIG RUNNER_PROFILE\n       supervise_publication ask JUDGE_PROFILE, as a helper program\n       supervise_publication fa VERB ADDRESS [--NAME VALUE]... [--as-actor ACTOR_PROFILE | --as-operator OPERATOR_PROFILE]\n       supervise_publication fa doctor\n       supervise_publication tower-exchange ACTOR_PROFILE TOWER_REQUEST_JSON [TOWER_REQUEST_JSON ...]\n       supervise_publication tower-operator-exchange OPERATOR_PROFILE TOWER_REQUEST_JSON [TOWER_REQUEST_JSON ...]\n       supervise_publication tower-policy-replay OPERATOR_PROFILE TOWER_REQUEST_JSON --max-pages 1..1024\n       supervise_publication tower-situation OPERATOR_PROFILE RUN_ADDRESS --max-pages 1..64 [--request-links] [--through-unresolved]\n       supervise_publication tower-tail OPERATOR_PROFILE RUN_ADDRESS (--after-revision N | --last-events N) --max-pages 1..1024 [--follow-captures 1..1024]\n       supervise_publication create-generated CONFIG GENERATION_RECIPE REVIEWER_PROFILE\n       supervise_publication create-learned-generated CONFIG LEARNED_RECIPE REVIEWER_PROFILE [--continue-generation]\n       supervise_publication serve-native-generated CONFIG SEQUENCE_PROFILE REVIEWER_PROFILE [--publication-profile PROFILE] [--continue-generation | --after-message PREVIOUS_REQUEST | --after-stream-reset CHECKPOINT with native operator and paired history] [--topology-profile PROFILE] [--operator-profile OPERATOR_PROFILE --tower-generation GENERATION] [--credibility-activation EVIDENCE_FILE with --after-message] [--history-anchor INPUT for recovery] [--retain-history-anchor NEW_OUTPUT]\n       supervise_publication serve-learned-generated CONFIG SEQUENCE_PROFILE REVIEWER_PROFILE [--continue-generation | --after-message PREVIOUS_REQUEST] [--topology-profile PATH] [--history-anchor INPUT] [--retain-history-anchor OUTPUT] [--credibility-activation EVIDENCE_FILE] [--campaign-profile PATH] [--operator-profile OPERATOR_PROFILE --tower-generation GENERATION] [--governor-profile GOVERNOR_PROFILE]\n       supervise_publication maintain-learned-andon CONFIG LEARNED_RECIPE ANDON_PROFILE register-window|promote REQUEST_JSON --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--topology-profile PROFILE]\n       supervise_publication create-learned-generated CONFIG LEARNED_RECIPE --resume\n       supervise_publication create-learned-generated CONFIG LEARNED_RECIPE (--recover-stop | --stop-admission | --drain-stopped) OPERATION [--topology-profile PATH] [--history-anchor INPUT] [--retain-history-anchor OUTPUT]\n       supervise_publication create-learned-generated CONFIG LEARNED_RECIPE --prepare-stream-checkpoint CHECKPOINT_PROFILE --retain-history-anchor NEW_OUTPUT [--campaign-profile PATH] [--topology-profile CREATE_PROFILE] [--stop-profile PEER_PROFILE]\n       supervise_publication create-learned-generated CONFIG LEARNED_RECIPE (--capture-stream-checkpoint CHECKPOINT_JSON | --narrow-stream-checkpoint NARROW_JSON | --begin-stream-reset RESET_JSON) --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--topology-profile TOPOLOGY_PROFILE]\n       supervise_publication create-learned-generated CONFIG LEARNED_RECIPE --complete-stream-reset REQUEST_JSON --history-anchor INPUT --retain-history-anchor NEW_OUTPUT [--topology-profile TOPOLOGY_PROFILE] [--stop-profile PEER_PROFILE]\n       supervise_publication create-learned-generated CONFIG LEARNED_RECIPE --recover-stopped-stream-reset REQUEST_JSON STOP_OPERATION --history-anchor INPUT --retain-history-anchor NEW_OUTPUT --topology-profile TOPOLOGY_PROFILE";
    // Role-specific and historical commands own the COMPLETE original argv.
    // Shared live-service options must not be stripped before these parsers can
    // reject them, and no supervisor Config is opened by the actor-only client.
    match args.first().map(String::as_str) {
        Some("evaluator-assess" | "evaluator-case") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::evaluator_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err("live evaluator exchange requires Linux peer credentials".into());
        }
        Some("fa") => return agent::command(&args[1..], output),
        Some("demo") => return demo::command(&args[1..], output),
        Some("demo-helper") if args.len() == 1 => return demo::helper(),
        Some("drill") => return drill::command(&args[1..], output),
        Some("drill-helper") if args.len() == 1 => return drill::helper(),
        Some("ask") => return ask::command(&args[1..]),
        Some("carry") => return carry::command(&args[1..], output),
        Some("observe") => return observe::command(&args[1..], output),
        Some("perimeter") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::perimeter_command(&args[1..], output);
            #[cfg(not(target_os = "linux"))]
            return Err("perimeter requires the Linux service build".into());
        }
        Some("work") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::work_command(&args[1..], output);
            #[cfg(not(target_os = "linux"))]
            return Err("work requires Linux peer credentials; no unchecked fallback".into());
        }
        Some("situation") => return situation::command(&args, output),
        Some("reviewer-drift") => return situation::drift::command(&args, output),
        Some("helpers") => return situation::helpers::command(&args, output),
        Some("actor-leakage") => return situation::leakage::command(&args, output),
        Some("maintain-learned-andon") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::maintain_learned_andon_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err("learned Andon maintenance requires the Linux operator build".into());
        }
        Some("policy-replay") => return policy_replay::command(&args, output),
        Some("export-review") => return review_export::command(&args, output),
        Some("export-learning") => return review_export::learning::command(&args, output),
        Some("policy-governor-exchange") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::policy_governor_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err("policy governor exchange requires Linux peer credentials".into());
        }
        Some("explain-proposal") => return diagnosis::command(&args, output),
        Some("compare-learned-prompt") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::prompt_counterfactual_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err("learned prompt comparison requires the Linux operator build".into());
        }
        Some("reconcile-receipts") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::reconcile_native_receipts(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err("native receipt reconciliation requires the Linux operator build".into());
        }
        Some("abandon-unknown") => {
            #[cfg(target_os = "linux")]
            if args.iter().any(|arg| arg == "--native-text") {
                return workflow::actor_service::abandon_native_unknown(&args, output);
            }
            return recover_stop::guarded::abandonment::command(&args, output);
        }
        Some("actor-precheck") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::precheck_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err(
                "actor-precheck requires Linux peer credentials; no unchecked fallback".into(),
            );
        }
        Some("tower-exchange") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::tower_exchange_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err(
                "Tower exchange requires Linux peer credentials; no unchecked fallback".into(),
            );
        }
        Some("tower-operator-exchange") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::tower_operator_exchange_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err(
                "Tower operator exchange requires Linux peer credentials; no unchecked fallback"
                    .into(),
            );
        }
        Some("tower-policy-replay") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::tower_policy_replay_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err(
                "Tower policy replay requires Linux peer credentials; no unchecked fallback".into(),
            );
        }
        Some("tower-situation") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::tower_situation_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err(
                "Tower situation requires Linux peer credentials; no unchecked fallback".into(),
            );
        }
        Some("tower-tail") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::tower_tail_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err("Tower tail requires Linux peer credentials; no unchecked fallback".into());
        }
        Some("shutdown-fleet") => {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::shutdown_fleet(&args[1..], output);
            #[cfg(not(target_os = "linux"))]
            return Err(
                "learned fleet shutdown requires the Linux operator profile; no fallback".into(),
            );
        }
        Some("create-learned-generated")
            if args.iter().skip(3).any(|value| {
                matches!(
                    value.as_str(),
                    "--policy-replay"
                        | "--explain-proposal"
                        | "--abandon-unknown"
                        | "--rotate-credential"
                        | "--revoke-credential"
                        | "--receipts-only"
                        | "--reconcile-receipts"
                        | "--audit-review"
                        | "--recover-stop"
                        | "--stop-admission"
                        | "--drain-stopped"
                        | "--serve-receipts"
                        | "--recover-receipt-checkpoint"
                        | "--recover-credential-checkpoint"
                        | "--recover-terminal-checkpoint"
                        | "--prepare-stream-checkpoint"
                        | "--capture-stream-checkpoint"
                        | "--narrow-stream-checkpoint"
                        | "--begin-stream-reset"
                        | "--complete-stream-reset"
                        | "--recover-stopped-stream-reset"
                )
            }) =>
        {
            #[cfg(target_os = "linux")]
            return workflow::actor_service::learned_history_command(&args, output);
            #[cfg(not(target_os = "linux"))]
            return Err("learned operator modes require the Linux profile; no fallback".into());
        }
        _ => {}
    }
    // The independent fleet roster owns its complete grammar and never reads Config.
    if args.first().is_some_and(|mode| mode == "stop-fleet") {
        return peers::fleet::command(&args, output);
    }
    // Native accounting owns its complete grammar before any option is removed.
    // Unsupported guard/activation combinations cannot fall back to legacy work.
    if args.iter().skip(3).any(|value| value == "--andon") {
        if args.first().is_some_and(|mode| {
            matches!(
                mode.as_str(),
                "serve-create" | "serve-open" | "serve-create-checked" | "serve-open-checked"
            )
        }) {
            #[cfg(target_os = "linux")]
            {
                // The selected service refuses a capsule here and says why.
                let credibility = qualification::take_option(&mut args)?;
                return workflow::actor_service::command(&args, credibility.as_deref());
            }
            #[cfg(not(target_os = "linux"))]
            return Err("live Andon publication requires Linux peer credentials".into());
        }
        return workflow::continuation::andon::command(&args, output);
    }
    // Terminal phases own a closed option set before any shared option removal.
    if args
        .first()
        .is_some_and(|mode| matches!(mode.as_str(), "stop-admission" | "drain-stopped"))
    {
        return recover_stop::admission::command(&args, output);
    }
    // Initial custody is an explicit create-only intent with a closed flag set.
    // Do not consume/ignore recovery or credibility flags before validating it.
    if args
        .first()
        .is_some_and(|mode| matches!(mode.as_str(), "create" | "create-checked"))
        && args
            .iter()
            .skip(3)
            .any(|value| value == "--retain-history-anchor")
    {
        return workflow::continuation::creation::command(&args, output);
    }
    let credibility = qualification::take_option(&mut args)?;
    if args.first().is_some_and(|mode| {
        matches!(
            mode.as_str(),
            "serve-create"
                | "serve-open"
                | "serve-create-checked"
                | "serve-open-checked"
                | "actor-submit"
                | "create-generated"
                | "create-learned-generated"
                | "serve-learned-generated"
                | "serve-native-generated"
        )
    }) {
        #[cfg(target_os = "linux")]
        {
            return workflow::actor_service::command(&args, credibility.as_deref());
        }
        #[cfg(not(target_os = "linux"))]
        {
            return Err(
                "live actor service requires Linux peer credentials; no unchecked fallback".into(),
            );
        }
    }
    if args.first().is_some_and(|mode| mode == "submit")
        && args.iter().skip(3).any(|value| value == "--guarded")
    {
        return workflow::continuation::guarded::command(&args, credibility.as_deref(), output);
    }
    let peer_profile = if (args.len() == 5
        && matches!(args[0].as_str(), "create" | "submit")
        && args[3] == "--reviewer-profile")
        || (args.len() == 6
            && matches!(args[0].as_str(), "create-checked" | "submit-checked")
            && args[4] == "--reviewer-profile")
    {
        let path = args.pop().ok_or(usage)?;
        args.pop();
        Some(PeerProfile::read(Path::new(&path))?)
    } else {
        None
    };
    let mode = args.first().map(String::as_str).ok_or(usage)?;
    if let [_, profile, requests @ .., last] = &args[..]
        && mode == "review-peer"
        && last == "--wait"
    {
        let requests = console::desk::requests(requests)?;
        return console::attend_peer(&PeerProfile::read(Path::new(profile))?, &requests);
    }
    let expected = match mode {
        "resume" | "recover-stop" if args.len() == 5 && args[3] == "--guarded" => 5,
        "create" | "submit" | "resume" | "review" | "review-peer" | "stop-peer"
        | "recover-stop" => 3,
        "create-checked" | "submit-checked" | "resume-checked" => 4,
        "proposal" | "proposal-next" => 5,
        "inspect" => 2,
        _ => return Err(usage.into()),
    };
    if args.len() != expected {
        return Err(usage.into());
    }
    // This role-specific path must not parse the private supervisor file merely
    // to review or stop. A checked profile failure never retries a legacy channel.
    if matches!(mode, "review-peer" | "stop-peer") {
        let profile = PeerProfile::read(Path::new(&args[1]))?;
        let request = args[2].parse::<u64>().map_err(debug)?;
        if request == 0 {
            return Err("request must be nonzero".into());
        }
        if mode == "stop-peer" {
            return peers::stop::request(&profile, request, output);
        }
        return console::review_peer(&profile, request);
    }
    // Parse the operator file and original actor document before creating a store
    // or starting a program. No profile flag silently selects an easier fallback.
    let path = Path::new(&args[1]);
    let config = match mode {
        // Reading and stopping work on every history. The other modes run one
        // request and could not put the actor back afterwards.
        "inspect" | "recover-stop" => Config::read_rewinding(path)?,
        _ => Config::read(path)?,
    };
    if mode == "resume" && args.len() == 5 {
        let document = read_regular(Path::new(&args[2]), MAX_FRAME_BYTES)?;
        let profile = recover_stop::guarded::ResumeProfile::read(Path::new(&args[4]))?;
        return guarded_resume::run(&config, &profile, &document, workflow::clock, output);
    }
    match mode {
        "create" | "submit" | "resume" | "create-checked" | "submit-checked" | "resume-checked" => {
            let document = read_regular(Path::new(&args[2]), MAX_FRAME_BYTES)?;
            let result = if matches!(mode, "create-checked" | "submit-checked" | "resume-checked") {
                let publication = publication::PublicationProfile::read(Path::new(&args[3]))?;
                if mode == "submit-checked" {
                    match credibility.as_deref() {
                        Some(path) => workflow::continuation::submit_with_credibility(
                            config,
                            &document,
                            peer_profile.as_ref(),
                            Some(&publication),
                            Some(path),
                            workflow::clock,
                        )?,
                        None => workflow::continuation::submit_existing(
                            config,
                            &document,
                            peer_profile.as_ref(),
                            Some(&publication),
                            workflow::clock,
                        )?,
                    }
                } else {
                    workflow::run_with_publication(
                        config,
                        &document,
                        mode == "resume-checked",
                        peer_profile.as_ref(),
                        Some(&publication),
                        workflow::clock,
                    )?
                }
            } else if mode == "submit" {
                match credibility.as_deref() {
                    Some(path) => workflow::continuation::submit_with_credibility(
                        config,
                        &document,
                        peer_profile.as_ref(),
                        None,
                        Some(path),
                        workflow::clock,
                    )?,
                    None => workflow::continuation::submit_existing(
                        config,
                        &document,
                        peer_profile.as_ref(),
                        None,
                        workflow::clock,
                    )?,
                }
            } else {
                match &peer_profile {
                    Some(profile) => workflow::run_with_peers(
                        config,
                        &document,
                        false,
                        Some(profile),
                        workflow::clock,
                    )?,
                    None => workflow::run(config, &document, mode == "resume", workflow::clock)?,
                }
            };
            let executed = matches!(
                &result.response.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            );
            output.write_all(&result.response.encode()).map_err(debug)?;
            output.write_all(b"\n").map_err(debug)?;
            output.flush().map_err(debug)?;
            // An actor-visible result comes only from its original gateway.
            // A failed output cannot unwind committed work or trigger a resend.
            if let Some(error) = result.failure {
                return Err(error);
            }
            if result.cleanup_pending != 0 {
                return Err(format!(
                    "{} direct helper children lack reaping confirmation",
                    result.cleanup_pending
                ));
            }
            if !executed {
                return Err(
                    "the original actor result does not confirm execution; see the JSON response"
                        .into(),
                );
            }
            Ok(())
        }
        "recover-stop" => {
            let operation = args[2].parse::<u64>().map_err(debug)?;
            if args.len() == 5 {
                let profile = recover_stop::guarded::Profile::read(Path::new(&args[4]))?;
                recover_stop::guarded::run(&config, &profile, operation, workflow::clock, output)
            } else {
                recover_stop::run(&config, operation, workflow::clock, output)
            }
        }
        "review" => {
            let request = args[2].parse::<u64>().map_err(debug)?;
            if request == 0 {
                return Err("request must be nonzero".into());
            }
            console::review(&config, request)
        }
        "proposal" | "proposal-next" => {
            let request = args[2].parse::<u64>().map_err(debug)?;
            let payload = read_regular(Path::new(&args[3]), MAX_PAYLOAD_BYTES)?;
            let ttl = args[4].parse::<u64>().map_err(debug)?;
            let basis = if mode == "proposal-next" {
                proposal::Basis::Existing
            } else {
                proposal::Basis::Bootstrap
            };
            let bytes = match credibility.as_deref() {
                Some(path) => {
                    let qualification = qualification::read(path)?;
                    proposal::document_qualified(
                        &config,
                        request,
                        payload,
                        ttl,
                        workflow::clock(),
                        &qualification,
                    )?
                }
                None => {
                    proposal::document(&config, request, payload, ttl, workflow::clock(), basis)?
                }
            };
            output.write_all(&bytes).map_err(debug)?;
            output.write_all(b"\n").map_err(debug)?;
            output.flush().map_err(debug)
        }
        "inspect" => {
            // This is privileged, historical inspection, not an actor API or a
            // fresh source observation. Preserve raw payload bytes through hex.
            let state =
                FileOversight::read_publication(&config.store, &config.profile).map_err(debug)?;
            let payload: String = state.payload.iter().map(|b| format!("{b:02x}")).collect();
            writeln!(
                output,
                "{{\"revision\":\"{}\",\"executions\":\"{}\",\"version\":\"{}\",\"payload_hex\":\"{}\",\"charged\":\"{}\",\"reserved\":\"{}\"}}",
                state.revision,
                state.executions,
                state.target.expected_version,
                payload,
                state.control.ledger.charged,
                state.control.ledger.reserved
            ).map_err(debug)?;
            output.flush().map_err(debug)
        }
        _ => unreachable!("validated subcommand"),
    }
}
