//! Actual declared-graph verification over authenticated operator transport.
//! Replies stay conditional observations; malformed replies cannot reach output
//! or cause the client to send another explicit document.
use super::super::super::mediation_verification as validation;
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    observed::mediation::{FileMediationObserver, FileMediationUpdate},
    requests::actor::{FileMediationVerificationPin, FileSupervisorMediationVerificationGrant},
};
use fa_reference::action::consequence::mediation::{
    AuthorityGraph, Completeness, MAX_CHECK_EDGE_VISITS,
};
use fa_reference::perimeter::Mediation;

#[path = "../../../../../../../../tests/support/file_mediation.rs"]
mod topology;

struct Original {
    tower: PublicationTower,
    supervisor: native::Supervisor,
    grant: Option<FileSupervisorMediationVerificationGrant>,
    observer: Option<FileMediationObserver>,
    storage: native::Directory,
}

impl Original {
    fn new(queries: usize, edge_budget: usize, graph: Option<AuthorityGraph>) -> Self {
        let storage = native::Directory::new();
        let (mut host, _) = FileOversight::create(storage.store(), native::profile()).unwrap();
        let observer = graph.map(|graph| host.enable_mediation(host.revision(), graph).unwrap());
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        let (actor, supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor
            .mediation_verification_port(queries, edge_budget)
            .unwrap();
        let mut tower =
            PublicationTower::new(mount(), actor, PublicationLimits::default()).unwrap();
        tower.set_mediation_verification(Some(port)).unwrap();
        Self {
            tower,
            supervisor,
            grant: Some(grant),
            observer,
            storage,
        }
    }

    fn image(&self) -> Vec<u8> {
        fs::read(self.storage.store().join("delivery.bin")).unwrap()
    }
    fn remaining(&self) -> usize {
        self.grant.as_ref().unwrap().remaining_queries()
    }
    fn response(&mut self, query: &TowerRequest, operator: bool) -> String {
        let before = self.supervisor.host().unwrap().inspect();
        let topology = self.supervisor.host().unwrap().mediation_snapshot().ok();
        let image = self.image();
        let access = TowerAccess::new(
            CallerScope::full_tenant_access("1"),
            operator,
            Vec::new(),
            0,
        );
        let reply = self
            .tower
            .exchange(&access, encode_request(query).unwrap().as_bytes())
            .to_json()
            .unwrap();
        assert_eq!(self.supervisor.host().unwrap().inspect(), before);
        assert_eq!(
            self.supervisor.host().unwrap().mediation_snapshot().ok(),
            topology
        );
        assert_eq!(self.image(), image);
        reply
    }
    fn withdraw(&mut self) {
        let mut host = self.supervisor.host_mut().unwrap();
        let update = FileMediationUpdate {
            operation: 71,
            expected_generation: host.mediation_snapshot().unwrap().graph.spec().generation,
            expected_authority_epoch: host.inspect().control.ledger.epoch,
            next: None,
        };
        let revision = host.revision();
        self.observer
            .as_ref()
            .unwrap()
            .update(&mut host, revision, &update)
            .unwrap();
    }
}

fn graph(bypass: bool) -> AuthorityGraph {
    let profile = native::profile();
    topology::graph(profile.delivery.scope, profile.delivery.target, 1, bypass)
}

fn query() -> TowerRequest {
    let mut request = TowerRequest::new("original-mediation-cut", mount(), Verb::Verify);
    request.idempotency_key = Some("conditional-read-label".into());
    request.arguments = ReadArguments::MediationVerification {
        expected: FileMediationVerificationPin {
            graph_generation: 1,
            inventory_generation: 1,
            authority_epoch: 0,
        },
        enforcers: vec![2],
    };
    request
}

fn settings(root: &Directory, queries: usize, exchanges: u64, edge_budget: usize) -> PathBuf {
    let path = root.settings(credentials().pid(), exchanges);
    let original = fs::read_to_string(&path).unwrap();
    let selected = original.replace("\"inspection_queries\":3", "\"inspection_queries\":0")
        .replace("\"explanation_queries\":2", "\"explanation_queries\":0")
        .replace("\"explanation_replay_events\":1024", "\"explanation_replay_events\":0")
        .replace("policy_and_selected_witnesses", "none")
        .replacen('{', &format!(
            "{{\"mediation_verification\":{{\"queries\":{queries},\"checker_edge_budget\":{edge_budget},\"disclosure\":\"declared_graph_cut\"}},"
        ), 1);
    fs::write(&path, selected).unwrap();
    path
}

fn authenticate(socket: &UnixStream) {
    let peer = credentials();
    PeerPolicy::new(peer.uid(), peer.gid(), Some(peer.pid()))
        .unwrap()
        .verify(socket)
        .unwrap();
}

fn accepted(bytes: &str, query: &TowerRequest) -> Json {
    let parsed = parse_response(bytes.as_bytes(), query).unwrap();
    validation::check_profile(&parsed, query, native::profile().delivery.scope, None).unwrap();
    parsed
}

fn field<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter()
        .fold(value, |value, key| value.get(key).unwrap())
}
fn outcome(value: &Json) -> &Json {
    field(value, &["result", "value", "knowledge", "value", "outcome"])
}

#[test]
fn authenticated_explicit_reads_spend_one_original_budget_without_installing_a_live_cut() {
    let root = Directory::new();
    let profile = settings(&root, 2, 3, 64);
    let request = query();
    let mut last = request.clone();
    last.operation_id = "explicit-exhausted-verification".into();
    let expected = [request.clone(), request, last];
    let documents: Vec<_> = expected
        .iter()
        .enumerate()
        .map(|(index, request)| root.document(&format!("verification-{index}.json"), request))
        .collect();
    let listener = UnixListener::bind(root.socket()).unwrap();
    let server = std::thread::spawn(move || {
        let mut original = Original::new(2, 64, Some(graph(false)));
        let before = original
            .supervisor
            .host()
            .unwrap()
            .mediation_snapshot()
            .unwrap();
        assert!(before.accepted.is_none() && before.last_check.is_none());
        let mut socket = bounded_socket(&listener);
        authenticate(&socket);
        let mut replies = Vec::new();
        for (index, request) in expected.iter().enumerate() {
            assert_eq!(
                decode_request(&read_document(&mut socket)).unwrap(),
                *request
            );
            let reply = original.response(request, true);
            let parsed = accepted(&reply, request);
            if index < 2 {
                assert_eq!(
                    field(outcome(&parsed), &["kind"]).as_str(),
                    Some("verified")
                );
                assert_eq!(
                    field(outcome(&parsed), &["enforcers"]).as_array().unwrap(),
                    &[Json::String("2".into())]
                );
                assert_eq!(
                    field(&parsed, &["result", "value", "enforcer_certification"]).as_bool(),
                    Some(false)
                );
                assert_eq!(
                    field(&parsed, &["result", "value", "effect_authority"]).as_bool(),
                    Some(false)
                );
            } else {
                assert_eq!(
                    field(&parsed, &["result", "value", "error", "code"]).as_str(),
                    Some("capacity")
                );
            }
            assert_eq!(original.remaining(), usize::from(index == 0));
            socket.write_all(format!("{reply}\n").as_bytes()).unwrap();
            replies.push(reply);
        }
        assert_eq!(
            socket.read(&mut [0_u8; 1]).unwrap(),
            0,
            "unrequested follow-up"
        );
        assert_eq!(
            original
                .supervisor
                .host()
                .unwrap()
                .mediation_snapshot()
                .unwrap(),
            before
        );
        replies
    });
    let mut output = Vec::new();
    operator_command(&args(&profile, &documents), &mut output).unwrap();
    assert_eq!(
        output,
        (server.join().unwrap().join("\n") + "\n").as_bytes()
    );
}

#[test]
fn native_negative_and_unknown_results_keep_their_exact_meaning_and_pin() {
    for kind in [
        "bypass",
        "unreachable",
        "missing",
        "withdrawn",
        "stale",
        "incomplete",
        "missing_route",
        "stale_inventory",
        "unqualified",
        "unregistered",
        "budget",
    ] {
        let mut spec = graph(kind == "bypass").spec().clone();
        match kind {
            "unreachable" => spec.edges.truncate(1),
            "incomplete" => spec.completeness = Completeness::Unknown,
            "missing_route" => spec.edges.clear(),
            "stale_inventory" => {
                spec.completeness = Completeness::DeclaredComplete {
                    inventory_generation: 2,
                }
            }
            "unqualified" => spec.family.routes[0].mediation = Mediation::ObserveOnly,
            _ => {}
        }
        let selected = if kind == "missing" {
            None
        } else {
            Some(AuthorityGraph::new(spec).unwrap())
        };
        let mut original = Original::new(1, if kind == "budget" { 1 } else { 64 }, selected);
        let mut request = query();
        if let ReadArguments::MediationVerification {
            expected,
            enforcers,
        } = &mut request.arguments
        {
            if kind == "stale" {
                expected.authority_epoch = 7;
            }
            if kind == "unregistered" {
                *enforcers = vec![99];
            }
        }
        if kind == "withdrawn" {
            original.withdraw();
        }
        let reply = original.response(&request, true);
        let parsed = accepted(&reply, &request);
        let observed = outcome(&parsed);
        let (expected_kind, reason) = match kind {
            "bypass" => ("bypass", None),
            "unreachable" => ("unreachable", None),
            "stale" => ("stale", None),
            "unregistered" => ("rejected", Some("unregistered_enforcers")),
            "budget" => ("rejected", Some("checker_budget_exhausted")),
            "missing" => ("unknown", Some("source_not_installed")),
            "withdrawn" => ("unknown", Some("source_withdrawn")),
            "incomplete" | "missing_route" => ("unknown", Some("incomplete_inventory")),
            "stale_inventory" => ("unknown", Some("stale_inventory")),
            "unqualified" => ("unknown", Some("unqualified_inventory")),
            _ => unreachable!(),
        };
        assert_eq!(
            field(observed, &["kind"]).as_str(),
            Some(expected_kind),
            "{kind}"
        );
        assert_eq!(
            observed.get("reason").and_then(Json::as_str),
            reason,
            "{kind}"
        );
        assert_eq!(original.remaining(), 0);
        let elevated = reply.replace(
            "\"enforcer_certification\":false",
            "\"enforcer_certification\":true",
        );
        assert_ne!(elevated, reply);
        assert!(parse_response(elevated.as_bytes(), &request).is_err());
    }
}

#[test]
fn ordered_bypass_paths_and_full_width_generations_survive_without_sorted_path_rewriting() {
    let mut spec = graph(true).spec().clone();
    spec.nodes[0].id = u64::MAX;
    spec.nodes[2].id = 1;
    spec.edges[0].from = u64::MAX;
    spec.edges[1].to = 1;
    spec.edges[2].from = u64::MAX;
    spec.edges[2].to = 1;
    let mut original = Original::new(1, 64, Some(AuthorityGraph::new(spec).unwrap()));
    let request = query();
    let reply = original.response(&request, true);
    let parsed = accepted(&reply, &request);
    assert_eq!(
        field(outcome(&parsed), &["nodes"]).as_array().unwrap(),
        &[Json::String(u64::MAX.to_string()), Json::String("1".into())]
    );
    for (from, to) in [
        (
            "\"nodes\":[\"18446744073709551615\",\"1\"]",
            "\"nodes\":[\"2\",\"1\"]",
        ),
        (
            "\"nodes\":[\"18446744073709551615\",\"1\"]",
            "\"nodes\":[\"1\",\"1\"]",
        ),
        ("\"edges\":[\"3\"]", "\"edges\":[]"),
    ] {
        assert!(reply.contains(from));
        assert!(parse_response(reply.replace(from, to).as_bytes(), &request).is_err());
    }
    let profile = native::profile();
    let mut original = Original::new(
        1,
        64,
        Some(topology::graph(
            profile.delivery.scope,
            profile.delivery.target,
            u64::MAX,
            false,
        )),
    );
    let mut request = query();
    if let ReadArguments::MediationVerification { expected, .. } = &mut request.arguments {
        expected.graph_generation = u64::MAX;
        expected.inventory_generation = u64::MAX;
    }
    let reply = original.response(&request, true);
    let parsed = accepted(&reply, &request);
    assert_eq!(
        field(outcome(&parsed), &["kind"]).as_str(),
        Some("verified")
    );
    assert!(reply.contains("\"graph_generation\":\"18446744073709551615\""));
}

#[test]
fn conditional_graph_evidence_cannot_be_relabelled_as_global_authority_or_another_query() {
    let mut original = Original::new(1, 64, Some(graph(false)));
    let request = query();
    let reply = original.response(&request, true);
    accepted(&reply, &request);
    for (from, to) in [
        ("fa.mediation-verification/1", "fa.mediation-verification/2"),
        (
            "\"kind\":\"mediation-verification\"",
            "\"kind\":\"refused\"",
        ),
        ("\"operation\":\"verify\"", "\"operation\":\"promote\""),
        ("declared_graph_only", "globally_authenticated_containment"),
        ("declared_graph_cut", "installed_cut_authority"),
        ("\"effect_authority\":false", "\"effect_authority\":true"),
        (
            "\"enforcer_certification\":false",
            "\"enforcer_certification\":true",
        ),
        ("\"status\":\"ok\"", "\"status\":\"error\""),
        (
            "\"reason_code\":null",
            "\"reason_code\":\"BudgetExhausted\"",
        ),
        ("\"retry_safe\":true", "\"retry_safe\":false"),
        (
            "\"registration\":\"fa://1/run/3@11\"",
            "\"registration\":\"fa://1/run/3@12\"",
        ),
        (
            "\"registration\":\"fa://1/run/3@11\"",
            "\"registration\":\"fa://1/run/3@011\"",
        ),
        (
            "\"query_address\":\"fa://1/run/3@11\"",
            "\"query_address\":\"fa://1/run/9@11\"",
        ),
        (
            "\"origin\":\"acknowledged_owner\"",
            "\"origin\":\"global_authentication\"",
        ),
        ("\"enforcers\":[\"2\"]", "\"enforcers\":[\"3\"]"),
        ("\"reachable\":[\"1\"]", "\"reachable\":[\"2\"]"),
        ("\"reachable\":[\"1\"]", "\"reachable\":[\"1\",\"1\"]"),
        ("\"available\":true", "\"available\":false"),
        ("\"node_count\":\"3\"", "\"node_count\":3"),
        ("\"node_count\":\"3\"", "\"node_count\":\"03\""),
        ("\"node_count\":\"3\"", "\"node_count\":\"257\""),
        (
            "\"node_count\":\"3\"",
            "\"node_count\":\"3\",\"authority\":true",
        ),
        (
            "\"checker_edge_budget\":\"64\"",
            "\"checker_edge_budget\":\"0\"",
        ),
        (
            "\"checker_edge_budget\":\"64\"",
            "\"checker_edge_budget\":\"2097153\"",
        ),
        (
            "\"declared_complete_inventory_generation\":\"1\"",
            "\"declared_complete_inventory_generation\":null",
        ),
        (
            "\"recorded_at\":\"1\",\"graph_generation\":\"1\"",
            "\"recorded_at\":\"1\",\"graph_generation\":\"2\"",
        ),
    ] {
        assert!(reply.contains(from), "fixture did not exercise {from}");
        assert!(
            parse_response(reply.replace(from, to).as_bytes(), &request).is_err(),
            "accepted {to}"
        );
    }
    let parsed = accepted(&reply, &request);
    let visits = field(outcome(&parsed), &["edge_visits"]).as_str().unwrap();
    for value in ["0", "65", "18446744073709551616"] {
        let changed = reply.replace(
            &format!("\"edge_visits\":\"{visits}\""),
            &format!("\"edge_visits\":\"{value}\""),
        );
        assert_ne!(changed, reply);
        assert!(parse_response(changed.as_bytes(), &request).is_err());
    }
}

#[test]
fn basis_scope_selected_checker_ceiling_and_stale_pins_remain_distinct_from_a_verified_cut() {
    let mut original = Original::new(2, 64, Some(graph(false)));
    let request = query();
    let reply = original.response(&request, true);
    let parsed = accepted(&reply, &request);
    let scope = native::profile().delivery.scope;
    validation::check_profile(&parsed, &request, scope, Some(64)).unwrap();
    assert!(validation::check_profile(&parsed, &request, scope, Some(63)).is_err());
    let foreign = reply.replace("\"principal\":\"2\"", "\"principal\":\"7\"");
    assert_ne!(foreign, reply);
    let parsed = parse_response(foreign.as_bytes(), &request).unwrap();
    assert!(
        validation::check_profile(&parsed, &request, native::profile().delivery.scope, None)
            .is_err()
    );
    let mut stale = request.clone();
    if let ReadArguments::MediationVerification { expected, .. } = &mut stale.arguments {
        expected.authority_epoch = 1;
    }
    let reply = original.response(&stale, true);
    accepted(&reply, &stale);
    let forged = reply.replace(
        "\"kind\":\"stale\"",
        "\"kind\":\"verified\",\"enforcers\":[\"2\"],\"reachable\":[\"1\"],\"edge_visits\":\"6\"",
    );
    assert_ne!(forged, reply);
    assert!(parse_response(forged.as_bytes(), &stale).is_err());
}

#[test]
fn authenticated_malformed_or_differently_budgeted_reply_stops_all_later_explicit_documents() {
    for wrong_budget in [false, true] {
        let root = Directory::new();
        let profile = settings(&root, 2, 2, 64);
        let request = query();
        let documents = [
            root.document("first-verify.json", &request),
            root.document("later-verify.json", &request),
        ];
        let listener = UnixListener::bind(root.socket()).unwrap();
        let server = std::thread::spawn(move || {
            let mut original =
                Original::new(2, if wrong_budget { 63 } else { 64 }, Some(graph(false)));
            let mut socket = bounded_socket(&listener);
            authenticate(&socket);
            assert_eq!(
                decode_request(&read_document(&mut socket)).unwrap(),
                request
            );
            let reply = original.response(&request, true);
            let changed = if wrong_budget {
                // Valid native evidence from an independently configured grant
                // still disagrees with the client's immutable selected ceiling.
                accepted(&reply, &request);
                reply
            } else {
                let changed = reply.replace(
                    "\"claim_scope\":\"declared_graph_only\"",
                    "\"claim_scope\":\"live_operating_system_containment\"",
                );
                assert_ne!(changed, reply);
                changed
            };
            socket.write_all(format!("{changed}\n").as_bytes()).unwrap();
            assert_eq!(
                socket.read(&mut [0_u8; 1]).unwrap(),
                0,
                "retry or later request"
            );
            assert_eq!(original.remaining(), 1);
        });
        let mut output = Vec::new();
        assert!(operator_command(&args(&profile, &documents), &mut output).is_err());
        assert!(output.is_empty());
        server.join().unwrap();
    }
}

#[test]
fn later_foreign_query_refuses_the_whole_document_sequence_before_connecting() {
    let root = Directory::new();
    let profile = settings(&root, 2, 2, 64);
    let first = query();
    let mut foreign = first.clone();
    foreign.address =
        Address::new("1".to_owned(), Noun::Run, "9".to_owned(), Some(GENERATION)).unwrap();
    let documents = [
        root.document("first-verify.json", &first),
        root.document("foreign-verify.json", &foreign),
    ];
    let listener = UnixListener::bind(root.socket()).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut output = Vec::new();
    assert!(operator_command(&args(&profile, &documents), &mut output).is_err());
    assert!(output.is_empty());
    assert!(
        matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
    );
}

#[test]
fn absent_revoked_and_borrowed_original_custody_remain_closed_observations() {
    let request = query();
    let mut original = Original::new(2, MAX_CHECK_EDGE_VISITS, Some(graph(false)));
    let withheld = original.response(&request, false);
    let parsed = accepted(&withheld, &request);
    assert_eq!(
        field(&parsed, &["result", "kind"]).as_str(),
        Some("refused")
    );
    assert_eq!(original.remaining(), 2);
    let borrow = original.supervisor.host_mut().unwrap();
    let unavailable = original
        .tower
        .exchange(
            &TowerAccess::new(CallerScope::full_tenant_access("1"), true, Vec::new(), 0),
            encode_request(&request).unwrap().as_bytes(),
        )
        .to_json()
        .unwrap();
    drop(borrow);
    let parsed = accepted(&unavailable, &request);
    assert_eq!(
        field(&parsed, &["result", "value", "knowledge", "state"]).as_str(),
        Some("unknown")
    );
    assert_eq!(original.remaining(), 2);
    original.grant.take().unwrap().revoke();
    let revoked = original.response(&request, true);
    let parsed = accepted(&revoked, &request);
    assert_eq!(
        field(&parsed, &["result", "value", "knowledge", "state"]).as_str(),
        Some("withheld")
    );
    original.tower.set_mediation_verification(None).unwrap();
    let absent = original.response(&request, true);
    let parsed = accepted(&absent, &request);
    assert_eq!(
        field(&parsed, &["result", "kind"]).as_str(),
        Some("refused")
    );
    assert_eq!(
        field(&parsed, &["envelope", "reason_code"]).as_str(),
        Some("CapabilityUnsupported")
    );
}
