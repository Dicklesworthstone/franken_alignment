//! Actual learned service and authenticated Tower client retain one accounting
//! grant beside the original raw/owned predictor, evaluator and human reviewer.
//! Fixed models and labels test composition, not forecasting or helper quality.
use super::*;
use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_ANDON_WINDOW_REPLAY_EVENTS;
use fa_reference::address_resolver::{Address, Noun};
use fa_reference::round::review::andon::AndonBudget;
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, encode_request};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const GENERATION: u64 = 41;
const OPERATION: u64 = 401;

fn selected_window() -> AndonBudget {
    // Selected before the owner or listener exists; the original fixture's
    // bootstrap window begins at 200. Requests can only assert this budget.
    AndonBudget {
        window: 2,
        start: 100,
        end: 200,
        false_stops_allowed: 0,
        cost_per_stop: 19,
    }
}

fn operator_profile(root: &Root, actor: &Profile) -> PathBuf {
    let path = root.0.join("window-operator.json");
    let scope = actor.scope;
    let identity = actor.supervisor;
    let budget = selected_window();
    fs::write(
        &path,
        format!(
            r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/peers/window-operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":3,"connection_limit":3,"exchange_limit":8,
        "response_bytes":65536,"runtime_ms":60000,"poll_ms":1,
        "inspection_queries":0,"explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "andon_window":{{"queries":2,"max_replay_events":{MAX_ANDON_WINDOW_REPLAY_EVENTS},
        "numerical_replay_events":{MAX_ANDON_WINDOW_REPLAY_EVENTS},
        "authority":"register_original_andon_window",
        "budget":{{"window":{},"start":{},"end":{},"false_stops_allowed":{},"cost_per_stop":{}}}}}}}"#,
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
            root.0.display(),
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
            budget.window,
            budget.start,
            budget.end,
            budget.false_stops_allowed,
            budget.cost_per_stop,
        ),
    )
    .unwrap();
    path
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

fn run(owned: bool, approve: bool) {
    let root = Root::new();
    let config = configured(&root);
    let path = fixture::write(&root, b"allow");
    super::super::forecast::install(&root, &path, owned, 60_000);
    evidence(&root, &config, 1, true, false);
    let mut loaded = recipe::load(&path, &config, true).unwrap();
    let reviewer = fixture::peers(&root, &config);
    let actor = peers::actor_profile(&root, &config, 1);
    let mut child = EvaluatorChild::start(&root, "assess");
    let (evaluation, accounting_path) =
        selected_profile(&root, &config, &mut loaded, &actor, child.0.id(), false);
    let accounting = andon_settings::Settings::read(&accounting_path).unwrap();
    let operator_path = operator_profile(&root, &actor);
    let selected = operator::Selection::read(&operator_path, GENERATION).unwrap();
    let registered = Arc::new(AtomicBool::new(false));
    let ready = Arc::clone(&registered);
    let review_socket = reviewer.socket(1);
    let documents = root.0.clone();
    let observer = std::thread::spawn(move || {
        // Generation and native Allow have finished. The human cannot connect
        // until all three explicit exchanges finish, and the separate evaluator
        // waits for the terminal actor outcome. This keeps one original cut.
        wait_for(&review_socket);
        let operator = operator::Selection::read(&operator_path, GENERATION).unwrap();
        let scope = operator.settings.scope;
        let address = Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(GENERATION),
        )
        .unwrap();
        let mut next = TowerRequest::new("window-before-human", address.clone(), Verb::Next);
        next.arguments = ReadArguments::AndonWindowNext {
            operation: OPERATION,
        };
        let next_path = document(&documents, "window-next.json", &next);
        let mut capabilities =
            TowerRequest::new("window-grant", address.clone(), Verb::Capabilities);
        capabilities.arguments = ReadArguments::OperatorCapabilities;
        let capabilities_path = document(&documents, "window-grant.json", &capabilities);
        let first = exchange(&operator_path, &[&next_path, &capabilities_path]);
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
        let action_path = documents.join("register-window.json");
        fs::write(
            &action_path,
            crate::workflow::actor_service::governor::protocol::json(field(plan, &["action"])),
        )
        .unwrap();
        let completed = exchange(
            &operator_path,
            &[&action_path, &action_path, &capabilities_path],
        );
        let receipt = known(&completed[0], "andon-window-registration");
        assert_eq!(field(receipt, &["registered"]).as_bool(), Some(true));
        assert_eq!(number(receipt, &["budget", "window"]), 2);
        assert_eq!(
            field(&completed[0], &["result"]),
            field(&completed[1], &["result"]),
            "an exact retry must return the original acknowledged registration"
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

        // A new connection and operation reuse the spent original lifetime.
        let mut exhausted = TowerRequest::new("window-grant-after-reconnect", address, Verb::Next);
        exhausted.arguments = ReadArguments::AndonWindowNext {
            operation: OPERATION + 1,
        };
        let exhausted_path = document(&documents, "window-exhausted.json", &exhausted);
        let last = exchange(&operator_path, &[&exhausted_path, &capabilities_path]);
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
        assert_eq!(
            field(&last[0], &["result", "value", "knowledge", "basis"]),
            after
        );
        let spent = grant(&last[1]);
        assert_eq!(number(spent, &["remaining_queries"]), 0);
        assert_eq!(number(spent, &["remaining_operations"]), 0);
        assert_eq!(
            number(spent, &["remaining_numerical_replay_events"]),
            remaining
        );
        ready.store(true, Ordering::Release);
    });

    let due = plus(crate::workflow::clock(), 55_000).unwrap();
    let mut submitted = None;
    let mut approved = None;
    let cycle = run_retained_with_operator(
        config,
        &loaded,
        &reviewer,
        &actor,
        &evaluation,
        Some(&selected),
        || {
            if submitted.is_none() && actor.socket.exists() {
                let peer = peers::actor(
                    actor.clone(),
                    LearnedTextRelease::Message,
                    due,
                    Behavior::Observe,
                );
                let finished = root.0.join("actor.finished");
                submitted = Some(std::thread::spawn(move || {
                    let response = peer.join().unwrap();
                    fs::write(finished, b"original learned actor ended").unwrap();
                    response
                }));
            }
            if approved.is_none()
                && registered.load(Ordering::Acquire)
                && reviewer.socket(1).exists()
            {
                approved = Some(peers::human(
                    reviewer.clone(),
                    1,
                    if approve {
                        ReviewDecision::Approve
                    } else {
                        ReviewDecision::Reject
                    },
                ));
            }
            crate::workflow::clock()
        },
    )
    .unwrap();
    fs::write(root.0.join("service.finished"), b"original service ended").unwrap();
    observer.join().unwrap();
    eprintln!("the service ended with {:?}", cycle.failure);
    child.finish();
    assert!(cycle.failure.is_none(), "{:?}", cycle.failure);
    let response = submitted.unwrap().join().unwrap();
    assert_eq!(response.result, cycle.response.result);
    assert!(matches!(response.result, Ok(Knowledge::Known { value, .. })
        if value == if approve { ActorOutcome::Executed } else { ActorOutcome::CancelledBeforeDispatch }));
    let packet = approved
        .expect("original separate human review")
        .join()
        .unwrap();
    assert_eq!(packet.views().len(), 2);
    assert_eq!(
        ReleaseFrame::decode(&packet.action().spec().payload)
            .unwrap()
            .message(),
        Some("A")
    );
    {
        let host = cycle.driver.supervisor().host().unwrap();
        let saved = host.inspect();
        assert_eq!(saved.executions, u64::from(approve));
        assert_eq!(
            saved.payload,
            if approve { b"A".to_vec() } else { Vec::new() }
        );
        assert_eq!(saved.control.ledger.reserved, 0);
        assert_eq!(host.andon_config().unwrap(), Some(&accounting.config));
        assert_eq!(host.joint_credibility_policy().unwrap(), None);
        let windows = host.andon_ledger().unwrap().windows();
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[&1].budget, accounting.config.windows()[0]);
        assert_eq!(windows[&2].budget, selected_window());
        for window in windows.values() {
            assert_eq!(window.false_stops, 0);
            assert_eq!(window.total_cost, 0);
            assert!(window.incident.is_none());
        }
        let report = host.credibility_report().unwrap();
        assert_eq!(report.revision, 2);
        assert_eq!(report.benign_origins, 1);
        assert_eq!(report.pending_cases, 0);
        assert_eq!(
            host.learned_generation_inspection()
                .unwrap()
                .numerical
                .sampled_draws,
            2
        );
        assert!(host.action_consistency_required());
        assert_eq!(host.owned_learned_action_consistency_required(), owned);
        let forecast = host.action_consistency_snapshot().unwrap();
        assert_eq!(forecast.evidence.samples(), 1);
        assert_eq!(forecast.pending_attempt, None);
        assert!(!forecast.coverage_lost && !forecast.evidence.crossed());
        assert_eq!(
            host.history_anchor().unwrap(),
            archive::load(&root.0.join("retained.anchor")).unwrap()
        );
    }
    for name in [
        "evidence.json",
        "model.json",
        "weights.safetensors",
        "native-roster.json",
    ] {
        assert!(!root.0.join(name).exists(), "late truth reopened {name}");
    }
    assert!(!actor.socket.exists());
    assert!(!selected.settings.socket.exists());
    assert!(!evaluation.peer.socket_path().exists());
    assert_eq!(cleanup(cycle.driver, 1000, 1), 0);
    drop(cycle.history);
}

#[test]
fn live_raw_and_owned_window_registration_keeps_forecasts_and_independent_publication_keys() {
    for owned in [false, true] {
        run(owned, true);
    }
}

#[test]
fn a_registered_predictive_window_cannot_replace_a_rejected_human_key() {
    for owned in [false, true] {
        run(owned, false);
    }
}
