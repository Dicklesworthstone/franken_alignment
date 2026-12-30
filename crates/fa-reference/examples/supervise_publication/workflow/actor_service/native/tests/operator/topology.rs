//! Actual generated publication with the original topology, observer and
//! independently paid precheck/Stop grants. Synthetic models prove no detector
//! quality; these cases exercise the native custody and effect boundaries.
use super::super::super::topology as mediated;
use super::super::topology_tests as topology_fixture;
use super::*;
use crate::workflow::actor_service::precheck::Settings as PrecheckSettings;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FilePrecheckOutcome, MAX_POLICY_PROMOTION_REPLAY_EVENTS,
    precheck_wire::{
        PrecheckRequest, PrecheckWireError, PrecheckWireResponse, client::PrecheckPeerClient,
    },
};
use fa_reference::action::consequence::oversight::actor_transport::DriveBudget;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "topology/abandonment.rs"]
mod abandonment;
#[path = "topology/cancellation.rs"]
mod cancellation;
#[path = "topology/narrowing.rs"]
mod narrowing;
#[path = "topology/resolution.rs"]
pub(in crate::workflow::actor_service::native) mod resolution;

fn disclosure(root: &Root, epoch: u64, path: Option<&Path>) -> exact_precheck::Selection {
    let socket = path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root.0.join("precheck.sock"));
    exact_precheck::Selection::new(PrecheckSettings::decode(format!(
        r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates","socket":"{}","expected_policy_epoch":{epoch},"disclosure_id":81,"query_limit":2,"exchange_limit":8,"candidate_limit":8,"connection_limit":8,"runtime_ms":15000}}"#,
        socket.display(),
    ).as_bytes()).unwrap()).unwrap()
}

fn precheck(
    actor: &Profile,
    path: &Path,
    proposal: ActorProposal,
    query: u64,
) -> PrecheckWireResponse {
    let epoch = proposal.expected_policy_epoch;
    let mut client = PrecheckPeerClient::connect(
        crate::test_directory::connect(path),
        actor.supervisor,
        PrecheckRequest { query, proposal },
        epoch,
    )
    .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(20));
        let report = client.drive(DriveBudget::default()).unwrap();
        assert!(report.status.failure.is_none(), "{:?}", report.status);
        if let Some(response) = client.take_response() {
            return response;
        }
        assert!(
            !report.status.closed(),
            "native precheck closed without its response"
        );
        pause(1);
    }
}

fn retained(config: &Config, root: &Root, open: bool) -> anchors::Selection {
    anchors::Options::from_paths(
        open.then(|| root.0.join("history-1.bin").display().to_string()),
        Some(
            root.0
                .join(if open {
                    "history-2.bin"
                } else {
                    "history-1.bin"
                })
                .display()
                .to_string(),
        ),
    )
    .unwrap()
    .admit(config, open)
    .unwrap()
    .unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behavior {
    Approve,
    Reject,
    Fence,
    ChangeTopology,
}

fn run(
    root: &Root,
    config: Config,
    native: Inputs,
    history: &anchors::Selection,
    topology: &mediated::Selection,
    epoch: u64,
    behavior: Behavior,
) -> (Result<(), String>, WireResponse, ReviewPacket) {
    run_selected(
        root, config, native, history, topology, epoch, behavior, None,
    )
}

fn run_selected(
    root: &Root,
    config: Config,
    native: Inputs,
    history: &anchors::Selection,
    topology: &mediated::Selection,
    epoch: u64,
    behavior: Behavior,
    selected_operator: Option<native_operator::Selection>,
) -> (Result<(), String>, WireResponse, ReviewPacket) {
    run_selected_control(
        root,
        config,
        native,
        history,
        topology,
        epoch,
        behavior,
        selected_operator,
        None,
    )
}

fn run_selected_control(
    root: &Root,
    config: Config,
    native: Inputs,
    history: &anchors::Selection,
    topology: &mediated::Selection,
    epoch: u64,
    behavior: Behavior,
    selected_operator: Option<native_operator::Selection>,
    selected_control: Option<fn(&Profile, &Settings, &mut UnixStream)>,
) -> (Result<(), String>, WireResponse, ReviewPacket) {
    let (mut actor, reviewer) = profiles(root, &config);
    actor.reply_ms = 1000;
    let operator =
        selected_operator.unwrap_or_else(|| selected(root, &actor, 2, behavior == Behavior::Fence));
    let precheck_selection = disclosure(root, epoch, None);
    let precheck_path = precheck_selection.settings.socket_path().to_path_buf();
    let operator_settings = operator.settings.clone();
    let operator_actor = actor.clone();
    let journal = config.store.join("delivery.bin");
    let live_source = root.0.join(if history.input().is_some() {
        "live-2.json"
    } else {
        "live-1.json"
    });
    let (source_sender, source_receiver) = mpsc::channel::<Vec<u8>>();
    let (actor_sender, actor_receiver) = mpsc::channel();
    let (offered, offer_receiver) = mpsc::channel();
    let (release, release_receiver) = mpsc::channel();
    let client = actor_thread(actor.clone(), actor_receiver);
    let human = held_reviewer(reviewer.clone(), offered, release_receiver);
    let observer = std::thread::spawn(move || {
        let document = source_receiver
            .recv_timeout(Duration::from_secs(20))
            .unwrap();
        let Command::Submit { proposal, .. } = decode_command(&document).unwrap() else {
            panic!("native source output changed command kind");
        };
        assert_eq!(
            proposal.payload.len(),
            FileGeneratedTextActorPort::INTENT_BYTES
        );
        assert_eq!(proposal.expected_policy_epoch, epoch);
        let before = fs::read(&journal).unwrap();
        for query in [1, 2] {
            let response = precheck(&operator_actor, &precheck_path, proposal.clone(), query);
            let Ok(Knowledge::Known { value, basis }) = response.result else {
                panic!("original precheck failed: {response:?}");
            };
            assert_eq!(value, FilePrecheckOutcome::PrecheckPassed);
            assert_eq!(
                (basis.query, basis.disclosure, basis.policy_epoch),
                (query, 81, epoch)
            );
        }
        assert_eq!(
            precheck(&operator_actor, &precheck_path, proposal, 3).result,
            Err(PrecheckWireError::Capacity),
            "reconnection cannot refill disclosure"
        );
        assert_eq!(
            fs::read(&journal).unwrap(),
            before,
            "prechecks wrote the original journal"
        );
        let mut socket = connect(&operator_settings);
        let initial = exchange(
            &mut socket,
            &request(&operator_actor, "before-actor", Verb::Situation),
            operator_settings.response_bytes,
        );
        known(&initial);
        assert_eq!(summary(&initial, "attempts"), 0);
        assert_eq!(summary(&initial, "executions"), 0);
        drop(socket);
        let mut socket = connect(&operator_settings);
        actor_sender.send(document).unwrap();
        let packet = offer_receiver
            .recv_timeout(Duration::from_secs(20))
            .unwrap();
        let pending = exchange(
            &mut socket,
            &request(&operator_actor, "before-human", Verb::Situation),
            operator_settings.response_bytes,
        );
        known(&pending);
        assert_eq!(summary(&pending, "pending_attempts"), 1);
        assert_eq!(
            summary(&pending, "executions"),
            0,
            "precheck replaced the human key"
        );
        assert_eq!(
            ReleaseFrame::decode(&packet.action().spec().payload)
                .unwrap()
                .message(),
            Some("A")
        );
        let exhausted = exchange(
            &mut socket,
            &request(&operator_actor, "spent-observer", Verb::Situation),
            operator_settings.response_bytes,
        );
        assert_eq!(
            field(&exhausted, &["envelope", "reason_code"]).as_str(),
            Some("BudgetExhausted")
        );
        if let Some(command) = selected_control {
            command(&operator_actor, &operator_settings, &mut socket);
            release.send(None).unwrap();
        } else if behavior == Behavior::Fence {
            let command = fence(&operator_actor, basis(&operator_actor, &pending));
            let acknowledged = exchange(&mut socket, &command, operator_settings.response_bytes);
            assert_eq!(
                field(&acknowledged, &["result", "kind"]).as_str(),
                Some("fence")
            );
            assert_eq!(
                field(&acknowledged, &["result", "value", "knowledge", "state"]).as_str(),
                Some("known")
            );
            drop(socket);
            let mut socket = connect(&operator_settings);
            assert_eq!(
                exchange(&mut socket, &command, operator_settings.response_bytes),
                acknowledged
            );
            release.send(None).unwrap();
        } else {
            if behavior == Behavior::ChangeTopology {
                fs::write(live_source, b"not the original authority graph").unwrap();
            }
            release
                .send(Some(if behavior == Behavior::Reject {
                    ReviewDecision::Reject
                } else {
                    ReviewDecision::Approve
                }))
                .unwrap();
        }
    });
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(source_sender),
    };
    let result = serve_lifecycle_with_topology(
        config,
        (&actor, &reviewer),
        native,
        (
            history.input().is_some(),
            None,
            None,
            finish::Intent::Existing,
        ),
        Services {
            operator: Some(&operator),
            precheck: Some(&precheck_selection),
            history: Some(history),
            evaluation: None,
        },
        Some(topology),
        || {
            ElapsedTick(if history.input().is_some() {
                1001
            } else {
                1000
            })
        },
        &mut output,
    );
    observer.join().unwrap();
    let packet = human.join().unwrap();
    let response = client.join().unwrap();
    assert!(!actor.socket.exists());
    assert!(!operator.settings.socket.exists());
    assert!(!precheck_selection.settings.socket_path().exists());
    (result, response, packet)
}

#[test]
fn original_topology_prechecks_and_observer_preserve_human_approval_fence_and_final_source_validation()
 {
    for behavior in [
        Behavior::Approve,
        Behavior::Reject,
        Behavior::Fence,
        Behavior::ChangeTopology,
    ] {
        let root = Root::new();
        let config = topology_fixture::configured_at(&root, 0);
        let native = inputs(&root, &config);
        let store = config.store.clone();
        let profile = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let history = retained(&config, &root, false);
        let topology = mediated::Selection::read(
            &config,
            &topology_fixture::creation(&root),
            false,
            Some(&history),
            None,
        )
        .unwrap();
        let (result, response, packet) =
            run(&root, config, native, &history, &topology, 0, behavior);
        if behavior != Behavior::ChangeTopology {
            assert!(result.is_ok(), "{behavior:?}: {result:?}");
        }
        let after =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
                .unwrap();
        assert_eq!(after.numerical.numerical.position, 4);
        assert_eq!(after.numerical.numerical.sampled_draws, 2);
        assert_eq!(after.text.bytes().unwrap(), b"A");
        let published = behavior == Behavior::Approve;
        assert_eq!(after.publication.executions, u64::from(published));
        assert_eq!(
            matches!(
                response.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            ),
            published
        );
        assert_eq!(after.publication.control.ledger.reserved, 0);
        let saved = topology_fixture::checkpoint(&root, 1);
        let final_refresh = matches!(behavior, Behavior::Approve | Behavior::ChangeTopology);
        assert_eq!(saved.work().checks, if final_refresh { 2 } else { 1 });
        assert_eq!(saved.expected().graph().spec().generation, 1);
        if published {
            assert_eq!(
                after.publication.control.ledger.charged,
                packet.action().spec().units
            );
            assert_eq!(after.publication.payload, b"A");
        } else {
            assert!(after.publication.payload.is_empty());
        }
        if behavior == Behavior::Fence {
            assert!(after.publication.stop.is_some());
        }
        if behavior == Behavior::ChangeTopology {
            assert!(!saved.available());
        }
    }
}

#[test]
fn recovered_topology_precheck_uses_the_original_post_rebind_epoch_before_any_remaining_generation()
{
    for epoch in [2, 3] {
        let root = Root::new();
        let (config, native) = topology_fixture::pending_selected(&root, false, false);
        let before = topology_fixture::checkpoint(&root, 1);
        let store = config.store.clone();
        let profile = config.profile.clone();
        let decoder = native.decoder.clone();
        let tokenizer = native.tokenizer.clone();
        let original =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
                .unwrap();
        assert_eq!(original.numerical.numerical.position, 1);
        let history = retained(&config, &root, true);
        let path = topology_fixture::recovery_profile(&root, 1, 2, 2, true);
        let topology =
            mediated::Selection::read(&config, &path, true, Some(&history), None).unwrap();
        if epoch == 3 {
            let (result, response, packet) = run(
                &root,
                config,
                native,
                &history,
                &topology,
                epoch,
                Behavior::Approve,
            );
            assert!(result.is_ok(), "{result:?}");
            assert!(matches!(
                response.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            ));
            assert_eq!(packet.action().spec().policy_epoch, 3);
        } else {
            let (actor, reviewer) = profiles(&root, &config);
            let operator = selected(&root, &actor, 1, false);
            let precheck = disclosure(&root, epoch, None);
            let mut output = Vec::new();
            let error = serve_lifecycle_with_topology(
                config,
                (&actor, &reviewer),
                native,
                (true, None, None, finish::Intent::Existing),
                Services {
                    operator: Some(&operator),
                    precheck: Some(&precheck),
                    history: Some(&history),
                    evaluation: None,
                },
                Some(&topology),
                || ElapsedTick(1001),
                &mut output,
            )
            .unwrap_err();
            assert!(error.contains("precheck expected policy epoch"), "{error}");
            assert!(output.is_empty());
            assert!(!reviewer.socket(91).exists());
            assert!(!precheck.settings.socket_path().exists());
            assert!(!operator.settings.socket.exists());
        }
        let after =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
                .unwrap();
        assert_eq!(
            after.numerical.numerical.position,
            if epoch == 3 { 4 } else { 1 }
        );
        assert_eq!(
            after.numerical.numerical.sampled_draws,
            if epoch == 3 {
                2
            } else {
                original.numerical.numerical.sampled_draws
            }
        );
        assert_eq!(after.publication.executions, u64::from(epoch == 3));
        assert_eq!(topology_fixture::checkpoint(&root, 1), before);
        let retained = topology_fixture::checkpoint(&root, 2);
        assert!(retained.work().checks > before.work().checks);
        assert_eq!(retained.expected().graph().spec().generation, 2);
    }
}

#[test]
fn topology_service_admission_keeps_original_source_and_archive_paths_outside_both_listeners() {
    let root = Root::new();
    let config = topology_fixture::configured_at(&root, 0);
    let (actor, _) = profiles(&root, &config);
    let history = retained(&config, &root, false);
    let profile = topology_fixture::creation(&root);
    let topology =
        mediated::Selection::read(&config, &profile, false, Some(&history), None).unwrap();
    let original = fs::read(root.0.join("live-1.json")).unwrap();
    let valid_operator = selected(&root, &actor, 1, true);
    let valid_precheck = disclosure(&root, 0, None);
    topology
        .check_services(Some(&valid_operator), Some(&valid_precheck), None)
        .unwrap();
    let link = root.0.join("source-hard-link");
    fs::hard_link(root.0.join("live-1.json"), &link).unwrap();
    let parent = root.0.join("aliased-parent");
    std::os::unix::fs::symlink(&root.0, &parent).unwrap();
    let mut aliases: Vec<PathBuf> = topology
        .custody_paths()
        .into_iter()
        .map(Path::to_path_buf)
        .collect();
    aliases.extend([link, parent.join("source-1.bin")]);
    for path in aliases {
        let mut settings = settings(&root, &actor, 1, false);
        settings.socket = path.clone();
        let operator = native_operator::Selection::new(settings, REGISTRATION).unwrap();
        assert!(
            topology
                .check_services(Some(&operator), None, None)
                .is_err(),
            "{}",
            path.display()
        );
        let precheck = disclosure(&root, 0, Some(&path));
        assert!(
            topology
                .check_services(None, Some(&precheck), None)
                .is_err(),
            "{}",
            path.display()
        );
    }
    let promotion = settings_with(
        &root,
        &actor,
        1,
        &format!(
            r#", "policy_promotion":{{"queries":1,"max_replay_events":{MAX_POLICY_PROMOTION_REPLAY_EVENTS},"numerical_replay_events":{MAX_POLICY_PROMOTION_REPLAY_EVENTS},"authority":"promote_approved_policy"}}"#
        ),
    );
    let promotion = native_operator::Selection::new_governed(promotion, REGISTRATION).unwrap();
    assert!(
        topology
            .check_services(Some(&promotion), None, None)
            .is_err(),
        "selecting observation must not silently admit governed policy promotion"
    );
    assert_eq!(fs::read(root.0.join("live-1.json")).unwrap(), original);
    assert!(!config.store.exists());
    assert!(!root.0.join("source-1.bin").exists());
    assert!(!root.0.join("history-1.bin").exists());
    assert!(!valid_operator.settings.socket.exists());
    assert!(!valid_precheck.settings.socket_path().exists());
}

#[test]
fn topology_grammar_preserves_both_selected_service_profiles_and_rejects_ambiguous_composition() {
    let base: Vec<_> = [
        "serve-create",
        "config",
        "actor",
        "reviewer",
        "--native-text",
        "recipe",
        "--topology-profile",
        "topology",
        "--retain-history-anchor",
        "new-history",
    ]
    .map(str::to_owned)
    .into();
    for controls in [
        vec!["--precheck-profile", "precheck"],
        vec!["--operator-profile", "operator", "--tower-generation", "41"],
        vec![
            "--precheck-profile",
            "precheck",
            "--operator-profile",
            "operator",
            "--tower-generation",
            "41",
        ],
    ] {
        let mut args = base.clone();
        args.extend(controls.iter().map(|value| (*value).to_owned()));
        let (remaining, topology) = mediated::take_option(&args).unwrap();
        assert_eq!(topology, Some(PathBuf::from("topology")));
        let (remaining, _) = anchors::take_options(&remaining).unwrap();
        let (remaining, precheck) = exact_precheck::take_option(&remaining).unwrap();
        assert_eq!(precheck.is_some(), controls.contains(&"--precheck-profile"));
        let (remaining, operator) = native_operator::take_option(&remaining).unwrap();
        assert_eq!(operator.is_some(), controls.contains(&"--operator-profile"));
        assert_eq!(
            remaining,
            vec![
                "serve-create",
                "config",
                "actor",
                "reviewer",
                "--native-text",
                "recipe"
            ]
        );
        let mut duplicate = args.clone();
        duplicate.extend(controls[0..2].iter().map(|value| (*value).to_owned()));
        assert!(mediated::take_option(&duplicate).is_err());
    }
    for pair in [
        ["--operator-profile", "operator"],
        ["--tower-generation", "41"],
        ["--governor-profile", "governor"],
    ] {
        let mut args = base.clone();
        args.extend(pair.map(str::to_owned));
        assert!(mediated::take_option(&args).is_err());
    }
    let mut historical = base;
    historical[0] = "serve-open".into();
    historical.extend(
        [
            "--history-anchor",
            "previous",
            "--andon",
            "accounting",
            "--evaluator-profile",
            "evaluator",
            "--evaluation-recovery",
            "recovery",
            "--evaluate-only",
        ]
        .map(str::to_owned),
    );
    for controls in [
        vec!["--precheck-profile", "precheck"],
        vec!["--operator-profile", "operator", "--tower-generation", "41"],
    ] {
        let mut args = historical.clone();
        args.extend(controls.into_iter().map(str::to_owned));
        assert!(
            mediated::take_option(&args).is_err(),
            "historical evaluation cannot acquire a live service"
        );
    }
}
