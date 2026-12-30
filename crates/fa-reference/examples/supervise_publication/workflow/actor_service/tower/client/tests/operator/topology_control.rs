//! Authenticated protocol fixtures exercise binding and emission barriers.
//! Constructed replies below are parser cases, not evidence of topology work;
//! actual source control is exercised by the native and live command tests.
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    observed::mediation::source::TOPOLOGY_REFRESH_READ_BYTES,
    requests::actor::{FileTopologyAction, FileTopologyBasis, FileTopologyRequest},
};
use fa_reference::typestate_cx::PurposeTag;

const OPERATION: u64 = 1801;

fn request(action: FileTopologyAction) -> TowerRequest {
    let mut request = TowerRequest::new("topology-1801", mount(), Verb::Propose);
    request.idempotency_key = Some(OPERATION.to_string());
    request.arguments = ReadArguments::TopologyControl {
        request: FileTopologyRequest::new(
            OPERATION,
            FileTopologyBasis {
                scope: native::profile().delivery.scope,
                journal_revision: 30,
                control_sequence: 5,
                actor_revision: 7,
                authority_epoch: 3,
                recorded_at: Some(ElapsedTick(1000)),
                graph_generation: 4,
                inventory_generation: 8,
                source_checks: 2,
                source_read_bytes: 2 * TOPOLOGY_REFRESH_READ_BYTES,
            },
            action,
        )
        .unwrap(),
    };
    request
}

fn query(action: FileTopologyAction) -> TowerRequest {
    let mut query = TowerRequest::new("topology-plan-1801", mount(), Verb::Next);
    query.arguments = ReadArguments::TopologyNext {
        operation: OPERATION,
        action,
    };
    query
}

fn original_refusal(request: &TowerRequest) -> String {
    let storage = native::Directory::new();
    let (host, _) = FileOversight::create(storage.store(), native::profile()).unwrap();
    let (actor, _supervisor) = host.into_actor_gateway();
    let mut tower =
        PublicationTower::new_control_operator(mount(), actor, PublicationLimits::default())
            .unwrap();
    let access = TowerAccess::new(
        CallerScope {
            caller_tenant: native::profile().delivery.scope.tenant.to_string(),
            allowed_planes: BTreeSet::from([ResolverPlane::ControlLedger]),
            granted_authorities: BTreeSet::from([AuthorityKind::Verify]),
        },
        true,
        vec![PurposeTag::Permit],
        0,
    );
    tower
        .exchange(&access, encode_request(request).unwrap().as_bytes())
        .to_json()
        .unwrap()
}

fn object(entries: impl IntoIterator<Item = (&'static str, Json)>) -> Json {
    Json::Object(
        entries
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    )
}
fn text(value: &str) -> Json {
    Json::String(value.to_owned())
}
fn count(value: u64) -> Json {
    text(&value.to_string())
}
fn field<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter()
        .fold(value, |value, name| value.get(name).unwrap())
}
fn set(value: &mut Json, path: &[&str], replacement: Json) {
    let (name, rest) = path.split_first().unwrap();
    let Json::Object(fields) = value else {
        panic!("expected fixture object");
    };
    if rest.is_empty() {
        assert!(fields.insert((*name).into(), replacement).is_some());
    } else {
        set(fields.get_mut(*name).unwrap(), rest, replacement);
    }
}
fn encode(value: &Json) -> String {
    match value {
        Json::Null => "null".into(),
        Json::Bool(value) => value.to_string(),
        Json::Number(value) => value.lexeme().to_owned(),
        Json::String(value) => {
            let mut out = String::from("\"");
            for ch in value.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    ch if ch < ' ' => out.push_str(&format!("\\u{:04x}", ch as u32)),
                    ch => out.push(ch),
                }
            }
            out.push('"');
            out
        }
        Json::Array(values) => format!(
            "[{}]",
            values.iter().map(encode).collect::<Vec<_>>().join(",")
        ),
        Json::Object(fields) => format!(
            "{{{}}}",
            fields
                .iter()
                .map(|(name, value)| format!("{}:{}", encode(&text(name)), encode(value)))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}
fn json(request: &TowerRequest) -> Json {
    strict_json::parse(
        encode_request(request).unwrap().as_bytes(),
        Limits::default(),
    )
    .unwrap()
}
fn unobserved() -> Json {
    object([("state", text("unknown")), ("reason", text("not_observed"))])
}
fn changed(previous: (u64, u64), current: Option<(u64, u64)>, floor: u64) -> Json {
    object([
        ("previous_graph_generation", count(previous.0)),
        ("previous_inventory_generation", count(previous.1)),
        (
            "graph_generation",
            current.map_or(Json::Null, |v| count(v.0)),
        ),
        (
            "inventory_generation",
            current.map_or(Json::Null, |v| count(v.1)),
        ),
        ("revocation_floor", count(floor)),
        ("cancelled", Json::Array(Vec::new())),
        ("refunded_units", count(0)),
    ])
}

fn linked(request: &TowerRequest, basis: Json, value: Json) -> Json {
    let original = original_refusal(request);
    validate_response(original.as_bytes(), request).unwrap();
    let mut response = strict_json::parse(original.as_bytes(), Limits::default()).unwrap();
    let (operation, action, mutation) = match &request.arguments {
        ReadArguments::TopologyNext { operation, action } => (*operation, *action, false),
        ReadArguments::TopologyControl { request } => (request.operation(), request.action(), true),
        _ => unreachable!(),
    };
    let selected = json(&query(action));
    let mut fields = vec![
        (
            "schema",
            text(if mutation {
                "fa.topology-control/1"
            } else {
                "fa.topology-next/1"
            }),
        ),
        ("operation", text(if mutation { "propose" } else { "next" })),
        ("registration", text(&mount().canonical_string())),
        ("topology_operation", count(operation)),
        ("selection", field(&selected, &["arguments"]).clone()),
        ("historical", Json::Bool(true)),
        ("clock_read", Json::Bool(false)),
        ("live_evidence_read", Json::Bool(false)),
        ("effect_authority", Json::Bool(false)),
        ("payload_disclosed", Json::Bool(false)),
        ("source_changed_by_query", Json::Bool(false)),
        ("idempotency_scope", text("live_topology_grant")),
        (
            "knowledge",
            object([("state", text("known")), ("basis", basis), ("value", value)]),
        ),
    ];
    if mutation {
        fields.push((
            "expected",
            field(&json(request), &["arguments", "expected"]).clone(),
        ));
    }
    set(
        &mut response,
        &["result"],
        object([
            (
                "kind",
                text(if mutation {
                    "topology-control"
                } else {
                    "topology-next"
                }),
            ),
            ("value", object(fields)),
        ]),
    );
    set(&mut response, &["envelope", "status"], text("ok"));
    set(&mut response, &["envelope", "reason_code"], Json::Null);
    set(
        &mut response,
        &["envelope", "missing"],
        Json::Array(Vec::new()),
    );
    set(
        &mut response,
        &["envelope", "would_change_this"],
        Json::Array(Vec::new()),
    );
    set(
        &mut response,
        &["envelope", "retry_safe"],
        Json::Bool(!mutation),
    );
    response
}

fn constructed_receipt(
    request: &TowerRequest,
    phase: &str,
    check: Option<&str>,
    rebound: bool,
) -> Json {
    let document = json(request);
    let before = field(&document, &["arguments", "expected"]).clone();
    let mut after = before.clone();
    let (graph, inventory) = if rebound { (5, 9) } else { (4, 8) };
    let mut revision = 30 + u64::from(rebound);
    let mut floor = 3 + u64::from(rebound);
    let mut checks = 2;
    let rebind = if rebound {
        changed((4, 8), Some((5, 9)), floor)
    } else {
        Json::Null
    };
    let refresh = if let Some(check) = check {
        let (outcome, refusal, withdrawal) = match check {
            "verified" => {
                checks += 1;
                revision += 1;
                ("verified", Json::Null, Json::Null)
            }
            "coverage_unavailable" => ("not_checked", text("coverage_unavailable"), Json::Null),
            "changed_input" | "input_invalid" | "silent" => {
                checks += 1;
                revision += 1;
                floor += 1;
                (
                    "not_checked",
                    text(check),
                    changed((graph, inventory), None, floor),
                )
            }
            "bypass" | "unreachable" | "checker_error" => {
                checks += 1;
                revision += 2;
                floor += 1;
                (
                    check,
                    text("not_certified"),
                    changed((graph, inventory), None, floor),
                )
            }
            _ => panic!("fixture check selection"),
        };
        object([
            ("journal_revision", count(revision)),
            ("source_checks", count(checks)),
            (
                "source_read_bytes",
                count(checks * TOPOLOGY_REFRESH_READ_BYTES),
            ),
            ("check", text(outcome)),
            ("refusal", refusal),
            ("withdrawal", withdrawal),
        ])
    } else {
        Json::Null
    };
    set(&mut after, &["journal_revision"], count(revision));
    set(&mut after, &["authority_epoch"], count(floor));
    set(&mut after, &["graph_generation"], count(graph));
    set(&mut after, &["inventory_generation"], count(inventory));
    set(&mut after, &["source_checks"], count(checks));
    set(
        &mut after,
        &["source_read_bytes"],
        count(checks * TOPOLOGY_REFRESH_READ_BYTES),
    );
    let acknowledged = rebound || phase == "completed";
    let receipt = object([
        ("phase", text(phase)),
        (
            "after",
            if acknowledged {
                after.clone()
            } else {
                Json::Null
            },
        ),
        ("rebind", rebind),
        ("refresh", refresh),
        (
            "failure",
            if phase == "failed" {
                text("stale_predecessor")
            } else {
                Json::Null
            },
        ),
        ("current_eligibility", unobserved()),
    ]);
    linked(request, if acknowledged { after } else { before }, receipt)
}

fn constructed_plan(action: FileTopologyAction, eligible: bool) -> (TowerRequest, Json) {
    let query = query(action);
    let mutation = request(action);
    let basis = field(&json(&mutation), &["arguments", "expected"]).clone();
    let plan = object([
        ("can_apply", Json::Bool(eligible)),
        (
            "block_reason",
            if eligible {
                Json::Null
            } else {
                text("outside_opportunity")
            },
        ),
        (
            "action",
            if eligible {
                json(&mutation)
            } else {
                Json::Null
            },
        ),
        ("current_eligibility", unobserved()),
    ]);
    let response = linked(&query, basis, plan);
    (query, response)
}

#[test]
fn client_retains_original_topology_stages_refusals_and_exact_action_selection() {
    for action in [
        FileTopologyAction::Refresh,
        FileTopologyAction::Rebind { selection: 9 },
    ] {
        let request = request(action);
        for (phase, check, rebound) in [
            ("pending", None, false),
            ("failed", None, false),
            (
                "completed",
                Some("verified"),
                matches!(action, FileTopologyAction::Rebind { .. }),
            ),
            (
                "completed",
                Some("changed_input"),
                matches!(action, FileTopologyAction::Rebind { .. }),
            ),
            (
                "completed",
                Some("silent"),
                matches!(action, FileTopologyAction::Rebind { .. }),
            ),
            (
                "completed",
                Some("input_invalid"),
                matches!(action, FileTopologyAction::Rebind { .. }),
            ),
            (
                "completed",
                Some("bypass"),
                matches!(action, FileTopologyAction::Rebind { .. }),
            ),
            (
                "completed",
                Some("unreachable"),
                matches!(action, FileTopologyAction::Rebind { .. }),
            ),
            (
                "completed",
                Some("checker_error"),
                matches!(action, FileTopologyAction::Rebind { .. }),
            ),
        ] {
            let reply = constructed_receipt(&request, phase, check, rebound);
            validate_response(encode(&reply).as_bytes(), &request).unwrap();
        }
        if matches!(action, FileTopologyAction::Rebind { .. }) {
            for phase in ["rebound", "failed"] {
                let reply = constructed_receipt(&request, phase, None, true);
                validate_response(encode(&reply).as_bytes(), &request).unwrap();
            }
        } else {
            let reply =
                constructed_receipt(&request, "completed", Some("coverage_unavailable"), false);
            validate_response(encode(&reply).as_bytes(), &request).unwrap();
        }
        for eligible in [false, true] {
            let (query, plan) = constructed_plan(action, eligible);
            validate_response(encode(&plan).as_bytes(), &query).unwrap();
            let mut altered = plan.clone();
            set(
                &mut altered,
                &["result", "value", "selection", "operation"],
                count(OPERATION + 1),
            );
            assert!(validate_response(encode(&altered).as_bytes(), &query).is_err());
        }
    }
}

/// A silent scan is one reading, one entry in the history and one step of the epoch. An
/// answer that says anything else is refused, also when all its numbers agree.
#[test]
fn a_silent_scan_has_exactly_one_effect_and_an_answer_with_another_is_refused() {
    fn put(reply: &mut Json, name: &str, value: u64) {
        let inner = ["result", "value", "knowledge"];
        let mut places = vec![vec!["basis", name], vec!["value", "after", name]];
        if name == "authority_epoch" {
            places.push(vec!["value", "refresh", "withdrawal", "revocation_floor"]);
        } else {
            places.push(vec!["value", "refresh", name]);
        }
        for place in places {
            set(reply, &[&inner[..], &place[..]].concat(), count(value));
        }
    }
    for action in [
        FileTopologyAction::Refresh,
        FileTopologyAction::Rebind { selection: 9 },
    ] {
        let request = request(action);
        let rebound = matches!(action, FileTopologyAction::Rebind { .. });
        let honest = constructed_receipt(&request, "completed", Some("silent"), rebound);
        let accepted = |reply: &Json| validate_response(encode(reply).as_bytes(), &request).is_ok();
        let own = u64::from(rebound);
        // `put` with the right numbers changes nothing, so the refusals below are about
        // the numbers.
        let mut same = honest.clone();
        put(&mut same, "journal_revision", 31 + own);
        put(&mut same, "authority_epoch", 4 + own);
        put(&mut same, "source_checks", 3);
        assert_eq!(encode(&same), encode(&honest));
        assert!(accepted(&honest));
        for (name, wrong) in [
            ("journal_revision", [30 + own, 32 + own]),
            ("authority_epoch", [3 + own, 5 + own]),
            ("source_checks", [2, 4]),
        ] {
            for wrong in wrong {
                let mut reply = honest.clone();
                put(&mut reply, name, wrong);
                if name == "source_checks" {
                    put(
                        &mut reply,
                        "source_read_bytes",
                        wrong * TOPOLOGY_REFRESH_READ_BYTES,
                    );
                }
                assert!(!accepted(&reply), "{action:?} {name} {wrong}");
            }
        }
        let refresh = ["result", "value", "knowledge", "value", "refresh"];
        for (name, wrong) in [
            ("withdrawal", Json::Null),
            ("check", text("verified")),
            ("check", text("bypass")),
        ] {
            let mut reply = honest.clone();
            set(&mut reply, &[&refresh[..], &[name][..]].concat(), wrong);
            assert!(!accepted(&reply), "{action:?} {name}");
        }
    }
}

#[test]
fn client_rejects_topology_authority_claims_phase_forgery_and_incoherent_native_accounting() {
    let request = request(FileTopologyAction::Rebind { selection: 9 });
    let completed = constructed_receipt(&request, "completed", Some("verified"), true);
    for (path, value) in [
        (vec!["result", "value", "selection", "selection"], count(10)),
        (
            vec!["result", "value", "expected", "scope", "principal"],
            count(99),
        ),
        (
            vec!["result", "value", "registration"],
            text("fa://1/run/3@12"),
        ),
        (
            vec!["result", "value", "effect_authority"],
            Json::Bool(true),
        ),
        (
            vec!["result", "value", "source_changed_by_query"],
            Json::Bool(true),
        ),
        (
            vec!["result", "value", "knowledge", "value", "phase"],
            text("pending"),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "rebind",
                "refunded_units",
            ],
            count(1),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "rebind",
                "revocation_floor",
            ],
            count(3),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "refresh",
                "refusal",
            ],
            text("not_certified"),
        ),
        (
            vec!["result", "value", "knowledge", "value", "refresh", "check"],
            text("not_checked"),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "current_eligibility",
                "state",
            ],
            text("known"),
        ),
        (vec!["envelope", "retry_safe"], Json::Bool(true)),
    ] {
        let mut forged = completed.clone();
        set(&mut forged, &path, value);
        assert!(
            validate_response(encode(&forged).as_bytes(), &request).is_err(),
            "{path:?}"
        );
    }
    for (name, changed) in [
        ("journal_revision", 31),
        ("control_sequence", 6),
        ("actor_revision", 8),
        ("authority_epoch", 5),
        ("source_checks", 4),
        ("source_read_bytes", 3 * TOPOLOGY_REFRESH_READ_BYTES + 1),
    ] {
        let mut coherent = completed.clone();
        set(
            &mut coherent,
            &["result", "value", "knowledge", "basis", name],
            count(changed),
        );
        set(
            &mut coherent,
            &["result", "value", "knowledge", "value", "after", name],
            count(changed),
        );
        if ["journal_revision", "source_checks", "source_read_bytes"].contains(&name) {
            set(
                &mut coherent,
                &["result", "value", "knowledge", "value", "refresh", name],
                count(changed),
            );
        }
        assert!(
            validate_response(encode(&coherent).as_bytes(), &request).is_err(),
            "{name}"
        );
    }
    for name in [
        "generation",
        "control_seq",
        "source_frontiers",
        "budgets_remaining",
        "realized_cost",
        "affordances",
    ] {
        for (key, value) in [
            ("state", "Known"),
            ("reason", "Incomplete"),
            ("type", "Unbound"),
        ] {
            let mut forged = completed.clone();
            set(&mut forged, &["envelope", name, key], text(value));
            assert!(validate_response(encode(&forged).as_bytes(), &request).is_err());
        }
    }
    let pending = constructed_receipt(&request, "pending", None, false);
    let mut premature = pending.clone();
    set(
        &mut premature,
        &["result", "value", "knowledge", "value", "phase"],
        text("completed"),
    );
    assert!(validate_response(encode(&premature).as_bytes(), &request).is_err());
    let mut wrong_kind = pending;
    set(
        &mut wrong_kind,
        &["result", "kind"],
        text("publication-request"),
    );
    assert!(validate_response(encode(&wrong_kind).as_bytes(), &request).is_err());
    let mut actor_request = request.clone();
    actor_request.arguments = ReadArguments::Propose {
        request: OPERATION,
        proposal: ActorProposal {
            target: native::profile().delivery.target,
            payload: b"actor output".to_vec(),
            units: 16,
            deadline: ElapsedTick(100),
            expected_policy_epoch: 0,
        },
    };
    assert!(validate_response(encode(&completed).as_bytes(), &actor_request).is_err());
    let (query, offered) = constructed_plan(FileTopologyAction::Rebind { selection: 9 }, true);
    for (path, value) in [
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "action",
                "arguments",
                "selection",
            ],
            count(10),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "action",
                "idempotency_key",
            ],
            text("1802"),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "action",
                "arguments",
                "expected",
                "authority_epoch",
            ],
            count(4),
        ),
    ] {
        let mut altered = offered.clone();
        set(&mut altered, &path, value);
        assert!(validate_response(encode(&altered).as_bytes(), &query).is_err());
    }
}

#[test]
fn topology_unknown_and_withheld_remain_closed_observations() {
    let request = request(FileTopologyAction::Refresh);
    let pending = constructed_receipt(&request, "pending", None, false);
    for (knowledge, reason) in [
        (
            object([
                ("state", text("unknown")),
                ("reason", text("controller_unavailable")),
            ]),
            "LowerLayerUnverified",
        ),
        (
            object([
                ("state", text("withheld")),
                ("authority_required", text("supervisor_topology")),
            ]),
            "DeniedByPolicy",
        ),
    ] {
        let mut reply = pending.clone();
        set(&mut reply, &["result", "value", "knowledge"], knowledge);
        set(&mut reply, &["envelope", "status"], text("error"));
        set(&mut reply, &["envelope", "reason_code"], text(reason));
        for name in ["missing", "would_change_this"] {
            set(
                &mut reply,
                &["envelope", name],
                Json::Array(vec![text(&request.address.canonical_string())]),
            );
        }
        validate_response(encode(&reply).as_bytes(), &request).unwrap();
        set(
            &mut reply,
            &["envelope", "reason_code"],
            text("IntegrityFailure"),
        );
        assert!(validate_response(encode(&reply).as_bytes(), &request).is_err());
    }
    let original = original_refusal(&request);
    validate_response(original.as_bytes(), &request).unwrap();
    let mut refused = strict_json::parse(original.as_bytes(), Limits::default()).unwrap();
    set(
        &mut refused,
        &["envelope", "affordances", "state"],
        text("Known"),
    );
    assert!(validate_response(encode(&refused).as_bytes(), &request).is_err());
}

#[test]
fn authenticated_topology_plan_never_sends_an_unselected_action_or_reconnects() {
    let root = Directory::new();
    let profile = root.settings(credentials().pid(), 4);
    // These host-only declarations intentionally do not exist on the client.
    // Decoding the selected endpoint must not open or synthesize either asset.
    let original = fs::read_to_string(&profile).unwrap();
    let declared = format!(
        r#"{{"topology_control":{{"queries":8,"operations":1,"pause_after_sampled_draws":1,"authority":"control_original_topology","successors":[{{"id":9,"topology_path":"{}","inventory_path":"{}"}}]}},"#,
        root.0.join("unavailable-successor-topology.json").display(),
        root.0
            .join("unavailable-successor-inventory.json")
            .display(),
    );
    fs::write(&profile, original.replacen('{', &declared, 1)).unwrap();
    let (query, plan) = constructed_plan(FileTopologyAction::Rebind { selection: 9 }, true);
    let document = root.document("next.json", &query);
    let response = encode(&plan);
    let expected_output = format!("{response}\n");
    let listener = UnixListener::bind(root.socket()).unwrap();
    let server = std::thread::spawn(move || {
        let mut socket = bounded_socket(&listener);
        assert_eq!(decode_request(&read_document(&mut socket)).unwrap(), query);
        socket.write_all(response.as_bytes()).unwrap();
        socket.write_all(b"\n").unwrap();
        assert_eq!(
            socket.read(&mut [0; 1]).unwrap(),
            0,
            "Next cannot select the offered Propose"
        );
        listener.set_nonblocking(true).unwrap();
        assert!(
            matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
        );
    });
    let mut output = Vec::new();
    operator_command(&args(&profile, &[document]), &mut output).unwrap();
    server.join().unwrap();
    assert_eq!(output, expected_output.as_bytes());
}

#[test]
fn authenticated_malformed_topology_reply_emits_nothing_and_prevents_the_later_document() {
    let root = Directory::new();
    let profile = root.settings(credentials().pid(), 4);
    let request = request(FileTopologyAction::Refresh);
    let documents = [
        root.document("refresh.json", &request),
        root.document(
            "later.json",
            &TowerRequest::new("later", mount(), Verb::Situation),
        ),
    ];
    let mut forged = constructed_receipt(&request, "pending", None, false);
    set(
        &mut forged,
        &["result", "value", "knowledge", "value", "phase"],
        text("completed"),
    );
    let response = encode(&forged);
    let listener = UnixListener::bind(root.socket()).unwrap();
    let server = std::thread::spawn(move || {
        let mut socket = bounded_socket(&listener);
        assert_eq!(
            decode_request(&read_document(&mut socket)).unwrap(),
            request
        );
        socket.write_all(response.as_bytes()).unwrap();
        socket.write_all(b"\n").unwrap();
        assert_eq!(
            socket.read(&mut [0; 1]).unwrap(),
            0,
            "invalid reply must end the sequence"
        );
    });
    let mut output = Vec::new();
    assert!(operator_command(&args(&profile, &documents), &mut output).is_err());
    assert!(output.is_empty());
    server.join().unwrap();
}

#[test]
fn topology_full_audience_and_operator_role_are_checked_before_any_connection() {
    let root = Directory::new();
    let profile_path = root.settings(credentials().pid(), 4);
    let first = root.document(
        "first.json",
        &TowerRequest::new("first", mount(), Verb::Situation),
    );
    let mut request = request(FileTopologyAction::Rebind { selection: 9 });
    let ReadArguments::TopologyControl { request: native } = request.arguments else {
        unreachable!()
    };
    let mut expected = native.expected();
    expected.scope.principal += 1;
    request.arguments = ReadArguments::TopologyControl {
        request: FileTopologyRequest::new(native.operation(), expected, native.action()).unwrap(),
    };
    let foreign = root.document("foreign.json", &request);
    let listener = UnixListener::bind(root.socket()).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut output = Vec::new();
    assert!(operator_command(&args(&profile_path, &[first, foreign]), &mut output).is_err());
    assert!(output.is_empty());
    assert!(matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
    let mut actor = super::super::profile();
    actor.scope = native::profile().delivery.scope;
    actor.socket = root.socket();
    for request in [
        self::request(FileTopologyAction::Refresh),
        query(FileTopologyAction::Refresh),
    ] {
        let path = root.document("actor-topology.json", &request);
        assert!(exchange(&actor, &[path.as_path()], &mut output, Instant::now()).is_err());
        assert!(output.is_empty());
        assert!(
            matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
        );
    }
}
