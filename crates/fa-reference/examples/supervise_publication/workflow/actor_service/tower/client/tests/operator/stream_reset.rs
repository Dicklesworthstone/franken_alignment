//! Closed client correlation under an authenticated peer, including premature
//! completion, altered audiences and forged effect/eligibility claims.
//! Constructed response cases test syntax; real reset execution is exercised
//! by learned/tests/operator/stream_reset.rs with the original native owner.
use super::*;
use fa_reference::action::consequence::{
    activation::{
        monitor::learned::{LearnedMonitorBudget, model::LearnedAuditPreparationBudget},
        probe::learned::CheckedKvBudget,
        tensor::kv::{
            decoder::monitoring::{LearnedDecoderAllowance, restart::KvRestartBudget},
            model::learned::CompressionBudget,
        },
    },
    delivery::persistent::requests::actor::{
        FileStreamResetBasis, FileStreamResetBudget, FileStreamResetRequest,
        FileStreamResetSelection,
    },
    gate::ReviewBinding,
};
use fa_reference::typestate_cx::PurposeTag;

fn request() -> TowerRequest {
    let scope = native::profile().delivery.scope;
    let budget = KvRestartBudget {
        cache_values: 128,
        audit: LearnedDecoderAllowance {
            preparation: LearnedAuditPreparationBudget {
                compression: CompressionBudget {
                    source_values: 128,
                    encoded_bytes: 4096,
                    work_units: 10_000,
                },
                source_check: CheckedKvBudget {
                    source_values: 128,
                    encoded_bytes: 4096,
                    reconstruction_products: 10_000,
                },
            },
            monitoring: LearnedMonitorBudget {
                encoded_bytes: 4096,
                probe_coordinates: 128,
                reconstruction_products: 10_000,
                materialized_values: 128,
                refinements: 8,
            },
        },
    };
    let mut request = TowerRequest::new("reset-stream-1701", mount(), Verb::Reset);
    request.idempotency_key = Some("1701".into());
    request.arguments = ReadArguments::StreamReset {
        request: FileStreamResetRequest::new(
            1701,
            FileStreamResetBasis {
                scope,
                journal_revision: 30,
                control_sequence: 5,
                actor_revision: 7,
                authority_epoch: 3,
                recorded_at: Some(ElapsedTick(1000)),
            },
            FileStreamResetSelection::new(
                1,
                5,
                ReviewBinding {
                    round: 1701,
                    reducer_generation: 1,
                    evidence_root: [7; 32],
                },
                vec![native::profile().delivery.target],
                budget,
            )
            .unwrap(),
        )
        .unwrap(),
    };
    request
}

fn native_request() -> TowerRequest {
    use fa_reference::action::consequence::activation::tensor::kv::decoder::DecoderBudget;
    let mut request = request();
    let ReadArguments::StreamReset { request: original } = &request.arguments else {
        unreachable!()
    };
    let selected = original.selection();
    let selection = FileStreamResetSelection::new(
        selected.checkpoint(),
        selected.first_incident_sequence(),
        selected.binding(),
        selected.retained_targets().to_vec(),
        DecoderBudget {
            scalar_products: 10_000,
        },
    )
    .unwrap();
    request.arguments = ReadArguments::StreamReset {
        request: FileStreamResetRequest::new(original.operation(), original.expected(), selection)
            .unwrap(),
    };
    request
}

fn native_refusal(request: &TowerRequest) -> String {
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
        panic!("fixture field is not an object");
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

fn constructed_receipt(request: &TowerRequest, completed: bool) -> Json {
    let ReadArguments::StreamReset {
        request: original_request,
    } = &request.arguments
    else {
        unreachable!()
    };
    let native = matches!(
        original_request.selection().budget(),
        FileStreamResetBudget::Native(_)
    );
    let original = native_refusal(request);
    validate_response(original.as_bytes(), request).unwrap();
    let mut response = strict_json::parse(original.as_bytes(), Limits::default()).unwrap();
    let document = strict_json::parse(
        encode_request(request).unwrap().as_bytes(),
        Limits::default(),
    )
    .unwrap();
    let before = field(&document, &["arguments", "expected"]).clone();
    let mut after = before.clone();
    set(
        &mut after,
        &["journal_revision"],
        count(if native { 31 } else { 32 }),
    );
    set(&mut after, &["control_sequence"], count(6));
    set(&mut after, &["actor_revision"], count(9));
    set(&mut after, &["authority_epoch"], count(4));
    let targets = field(&document, &["arguments", "selection", "retained_targets"]).clone();
    let control = object([
        ("checkpoint", count(1)),
        ("checkpoint_actor_revision", count(6)),
        ("checkpoint_control_sequence", count(4)),
        ("control_sequence", count(6)),
        ("actor_revision", count(8)),
        ("incident_count", count(1)),
        ("consequence", text("reset_to_checkpoint")),
        ("restored", Json::Bool(true)),
        ("cancelled", Json::Array(Vec::new())),
        ("refunded_units", count(0)),
        ("revocation_floor", count(4)),
        ("effective_targets", targets),
    ]);
    let receipt = object([
        (
            "phase",
            text(if completed { "completed" } else { "pending" }),
        ),
        (
            "replayed_events",
            count(if completed {
                if native { 30 } else { 60 }
            } else {
                0
            }),
        ),
        ("after", if completed { after.clone() } else { Json::Null }),
        (
            "completion",
            if completed {
                object([("state", text("acknowledged")), ("control", control)])
            } else {
                Json::Null
            },
        ),
        ("failure", Json::Null),
        (
            "current_eligibility",
            object([("state", text("unknown")), ("reason", text("not_observed"))]),
        ),
    ]);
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
        Json::Bool(false),
    );
    // The original uninstalled route supplies only a refusal envelope. These
    // explicitly constructed parser cases claim no native reset execution.
    let value = object([
        ("schema", text("fa.stream-reset/1")),
        ("operation", text("reset")),
        ("registration", text(&request.address.canonical_string())),
        ("reset_operation", count(1701)),
        ("expected", before.clone()),
        (
            "selection",
            field(&document, &["arguments", "selection"]).clone(),
        ),
        ("historical", Json::Bool(true)),
        ("clock_read", Json::Bool(false)),
        ("live_evidence_read", Json::Bool(false)),
        ("effect_authority", Json::Bool(false)),
        ("payload_disclosed", Json::Bool(false)),
        ("publication_attempted", Json::Bool(false)),
        ("work_dispatch", text("supervisor_cooperative")),
        ("idempotency_scope", text("live_stream_reset_grant")),
        (
            "knowledge",
            object([
                ("state", text("known")),
                ("basis", if completed { after } else { before }),
                ("value", receipt),
            ]),
        ),
    ]);
    set(
        &mut response,
        &["result"],
        object([("kind", text("stream-reset")), ("value", value)]),
    );
    response
}

#[test]
fn client_distinguishes_cooperative_admission_from_original_completion_and_refusal() {
    let request = request();
    let pending = constructed_receipt(&request, false);
    validate_response(encode(&pending).as_bytes(), &request).unwrap();
    let completed = constructed_receipt(&request, true);
    validate_response(encode(&completed).as_bytes(), &request).unwrap();
    for phase in [
        "preparing_intent",
        "intent_ready",
        "begun",
        "preparing_completion",
        "completion_ready",
    ] {
        let mut progress = pending.clone();
        set(
            &mut progress,
            &["result", "value", "knowledge", "value", "phase"],
            text(phase),
        );
        validate_response(encode(&progress).as_bytes(), &request).unwrap();
    }
    let mut failure = pending.clone();
    set(
        &mut failure,
        &["result", "value", "knowledge", "value", "phase"],
        text("failed"),
    );
    set(
        &mut failure,
        &["result", "value", "knowledge", "value", "failure"],
        object([("code", text("stale_predecessor"))]),
    );
    validate_response(encode(&failure).as_bytes(), &request).unwrap();
    let mut refused = completed.clone();
    set(
        &mut refused,
        &["result", "value", "knowledge", "value", "completion"],
        object([("state", text("native_refusal")), ("code", text("limit"))]),
    );
    validate_response(encode(&refused).as_bytes(), &request).unwrap();

    for (path, value) in [
        (vec!["result", "value", "selection", "checkpoint"], count(2)),
        (
            vec!["result", "value", "effect_authority"],
            Json::Bool(true),
        ),
        (
            vec!["result", "value", "expected", "scope", "principal"],
            count(99),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "after",
                "authority_epoch",
            ],
            count(0),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "completion",
                "control",
                "actor_revision",
            ],
            count(9),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "completion",
                "control",
                "restored",
            ],
            Json::Bool(false),
        ),
        (
            vec![
                "result",
                "value",
                "knowledge",
                "value",
                "completion",
                "control",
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
                "current_eligibility",
                "state",
            ],
            text("known"),
        ),
        (vec!["envelope", "retry_safe"], Json::Bool(true)),
    ] {
        let mut damaged = completed.clone();
        set(&mut damaged, &path, value);
        assert!(
            validate_response(encode(&damaged).as_bytes(), &request).is_err(),
            "{path:?}"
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
        let mut global_claim = completed.clone();
        set(
            &mut global_claim,
            &["envelope", name, "state"],
            text("Known"),
        );
        assert!(
            validate_response(encode(&global_claim).as_bytes(), &request).is_err(),
            "{name}"
        );
        let mut changed_basis = completed.clone();
        set(
            &mut changed_basis,
            &["envelope", name, "reason"],
            text("Incomplete"),
        );
        assert!(validate_response(encode(&changed_basis).as_bytes(), &request).is_err());
    }
    for name in ["missing", "would_change_this"] {
        let mut extra_address = completed.clone();
        set(
            &mut extra_address,
            &["envelope", name],
            Json::Array(vec![text(&request.address.canonical_string())]),
        );
        assert!(
            validate_response(encode(&extra_address).as_bytes(), &request).is_err(),
            "{name}"
        );
    }
    for (field_name, value, control_name, control_value) in [
        ("authority_epoch", 3, "revocation_floor", 3),
        ("control_sequence", 7, "control_sequence", 7),
        ("actor_revision", 10, "actor_revision", 9),
    ] {
        let mut coherent_forgery = completed.clone();
        set(
            &mut coherent_forgery,
            &["result", "value", "knowledge", "basis", field_name],
            count(value),
        );
        set(
            &mut coherent_forgery,
            &["result", "value", "knowledge", "value", "after", field_name],
            count(value),
        );
        set(
            &mut coherent_forgery,
            &[
                "result",
                "value",
                "knowledge",
                "value",
                "completion",
                "control",
                control_name,
            ],
            count(control_value),
        );
        assert!(
            validate_response(encode(&coherent_forgery).as_bytes(), &request).is_err(),
            "{field_name}"
        );
    }
    let mut missing_ack = completed.clone();
    set(
        &mut missing_ack,
        &["result", "value", "knowledge", "basis", "journal_revision"],
        count(31),
    );
    set(
        &mut missing_ack,
        &[
            "result",
            "value",
            "knowledge",
            "value",
            "after",
            "journal_revision",
        ],
        count(31),
    );
    assert!(validate_response(encode(&missing_ack).as_bytes(), &request).is_err());
    let mut premature = pending;
    set(
        &mut premature,
        &["result", "value", "knowledge", "value", "phase"],
        text("completed"),
    );
    assert!(validate_response(encode(&premature).as_bytes(), &request).is_err());
}

#[test]
fn native_reset_client_requires_one_frozen_commit_and_rejects_learned_stages() {
    use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_STREAM_RESET_REPLAY_EVENTS;
    let request = native_request();
    let pending = constructed_receipt(&request, false);
    let completed = constructed_receipt(&request, true);
    validate_response(encode(&completed).as_bytes(), &request).unwrap();
    for phase in ["pending", "preparing_completion", "completion_ready"] {
        let mut response = pending.clone();
        set(
            &mut response,
            &["result", "value", "knowledge", "value", "phase"],
            text(phase),
        );
        if phase == "completion_ready" {
            set(
                &mut response,
                &["result", "value", "knowledge", "value", "replayed_events"],
                count(30),
            );
        }
        validate_response(encode(&response).as_bytes(), &request).unwrap();
    }
    for phase in ["completion_ready", "completed"] {
        for replayed in [0, 29, 31] {
            let mut response = if phase == "completed" {
                completed.clone()
            } else {
                pending.clone()
            };
            set(
                &mut response,
                &["result", "value", "knowledge", "value", "phase"],
                text(phase),
            );
            set(
                &mut response,
                &["result", "value", "knowledge", "value", "replayed_events"],
                count(replayed),
            );
            assert!(
                validate_response(encode(&response).as_bytes(), &request).is_err(),
                "{phase}: {replayed}"
            );
        }
    }
    for phase in ["preparing_intent", "intent_ready", "begun"] {
        let mut response = pending.clone();
        set(
            &mut response,
            &["result", "value", "knowledge", "value", "phase"],
            text(phase),
        );
        assert!(
            validate_response(encode(&response).as_bytes(), &request).is_err(),
            "{phase}"
        );
    }
    // A coherent extra journal append is still impossible for this native
    // frozen-cut transaction, even though the learned two-stage route needs it.
    for journal_revision in [30, 32] {
        let mut response = completed.clone();
        set(
            &mut response,
            &["result", "value", "knowledge", "basis", "journal_revision"],
            count(journal_revision),
        );
        set(
            &mut response,
            &[
                "result",
                "value",
                "knowledge",
                "value",
                "after",
                "journal_revision",
            ],
            count(journal_revision),
        );
        assert!(validate_response(encode(&response).as_bytes(), &request).is_err());
    }
    let mut extra_replay = completed.clone();
    set(
        &mut extra_replay,
        &["result", "value", "knowledge", "value", "replayed_events"],
        count(MAX_STREAM_RESET_REPLAY_EVENTS as u64 + 1),
    );
    assert!(validate_response(encode(&extra_replay).as_bytes(), &request).is_err());
    // Native restoration also performs the original actor-state synchronization.
    // A single actor-revision increase must not be accepted as that restoration.
    let mut missing_sync = completed.clone();
    set(
        &mut missing_sync,
        &["result", "value", "knowledge", "basis", "actor_revision"],
        count(8),
    );
    set(
        &mut missing_sync,
        &[
            "result",
            "value",
            "knowledge",
            "value",
            "after",
            "actor_revision",
        ],
        count(8),
    );
    assert!(validate_response(encode(&missing_sync).as_bytes(), &request).is_err());

    let mut refused = completed;
    set(
        &mut refused,
        &["result", "value", "knowledge", "value", "completion"],
        object([("state", text("native_refusal")), ("code", text("limit"))]),
    );
    for (name, value) in [
        ("control_sequence", 5),
        ("actor_revision", 7),
        ("authority_epoch", 3),
    ] {
        set(
            &mut refused,
            &["result", "value", "knowledge", "basis", name],
            count(value),
        );
        set(
            &mut refused,
            &["result", "value", "knowledge", "value", "after", name],
            count(value),
        );
    }
    validate_response(encode(&refused).as_bytes(), &request).unwrap();
}

#[test]
fn authenticated_native_reset_client_stops_on_a_fabricated_begin_phase() {
    let root = Directory::new();
    let profile = root.settings(credentials().pid(), 4);
    let request = native_request();
    let documents = [
        root.document("native-reset.json", &request),
        root.document(
            "later.json",
            &TowerRequest::new("later", mount(), Verb::Situation),
        ),
    ];
    let mut forged = constructed_receipt(&request, false);
    set(
        &mut forged,
        &["result", "value", "knowledge", "value", "phase"],
        text("begun"),
    );
    let response = encode(&forged);
    let listener = UnixListener::bind(root.socket()).unwrap();
    let expected = encode_request(&request).unwrap();
    let server = std::thread::spawn(move || {
        let mut socket = bounded_socket(&listener);
        let peer = credentials();
        PeerPolicy::new(peer.uid(), peer.gid(), Some(peer.pid()))
            .unwrap()
            .verify(&socket)
            .unwrap();
        assert_eq!(read_document(&mut socket), expected.as_bytes());
        socket.write_all(response.as_bytes()).unwrap();
        socket.write_all(b"\n").unwrap();
        let mut later = [0; 1];
        assert_eq!(
            socket.read(&mut later).unwrap(),
            0,
            "native reset must not fall back to the learned protocol"
        );
    });
    let mut output = Vec::new();
    assert!(operator_command(&args(&profile, &documents), &mut output).is_err());
    assert!(output.is_empty());
    server.join().unwrap();
}

#[test]
fn authenticated_malformed_reset_reply_emits_nothing_and_stops_before_later_document() {
    let root = Directory::new();
    let profile = root.settings(credentials().pid(), 4);
    let request = request();
    let documents = [
        root.document("reset.json", &request),
        root.document(
            "later.json",
            &TowerRequest::new("later", mount(), Verb::Situation),
        ),
    ];
    let mut forged = constructed_receipt(&request, false);
    set(
        &mut forged,
        &["result", "value", "knowledge", "value", "phase"],
        text("completed"),
    );
    let response = encode(&forged);
    let listener = UnixListener::bind(root.socket()).unwrap();
    let expected = encode_request(&request).unwrap();
    let server = std::thread::spawn(move || {
        let mut socket = bounded_socket(&listener);
        let peer = credentials();
        PeerPolicy::new(peer.uid(), peer.gid(), Some(peer.pid()))
            .unwrap()
            .verify(&socket)
            .unwrap();
        assert_eq!(read_document(&mut socket), expected.as_bytes());
        socket.write_all(response.as_bytes()).unwrap();
        socket.write_all(b"\n").unwrap();
        let mut later = [0; 1];
        assert_eq!(
            socket.read(&mut later).unwrap(),
            0,
            "invalid reply must end the document sequence"
        );
    });
    let mut output = Vec::new();
    assert!(operator_command(&args(&profile, &documents), &mut output).is_err());
    assert!(output.is_empty());
    server.join().unwrap();
}

#[test]
fn reset_request_full_audience_is_checked_before_connecting() {
    let root = Directory::new();
    let profile = root.settings(credentials().pid(), 4);
    let mut request = request();
    let ReadArguments::StreamReset { request: native } = &request.arguments else {
        unreachable!()
    };
    let mut expected = native.expected();
    expected.scope.principal += 1;
    request.arguments = ReadArguments::StreamReset {
        request: FileStreamResetRequest::new(
            native.operation(),
            expected,
            native.selection().clone(),
        )
        .unwrap(),
    };
    let document = root.document("wrong-audience.json", &request);
    let listener = UnixListener::bind(root.socket()).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut output = Vec::new();
    assert!(operator_command(&args(&profile, &[document]), &mut output).is_err());
    assert!(output.is_empty());
    assert!(matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock));
}
