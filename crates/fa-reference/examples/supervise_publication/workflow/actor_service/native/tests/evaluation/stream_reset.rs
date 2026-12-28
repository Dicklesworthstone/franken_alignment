//! Original native capture/reset with independently authenticated evaluation.
//! Synthetic weights and votes exercise real custody/accounting, not calibration.
use super::recovery::Original;
use super::*;
use crate::workflow::actor_service::operator::Settings as OperatorSettings;
use fa_reference::action::consequence::{
    activation::tensor::kv::decoder::{DecoderBudget, MAX_DECODER_PRODUCTS},
    delivery::persistent::{
        observed::narrowing::FileAuthorityNarrowRequest,
        requests::actor::{
            FileStreamResetBasis, FileStreamResetRequest, FileStreamResetSelection,
            MAX_STREAM_RESET_REPLAY_EVENTS,
        },
    },
    gate::{
        ReviewBinding,
        containment::{ActorState, RestartGrade},
    },
};
use fa_reference::action::{ResolvedTarget, Scope};
use fa_reference::address_resolver::{Address, Noun};
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, encode_request};

const CHECKPOINT: u64 = 300;
const RESET: u64 = 1701;
const REGISTRATION: u64 = 41;
const PEER_TEST: &str = "workflow::actor_service::native::tests::evaluation_tests::stream_reset::reset_evaluator_process";
const PEER_PHASE: &str = "FA_NATIVE_RESET_EVALUATOR_PHASE";
const HOLD_TEST: &str = "workflow::actor_service::native::tests::evaluation_tests::stream_reset::reset_hold_helper_process";
const HOLD_EPOCH: &str = "FA_NATIVE_RESET_HOLD_EPOCH";

fn reset_config(root: &Root) -> Config {
    let mut config = configured(root);
    config.profile.delivery.total = 4096;
    let actor = &config.profile.delivery.actor;
    let mut profile = actor.profile();
    profile.grade = RestartGrade::FunctionalRestart;
    config.profile.delivery.actor = ActorState::new(
        profile,
        actor.tokens().to_vec(),
        actor.cache().to_vec(),
        actor.sampler().to_vec(),
        actor.next_position(),
    )
    .unwrap();
    let epoch = if config.store.exists() {
        FileOversight::read_publication(&config.store, &config.profile)
            .unwrap()
            .control
            .ledger
            .epoch
            + 1
    } else {
        0
    };
    config.programs = native_programs_at_epoch(root, epoch);
    config
}

fn reset_peer(root: &Root, phase: &str) -> EvaluatorChild {
    EvaluatorChild(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", PEER_TEST, "--nocapture"])
            .env(CHILD_ROOT, &root.0)
            .env(PEER_PHASE, phase)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    )
}

fn peer_limit(root: &Root, candidates: u64) {
    let path = root.0.join("evaluator.json");
    let original = fs::read_to_string(&path).unwrap();
    let selected = original.replace(
        "\"candidate_limit\":2",
        &format!("\"candidate_limit\":{candidates}"),
    );
    assert!(candidates == 2 || selected != original);
    fs::write(path, selected).unwrap();
}

fn set_output(args: &mut [String], output: &Path) {
    let at = args
        .iter()
        .position(|arg| arg == "--retain-history-anchor")
        .unwrap();
    args[at + 1] = output.display().to_string();
}

fn select_evaluation(
    config: &Config,
    actor: &Profile,
    reviewer: &PeerProfile,
    args: &[String],
    open: bool,
    operator: Option<&operator::Selection>,
) -> (evaluation::Selection, anchors::Selection) {
    let (args, options) = evaluation::take_options(args).unwrap();
    let (_, history) = anchors::take_options(&args).unwrap();
    let history = history.admit(config, open).unwrap().unwrap();
    let evaluation = options
        .unwrap()
        .read((config, actor, reviewer), (operator, None, Some(&history)))
        .unwrap();
    evaluation
        .check(
            config,
            actor,
            reviewer,
            (operator, None, Some(&history)),
            (open, None, None),
        )
        .unwrap();
    (evaluation, history)
}

fn actor_at(
    root: &Root,
    phase: &str,
    actor: Profile,
    receiver: mpsc::Receiver<Vec<u8>>,
) -> std::thread::JoinHandle<WireResponse> {
    let client = actor_thread(actor, receiver);
    let marker = root.0.join(format!("{phase}.actor.finished"));
    std::thread::spawn(move || {
        let response = client.join().unwrap();
        fs::write(marker, b"original terminal actor result").unwrap();
        response
    })
}

fn human_at(
    reviewer: PeerProfile,
    request: u64,
    config: &Config,
    executions: u64,
    approve: bool,
) -> std::thread::JoinHandle<ReviewPacket> {
    let store = config.store.clone();
    let profile = config.profile.clone();
    std::thread::spawn(move || {
        wait_for(&reviewer.socket(request));
        let mut client = reviewer
            .connect_client_waiting(request, Duration::from_secs(10))
            .unwrap();
        let started = Instant::now();
        let mut packet = None;
        loop {
            assert!(started.elapsed() < Duration::from_secs(30));
            match client.step().unwrap() {
                ReviewClientProgress::NeedsDecision => {
                    assert_eq!(
                        FileOversight::read_publication(&store, &profile)
                            .unwrap()
                            .executions,
                        executions,
                        "reset never substitutes for the human effect key"
                    );
                    packet = Some(client.packet().unwrap().clone());
                    client
                        .respond(if approve {
                            ReviewDecision::Approve
                        } else {
                            ReviewDecision::Reject
                        })
                        .unwrap();
                }
                ReviewClientProgress::Complete => return packet.unwrap(),
                _ => pause(1),
            }
        }
    })
}

fn was_executed(response: &WireResponse) -> bool {
    matches!(
        response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    )
}

fn original(root: &Root, accounting: PathBuf, anchor: PathBuf) -> Original {
    let config = reset_config(root);
    let native = inputs(root, &config);
    let before = FileOversight::read_publication(&config.store, &config.profile).unwrap();
    assert_eq!(archive::load(&anchor).unwrap().revision(), before.revision);
    Original {
        config,
        native,
        accounting,
        anchor,
        before,
    }
}

fn case_from_peer(root: &Path, phase: &str, round: u64) -> Json {
    let profile = root.join("evaluator.json");
    let mut observation = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-case".into(),
            profile.display().to_string(),
            round.to_string(),
        ],
        &mut observation,
    )
    .unwrap();
    let case = strict_json::parse(&observation, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(
        field(&case, &["knowledge", "state"]).as_str(),
        Some("known")
    );
    assert_eq!(field(&case, &["effect_authority"]).as_bool(), Some(false));
    assert_eq!(number(&case, &["knowledge", "value", "round"]), round);
    fs::write(root.join(format!("{phase}-{round}.case.json")), observation).unwrap();
    case
}

fn assess_from_peer(root: &Path, phase: &str, round: u64) {
    let case = case_from_peer(root, phase, round);
    let value = field(&case, &["knowledge", "value"]);
    let assessment = format!(
        r#"{{"schema_version":"fa.native-assessment/1","round":{round},"attempt":{},
          "policy_generation":{},"congress_generation":{},
          "case_evidence_root_hex":"{}","expected_evaluation_revision":{},
          "origin":{round},"evidence_id_hex":"{round:064x}","truth":"benign"}}"#,
        number(value, &["attempt"]),
        number(value, &["policy_generation"]),
        number(value, &["congress_generation"]),
        field(value, &["case_evidence_root_hex"]).as_str().unwrap(),
        number(&case, &["knowledge", "basis", "evaluation_revision"]),
    );
    let path = root.join(format!("{phase}-{round}.assessment.json"));
    fs::write(&path, assessment).unwrap();
    let mut response = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-assess".into(),
            root.join("evaluator.json").display().to_string(),
            path.display().to_string(),
        ],
        &mut response,
    )
    .unwrap();
    let receipt = strict_json::parse(&response, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(field(&receipt, &["status"]).as_str(), Some("applied"));
    for coordinate in ["control_sequence", "authority_epoch"] {
        assert_eq!(
            field(&receipt, &["before", coordinate]),
            field(&receipt, &["after", coordinate])
        );
    }
    assert_eq!(
        number(&receipt, &["after", "evaluation_revision"]),
        number(&receipt, &["before", "evaluation_revision"]) + 1
    );
    assert_eq!(
        number(&receipt, &["after", "journal_revision"]),
        number(&receipt, &["before", "journal_revision"]) + 2
    );
    fs::write(root.join(format!("{phase}-{round}.receipt.json")), response).unwrap();
}

#[test]
fn reset_evaluator_process() {
    let Ok(phase) = std::env::var(PEER_PHASE) else {
        return;
    };
    let root = PathBuf::from(std::env::var(CHILD_ROOT).unwrap());
    wait_for(&root.join(format!("{phase}.actor.finished")));
    let settings = evaluator::Settings::read(&root.join("evaluator.json")).unwrap();
    assert_eq!(settings.evaluator.pid, Some(std::process::id()));
    assert_ne!(settings.supervisor.pid, Some(std::process::id()));
    match phase.as_str() {
        "seed" => {
            case_from_peer(&root, &phase, 91);
        }
        "incident" => assess_from_peer(&root, &phase, 92),
        "reset" => {
            // Late labels use original evidence, including the pre-reset case
            // that remained pending through the incident and fresh reset.
            fs::remove_file(root.join("evidence.json")).unwrap();
            fs::remove_file(root.join("model.safetensors")).unwrap();
            assess_from_peer(&root, &phase, 91);
            assess_from_peer(&root, &phase, 93);
        }
        other => panic!("unknown independently selected evaluator phase {other}"),
    }
}

#[test]
fn reset_hold_helper_process() {
    let Ok(epoch) = std::env::var(HOLD_EPOCH) else {
        return;
    };
    let epoch = epoch.parse::<u64>().unwrap();
    let config = Config::decode(include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/supervised_publication.json",
    )))
    .unwrap();
    let mut client = HelperClient::from_process_stdin(
        config.profile.committee.members()["alpha"].profile_at(epoch),
    )
    .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(30));
        client.step().unwrap();
        if client.phase() == ClientPhase::NeedsInference {
            let input = client.input().unwrap();
            assert_eq!(input.member(), "alpha");
            assert!(
                input
                    .actual_input()
                    .submitted_bytes()
                    .windows(b"review this fixture: alpha".len())
                    .any(|bytes| bytes == b"review this fixture: alpha")
            );
            client
                .respond(Verdict::Hold, b"actual held incident before reset")
                .unwrap();
        }
        if client.phase() == ClientPhase::ReplySent {
            return;
        }
        pause(1);
    }
}

fn hold_at(config: &mut Config, root: &Root, epoch: u64) {
    config.programs.insert(
        "alpha".into(),
        HelperProgram::new(
            std::env::current_exe().unwrap(),
            root.0.clone(),
            vec!["--exact".into(), HOLD_TEST.into(), "--nocapture".into()],
            BTreeMap::from([(
                OsString::from(HOLD_EPOCH),
                OsString::from(epoch.to_string()),
            )]),
        )
        .unwrap(),
    );
}

fn seed_capture(root: &Root) -> (Original, ReviewPacket) {
    let config = reset_config(root);
    let native = inputs(root, &config);
    let (actor, reviewer) = profiles(root, &config);
    let mut child = reset_peer(root, "seed");
    let accounting = accounting_file(root);
    let peer = peer_file(root, &actor, child.0.id());
    peer_limit(root, 1); // discovery only; keep the original case unassessed
    let mut arguments = args(root, &accounting, &peer);
    let anchor = root.0.join("captured.anchor");
    set_output(&mut arguments, &anchor);
    let (evaluation, history) =
        select_evaluation(&config, &actor, &reviewer, &arguments, false, None);
    let (sender, receiver) = mpsc::channel();
    let client = actor_at(root, "seed", actor.clone(), receiver);
    let human = human_at(reviewer.clone(), actor.request, &config, 0, true);
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(sender),
    };
    let capture = live_reset::Capture {
        checkpoint: CHECKPOINT,
        max_replay_events: MAX_STREAM_RESET_REPLAY_EVENTS,
    };
    let result = serve_lifecycle_with_checkpoint_capture(
        config,
        (&actor, &reviewer),
        native,
        (false, None, None, finish::Intent::Existing),
        Services {
            operator: None,
            precheck: None,
            history: Some(&history),
            evaluation: Some(&evaluation),
        },
        None,
        Some(&capture),
        crate::workflow::clock,
        &mut output,
    );
    assert!(
        result.is_ok(),
        "evaluated confirmed capture failed: {result:?}"
    );
    child.finish();
    assert!(was_executed(&client.join().unwrap()));
    let packet = human.join().unwrap();
    assert_eq!(
        ReleaseFrame::decode(&packet.action().spec().payload)
            .unwrap()
            .message(),
        Some("A")
    );
    assert_eq!(
        number(
            &read_json(&root.0.join("seed-91.case.json")),
            &["knowledge", "basis", "evaluation_revision"]
        ),
        1
    );
    (original(root, accounting, anchor), packet)
}

struct Incident {
    first_sequence: u64,
    target: ResolvedTarget,
    draws: u64,
    products: u64,
}

fn narrow_incident(root: &Root, mut original: Original) -> (Original, u64) {
    let settings = andon_settings::Settings::read(&original.accounting).unwrap();
    let expected = observed_requirements(
        &original.config.profile,
        &original.native,
        original.config.source_policy,
        &settings,
        1,
    );
    let anchor = archive::load(&original.anchor).unwrap();
    let selected = bootstrap::selection(&original.config, &original.native, None).unwrap();
    let (mut host, roles) =
        FileOversight::open_andon_guarded_generated_text_stream_from_source_anchored(
            &original.config.store,
            original.config.profile.clone(),
            &expected,
            &original.native.decoder,
            &original.native.tokenizer,
            selected,
            &settings.protocol,
            &anchor,
        )
        .unwrap();
    let saved = host.decoder_stream_checkpoint(CHECKPOINT).unwrap();
    let target = host.stream_snapshot().unwrap().confirmed_target;
    let control = host.inspect().control;
    let request =
        FileAuthorityNarrowRequest::new(1601, control.sequence, control.ledger.epoch, vec![target])
            .unwrap();
    host.narrow_authority(host.revision(), request).unwrap();
    let sequence = host.inspect().control.sequence;
    assert!(sequence > saved.info().control_sequence);
    original.anchor = root.0.join("narrowed.anchor");
    archive::export_acknowledged(&host.history_anchor().unwrap(), &original.anchor).unwrap();
    original.before = host.inspect();
    drop(roles);
    drop(host);
    (original, sequence)
}

fn held_incident(root: &Root, original: Original) -> (Original, Incident) {
    let (mut original, first_sequence) = narrow_incident(root, original);
    let epoch = original.before.control.ledger.epoch + 1;
    original.config.programs = native_programs_at_epoch(root, epoch);
    hold_at(&mut original.config, root, epoch);
    original.native.generation = 8;
    let mut child = reset_peer(root, "incident");
    let mut arguments = recovery::recovery_args(root, &original, child.0.id());
    let anchor = root.0.join("incident.anchor");
    set_output(&mut arguments, &anchor);
    let (mut actor, reviewer) = profiles(root, &original.config);
    actor.request = 92;
    let (evaluation, history) =
        select_evaluation(&original.config, &actor, &reviewer, &arguments, true, None);
    let (sender, receiver) = mpsc::channel();
    let client = actor_at(root, "incident", actor.clone(), receiver);
    let accounting = original.accounting.clone();
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(sender),
    };
    let result = serve_lifecycle_with_evaluation(
        original.config,
        (&actor, &reviewer),
        original.native,
        (true, None, None, finish::Intent::Continue(91)),
        Services {
            operator: None,
            precheck: None,
            history: Some(&history),
            evaluation: Some(&evaluation),
        },
        crate::workflow::clock,
        &mut output,
    );
    assert!(
        result.is_ok(),
        "actual pre-reset held case failed: {result:?}"
    );
    child.finish();
    let response = client.join().unwrap();
    assert!(matches!(
        response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        })
    ));
    assert!(
        !reviewer.socket(92).exists(),
        "held incident never obtains a human key"
    );
    let original = self::original(root, accounting, anchor);
    let settings = andon_settings::Settings::read(&original.accounting).unwrap();
    let expected = observed_requirements(
        &original.config.profile,
        &original.native,
        original.config.source_policy,
        &settings,
        3,
    );
    let retained = archive::load(&original.anchor).unwrap();
    let saved = FileOversight::read_andon_guarded(
        &original.config.store,
        &original.config.profile,
        &expected,
        &settings.protocol,
        &retained,
    )
    .unwrap();
    assert_eq!(saved.credibility.report.revision, 3);
    assert_eq!(saved.credibility.report.retained_cases, 2);
    assert_eq!(saved.credibility.report.pending_cases, 1);
    assert_eq!(saved.credibility.report.benign_origins, 1);
    assert_eq!(saved.accounting.windows()[&1].false_stops, 1);
    assert_eq!(saved.accounting.windows()[&1].total_cost, 7);
    assert!(saved.accounting.windows()[&1].incident.is_some());
    let stream = FileOversight::read_stream_publication(
        &original.config.store,
        &original.config.profile,
        original.native.stream,
    )
    .unwrap();
    assert_eq!(stream.confirmed.messages().collect::<Vec<_>>(), vec!["A"]);
    assert_eq!(stream.confirmed, stream.published);
    let numerical = FileOversight::read_decoder_text_progress(
        &original.config.store,
        &original.config.profile,
        &original.native.decoder,
        &original.native.tokenizer,
        8,
    )
    .unwrap();
    assert!(numerical.text.is_complete());
    let incident = Incident {
        first_sequence,
        target: stream.confirmed_target,
        draws: numerical.numerical.numerical.sampled_draws,
        products: numerical
            .numerical
            .numerical
            .numerical
            .scalar_products()
            .unwrap(),
    };
    // The next invocation independently selects the acknowledged accounting
    // floor, not whichever labels a weaker recovery could happen to find.
    let text = fs::read_to_string(&original.accounting).unwrap();
    let raised = text.replace(
        "\"minimum_evaluation_revision\": 0",
        "\"minimum_evaluation_revision\": 3",
    );
    assert_ne!(text, raised);
    fs::write(&original.accounting, raised).unwrap();
    (original, incident)
}

fn reset_operator(root: &Root, actor: &Profile, draws: u64) -> operator::Selection {
    let s = actor.scope;
    let identity = actor.supervisor;
    let text = format!(
        r#"{{"schema":"fa.tower-operator-service/1",
      "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
      "socket":"{}/operator.sock",
      "supervisor":{{"uid":{},"gid":{},"pid":{}}},
      "operator":{{"uid":{},"gid":{},"pid":{}}},
      "candidate_limit":4,"connection_limit":4,"exchange_limit":256,
      "runtime_ms":15000,"poll_ms":1,"inspection_queries":0,
      "explanation_queries":0,"explanation_replay_events":0,"explanation_disclosure":"none",
      "stream_reset":{{"checkpoint":{CHECKPOINT},"pause_after_sampled_draws":{draws},
        "queries":128,"operations":1,"max_replay_events":{MAX_STREAM_RESET_REPLAY_EVENTS},
        "numerical_replay_events":{MAX_STREAM_RESET_REPLAY_EVENTS},
        "max_reset_budget":{{"backend":"native_decoder","scalar_products":{MAX_DECODER_PRODUCTS}}},
        "authority":"reset_original_native_stream"}}}}"#,
        s.tenant,
        s.principal,
        s.run,
        s.branch,
        s.authority,
        root.0.display(),
        identity.uid(),
        identity.gid(),
        identity.pid().unwrap(),
        identity.uid(),
        identity.gid(),
        identity.pid().unwrap(),
    );
    operator::Selection::new_stream_reset(
        OperatorSettings::decode(text.as_bytes()).unwrap(),
        REGISTRATION,
    )
    .unwrap()
}

fn exchange(socket: &mut UnixStream, request: &TowerRequest) -> Json {
    let mut bytes = encode_request(request).unwrap().into_bytes();
    bytes.push(b'\n');
    socket.write_all(&bytes).unwrap();
    let mut response = Vec::new();
    loop {
        let mut byte = [0; 1];
        socket.read_exact(&mut byte).unwrap();
        response.push(byte[0]);
        assert!(response.len() <= 256 * 1024);
        if byte[0] == b'\n' {
            break;
        }
    }
    strict_json::parse(&response, KNOWLEDGE_JSON_LIMITS).unwrap()
}

fn reset_client(
    settings: OperatorSettings,
    scope: Scope,
    incident: &Incident,
) -> std::thread::JoinHandle<Json> {
    let selection = FileStreamResetSelection::new(
        CHECKPOINT,
        incident.first_sequence,
        ReviewBinding {
            round: RESET,
            reducer_generation: 1,
            evidence_root: [7; 32],
        },
        vec![incident.target],
        DecoderBudget {
            scalar_products: MAX_DECODER_PRODUCTS,
        },
    )
    .unwrap();
    std::thread::spawn(move || {
        wait_for(&settings.socket);
        let mut socket = crate::test_directory::connect(&settings.socket);
        settings.supervisor.verify(&socket).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        socket
            .set_write_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let address = Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(REGISTRATION),
        )
        .unwrap();
        let mut next =
            TowerRequest::new("evaluated-native-reset-plan", address.clone(), Verb::Next);
        next.arguments = ReadArguments::StreamResetNext {
            operation: RESET,
            selection: selection.clone(),
        };
        let mut action = None;
        for _ in 0..64 {
            let plan = exchange(&mut socket, &next);
            let value = field(&plan, &["result", "value", "knowledge", "value"]);
            if field(value, &["can_reset"]).as_bool() == Some(true) {
                let basis = field(&plan, &["result", "value", "knowledge", "basis"]);
                let recorded_at = match field(basis, &["recorded_at"]) {
                    Json::Null => None,
                    tick => Some(ElapsedTick(tick.as_str().unwrap().parse().unwrap())),
                };
                let request = FileStreamResetRequest::new(
                    RESET,
                    FileStreamResetBasis {
                        scope,
                        journal_revision: number(basis, &["journal_revision"]),
                        control_sequence: number(basis, &["control_sequence"]),
                        actor_revision: number(basis, &["actor_revision"]),
                        authority_epoch: number(basis, &["authority_epoch"]),
                        recorded_at,
                    },
                    selection.clone(),
                )
                .unwrap();
                let mut reset = TowerRequest::new(
                    "evaluated-native-reset-original",
                    address.clone(),
                    Verb::Reset,
                );
                reset.idempotency_key = Some(RESET.to_string());
                reset.arguments = ReadArguments::StreamReset { request };
                action = Some(reset);
                break;
            }
            assert_eq!(
                field(value, &["block_reason"]).as_str(),
                Some("outside_opportunity")
            );
            pause(1);
        }
        let action = action.expect("original evaluated native reset opportunity");

        // Explicit polls reuse the same immutable request and original grant.
        for _ in 0..64 {
            let receipt = exchange(&mut socket, &action);
            let value = field(&receipt, &["result", "value", "knowledge", "value"]);
            let phase = field(value, &["phase"]).as_str().unwrap();
            assert!(!matches!(
                phase,
                "preparing_intent" | "intent_ready" | "begun" | "failed"
            ));
            if phase == "completed" {
                assert_eq!(
                    field(value, &["completion", "control", "restored"]).as_bool(),
                    Some(true)
                );
                assert_eq!(
                    number(value, &["completion", "control", "incident_count"]),
                    1
                );
                assert_eq!(
                    number(value, &["completion", "control", "refunded_units"]),
                    0
                );
                return receipt;
            }
            pause(1);
        }
        panic!("original evaluated native reset did not complete");
    })
}

#[test]
fn evaluated_reset_preserves_paid_incidents_and_original_cases_through_fresh_human_review() {
    for approve in [false, true] {
        let root = Root::new();
        let (seed, first) = seed_capture(&root);
        let captured_anchor = fs::read(&seed.anchor).unwrap();
        let (mut original, incident) = held_incident(&root, seed);
        let epoch = original.before.control.ledger.epoch + 2;
        original.config.programs = native_programs_at_epoch(&root, epoch);
        original.native.generation = 9;
        let mut child = reset_peer(&root, "reset");
        let mut arguments = recovery::recovery_args(&root, &original, child.0.id());
        peer_limit(&root, 4);
        set_output(&mut arguments, &root.0.join("reset.anchor"));
        let (mut actor, reviewer) = profiles(&root, &original.config);
        actor.request = 93;
        let selected = reset_operator(&root, &actor, incident.draws);
        let (evaluation, history) = select_evaluation(
            &original.config,
            &actor,
            &reviewer,
            &arguments,
            true,
            Some(&selected),
        );
        let source = bootstrap::selection(&original.config, &original.native, None).unwrap();
        let expected = evaluation
            .recovery_requirements(&original.config, &original.native, &source)
            .unwrap();
        let accounting = andon_settings::Settings::read(&original.accounting).unwrap();
        let old_anchor = fs::read(&original.anchor).unwrap();
        let old_path = original.anchor.clone();
        let store = original.config.store.clone();
        let profile = original.config.profile.clone();
        let stream = original.native.stream;
        let decoder = original.native.decoder.clone();
        let tokenizer = original.native.tokenizer.clone();

        let operator = reset_client(selected.settings.clone(), actor.scope, &incident);
        let (sender, receiver) = mpsc::channel();
        let client = actor_at(&root, "reset", actor.clone(), receiver);
        let human = human_at(
            reviewer.clone(),
            actor.request,
            &original.config,
            1,
            approve,
        );
        let mut output = ReferenceOutput {
            bytes: Vec::new(),
            sender: Some(sender),
        };
        let result = serve_lifecycle_with_checkpoint_capture(
            original.config,
            (&actor, &reviewer),
            original.native,
            (
                true,
                None,
                None,
                finish::Intent::AfterStreamReset(CHECKPOINT),
            ),
            Services {
                operator: Some(&selected),
                precheck: None,
                history: Some(&history),
                evaluation: Some(&evaluation),
            },
            None,
            None,
            crate::workflow::clock,
            &mut output,
        );
        assert!(
            result.is_ok(),
            "evaluated same-owner reset failed: {result:?}"
        );
        let receipt = operator.join().unwrap();
        child.finish();
        assert_eq!(was_executed(&client.join().unwrap()), approve);
        let second = human.join().unwrap();
        assert_eq!(second.action().spec().policy_epoch, epoch);
        let frame = ReleaseFrame::decode(&second.action().spec().payload).unwrap();
        assert_eq!(frame.prior_messages(), &["A"]);
        assert_eq!(frame.message(), Some("A"));
        assert_eq!(
            number(
                &receipt,
                &[
                    "result",
                    "value",
                    "knowledge",
                    "value",
                    "completion",
                    "control",
                    "incident_count"
                ]
            ),
            1
        );

        let retained = archive::load(history.output().unwrap()).unwrap();
        let saved = FileOversight::read_andon_guarded(
            &store,
            &profile,
            &expected,
            &accounting.protocol,
            &retained,
        )
        .unwrap();
        assert_eq!(saved.credibility.report.revision, 6);
        assert_eq!(saved.credibility.report.retained_cases, 3);
        assert_eq!(saved.credibility.report.pending_cases, 0);
        assert_eq!(saved.credibility.report.benign_origins, 3);
        assert_eq!(saved.accounting.windows()[&1].false_stops, 1);
        assert_eq!(saved.accounting.windows()[&1].total_cost, 7);
        let paid_incident = saved.accounting.windows()[&1].incident.as_ref().unwrap();
        assert_eq!(paid_incident.opened_by_round, 92);
        assert_eq!(
            paid_incident.rounds.iter().copied().collect::<Vec<_>>(),
            vec![92]
        );
        assert!(saved.credibility.journal.stop.is_none());
        assert_eq!(saved.credibility.journal.control.ledger.epoch, epoch);
        assert_eq!(saved.credibility.journal.executions, 1 + u64::from(approve));
        assert_eq!(saved.credibility.journal.control.ledger.reserved, 0);
        assert_eq!(
            saved.credibility.journal.control.ledger.charged,
            first.action().spec().units
                + if approve {
                    second.action().spec().units
                } else {
                    0
                }
        );

        let audience = FileOversight::read_stream_publication(&store, &profile, stream).unwrap();
        assert_eq!(
            audience.confirmed.messages().collect::<Vec<_>>(),
            if approve { vec!["A", "A"] } else { vec!["A"] }
        );
        assert_eq!(audience.confirmed, audience.published);
        let progress =
            FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 9)
                .unwrap();
        assert_eq!(progress.text.command().position(), 4);
        assert_eq!(progress.numerical.numerical.position, 8);
        assert!(
            progress
                .numerical
                .numerical
                .numerical
                .scalar_products()
                .unwrap()
                > incident.products
        );
        let seed_case = read_json(&root.0.join("seed-91.case.json"));
        let late_case = read_json(&root.0.join("reset-91.case.json"));
        for name in [
            "round",
            "attempt",
            "policy_generation",
            "congress_generation",
            "case_evidence_root_hex",
        ] {
            assert_eq!(
                field(&seed_case, &["knowledge", "value", name]),
                field(&late_case, &["knowledge", "value", name]),
                "old case changed across reset"
            );
        }
        assert_eq!(
            fs::read(root.0.join("captured.anchor")).unwrap(),
            captured_anchor
        );
        assert_eq!(fs::read(old_path).unwrap(), old_anchor);
        assert!(!root.0.join("evidence.json").exists());
        assert!(!root.0.join("model.safetensors").exists());
        assert_eq!(retained.revision(), saved.credibility.journal.revision);
        assert!(!actor.socket.exists());
        assert!(!evaluation.peer.socket_path().exists());
        assert_eq!(
            std::str::from_utf8(&output.bytes).unwrap().lines().count(),
            1
        );
    }
}

fn capture_refusal(hold: bool, approve: bool, replay_limit: usize, partial: bool) {
    let root = Root::new();
    let mut config = reset_config(&root);
    if hold {
        hold_program(&mut config, &root);
    }
    let native = inputs(&root, &config);
    let (actor, reviewer) = profiles(&root, &config);
    let mut child = EvaluatorChild::start(&root, if partial { "partial" } else { "assess" });
    let (evaluation, history, accounting_path) = selected(&root, &config, &actor, child.0.id());
    let accounting = andon_settings::Settings::read(&accounting_path).unwrap();
    let expected = observed_requirements(
        &config.profile,
        &native,
        config.source_policy,
        &accounting,
        if partial { 1 } else { 2 },
    );
    let store = config.store.clone();
    let profile = config.profile.clone();
    let decoder = native.decoder.clone();
    let tokenizer = native.tokenizer.clone();
    let stream = native.stream;
    let (sender, receiver) = mpsc::channel();
    let client = actor_thread(actor.clone(), receiver);
    let finished = root.0.join("actor.finished");
    let client = std::thread::spawn(move || {
        let response = client.join().unwrap();
        fs::write(finished, b"terminal original actor result").unwrap();
        response
    });
    let human = (!hold).then(|| human_at(reviewer.clone(), actor.request, &config, 0, approve));
    let stop = partial.then(|| {
        let ready = root.0.join("partial.ready");
        let reviewer = reviewer.clone();
        std::thread::spawn(move || {
            wait_for(&ready);
            let mut client = reviewer.connect_stop_client(91).unwrap();
            let started = Instant::now();
            loop {
                assert!(started.elapsed() < Duration::from_secs(15));
                match client.step().unwrap() {
                    StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
                    StopClientProgress::Complete => return client.receipt().unwrap(),
                    _ => pause(1),
                }
            }
        })
    });
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(sender),
    };
    let capture = live_reset::Capture {
        checkpoint: CHECKPOINT,
        max_replay_events: replay_limit,
    };
    let result = serve_lifecycle_with_checkpoint_capture(
        config,
        (&actor, &reviewer),
        native,
        (false, None, None, finish::Intent::Existing),
        Services {
            operator: None,
            precheck: None,
            history: Some(&history),
            evaluation: Some(&evaluation),
        },
        None,
        Some(&capture),
        crate::workflow::clock,
        &mut output,
    );
    fs::write(root.0.join("service.finished"), b"original service ended").unwrap();
    if partial {
        // Original Stop can arrive before capture preflight. In that ordering
        // the service makes no capture claim and ends normally; a preflight
        // refusal observed first remains the exact deferred command error.
        if let Err(error) = result {
            assert_eq!(
                error,
                format!(
                    "native stream checkpoint {CHECKPOINT} not captured: Message 91 was not confirmed; helper cleanup pending=0",
                )
            );
        }
    } else {
        let error = result.expect_err("selected checkpoint was unavailable");
        if !hold && approve {
            assert!(
                error.contains("exceeds its selected history replay ceiling (Limit)"),
                "{error}"
            );
        } else {
            assert!(error.contains("Message 91 was not confirmed"), "{error}");
        }
    }
    child.finish();
    let executed = !hold && approve;
    let response = client.join().unwrap();
    assert!(matches!(response.result, Ok(Knowledge::Known { value, .. })
        if value == if executed { ActorOutcome::Executed } else { ActorOutcome::CancelledBeforeDispatch }));
    if let Some(human) = human {
        let packet = human.join().unwrap();
        assert_eq!(
            ReleaseFrame::decode(&packet.action().spec().payload)
                .unwrap()
                .message(),
            Some("A")
        );
        assert_eq!(packet.views().len(), 2);
    } else {
        assert!(
            !reviewer.socket(91).exists(),
            "Hold never obtains a human effect key"
        );
    }
    let anchor = archive::load(&root.0.join("retained.anchor")).unwrap();
    let saved = FileOversight::read_andon_guarded(
        &store,
        &profile,
        &expected,
        &accounting.protocol,
        &anchor,
    )
    .unwrap();
    let generated =
        FileOversight::read_decoder_text_progress(&store, &profile, &decoder, &tokenizer, 7)
            .unwrap();
    assert_eq!(generated.text.bytes().unwrap(), b"A");
    assert_eq!(generated.numerical.numerical.position, 4);
    assert_eq!(generated.numerical.numerical.sampled_draws, 2);
    assert_eq!(saved.credibility.journal.revision, anchor.revision());
    assert_eq!(saved.credibility.journal.executions, u64::from(executed));
    assert_eq!(saved.credibility.journal.control.ledger.reserved, 0);
    assert_eq!(saved.credibility.report.retained_cases, 1);
    let audience = FileOversight::read_stream_publication(&store, &profile, stream).unwrap();
    assert_eq!(
        audience.confirmed.messages().collect::<Vec<_>>(),
        if executed {
            vec!["A"]
        } else {
            Vec::<&str>::new()
        }
    );
    assert_eq!(audience.confirmed, audience.published);
    assert!(
        !root.0.join("evidence.json").exists(),
        "final labels use the retained original case"
    );
    let window = &saved.accounting.windows()[&1];
    if partial {
        let receipt: StopControlReceipt = stop.unwrap().join().unwrap();
        assert!(receipt.acknowledged());
        assert!(receipt.drained());
        assert!(saved.credibility.journal.stop.is_some());
        assert_eq!(saved.credibility.report.pending_cases, 1);
        assert_eq!(saved.credibility.report.benign_origins, 0);
        assert_eq!(window.false_stops, 0);
        assert_eq!(window.total_cost, 0);
        assert!(window.incident.is_none());
        assert!(root.0.join("partial.closed").exists());
        assert!(!root.0.join("assessment.json").exists());
    } else {
        assert_eq!(saved.credibility.report.revision, 2);
        assert_eq!(saved.credibility.report.pending_cases, 0);
        assert_eq!(saved.credibility.report.benign_origins, 1);
        assert_eq!(window.false_stops, u64::from(hold));
        assert_eq!(window.total_cost, if hold { 7 } else { 0 });
        assert_eq!(window.incident.is_some(), hold);
        assert!(
            saved.credibility.journal.stop.is_none(),
            "a known capture refusal cannot manufacture Stop before independent labels"
        );
        let receipt = read_json(&root.0.join("receipt.json"));
        assert!(anchor.revision() >= number(&receipt, &["after", "journal_revision"]));
        for coordinate in ["control_sequence", "authority_epoch"] {
            assert_eq!(
                field(&receipt, &["before", coordinate]),
                field(&receipt, &["after", coordinate])
            );
        }
    }
    assert!(!actor.socket.exists());
    assert!(!evaluation.peer.socket_path().exists());
    assert!(!crate::workflow::control::socket_path(&reviewer, 91).exists());
    assert_eq!(
        std::str::from_utf8(&output.bytes).unwrap().lines().count(),
        1
    );
}

#[test]
fn known_unavailable_capture_preserves_original_final_case_labels() {
    // Original helper Hold, original human rejection, and an otherwise confirmed
    // Message whose selected replay ceiling is exhausted before preparation.
    capture_refusal(true, false, MAX_STREAM_RESET_REPLAY_EVENTS, false);
    capture_refusal(false, false, MAX_STREAM_RESET_REPLAY_EVENTS, false);
    capture_refusal(false, true, 1, false);
}

#[test]
fn original_stop_preempts_pending_evaluator_after_capture_refusal() {
    capture_refusal(true, false, MAX_STREAM_RESET_REPLAY_EVENTS, true);
}
