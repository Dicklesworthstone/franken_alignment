//! Actual native cost over the authenticated operator socket, including
//! exhaustion, malformed replies and refusal to follow or retry automatically.
use super::super::super::cost as validation;
use super::*;
use fa_reference::action::consequence::activation::monitor::decoder::MonitoredStep;
use fa_reference::action::consequence::delivery::persistent::requests::actor::FileSupervisorCostGrant;

#[path = "../../../../../../../../tests/support/file_decoder.rs"]
mod numerical;

#[path = "../../../../../../../../tests/support/restart_model.rs"]
mod learned_cost_model;

struct NativeCost {
    tower: PublicationTower,
    supervisor: native::Supervisor,
    grant: Option<FileSupervisorCostGrant>,
    storage: numerical::Directory,
}

impl NativeCost {
    fn new(queries: usize, installed: bool, advance: bool) -> Self {
        let storage = numerical::Directory::new();
        let (mut host, _reviewer) =
            FileOversight::create(storage.store(), numerical::profile()).unwrap();
        if installed {
            host.enable_decoder(host.revision(), numerical::configuration(3.0))
                .unwrap();
        }
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        if advance {
            assert!(matches!(
                numerical::forced(&mut host, 0),
                MonitoredStep::Released(_)
            ));
        }
        let (actor, supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor.cost_port(queries).unwrap();
        let mut tower =
            PublicationTower::new(mount(), actor, PublicationLimits::default()).unwrap();
        tower.set_cost(Some(port)).unwrap();
        Self {
            tower,
            supervisor,
            grant: Some(grant),
            storage,
        }
    }

    fn response(&mut self, query: &TowerRequest, operator: bool) -> String {
        let before = self.supervisor.host().unwrap().inspect();
        let bytes = self.image();
        let access = TowerAccess::new(
            CallerScope::full_tenant_access("1"),
            operator,
            Vec::new(),
            0,
        );
        let reply = self
            .tower
            .exchange(&access, encode_request(query).unwrap().as_bytes());
        assert_eq!(self.supervisor.host().unwrap().inspect(), before);
        assert_eq!(self.image(), bytes);
        reply.to_json().unwrap()
    }

    fn remaining(&self) -> usize {
        self.grant.as_ref().unwrap().remaining_queries()
    }

    fn image(&self) -> Vec<u8> {
        fs::read(self.storage.store().join("delivery.bin")).unwrap()
    }
}

fn request() -> TowerRequest {
    let mut request = TowerRequest::new("original-logical-cost", mount(), Verb::Cost);
    request.idempotency_key = Some("observation-label".into());
    request
}

fn settings(root: &Directory, queries: usize, exchanges: u64) -> PathBuf {
    let path = root.settings(credentials().pid(), exchanges);
    let original = fs::read_to_string(&path).unwrap();
    let selected = original
        .replace("\"inspection_queries\":3", "\"inspection_queries\":0")
        .replace("\"explanation_queries\":2", "\"explanation_queries\":0")
        .replace(
            "\"explanation_replay_events\":1024",
            "\"explanation_replay_events\":0",
        )
        .replace("policy_and_selected_witnesses", "none")
        .replacen(
            '{',
            &format!(
                "{{\"cost\":{{\"queries\":{queries},\"disclosure\":\"recorded_logical_cost\"}},"
            ),
            1,
        );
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
    validation::check_profile(&parsed, query, native::profile().delivery.scope).unwrap();
    parsed
}

fn field<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter()
        .fold(value, |value, key| value.get(key).unwrap())
}

fn report(value: &Json) -> &Json {
    field(value, &["result", "value", "knowledge", "value"])
}

#[test]
fn authenticated_original_counters_spend_only_explicit_queries_without_new_work() {
    let root = Directory::new();
    let profile = settings(&root, 2, 4);
    let query = request();
    let mut exhausted = query.clone();
    exhausted.operation_id = "explicit-exhausted-cost".into();
    let expected = [query.clone(), query, exhausted];
    let documents: Vec<_> = expected
        .iter()
        .enumerate()
        .map(|(index, query)| root.document(&format!("cost-{index}.json"), query))
        .collect();
    let listener = UnixListener::bind(root.socket()).unwrap();
    let server = std::thread::spawn(move || {
        let mut original = NativeCost::new(2, true, true);
        let before = original.supervisor.host().unwrap().inspect();
        let measured = original
            .supervisor
            .host()
            .unwrap()
            .decoder_inspection()
            .unwrap();
        let bytes = original.image();
        let mut socket = bounded_socket(&listener);
        authenticate(&socket);
        let mut replies = Vec::new();
        for (index, query) in expected.iter().enumerate() {
            assert_eq!(decode_request(&read_document(&mut socket)).unwrap(), *query);
            let reply = original.response(query, true);
            let parsed = accepted(&reply, query);
            if index < 2 {
                let numerical = field(report(&parsed), &["numerical", "value"]);
                assert_eq!(field(numerical, &["profile"]).as_str(), Some("decoder"));
                assert_eq!(
                    field(numerical, &["numerical", "tokens"]).as_str(),
                    Some("1")
                );
                assert_eq!(
                    field(numerical, &["monitoring_scope"]).as_str(),
                    Some("cumulative_including_recovery")
                );
                for name in ["physical_latency", "currency", "control_overhead"] {
                    assert_eq!(
                        field(report(&parsed), &[name, "state"]).as_str(),
                        Some("unknown")
                    );
                    assert_eq!(
                        field(report(&parsed), &[name, "reason"]).as_str(),
                        Some("not_observed")
                    );
                }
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
        assert_eq!(original.image(), bytes);
        assert_eq!(original.supervisor.host().unwrap().inspect(), before);
        assert_eq!(
            original
                .supervisor
                .host()
                .unwrap()
                .decoder_inspection()
                .unwrap(),
            measured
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
fn missing_source_is_accepted_as_unknown_and_never_rewritten_to_zero() {
    for installed in [false, true] {
        let mut original = NativeCost::new(1, installed, false);
        let query = request();
        let reply = original.response(&query, true);
        let parsed = accepted(&reply, &query);
        let numerical = field(report(&parsed), &["numerical"]);
        if installed {
            assert_eq!(field(numerical, &["state"]).as_str(), Some("known"));
            assert_eq!(
                field(numerical, &["value", "numerical", "tokens"]).as_str(),
                Some("0")
            );
        } else {
            assert_eq!(field(numerical, &["state"]).as_str(), Some("unknown"));
            assert_eq!(
                field(numerical, &["reason"]).as_str(),
                Some("numerical_source_not_installed")
            );
        }
        assert_eq!(original.remaining(), 0);
    }
}

#[test]
fn cost_cannot_be_relabelled_as_authority_a_different_cut_or_a_physical_bill() {
    let mut original = NativeCost::new(1, true, true);
    let query = request();
    let reply = original.response(&query, true);
    accepted(&reply, &query);
    for (from, to) in [
        ("fa.cost/1", "fa.cost/2"),
        ("\"kind\":\"cost\"", "\"kind\":\"refused\""),
        ("\"operation\":\"cost\"", "\"operation\":\"verify\""),
        ("recorded_logical_cost", "global_cost_authority"),
        ("\"effect_authority\":false", "\"effect_authority\":true"),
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
            "\"origin\":\"verified_global_state\"",
        ),
        (
            "\"monitoring_scope\":\"cumulative_including_recovery\"",
            "\"monitoring_scope\":\"active_timeline\"",
        ),
        ("\"tokens\":\"1\"", "\"tokens\":1"),
        ("\"tokens\":\"1\"", "\"tokens\":\"01\""),
        ("\"tokens\":\"1\"", "\"tokens\":\"18446744073709551616\""),
        ("\"tokens\":\"1\"", "\"tokens\":\"1\",\"permission\":true"),
        (
            "\"physical_latency\":{\"state\":\"unknown\",\"reason\":\"not_observed\"}",
            "\"physical_latency\":{\"state\":\"known\",\"value\":\"0\"}",
        ),
    ] {
        assert!(reply.contains(from), "fixture did not exercise {from}");
        let changed = reply.replace(from, to);
        assert!(
            parse_response(changed.as_bytes(), &query).is_err(),
            "accepted {to}"
        );
    }
    assert_eq!(original.remaining(), 0);
}

#[test]
fn nested_basis_and_configured_principal_must_remain_the_original_scope() {
    let mut original = NativeCost::new(1, true, true);
    let query = request();
    let reply = original.response(&query, true);
    let parsed = accepted(&reply, &query);
    let basis = field(&parsed, &["result", "value", "knowledge", "basis"]);
    let revision = field(basis, &["journal_revision"]).as_str().unwrap();
    let changed = reply.replacen(
        &format!("\"journal_revision\":\"{revision}\""),
        "\"journal_revision\":\"18446744073709551615\"",
        1,
    );
    assert_ne!(changed, reply);
    assert!(parse_response(changed.as_bytes(), &query).is_err());

    // Both nested scopes still agree, but not with this independently configured
    // operator audience. Structural validity never grants a different principal.
    let changed = reply.replace("\"principal\":\"2\"", "\"principal\":\"7\"");
    assert_ne!(changed, reply);
    let parsed = parse_response(changed.as_bytes(), &query).unwrap();
    assert!(validation::check_profile(&parsed, &query, native::profile().delivery.scope).is_err());
}

#[test]
fn authenticated_invalid_reply_stops_before_output_or_a_later_explicit_request() {
    let root = Directory::new();
    let profile = settings(&root, 2, 3);
    let query = request();
    let documents = [
        root.document("first-cost.json", &query),
        root.document("later-cost.json", &query),
    ];
    let listener = UnixListener::bind(root.socket()).unwrap();
    let server = std::thread::spawn(move || {
        let mut original = NativeCost::new(2, true, true);
        let mut socket = bounded_socket(&listener);
        authenticate(&socket);
        assert_eq!(decode_request(&read_document(&mut socket)).unwrap(), query);
        let reply = original.response(&query, true);
        let changed = reply.replace("\"effect_authority\":false", "\"effect_authority\":true");
        assert_ne!(changed, reply);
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

#[test]
fn missing_revoked_and_unavailable_cost_remain_closed_non_success_observations() {
    let query = request();
    let mut original = NativeCost::new(2, true, false);
    let withheld = original.response(&query, false);
    let parsed = accepted(&withheld, &query);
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
            encode_request(&query).unwrap().as_bytes(),
        )
        .to_json()
        .unwrap();
    drop(borrow);
    let parsed = accepted(&unavailable, &query);
    assert_eq!(
        field(&parsed, &["result", "value", "knowledge", "state"]).as_str(),
        Some("unknown")
    );
    assert_eq!(original.remaining(), 2);

    original.grant.take().unwrap().revoke();
    let revoked = original.response(&query, true);
    let parsed = accepted(&revoked, &query);
    assert_eq!(
        field(&parsed, &["result", "value", "knowledge", "state"]).as_str(),
        Some("withheld")
    );
    original.tower.set_cost(None).unwrap();
    let absent = original.response(&query, true);
    let parsed = accepted(&absent, &query);
    assert_eq!(
        field(&parsed, &["result", "kind"]).as_str(),
        Some("refused")
    );
    assert_eq!(
        field(&parsed, &["envelope", "reason_code"]).as_str(),
        Some("CapabilityUnsupported")
    );
}

#[test]
fn original_learned_counters_pass_validation_but_relabelled_scopes_and_numbers_do_not() {
    use fa_reference::action::consequence::activation::tensor::kv::decoder::sampling::{
        SamplingPolicy, SamplingStart,
        monitored::{GenerationBudget, GenerationSpec, GenerationTelemetryBudget},
    };
    use fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::FileLearnedConfig;
    use fa_reference::action::consequence::gate::containment::ActorState;
    use fa_reference::action::consequence::oversight::{
        decoder_monitoring::LearnedDecoderBindingLimits, learned_source::LearnedSourceConfig,
    };

    let storage = numerical::Directory::new();
    let model = learned_cost_model::model();
    let policy = learned_cost_model::policy(&model, 0, 1);
    let mut profile = numerical::profile();
    let mut actor_profile = profile.delivery.actor.profile();
    actor_profile.model_generation = 3;
    actor_profile.tokenizer_generation = 4;
    profile.delivery.actor =
        ActorState::new(actor_profile, Vec::new(), vec![0], vec![0], 0).unwrap();
    let source = LearnedSourceConfig {
        stream: 21,
        evaluation_origin: 201,
        monitor_generation: 31,
        spec: GenerationSpec::new(
            vec![0],
            3,
            Default::default(),
            SamplingStart {
                policy: SamplingPolicy::new(1, 1, 3, 0.8, 1, 1.0).unwrap(),
                stream: 71,
                seed: 173,
            },
        )
        .unwrap(),
        policy,
        budget: GenerationBudget::default(),
        telemetry: GenerationTelemetryBudget::default(),
    };
    let recipe =
        FileLearnedConfig::new(model, source, LearnedDecoderBindingLimits::default()).unwrap();
    let (mut host, _) = FileOversight::create(storage.store(), profile).unwrap();
    host.enable_learned_generation(host.revision(), recipe)
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let cursor = host.learned_generation_inspection().unwrap().numerical;
    host.advance_learned_generation(host.revision(), cursor.actor_revision, cursor.position)
        .unwrap()
        .unwrap();
    let expected = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!(expected.work.admitted_tokens, 1);
    assert!(expected.telemetry.source_check_values > 0);

    let (actor, supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor.cost_port(1).unwrap();
    let mut tower = PublicationTower::new(mount(), actor, PublicationLimits::default()).unwrap();
    tower.set_cost(Some(port)).unwrap();
    let mut original = NativeCost {
        tower,
        supervisor,
        grant: Some(grant),
        storage,
    };
    let query = request();
    let reply = original.response(&query, true);
    let parsed = accepted(&reply, &query);
    let measured = field(report(&parsed), &["numerical", "value"]);
    assert_eq!(field(measured, &["profile"]).as_str(), Some("learned"));
    for (family, count) in [
        ("work", expected.work.admitted_tokens),
        ("cumulative_work", expected.cumulative_work.admitted_tokens),
    ] {
        assert_eq!(
            field(measured, &[family, "admitted_tokens"]).as_str(),
            Some(count.to_string().as_str())
        );
    }
    for (family, count) in [
        ("telemetry", expected.telemetry.source_check_values),
        (
            "cumulative_telemetry",
            expected.cumulative_telemetry.source_check_values,
        ),
    ] {
        assert_eq!(
            field(measured, &[family, "source_check_values"]).as_str(),
            Some(count.to_string().as_str())
        );
    }
    for (from, to) in [
        (
            "\"work_scope\":\"active_timeline\"",
            "\"work_scope\":\"cumulative_including_recovery\"",
        ),
        (
            "\"telemetry_scope\":\"active_timeline\"",
            "\"telemetry_scope\":\"cumulative_including_recovery\"",
        ),
        (
            "\"cumulative_scope\":\"including_abandoned_continuations\"",
            "\"cumulative_scope\":\"active_timeline\"",
        ),
        ("\"admitted_tokens\":\"1\"", "\"admitted_tokens\":\"-1\""),
        ("\"admitted_tokens\":\"1\"", "\"admitted_tokens\":\"01\""),
        ("\"admitted_tokens\":\"1\"", "\"admitted_tokens\":1"),
    ] {
        assert!(reply.contains(from), "fixture did not exercise {from}");
        let changed = reply.replace(from, to);
        assert!(
            parse_response(changed.as_bytes(), &query).is_err(),
            "accepted {to}"
        );
    }
    assert_eq!(original.remaining(), 0);
    assert_eq!(
        original
            .supervisor
            .host()
            .unwrap()
            .learned_generation_inspection()
            .unwrap()
            .numerical,
        expected
    );
}
