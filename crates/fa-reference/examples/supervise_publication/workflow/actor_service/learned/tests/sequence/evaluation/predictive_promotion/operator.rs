//! Separate authenticated operator at the retained, fully settled owner cut.
use super::*;
use fa_reference::action::Scope;
use fa_reference::address_resolver::Address;
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, decode_request, encode_request};

pub(super) const OPERATION: u64 = 801;

pub(super) fn profile(root: &Root, actor: &Profile, funded: bool) -> PathBuf {
    let scope = actor.scope;
    let identity = actor.supervisor;
    let path = root.0.join("operator.json");
    let allowance = if funded {
        MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS
    } else {
        1
    };
    fs::write(&path, format!(
        r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/peers/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":2,"connection_limit":2,"exchange_limit":16,
        "response_bytes":65536,"runtime_ms":60000,"poll_ms":1,
        "inspection_queries":0,"explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "credibility_promotion":{{"queries":3,"max_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},
        "numerical_replay_events":{allowance},"authority":"promote_qualified_credibility"}}}}"#,
        scope.tenant, scope.principal, scope.run, scope.branch, scope.authority, root.0.display(),
        identity.uid(), identity.gid(), identity.pid().unwrap(),
        identity.uid(), identity.gid(), identity.pid().unwrap(),
    )).unwrap();
    path
}

fn connect(selected: &live_operator::Selection) -> UnixStream {
    wait_for(&selected.settings.socket);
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

fn exchange(socket: &mut UnixStream, command: &str) -> Json {
    socket.write_all(command.as_bytes()).unwrap();
    socket.write_all(b"\n").unwrap();
    let mut bytes = Vec::new();
    loop {
        let mut byte = [0_u8; 1];
        socket.read_exact(&mut byte).unwrap();
        bytes.push(byte[0]);
        assert!(bytes.len() <= 65537);
        if byte[0] == b'\n' {
            break;
        }
    }
    strict_json::parse(&bytes, KNOWLEDGE_JSON_LIMITS).unwrap()
}

fn request(scope: Scope, verb: Verb) -> TowerRequest {
    TowerRequest::new(
        "retained-predictive-weights",
        Address::parse(&format!(
            "fa://{}/run/{}@{GENERATION}",
            scope.tenant, scope.run,
        ))
        .unwrap(),
        verb,
    )
}

fn next(socket: &mut UnixStream, scope: Scope, operation: u64) -> Json {
    let mut request = request(scope, Verb::Next);
    request.arguments = ReadArguments::CredibilityPromotionNext { operation };
    exchange(socket, &encode_request(&request).unwrap())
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

fn capabilities(socket: &mut UnixStream, scope: Scope) -> Json {
    let mut request = request(scope, Verb::Capabilities);
    request.arguments = ReadArguments::OperatorCapabilities;
    exchange(socket, &encode_request(&request).unwrap())
}

fn grant(reply: &Json) -> &Json {
    let configurations = field(reply, &["result", "value", "configuration", "value"])
        .as_array()
        .unwrap();
    let selected = configurations
        .iter()
        .find(|entry| field(entry, &["capability"]).as_str() == Some("credibility_promotion"))
        .unwrap();
    for predicate in ["installed", "route_connected", "purpose_allowed"] {
        assert_eq!(field(selected, &[predicate]).as_bool(), Some(true));
    }
    assert_eq!(field(selected, &["grant", "state"]).as_str(), Some("known"));
    field(selected, &["grant", "value"])
}

pub(super) fn run(
    root: &Root,
    profile: &Path,
    recipe: &Path,
    funded: bool,
) -> JoinHandle<(FileDeliverySnapshot, FileDeliverySnapshot)> {
    let directory = root.0.clone();
    let profile = profile.to_path_buf();
    let recipe = recipe.to_path_buf();
    thread::spawn(move || {
        let selected = live_operator::Selection::read(&profile, GENERATION).unwrap();
        let config = Config::read_learned_generation(&directory.join("command-host.json")).unwrap();
        let loaded = recipe::load(&recipe, &config, false).unwrap();
        let reader = Reader { config, loaded };
        // The two prepared cases and the actual new native case all need their
        // independently acknowledged labels before qualification is possible.
        wait_for(&directory.join(format!("receipt-{}.json", native::deciding_round(2))));
        let mut socket = connect(&selected);
        let scope = selected.settings.scope;
        let before = reader.snapshot();
        assert_eq!(before.control.ledger.epoch, 1);
        assert_eq!(before.executions, 2);
        assert_eq!(before.control.ledger.reserved, 0);
        fs::remove_file(reader.config.source.path()).unwrap();
        let plan_reply = next(&mut socket, scope, OPERATION);
        let plan = known(&plan_reply, "credibility-promotion-next");
        assert_eq!(field(plan, &["can_promote"]).as_bool(), Some(funded));
        let initial_limits = capabilities(&mut socket, scope);
        assert_eq!(number(grant(&initial_limits), &["remaining_queries"]), 2);
        assert_eq!(number(grant(&initial_limits), &["remaining_operations"]), 1);
        let canonical = directory.join("store/delivery.bin");
        let original = fs::read(&canonical).unwrap();
        if funded {
            let command =
                crate::workflow::actor_service::governor::protocol::json(field(plan, &["action"]));
            let mut stale = decode_request(command.as_bytes()).unwrap();
            let ReadArguments::PromoteCredibility { expected, .. } = &mut stale.arguments else {
                panic!("qualified plan omitted its native promotion action");
            };
            expected.evaluation_revision -= 1;
            let refused = exchange(&mut socket, &encode_request(&stale).unwrap());
            assert_eq!(
                field(&refused, &["envelope", "reason_code"]).as_str(),
                Some("StaleGeneration")
            );
            assert_eq!(fs::read(&canonical).unwrap(), original);
            let untouched = capabilities(&mut socket, scope);
            assert_eq!(number(grant(&untouched), &["remaining_operations"]), 1);
            assert_eq!(
                number(grant(&untouched), &["remaining_numerical_replay_events"]),
                MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS as u64
            );
            let acknowledged = exchange(&mut socket, &command);
            known(&acknowledged, "credibility-promotion");
            let after = reader.snapshot();
            assert_eq!(after.revision, before.revision + 1);
            assert_eq!(after.control.sequence, before.control.sequence + 1);
            assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch + 1);
            assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
            assert_eq!(after.executions, before.executions);
            assert_eq!(after.payload, before.payload);
            assert!(
                !reader.config.source.path().exists(),
                "promotion reopened live evidence"
            );
            let saved = fs::read(&canonical).unwrap();
            drop(socket);
            let mut socket = connect(&selected);
            assert_eq!(exchange(&mut socket, &command), acknowledged);
            let exhausted = next(&mut socket, scope, OPERATION + 1);
            assert_eq!(
                field(
                    known(&exhausted, "credibility-promotion-next"),
                    &["block_reason"]
                )
                .as_str(),
                Some("operation_limit")
            );
            let spent = capabilities(&mut socket, scope);
            assert_eq!(number(grant(&spent), &["remaining_operations"]), 0);
            assert_eq!(number(grant(&spent), &["remaining_queries"]), 1);
            assert_eq!(
                number(grant(&spent), &["remaining_numerical_replay_events"]),
                MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS as u64 - before.revision - 1
            );
            assert_eq!(fs::read(&canonical).unwrap(), saved);
            fs::write(
                directory.join("promotion.finished"),
                b"original entered promotion acknowledged",
            )
            .unwrap();
            (before, after)
        } else {
            assert_eq!(
                field(plan, &["block_reason"]).as_str(),
                Some("numerical_replay_limit")
            );
            assert!(field(plan, &["action"]).is_null());
            assert_eq!(
                number(
                    grant(&initial_limits),
                    &["remaining_numerical_replay_events"]
                ),
                1
            );
            let refused = next(&mut socket, scope, OPERATION);
            assert_eq!(
                field(
                    known(&refused, "credibility-promotion-next"),
                    &["block_reason"]
                )
                .as_str(),
                Some("numerical_replay_limit")
            );
            let retained = capabilities(&mut socket, scope);
            assert_eq!(number(grant(&retained), &["remaining_operations"]), 1);
            assert_eq!(number(grant(&retained), &["remaining_queries"]), 1);
            assert_eq!(
                number(grant(&retained), &["remaining_numerical_replay_events"]),
                1
            );
            assert_eq!(fs::read(&canonical).unwrap(), original);
            let after = reader.snapshot();
            assert_eq!(after, before);
            fs::write(
                directory.join("promotion.finished"),
                b"unfunded mutation remained unentered",
            )
            .unwrap();
            (before, after)
        }
    })
}
