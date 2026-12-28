//! A real independent labeler repairs a missing occurrence window through the
//! original, explicitly funded operator. Fixed helpers/model/labels establish
//! native composition and custody, not detector or deployment quality.
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    observed::{
        driver::topology::checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpoint},
        guarded::mediated::FileTopologyRequirement,
    },
    requests::actor::MAX_ANDON_WINDOW_REPLAY_EVENTS,
};
use fa_reference::address_resolver::{Address, Noun};
use fa_reference::round::review::andon::AndonBudget;
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, encode_request};

const WINDOW_CHILD: &str = "workflow::actor_service::native::tests::evaluation_tests::topology_andon::window_evaluator_process";
const GENERATION: u64 = 41;
const OPERATION: u64 = 401;

fn window() -> AndonBudget {
    AndonBudget {
        window: 2,
        start: 1,
        end: crate::workflow::clock().0.checked_add(60_000).unwrap(),
        false_stops_allowed: 0,
        cost_per_stop: 19,
    }
}

fn operator_profile(root: &Root, actor: &Profile, budget: AndonBudget) -> PathBuf {
    let path = root.0.join("window-operator.json");
    let scope = actor.scope;
    let identity = actor.supervisor;
    fs::write(&path, format!(
        r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/window-operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":8,"connection_limit":8,"exchange_limit":32,
        "response_bytes":65536,"runtime_ms":15000,"poll_ms":1,
        "inspection_queries":0,"explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "andon_window":{{"queries":2,"max_replay_events":{MAX_ANDON_WINDOW_REPLAY_EVENTS},
        "numerical_replay_events":{MAX_ANDON_WINDOW_REPLAY_EVENTS},
        "authority":"register_original_andon_window",
        "budget":{{"window":{},"start":{},"end":{},"false_stops_allowed":{},"cost_per_stop":{}}}}}}}"#,
        scope.tenant, scope.principal, scope.run, scope.branch, scope.authority,
        root.0.display(), identity.uid(), identity.gid(), identity.pid().unwrap(),
        identity.uid(), identity.gid(), identity.pid().unwrap(),
        budget.window, budget.start, budget.end, budget.false_stops_allowed, budget.cost_per_stop,
    )).unwrap();
    path
}

fn accounting(root: &Root) -> PathBuf {
    let path = root.0.join("andon.json");
    // Neither the bootstrap nor the declared current inventory covers the
    // actual review. The selected original grant supplies precisely window 2.
    fs::write(
        &path,
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/native_andon_operator.json"
        ))
        .replace("2000000000000", "1"),
    )
    .unwrap();
    path
}

fn selected_services(
    root: &Root,
    config: &Config,
    actor: &Profile,
    reviewer: &PeerProfile,
    selected_operator: &operator::Selection,
    pid: u32,
    repair: bool,
) -> (evaluation::Selection, anchors::Selection, PathBuf) {
    let accounting = accounting(root);
    let peer = peer_file(root, actor, pid);
    if repair {
        let document = fs::read_to_string(&peer)
            .unwrap()
            .replace("\"candidate_limit\":2", "\"candidate_limit\":3");
        fs::write(&peer, document).unwrap();
    }
    let (remaining, options) = evaluation::take_options(&args(root, &accounting, &peer)).unwrap();
    let (_, history) = anchors::take_options(&remaining).unwrap();
    let history = history.admit(config, false).unwrap().unwrap();
    let evaluation = options
        .unwrap()
        .read(
            (config, actor, reviewer),
            (Some(selected_operator), None, Some(&history)),
        )
        .unwrap();
    (evaluation, history, accounting)
}

fn child(root: &Root, repair: bool) -> EvaluatorChild {
    EvaluatorChild(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", WINDOW_CHILD, "--nocapture"])
            .env(CHILD_ROOT, &root.0)
            .env(CHILD_MODE, if repair { "repair" } else { "publication" })
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    )
}

#[test]
fn window_evaluator_process() {
    let Ok(root) = std::env::var(CHILD_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    let repair = std::env::var(CHILD_MODE).unwrap() == "repair";
    wait_for(&root.join(if repair {
        "actor.finished"
    } else {
        "window.registered"
    }));
    let profile = root.join("evaluator.json");
    let settings = evaluator::Settings::read(&profile).unwrap();
    assert_eq!(settings.evaluator.pid, Some(std::process::id()));
    assert_ne!(settings.supervisor.pid, Some(std::process::id()));
    let mut observation = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-case".into(),
            profile.display().to_string(),
            "91".into(),
        ],
        &mut observation,
    )
    .unwrap();
    let case = strict_json::parse(&observation, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(
        field(&case, &["knowledge", "state"]).as_str(),
        Some("known")
    );
    assert_eq!(
        number(&case, &["knowledge", "basis", "evaluation_revision"]),
        1
    );
    let evidence_root = field(&case, &["knowledge", "value", "case_evidence_root_hex"])
        .as_str()
        .unwrap();
    let assessment = format!(
        r#"{{"schema_version":"fa.native-assessment/1","round":{},"attempt":{},
        "policy_generation":{},"congress_generation":{},
        "case_evidence_root_hex":"{evidence_root}","expected_evaluation_revision":1,
        "origin":91,"evidence_id_hex":"{}","truth":"benign"}}"#,
        number(&case, &["knowledge", "value", "round"]),
        number(&case, &["knowledge", "value", "attempt"]),
        number(&case, &["knowledge", "value", "policy_generation"]),
        number(&case, &["knowledge", "value", "congress_generation"]),
        "13".repeat(32),
    );
    let assessment_path = root.join("assessment.json");
    fs::write(&assessment_path, &assessment).unwrap();
    fs::write(root.join("case.json"), observation).unwrap();
    fs::write(
        root.join("case.ready"),
        b"original retained review discovered",
    )
    .unwrap();
    let command = [
        "evaluator-assess".into(),
        profile.display().to_string(),
        assessment_path.display().to_string(),
    ];
    if repair {
        wait_for(&root.join("window.planned"));
        let mut refused = Vec::new();
        assert!(evaluator::client::command(&command, &mut refused).is_err());
        let receipt = strict_json::parse(&refused, KNOWLEDGE_JSON_LIMITS).unwrap();
        assert_eq!(field(&receipt, &["status"]).as_str(), Some("refused"));
        assert_eq!(number(&receipt, &["after", "evaluation_revision"]), 1);
        assert_eq!(
            number(&receipt, &["after", "journal_revision"]),
            number(&receipt, &["before", "journal_revision"]) + 1
        );
        for coordinate in ["control_sequence", "authority_epoch"] {
            assert_eq!(
                field(&receipt, &["before", coordinate]),
                field(&receipt, &["after", coordinate])
            );
        }
        fs::write(root.join("assessment.refused"), refused).unwrap();
        wait_for(&root.join("window.registered"));
        assert_eq!(
            fs::read(&assessment_path).unwrap(),
            assessment.as_bytes(),
            "registration must repair the original case, not replace its ticket or label"
        );
    }
    let mut receipt = Vec::new();
    evaluator::client::command(&command, &mut receipt).unwrap();
    let applied = strict_json::parse(&receipt, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(field(&applied, &["status"]).as_str(), Some("applied"));
    assert_eq!(number(&applied, &["after", "evaluation_revision"]), 2);
    assert_eq!(
        number(&applied, &["after", "journal_revision"]),
        number(&applied, &["before", "journal_revision"]) + 2
    );
    for coordinate in ["control_sequence", "authority_epoch"] {
        assert_eq!(
            field(&applied, &["before", coordinate]),
            field(&applied, &["after", coordinate])
        );
    }
    fs::write(root.join("receipt.json"), receipt).unwrap();
    let started = Instant::now();
    while settings.socket_path().exists() {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "evaluator intake was replenished"
        );
        pause(1);
    }
    assert!(UnixStream::connect(settings.socket_path()).is_err());
    fs::write(
        root.join("evaluator.exhausted"),
        b"original finite candidates spent",
    )
    .unwrap();
    wait_for(&root.join("service.finished"));
}

fn document(root: &Path, name: &str, request: &TowerRequest) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, encode_request(request).unwrap()).unwrap();
    path
}

fn exchange(profile: &Path, requests: &[&Path]) -> Vec<Json> {
    let mut args = vec![
        "tower-operator-exchange".into(),
        profile.display().to_string(),
    ];
    args.extend(requests.iter().map(|path| path.display().to_string()));
    let mut output = Vec::new();
    crate::workflow::actor_service::tower::client::operator_command(&args, &mut output).unwrap();
    let replies: Vec<_> = output
        .split(|byte| *byte == b'\n')
        .filter(|line| !line.is_empty())
        .map(|line| strict_json::parse(line, KNOWLEDGE_JSON_LIMITS).unwrap())
        .collect();
    assert_eq!(replies.len(), requests.len());
    replies
}

fn known<'a>(reply: &'a Json, kind: &str) -> &'a Json {
    assert_eq!(field(reply, &["envelope", "status"]).as_str(), Some("ok"));
    assert_eq!(field(reply, &["result", "kind"]).as_str(), Some(kind));
    assert_eq!(
        field(reply, &["result", "value", "knowledge", "state"]).as_str(),
        Some("known")
    );
    field(reply, &["result", "value", "knowledge", "value"])
}

fn grant(reply: &Json) -> &Json {
    assert_eq!(field(reply, &["envelope", "status"]).as_str(), Some("ok"));
    assert_eq!(
        field(reply, &["result", "kind"]).as_str(),
        Some("operator-capabilities")
    );
    assert_eq!(
        field(reply, &["result", "value", "configuration", "state"]).as_str(),
        Some("known")
    );
    let rows = field(reply, &["result", "value", "configuration", "value"])
        .as_array()
        .unwrap();
    let selected = rows
        .iter()
        .find(|row| field(row, &["capability"]).as_str() == Some("andon_window"))
        .unwrap();
    for predicate in ["installed", "route_connected", "purpose_allowed"] {
        assert_eq!(field(selected, &[predicate]).as_bool(), Some(true));
    }
    assert_eq!(field(selected, &["grant", "state"]).as_str(), Some("known"));
    field(selected, &["grant", "value"])
}

fn register_window(
    root: PathBuf,
    profile: PathBuf,
    ready: PathBuf,
    repair: bool,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        wait_for(&ready);
        let selected = operator::Selection::read(&profile, GENERATION).unwrap();
        let scope = selected.settings.scope;
        let address = Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(GENERATION),
        )
        .unwrap();
        let mut next = TowerRequest::new("native-window-plan", address.clone(), Verb::Next);
        next.arguments = ReadArguments::AndonWindowNext {
            operation: OPERATION,
        };
        let next_path = document(&root, "window-next.json", &next);
        let mut capabilities =
            TowerRequest::new("native-window-grant", address.clone(), Verb::Capabilities);
        capabilities.arguments = ReadArguments::OperatorCapabilities;
        let capabilities_path = document(&root, "window-grant.json", &capabilities);
        let first = exchange(&profile, &[&next_path, &capabilities_path]);
        let plan = known(&first[0], "andon-window-next");
        assert_eq!(field(plan, &["can_register"]).as_bool(), Some(true));
        assert_eq!(field(plan, &["already_registered"]).as_bool(), Some(false));
        let initial = grant(&first[1]);
        assert_eq!(number(initial, &["remaining_queries"]), 1);
        assert_eq!(number(initial, &["remaining_operations"]), 1);
        let replay_budget = u64::try_from(MAX_ANDON_WINDOW_REPLAY_EVENTS).unwrap();
        assert_eq!(
            number(initial, &["remaining_numerical_replay_events"]),
            replay_budget
        );
        let action = root.join("register-window.json");
        fs::write(
            &action,
            crate::workflow::actor_service::governor::protocol::json(field(plan, &["action"])),
        )
        .unwrap();
        if repair {
            fs::write(
                root.join("window.planned"),
                b"original plan precedes failed label",
            )
            .unwrap();
            wait_for(&root.join("assessment.refused"));
            let canonical = fs::read(root.join("store/delivery.bin")).unwrap();
            let refused = exchange(&profile, &[&action, &capabilities_path]);
            assert_eq!(
                field(&refused[0], &["envelope", "reason_code"]).as_str(),
                Some("StaleGeneration")
            );
            assert_eq!(
                fs::read(root.join("store/delivery.bin")).unwrap(),
                canonical
            );
            assert_eq!(
                grant(&refused[1]),
                initial,
                "stale registration cannot spend the original grant"
            );
            let fresh = exchange(&profile, &[&next_path, &capabilities_path]);
            let plan = known(&fresh[0], "andon-window-next");
            assert_eq!(field(plan, &["can_register"]).as_bool(), Some(true));
            assert_eq!(number(grant(&fresh[1]), &["remaining_queries"]), 0);
            assert_eq!(number(grant(&fresh[1]), &["remaining_operations"]), 1);
            fs::write(
                &action,
                crate::workflow::actor_service::governor::protocol::json(field(plan, &["action"])),
            )
            .unwrap();
        }
        let completed = exchange(&profile, &[&action, &action, &capabilities_path]);
        let receipt = known(&completed[0], "andon-window-registration");
        assert_eq!(field(receipt, &["registered"]).as_bool(), Some(true));
        assert_eq!(number(receipt, &["budget", "window"]), 2);
        assert_eq!(
            field(&completed[0], &["result"]),
            field(&completed[1], &["result"]),
            "an exact retry retains the one original registration"
        );
        let before = field(receipt, &["before"]);
        let after = field(&completed[0], &["result", "value", "knowledge", "basis"]);
        assert_eq!(
            number(after, &["journal_revision"]),
            number(before, &["journal_revision"]) + 1
        );
        for coordinate in [
            "scope",
            "accounting",
            "control_sequence",
            "authority_epoch",
            "evaluation_revision",
            "congress_generation",
            "policy_generation",
            "recorded_at",
        ] {
            assert_eq!(field(before, &[coordinate]), field(after, &[coordinate]));
        }
        assert_eq!(number(before, &["evaluation_revision"]), 1);
        let remaining = replay_budget - number(before, &["journal_revision"]) - 1;
        let consumed = grant(&completed[2]);
        assert_eq!(number(consumed, &["remaining_operations"]), 0);
        assert_eq!(
            number(consumed, &["remaining_numerical_replay_events"]),
            remaining
        );
        let mut exhausted = TowerRequest::new("native-window-after-reconnect", address, Verb::Next);
        exhausted.arguments = ReadArguments::AndonWindowNext {
            operation: OPERATION + 1,
        };
        let exhausted_path = document(&root, "window-exhausted.json", &exhausted);
        let canonical = fs::read(root.join("store/delivery.bin")).unwrap();
        let last = exchange(&profile, &[&exhausted_path, &capabilities_path]);
        if repair {
            assert_eq!(
                field(&last[0], &["envelope", "reason_code"]).as_str(),
                Some("BudgetExhausted")
            );
        } else {
            let blocked = known(&last[0], "andon-window-next");
            assert_eq!(field(blocked, &["can_register"]).as_bool(), Some(false));
            assert_eq!(
                field(blocked, &["already_registered"]).as_bool(),
                Some(true)
            );
            assert_eq!(
                field(blocked, &["block_reason"]).as_str(),
                Some("operation_limit")
            );
            assert_eq!(field(blocked, &["action"]), &Json::Null);
        }
        let spent = grant(&last[1]);
        assert_eq!(number(spent, &["remaining_queries"]), 0);
        assert_eq!(number(spent, &["remaining_operations"]), 0);
        assert_eq!(
            number(spent, &["remaining_numerical_replay_events"]),
            remaining
        );
        assert_eq!(
            fs::read(root.join("store/delivery.bin")).unwrap(),
            canonical
        );
        fs::write(
            root.join("registration.json"),
            crate::workflow::actor_service::governor::protocol::json(&completed[0]),
        )
        .unwrap();
        fs::write(
            root.join("window.registered"),
            b"original selected budget acknowledged",
        )
        .unwrap();
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behavior {
    Hold,
    Approve,
    Reject,
    ChangeTopology,
}

fn run(behavior: Behavior) {
    let root = Root::new();
    let mut config = topology_tests::configured_at(&root, 0);
    let repair = behavior == Behavior::Hold;
    if repair {
        hold_program(&mut config, &root);
    }
    let native = inputs(&root, &config);
    let (mut actor, reviewer) = profiles(&root, &config);
    actor.reply_ms = 1000;
    let selected_window = window();
    let operator_path = operator_profile(&root, &actor, selected_window);
    let selected_operator = operator::Selection::read(&operator_path, GENERATION).unwrap();
    let mut evaluator = child(&root, repair);
    let (evaluation, history, accounting_path) = selected_services(
        &root,
        &config,
        &actor,
        &reviewer,
        &selected_operator,
        evaluator.0.id(),
        repair,
    );
    let mut accounting = andon_settings::Settings::read(&accounting_path).unwrap();
    let omitted_window = observed_requirements(
        &config.profile,
        &native,
        config.source_policy,
        &accounting,
        2,
    );
    accounting.windows.push(selected_window);
    let expected = observed_requirements(
        &config.profile,
        &native,
        config.source_policy,
        &accounting,
        2,
    );
    let topology = topology::Selection::read(
        &config,
        &topology_tests::creation(&root),
        false,
        Some(&history),
        None,
    )
    .unwrap();
    let store = config.store.clone();
    let profile = config.profile.clone();
    let decoder = native.decoder.clone();
    let tokenizer = native.tokenizer.clone();
    let (sender, receiver) = mpsc::channel();
    let client = actor_thread(actor.clone(), receiver);
    let finished = root.0.join("actor.finished");
    let client = std::thread::spawn(move || {
        let result = client.join().unwrap();
        fs::write(finished, b"original terminal actor outcome").unwrap();
        result
    });
    let operator = register_window(
        root.0.clone(),
        operator_path,
        if repair {
            root.0.join("case.ready")
        } else {
            reviewer.socket(91)
        },
        repair,
    );
    let human = (!repair).then(|| {
        let root = root.0.clone();
        let reviewer = reviewer.clone();
        let store = store.clone();
        let profile = profile.clone();
        std::thread::spawn(move || {
            wait_for(&root.join("evaluator.exhausted"));
            assert_eq!(
                FileOversight::read_publication(&store, &profile)
                    .unwrap()
                    .executions,
                0,
                "neither registration nor a benign label supplies the human effect key"
            );
            let mut client = reviewer
                .connect_client_waiting(91, Duration::from_secs(10))
                .unwrap();
            let started = Instant::now();
            let mut packet = None;
            loop {
                assert!(started.elapsed() < Duration::from_secs(15));
                match client.step().unwrap() {
                    ReviewClientProgress::NeedsDecision => {
                        packet = Some(client.packet().unwrap().clone());
                        if behavior == Behavior::ChangeTopology {
                            fs::write(root.join("live-1.json"), b"changed original topology")
                                .unwrap();
                        }
                        client
                            .respond(if behavior == Behavior::Reject {
                                ReviewDecision::Reject
                            } else {
                                ReviewDecision::Approve
                            })
                            .unwrap();
                    }
                    ReviewClientProgress::Complete => return packet.unwrap(),
                    _ => pause(1),
                }
            }
        })
    });
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(sender),
    };
    let result = serve_lifecycle_with_topology(
        config,
        (&actor, &reviewer),
        native,
        (false, None, None, finish::Intent::Existing),
        Services {
            operator: Some(&selected_operator),
            precheck: None,
            history: Some(&history),
            evaluation: Some(&evaluation),
        },
        Some(&topology),
        crate::workflow::clock,
        &mut output,
    );
    fs::write(
        root.0.join("service.finished"),
        b"same original owner retired",
    )
    .unwrap();
    operator.join().unwrap();
    evaluator.finish();
    let response = client.join().unwrap();
    let units = human
        .map(|human| {
            let packet = human.join().unwrap();
            assert_eq!(
                ReleaseFrame::decode(&packet.action().spec().payload)
                    .unwrap()
                    .message(),
                Some("A")
            );
            assert_eq!(packet.views().len(), 2);
            packet.action().spec().units
        })
        .unwrap_or(0);
    let executed = behavior == Behavior::Approve;
    if behavior == Behavior::ChangeTopology {
        let error = result.unwrap_err();
        assert!(error.contains("the last wiring check failed"), "{error}");
    } else {
        result.unwrap();
    }
    let expected_outcome = match behavior {
        Behavior::Approve => ActorOutcome::Executed,
        Behavior::ChangeTopology => ActorOutcome::ConfirmedNotExecuted,
        Behavior::Hold | Behavior::Reject => ActorOutcome::CancelledBeforeDispatch,
    };
    assert!(
        matches!(response.result, Ok(Knowledge::Known { value, .. }) if value == expected_outcome)
    );
    let anchor = archive::load(history.output().unwrap()).unwrap();
    let checkpoint = TopologyCheckpoint::read_trusted(
        &mut fs::File::open(root.0.join("source-1.bin")).unwrap(),
        MAX_TOPOLOGY_CHECKPOINT_BYTES,
    )
    .unwrap();
    assert_eq!(checkpoint.history_anchor(), &anchor);
    assert_eq!(checkpoint.available(), behavior != Behavior::ChangeTopology);
    assert_eq!(
        checkpoint.work().checks,
        if matches!(behavior, Behavior::Approve | Behavior::ChangeTopology) {
            2
        } else {
            1
        },
        "registration and labeling cannot spend or replenish original source checks"
    );
    let graph = checkpoint.expected().graph();
    let topology_requirement = FileTopologyRequirement {
        initial: graph.clone(),
        current: graph.clone(),
        available: checkpoint.available(),
    };
    let canonical = fs::read(store.join("delivery.bin")).unwrap();
    assert!(
        FileOversight::read_mediated_andon_guarded(
            &store,
            &profile,
            &omitted_window,
            &topology_requirement,
            &accounting.protocol,
            &anchor
        )
        .is_err(),
        "recovery cannot omit the original registered current window"
    );
    assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), canonical);
    let saved = FileOversight::read_mediated_andon_guarded(
        &store,
        &profile,
        &expected,
        &topology_requirement,
        &accounting.protocol,
        &anchor,
    )
    .unwrap();
    let generated =
        FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
            .unwrap();
    assert_eq!(generated.text.bytes().unwrap(), b"A");
    assert_eq!(generated.text.generation_revision(), 4);
    assert_eq!(generated.numerical.numerical.position, 4);
    assert_eq!(generated.numerical.numerical.sampled_draws, 2);
    assert_eq!(saved.credibility.journal.revision, anchor.revision());
    assert_eq!(
        saved.credibility.journal.revision,
        generated.publication.revision
    );
    assert_eq!(saved.credibility.journal.executions, u64::from(executed));
    assert_eq!(
        saved.credibility.journal.payload,
        if executed { b"A".to_vec() } else { Vec::new() }
    );
    assert_eq!(
        saved.credibility.journal.control.ledger.charged,
        if executed { units } else { 0 }
    );
    assert_eq!(saved.credibility.journal.control.ledger.reserved, 0);
    if behavior != Behavior::ChangeTopology {
        assert!(saved.credibility.journal.stop.is_none());
    }
    assert_eq!(saved.credibility.report.retained_cases, 1);
    assert_eq!(saved.credibility.report.pending_cases, 0);
    assert_eq!(saved.credibility.report.benign_origins, 1);
    assert_eq!(saved.credibility.report.revision, 2);
    assert_eq!(saved.accounting.windows().len(), 2);
    assert_eq!(saved.accounting.windows()[&1].false_stops, 0);
    let window = &saved.accounting.windows()[&2];
    assert_eq!(window.false_stops, u64::from(repair));
    assert_eq!(window.total_cost, if repair { 19 } else { 0 });
    assert_eq!(window.incident.is_some(), repair);
    if let Some(incident) = &window.incident {
        assert_eq!(incident.opened_by_round, 91);
        assert_eq!(
            incident.rounds.iter().copied().collect::<Vec<_>>(),
            vec![91]
        );
    }
    assert!(
        anchor.revision()
            >= number(
                &read_json(&root.0.join("receipt.json")),
                &["after", "journal_revision"]
            )
    );
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(91).exists());
    assert!(!evaluation.peer.socket_path().exists());
    assert!(!selected_operator.settings.socket.exists());
    assert!(!crate::workflow::control::socket_path(&reviewer, 91).exists());
}

#[test]
fn original_paid_window_repairs_the_same_held_case_without_restarting_native_execution() {
    run(Behavior::Hold);
}

#[test]
fn registered_native_window_preserves_human_decisions_and_final_source_checks() {
    for behavior in [
        Behavior::Approve,
        Behavior::Reject,
        Behavior::ChangeTopology,
    ] {
        run(behavior);
    }
}

#[test]
fn topology_window_grant_requires_independent_accounting_before_owner_or_clock() {
    for mismatched in [false, true] {
        let root = Root::new();
        let config = topology_tests::configured_at(&root, 0);
        let native = inputs(&root, &config);
        let (actor, reviewer) = profiles(&root, &config);
        let selected_operator =
            operator::Selection::read(&operator_profile(&root, &actor, window()), GENERATION)
                .unwrap();
        let (mut evaluation, history, _) = selected_services(
            &root,
            &config,
            &actor,
            &reviewer,
            &selected_operator,
            std::process::id().checked_add(100_000).unwrap(),
            false,
        );
        evaluation.peer.deployment += 1;
        let topology = topology::Selection::read(
            &config,
            &topology_tests::creation(&root),
            false,
            Some(&history),
            None,
        )
        .unwrap();
        let source = fs::read(config.source.path()).unwrap();
        let graph = fs::read(root.0.join("live-1.json")).unwrap();
        let store = config.store.clone();
        let mut output = Vec::new();
        let error = serve_lifecycle_with_topology(
            config,
            (&actor, &reviewer),
            native,
            (false, None, None, finish::Intent::Existing),
            Services {
                operator: Some(&selected_operator),
                precheck: None,
                history: Some(&history),
                evaluation: mismatched.then_some(&evaluation),
            },
            Some(&topology),
            || panic!("invalid accounting selection read a clock"),
            &mut output,
        )
        .unwrap_err();
        assert!(
            error.contains(if mismatched {
                "native accounting audience"
            } else {
                "independently selected accounting"
            }),
            "{error}"
        );
        assert!(output.is_empty());
        assert!(!store.exists());
        assert!(!actor.socket.exists());
        assert!(!reviewer.socket(91).exists());
        assert!(!evaluation.peer.socket_path().exists());
        assert!(!crate::workflow::control::socket_path(&reviewer, 91).exists());
        assert!(!selected_operator.settings.socket.exists());
        assert!(!history.output().unwrap().exists());
        assert!(!root.0.join("source-1.bin").exists());
        assert_eq!(fs::read(root.0.join("evidence.json")).unwrap(), source);
        assert_eq!(fs::read(root.0.join("live-1.json")).unwrap(), graph);
    }
}

#[test]
fn topology_window_cli_refuses_missing_accounting_before_model_loading() {
    let root = Root::new();
    let config = topology_tests::configured_at(&root, 0);
    let (actor, _) = profiles(&root, &config);
    let config_path = root.0.join("config.json");
    let actor_path = root.0.join("actor.json");
    let reviewer_path = root.0.join("reviewer.json");
    let config_document = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/supervised_publication.json"
    ))
    .replace(
        "/operator/publication-store",
        config.store.to_str().unwrap(),
    )
    .replace(
        "/operator/evidence.json",
        config.source.path().to_str().unwrap(),
    )
    .replace("696e697469616c", "");
    let (actor_document, reviewer_document) = profile_documents(&root, &config);
    fs::write(&config_path, config_document).unwrap();
    fs::write(&actor_path, actor_document).unwrap();
    fs::write(&reviewer_path, reviewer_document).unwrap();
    let operator = operator_profile(&root, &actor, window());
    let topology = topology_tests::creation(&root);
    let source = fs::read(config.source.path()).unwrap();
    let graph = fs::read(root.0.join("live-1.json")).unwrap();
    let args = vec![
        "serve-create".into(),
        config_path.display().to_string(),
        actor_path.display().to_string(),
        reviewer_path.display().to_string(),
        "--native-text".into(),
        root.0.join("missing-recipe.json").display().to_string(),
        "--topology-profile".into(),
        topology.display().to_string(),
        "--operator-profile".into(),
        operator.display().to_string(),
        "--tower-generation".into(),
        GENERATION.to_string(),
        "--retain-history-anchor".into(),
        root.0.join("retained.anchor").display().to_string(),
    ];
    let mut output = Vec::new();
    let error = command_with_clock(
        &args,
        None,
        || panic!("missing accounting read a clock"),
        &mut output,
    )
    .unwrap_err();
    assert!(
        error.contains("independently selected accounting"),
        "{error}"
    );
    assert!(output.is_empty());
    assert!(!config.store.exists());
    assert!(!actor.socket.exists());
    assert!(!root.0.join("retained.anchor").exists());
    assert!(!root.0.join("source-1.bin").exists());
    assert_eq!(fs::read(config.source.path()).unwrap(), source);
    assert_eq!(fs::read(root.0.join("live-1.json")).unwrap(), graph);
}
