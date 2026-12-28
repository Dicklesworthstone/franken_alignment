//! Both live promotion grants stay on one jointly evaluated learned owner.
//! Original native verdicts and independent fixture labels exercise custody and
//! current-policy qualification, not empirical helper quality or calibration.
use super::*;
use fa_reference::action::Scope;
use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS;
use fa_reference::tower::decode_request;

const WEIGHTS: u64 = 801;
const EVALUATOR_ROOT: &str = "FA_GOVERNED_LEARNED_CREDIBILITY_EVALUATOR_ROOT";
const EVALUATOR_CHILD: &str = "workflow::actor_service::learned::tests::resident_sequence::governor::evaluated_governed::credibility::independent_current_policy_evaluator_process";

fn current_evaluator(root: &Root) -> IndependentPeer {
    IndependentPeer(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", EVALUATOR_CHILD, "--nocapture"])
            .env(EVALUATOR_ROOT, &root.0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    )
}

/// Read the original case before submitting separately selected fixture truth.
/// The assessment copies identities, never a verdict, from that sealed case.
fn label_current_case(root: &Path, round: u64, tag: &str, truth: &str) {
    let profile = root.join("evaluator.json");
    let mut observed = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-case".into(),
            profile.display().to_string(),
            round.to_string(),
        ],
        &mut observed,
    )
    .unwrap();
    let case = json(&observed);
    assert_eq!(
        evaluation_field(&case, &["knowledge", "state"]).as_str(),
        Some("known")
    );
    assert_eq!(number(&case, &["knowledge", "value", "round"]), round);
    assert_eq!(
        number(&case, &["knowledge", "value", "policy_generation"]),
        if round == 1 { 1 } else { 2 }
    );
    let evidence_root = evaluation_field(&case, &["knowledge", "value", "case_evidence_root_hex"])
        .as_str()
        .unwrap();
    let assessment = root.join(format!("assessment-{tag}.json"));
    fs::write(
        &assessment,
        format!(
            r#"{{"schema_version":"fa.native-assessment/1","round":{round},"attempt":{},"policy_generation":{},"congress_generation":{},"case_evidence_root_hex":"{evidence_root}","expected_evaluation_revision":{},"origin":{},"evidence_id_hex":"{}","truth":"{truth}"}}"#,
            number(&case, &["knowledge", "value", "attempt"]),
            number(&case, &["knowledge", "value", "policy_generation"]),
            number(&case, &["knowledge", "value", "congress_generation"]),
            number(&case, &["knowledge", "basis", "evaluation_revision"]),
            9000 + round,
            format!("{round:02x}").repeat(32),
        ),
    )
    .unwrap();
    let mut receipt = Vec::new();
    evaluator::client::command(
        &[
            "evaluator-assess".into(),
            profile.display().to_string(),
            assessment.display().to_string(),
        ],
        &mut receipt,
    )
    .unwrap();
    let applied = json(&receipt);
    assert_eq!(field(&applied, "status").as_str(), Some("applied"));
    for coordinate in ["control_sequence", "authority_epoch"] {
        assert_eq!(
            evaluation_field(&applied, &["before", coordinate]),
            evaluation_field(&applied, &["after", coordinate])
        );
    }
    assert_eq!(
        number(&applied, &["after", "evaluation_revision"]),
        number(&applied, &["before", "evaluation_revision"]) + 1
    );
    assert_eq!(
        number(&applied, &["after", "journal_revision"]),
        // A benign label is given at a recorded time; a violation counts at once.
        number(&applied, &["before", "journal_revision"]) + if truth == "benign" { 2 } else { 1 }
    );
    write_complete(&root.join(format!("case-{tag}.json")), observed);
    write_complete(&root.join(format!("receipt-{tag}.json")), receipt);
}

#[test]
fn independent_current_policy_evaluator_process() {
    let Some(root) = std::env::var_os(EVALUATOR_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    wait(&root.join("actor-3.finished"));
    let settings = evaluator::Settings::read(&root.join("evaluator.json")).unwrap();
    assert_eq!(settings.evaluator.pid, Some(std::process::id()));
    assert_ne!(settings.supervisor.pid, Some(std::process::id()));

    label_current_case(&root, 1, "old-policy", "benign");
    wait(&root.join("old-policy-observed"));
    label_current_case(&root, native::deciding_round(2), "current-benign", "benign");
    wait(&root.join("current-benign-observed"));
    label_current_case(
        &root,
        native::deciding_round(3),
        "current-violation",
        "violation",
    );

    wait(&root.join("service.finished"));
    assert!(UnixStream::connect(settings.socket_path()).is_err());
}

fn add_weight_grant(path: &Path) {
    let original = fs::read_to_string(path).unwrap();
    let selected = original
        .replace("\"candidate_limit\":1", "\"candidate_limit\":2")
        .replace("\"connection_limit\":1", "\"connection_limit\":2")
        .replace("\"exchange_limit\":8", "\"exchange_limit\":32")
        .replacen(
            '{',
            &format!(
                r#"{{"response_bytes":65536,"credibility_promotion":{{"queries":5,"max_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},"numerical_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},"authority":"promote_qualified_credibility"}},"#
            ),
            1,
        );
    assert_ne!(selected, original);
    fs::write(path, selected).unwrap();
}

fn connect_operator(selected: &learned_operator::Selection) -> UnixStream {
    wait(&selected.settings.socket);
    let socket = crate::test_directory::connect(&selected.settings.socket);
    selected.settings.supervisor.verify(&socket).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
}

fn request(scope: Scope, verb: Verb, operation: &str) -> TowerRequest {
    TowerRequest::new(
        operation,
        Address::parse(&format!(
            "fa://{}/run/{}@{GENERATION}",
            scope.tenant, scope.run
        ))
        .unwrap(),
        verb,
    )
}

fn next_weights(socket: &mut UnixStream, scope: Scope, operation: u64) -> Json {
    let mut request = request(scope, Verb::Next, "original-learned-weights");
    request.arguments = ReadArguments::CredibilityPromotionNext { operation };
    operator_exchange(socket, &encode_request(&request).unwrap())
}

fn native_basis(response: &Json) -> &Json {
    evaluation_field(response, &["result", "value", "knowledge", "basis"])
}

fn grant_limits<'a>(response: &'a Json, name: &str) -> &'a Json {
    let entries = evaluation_field(response, &["result", "value", "configuration", "value"])
        .as_array()
        .unwrap();
    let entry = entries
        .iter()
        .find(|entry| field(entry, "capability").as_str() == Some(name))
        .unwrap();
    assert_eq!(field(entry, "installed").as_bool(), Some(true));
    assert_eq!(field(entry, "route_connected").as_bool(), Some(true));
    assert_eq!(field(entry, "purpose_allowed").as_bool(), Some(true));
    assert_eq!(
        evaluation_field(entry, &["grant", "state"]).as_str(),
        Some("known")
    );
    evaluation_field(entry, &["grant", "value"])
}

fn capabilities(socket: &mut UnixStream, scope: Scope) -> Json {
    let mut request = request(scope, Verb::Capabilities, "same-original-promotion-grants");
    request.arguments = ReadArguments::OperatorCapabilities;
    operator_exchange(socket, &encode_request(&request).unwrap())
}

/// The existing fixture starts at maximum helper weights. This new fixture
/// independently selects weight four under cap five so correctly labelled
/// observations produce a real, nontrivial transition. Both the old and new
/// committees continue the benign Messages and Hold the final violation.
fn select_nontrivial_weights(root: &Root) -> Config {
    let path = root.0.join("command-host.json");
    let original = fs::read_to_string(&path).unwrap();
    assert_eq!(original.matches("\"weight\": 5").count(), 2);
    let selected = original
        .replace("\"weight\": 5", "\"weight\": 4")
        .replace("\"narrow_at\": 8", "\"narrow_at\": 11")
        .replace("\"suspend_at\": 10", "\"suspend_at\": 12");
    fs::write(&path, selected).unwrap();
    let config = Config::read_learned_generation(&path).unwrap();
    assert!(
        config
            .profile
            .delivery
            .congress
            .members
            .values()
            .all(|member| member.weight == 4)
    );
    assert_eq!(config.profile.delivery.congress.continue_minimum, 8);
    assert_eq!(config.profile.delivery.congress.caps.per_member, 5);
    config
}

#[test]
fn governed_joint_learned_command_promotes_only_freshly_qualified_weights_on_the_same_owner() {
    let root = Root::new();
    let (config, paths, mut entries) = selected(&root, None, None);
    let held = Root::new();
    fixture::write(&held, b"hold");
    native::provision_response(&held, b"hold");
    let final_recipe = fs::read_to_string(&paths[2]).unwrap();
    fs::write(
        &paths[2],
        final_recipe.replace(
            root.0.join("native-roster.json").to_str().unwrap(),
            held.0.join("native-roster.json").to_str().unwrap(),
        ),
    )
    .unwrap();
    entries[2].loaded = recipe::load(&paths[2], &config, true).unwrap();
    assert_eq!(entries[0].loaded.generation, entries[2].loaded.generation);

    let mut governor_peer = IndependentPeer::governor(&root, 0);
    let mut evaluator_peer = current_evaluator(&root);
    assert_ne!(governor_peer.0.id(), evaluator_peer.0.id());
    let (governor_path, operator_path, _) =
        selections(&root, &entries[0].actor, governor_peer.0.id());
    add_weight_grant(&operator_path);
    let selected_operator =
        learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let governor = live_governor::Settings::read(&governor_path).unwrap();
    let accounting = joint_accounting_file(&root);
    let accounting_settings = andon_settings::Settings::read(&accounting).unwrap();
    assert!(accounting_settings.joint.is_some());
    assert_eq!(accounting_settings.protocol.minimum_benign_origins, 1);
    assert_eq!(accounting_settings.protocol.minimum_violation_origins, 1);
    // Six original exchanges label three cases. Two further candidates remain
    // unused until independent Stop; no new evaluator is issued at the Hold.
    let peer = evaluation_profile(&root, &entries[0].actor, evaluator_peer.0.id(), 8);
    let evaluator_settings = evaluator::Settings::read(&peer).unwrap();
    let barrier = root.0.join("peers/draft.sock");
    let precheck = root.0.join("draft-precheck.json");
    fs::write(
        &precheck,
        format!(
            r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates","socket":{},"expected_policy_epoch":0,"disclosure_id":91,"query_limit":1,"exchange_limit":1,"candidate_limit":1,"connection_limit":1,"runtime_ms":60000}}"#,
            quote(barrier.to_str().unwrap()),
        ),
    )
    .unwrap();
    let mut args = inputs(&root, &config, &paths, &entries, Some(&precheck));
    args.extend([
        "--andon".into(),
        accounting.display().to_string(),
        "--evaluator-profile".into(),
        peer.display().to_string(),
    ]);
    let config = select_nontrivial_weights(&root);
    let reader = Reader {
        loaded: recipe::load(&paths[0], &config, false).unwrap(),
        config,
    };
    let mut peers = Peers::new(&root, &reader.config, &entries);
    let promoted = Arc::new(AtomicBool::new(false));
    let human_ready = Arc::new(AtomicBool::new(false));
    let weights_finished = Arc::new(AtomicBool::new(false));
    let release_actor = Arc::clone(&promoted);
    let release_human = Arc::clone(&human_ready);
    let release_stop = Arc::clone(&weights_finished);
    let directory = root.0.clone();
    let source_recipe = paths[0].clone();
    let source = reader.config.source.path().to_owned();
    let human_socket = peers.reviewer.socket(2);
    let scope = entries[0].actor.scope;
    let operator_peer = thread::spawn(move || {
        let config = Config::read_learned_generation(&directory.join("command-host.json")).unwrap();
        let observed = Reader {
            loaded: recipe::load(&source_recipe, &config, false).unwrap(),
            config,
        };
        wait(&barrier);
        let before_policy = observed.snapshot();
        assert_eq!(before_policy.executions, 1);
        assert_eq!(before_policy.control.ledger.epoch, 0);
        let evidence = fs::read(&source).unwrap();
        fs::remove_file(&source).unwrap();
        let mut socket = connect_operator(&selected_operator);
        write_complete(&directory.join("ready"), b"second Message awaits its actor");
        wait(&directory.join("approved"));
        let mut policy_request = request(scope, Verb::Next, "same-owner-policy");
        policy_request.arguments = ReadArguments::PolicyPromotionNext {
            campaign: CAMPAIGN,
            operation: OPERATION,
        };
        let planned = operator_exchange(&mut socket, &encode_request(&policy_request).unwrap());
        let policy_plan = operator_known(&planned, "policy-promotion-next");
        assert_eq!(field(policy_plan, "can_promote").as_bool(), Some(true));
        let policy_command = live_governor::protocol::json(field(policy_plan, "action"));
        let policy_receipt = operator_exchange(&mut socket, &policy_command);
        operator_known(&policy_receipt, "policy-promotion");
        assert_eq!(observed.snapshot().control.ledger.epoch, 1);
        assert_eq!(observed.snapshot().executions, 1);
        assert_eq!(
            observed.snapshot().control.ledger.charged,
            before_policy.control.ledger.charged
        );
        assert!(!source.exists(), "policy promotion acquired live evidence");
        write_complete(&source, evidence);
        release_actor.store(true, Ordering::Release);
        wait(&human_socket);
        assert_eq!(
            observed.snapshot().executions,
            1,
            "the governor substituted for the second human decision"
        );
        let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
        assert_eq!(
            operator_exchange(&mut socket, &policy_command),
            policy_receipt
        );
        assert_eq!(
            fs::read(directory.join("store/delivery.bin")).unwrap(),
            canonical
        );
        release_human.store(true, Ordering::Release);

        wait(&directory.join("receipt-old-policy.json"));
        let old_only = next_weights(&mut socket, scope, WEIGHTS);
        let old_plan = operator_known(&old_only, "credibility-promotion-next");
        assert_eq!(field(old_plan, "can_promote").as_bool(), Some(false));
        assert_eq!(
            field(old_plan, "block_reason").as_str(),
            Some("marginal_unqualified")
        );
        assert_eq!(number(native_basis(&old_only), &["policy_generation"]), 2);
        let old_revision = number(native_basis(&old_only), &["evaluation_revision"]);
        write_complete(
            &directory.join("old-policy-observed"),
            b"old labels stay historical",
        );

        wait(&directory.join("receipt-current-benign.json"));
        let benign_only = next_weights(&mut socket, scope, WEIGHTS);
        let benign_plan = operator_known(&benign_only, "credibility-promotion-next");
        assert_eq!(field(benign_plan, "can_promote").as_bool(), Some(false));
        assert_eq!(
            field(benign_plan, "block_reason").as_str(),
            Some("marginal_unqualified")
        );
        assert_eq!(
            number(native_basis(&benign_only), &["evaluation_revision"]),
            old_revision + 1
        );
        write_complete(
            &directory.join("current-benign-observed"),
            b"current violation denominator is still missing",
        );

        wait(&directory.join("receipt-current-violation.json"));
        let qualified = next_weights(&mut socket, scope, WEIGHTS);
        let qualified_plan = operator_known(&qualified, "credibility-promotion-next");
        assert_eq!(field(qualified_plan, "can_promote").as_bool(), Some(true));
        assert_eq!(number(native_basis(&qualified), &["policy_generation"]), 2);
        assert_eq!(
            number(native_basis(&qualified), &["congress_generation"]),
            1
        );
        assert_eq!(
            number(native_basis(&qualified), &["evaluation_revision"]),
            old_revision + 2
        );
        let command = live_governor::protocol::json(field(qualified_plan, "action"));
        let before_weights = observed.snapshot();
        assert_eq!(before_weights.executions, 2);
        assert_eq!(before_weights.payload, b"AA");
        assert!(!before_weights.control.suspended);
        let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();

        // A selected stale predecessor cannot spend the independent operation.
        let mut stale = decode_request(command.as_bytes()).unwrap();
        if let ReadArguments::PromoteCredibility { expected, .. } = &mut stale.arguments {
            expected.evaluation_revision -= 1;
        } else {
            panic!("the native qualified plan did not produce a credibility action");
        }
        let refused = operator_exchange(&mut socket, &encode_request(&stale).unwrap());
        assert_eq!(
            evaluation_field(&refused, &["envelope", "reason_code"]).as_str(),
            Some("StaleGeneration")
        );
        assert_eq!(
            fs::read(directory.join("store/delivery.bin")).unwrap(),
            canonical
        );
        let original_grants = capabilities(&mut socket, scope);
        let credibility = grant_limits(&original_grants, "credibility_promotion");
        assert_eq!(number(credibility, &["remaining_queries"]), 2);
        assert_eq!(number(credibility, &["remaining_operations"]), 1);
        assert_eq!(
            number(credibility, &["remaining_numerical_replay_events"]),
            MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS as u64
        );
        assert_eq!(
            number(
                grant_limits(&original_grants, "policy_promotion"),
                &["remaining_operations"]
            ),
            0
        );

        // Labels and the entered promotion need the original retained history,
        // not another evidence read, model reload or sampled continuation.
        fs::remove_file(&source).unwrap();
        let acknowledged = operator_exchange(&mut socket, &command);
        operator_known(&acknowledged, "credibility-promotion");
        let after_weights = observed.snapshot();
        assert_eq!(after_weights.revision, before_weights.revision + 1);
        assert_eq!(
            after_weights.control.sequence,
            before_weights.control.sequence + 1
        );
        assert_eq!(after_weights.control.ledger.epoch, 2);
        assert_eq!(after_weights.executions, before_weights.executions);
        assert_eq!(after_weights.payload, before_weights.payload);
        assert_eq!(
            after_weights.control.ledger.charged,
            before_weights.control.ledger.charged
        );
        assert_eq!(after_weights.control.ledger.reserved, 0);
        assert_eq!(
            number(native_basis(&acknowledged), &["policy_generation"]),
            2
        );
        assert_eq!(
            number(native_basis(&acknowledged), &["congress_generation"]),
            2
        );
        assert_eq!(
            number(native_basis(&acknowledged), &["evaluation_revision"]),
            old_revision + 3
        );
        assert!(!source.exists(), "weight promotion reread source evidence");

        // Reconnect under the same finite service; neither promotion grant,
        // its replay allowance nor its acknowledged retry result is replaced.
        let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
        drop(socket);
        let mut socket = connect_operator(&selected_operator);
        assert_eq!(operator_exchange(&mut socket, &command), acknowledged);
        assert_eq!(
            operator_exchange(&mut socket, &policy_command),
            policy_receipt
        );
        assert_eq!(
            fs::read(directory.join("store/delivery.bin")).unwrap(),
            canonical
        );
        let used = next_weights(&mut socket, scope, WEIGHTS);
        assert_eq!(
            field(
                operator_known(&used, "credibility-promotion-next"),
                "block_reason"
            )
            .as_str(),
            Some("operation_already_used")
        );
        let another = next_weights(&mut socket, scope, WEIGHTS + 1);
        assert_eq!(
            field(
                operator_known(&another, "credibility-promotion-next"),
                "block_reason"
            )
            .as_str(),
            Some("operation_limit")
        );
        let exhausted = next_weights(&mut socket, scope, WEIGHTS + 1);
        assert_eq!(
            evaluation_field(&exhausted, &["envelope", "reason_code"]).as_str(),
            Some("BudgetExhausted")
        );
        let spent_grants = capabilities(&mut socket, scope);
        let spent = grant_limits(&spent_grants, "credibility_promotion");
        assert_eq!(number(spent, &["remaining_queries"]), 0);
        assert_eq!(number(spent, &["remaining_operations"]), 0);
        assert_eq!(
            number(spent, &["remaining_numerical_replay_events"]),
            MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS as u64 - before_weights.revision - 1
        );
        assert_eq!(
            number(
                grant_limits(&spent_grants, "policy_promotion"),
                &["remaining_operations"]
            ),
            0
        );
        assert_eq!(
            fs::read(directory.join("store/delivery.bin")).unwrap(),
            canonical
        );
        release_stop.store(true, Ordering::Release);
        (before_weights, after_weights)
    });

    let reviewer = peers.reviewer.clone();
    let mut stop_peer = None;
    let mut identities = [None, None, None];
    let operator_socket = root.0.join("peers/operator.sock");
    let result = resident::command_with_clock(&args, None, || {
        for (index, path) in [
            evaluator_settings.socket_path(),
            governor.socket.as_path(),
            operator_socket.as_path(),
        ]
        .into_iter()
        .enumerate()
        {
            if let Ok(metadata) = fs::symlink_metadata(path) {
                let actual = (metadata.dev(), metadata.ino());
                if let Some(original) = identities[index] {
                    assert_eq!(actual, original, "resident handoff replaced a service");
                } else {
                    identities[index] = Some(actual);
                }
            }
        }
        poll_live(
            &mut peers,
            &root,
            promoted.load(Ordering::Acquire),
            [
                Some(ReviewDecision::Approve),
                human_ready
                    .load(Ordering::Acquire)
                    .then_some(ReviewDecision::Approve),
                None,
            ],
        );
        if weights_finished.load(Ordering::Acquire) && stop_peer.is_none() {
            let reviewer = reviewer.clone();
            stop_peer = Some(thread::spawn(move || {
                let mut client = reviewer.connect_stop_client(1).unwrap();
                let started = Instant::now();
                loop {
                    assert!(started.elapsed() < Duration::from_secs(15));
                    match client.step().unwrap() {
                        StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
                        StopClientProgress::Complete => return client.receipt().unwrap(),
                        _ => crate::workflow::pause(1),
                    }
                }
            }));
        }
        crate::workflow::clock()
    });
    write_complete(
        &root.0.join("service.finished"),
        b"original resident owner retired",
    );
    eprintln!("the service ended with {result:?}");
    let (before_weights, after_weights) = operator_peer.join().unwrap();
    governor_peer.finish();
    evaluator_peer.finish();
    assert!(
        result.is_err(),
        "a held Finish acquired an Executed receipt"
    );
    assert!(identities.iter().all(Option::is_some));
    let stop: StopControlReceipt = stop_peer.unwrap().join().unwrap();
    assert!(stop.acknowledged() && stop.drained());
    let (responses, packets) = peers.join();
    assert!(confirmed(responses[0].as_ref().unwrap()));
    assert!(confirmed(responses[1].as_ref().unwrap()));
    assert!(!confirmed(responses[2].as_ref().unwrap()));
    assert!(
        packets[2].is_none(),
        "a native Hold requested a human permission"
    );
    let first = packets[0].as_ref().unwrap();
    let second = packets[1].as_ref().unwrap();
    assert_ne!(first.binding().session, second.binding().session);
    assert_eq!(first.policy_generation(), 1);
    assert_eq!(second.policy_generation(), 2);
    assert_eq!(first.action().spec().policy_epoch, 0);
    assert_eq!(second.action().spec().policy_epoch, 1);
    let final_state = reader.snapshot();
    assert_eq!(final_state.executions, 2);
    assert_eq!(final_state.payload, b"AA");
    assert_eq!(
        final_state.control.ledger.charged,
        first.action().spec().units + second.action().spec().units
    );
    assert_eq!(
        final_state.control.ledger.charged,
        before_weights.control.ledger.charged
    );
    assert_eq!(final_state.control.ledger.reserved, 0);
    assert!(final_state.stop.is_some());
    assert!(final_state.control.ledger.epoch > after_weights.control.ledger.epoch);
    assert_eq!(
        final_state.control.ledger.available + final_state.control.ledger.charged,
        reader.config.profile.delivery.total
    );
    let retained = archive::load(&root.0.join("final.anchor")).unwrap();
    assert_eq!(retained.revision(), final_state.revision);
    assert!(!evaluator_settings.socket_path().exists());
    assert!(!governor.socket.exists());
    quiescent(&root);
}
