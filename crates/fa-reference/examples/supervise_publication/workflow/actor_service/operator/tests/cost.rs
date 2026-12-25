//! Explicit logical-cost disclosure through the authenticated operator service.
//! Real numerical work is observed without source capture or effect authority.
use super::*;
use fa_reference::action::consequence::activation::monitor::decoder::MonitoredStep;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::MonitoredSampledStep;
use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_COST_QUERIES;

#[path = "../../../../../../tests/support/file_decoder.rs"]
mod native;

fn with_cost(profile: &str, selected: &str) -> String {
    profile.replacen('{', &format!("{{\"cost\":{selected},"), 1)
}

fn selection(queries: usize) -> String {
    format!(r#"{{"queries":{queries},"disclosure":"recorded_logical_cost"}}"#)
}

fn select_cost(fixture: &mut Fixture, queries: usize) {
    fixture.settings = Settings::decode(
        with_cost(
            &profile_json(&fixture.settings.socket, fixture.settings.operator, 0, 0),
            &selection(queries),
        )
        .as_bytes(),
    )
    .unwrap();
    fixture.settings.connection_limit = 8;
}

fn fixture(queries: usize) -> Fixture {
    let mut fixture = Fixture::new(1, 0);
    select_cost(&mut fixture, queries);
    fixture
}

fn decoder_fixture(queries: usize) -> (Fixture, native::Directory) {
    let mut fixture = fixture(queries);
    let storage = native::Directory::new();
    let mut profile = native::profile();
    profile.delivery.clock_domain = fixture.config.profile.delivery.clock_domain;
    let (mut host, human) = FileOversight::create(storage.store(), profile.clone()).unwrap();
    host.enable_decoder(host.revision(), native::configuration(1.5))
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1_000))
        .unwrap();
    let (port, driver) = host.into_supervised_driver();
    fixture.config.store = storage.store();
    fixture.config.profile = profile;
    fixture.port = port;
    fixture.driver = driver;
    fixture.human = human;
    (fixture, storage)
}

fn remaining(service: &Service) -> usize {
    service
        .active
        .as_ref()
        .unwrap()
        .cost
        .as_ref()
        .unwrap()
        .remaining_queries()
}

fn read(fixture: &Fixture, service: &mut Service) -> Json {
    let before = fixture.files();
    let original = fixture.driver.supervisor().host().unwrap().inspect();
    let response = fixture.query(service, fixture.request(Verb::Cost));
    assert_eq!(fixture.files(), before);
    assert_eq!(
        fixture.driver.supervisor().host().unwrap().inspect(),
        original
    );
    assert_eq!(fixture.config.source.status().read_attempts, 0);
    response
}

fn known_cost<'a>(fixture: &Fixture, response: &'a Json) -> &'a Json {
    known(response, "cost");
    assert_eq!(
        field(response, &["result", "value", "schema"]).as_str(),
        Some("fa.cost/1")
    );
    assert_eq!(
        field(response, &["result", "value", "disclosure"]).as_str(),
        Some("recorded_logical_cost")
    );
    assert_eq!(
        field(response, &["result", "value", "effect_authority"]).as_bool(),
        Some(false)
    );
    let original = fixture.driver.supervisor().host().unwrap().inspect();
    let basis = field(response, &["result", "value", "knowledge", "basis"]);
    assert_eq!(
        field(basis, &["origin"]).as_str(),
        Some("acknowledged_owner")
    );
    for (name, expected) in [
        ("journal_revision", original.revision),
        ("control_sequence", original.control.sequence),
        ("authority_epoch", original.control.ledger.epoch),
    ] {
        assert_eq!(
            field(basis, &[name])
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap(),
            expected
        );
    }
    let value = field(response, &["result", "value", "knowledge", "value"]);
    for category in ["physical_latency", "currency", "control_overhead"] {
        assert_eq!(field(value, &[category, "state"]).as_str(), Some("unknown"));
        assert_eq!(
            field(value, &[category, "reason"]).as_str(),
            Some("not_observed")
        );
    }
    value
}

fn numerical<'a>(fixture: &Fixture, response: &'a Json) -> &'a Json {
    let value = known_cost(fixture, response);
    let numerical = field(value, &["numerical"]);
    assert_eq!(field(numerical, &["state"]).as_str(), Some("known"));
    assert_eq!(
        field(numerical, &["basis"]),
        field(response, &["result", "value", "knowledge", "basis"])
    );
    let measured = field(numerical, &["value"]);
    assert_eq!(field(measured, &["profile"]).as_str(), Some("decoder"));
    for scope in ["numerical_scope", "monitoring_scope"] {
        assert_eq!(
            field(measured, &[scope]).as_str(),
            Some("cumulative_including_recovery")
        );
    }
    measured
}

#[test]
fn cost_profile_requires_explicit_finite_logical_work_disclosure() {
    let identity = PeerPolicy::new(1, 2, Some(3)).unwrap();
    let path = Path::new("/operator/cost.sock");
    let original = profile_json(path, identity, 1, 1);
    for compatible in [original.clone(), with_cost(&original, "null")] {
        let decoded = Settings::decode(compatible.as_bytes()).unwrap();
        assert!(decoded.cost.is_none());
        assert_eq!(
            (decoded.inspection_queries, decoded.explanation_queries),
            (1, 1)
        );
    }
    for queries in [1, MAX_COST_QUERIES] {
        let only = with_cost(&profile_json(path, identity, 0, 0), &selection(queries));
        let decoded = Settings::decode(only.as_bytes()).unwrap();
        // Counters are already acknowledged; neither numerical profile needs
        // a replay allowance merely to observe them.
        decoded.check_generated_operator().unwrap();
        decoded.check_learned_operator().unwrap();
        let selected = decoded.cost.unwrap();
        assert_eq!(selected.queries, queries);
        assert_eq!(selected.disclosure, "recorded_logical_cost");
    }
    for invalid in [
        "{}".to_owned(),
        "[]".into(),
        "false".into(),
        selection(0),
        selection(MAX_COST_QUERIES + 1),
        selection(1).replace("recorded_logical_cost", "none"),
        selection(1).replace("recorded_logical_cost", "raw_state"),
        selection(1).replace("\"queries\":1", "\"queries\":\"1\""),
        selection(1).replace("\"queries\":1", "\"queries\":1.5"),
        selection(1).replacen('{', "{\"queries\":1,", 1),
        selection(1).replacen('{', "{\"effect_authority\":true,", 1),
        selection(1).replacen('{', "{\"numerical_replay_events\":1,", 1),
    ] {
        assert!(
            Settings::decode(with_cost(&original, &invalid).as_bytes()).is_err(),
            "accepted {invalid}"
        );
    }
    assert!(
        Settings::decode(with_cost(&profile_json(path, identity, 0, 0), "null").as_bytes())
            .is_err()
    );
    let duplicate = with_cost(&with_cost(&original, &selection(1)), &selection(2));
    assert!(Settings::decode(duplicate.as_bytes()).is_err());
}

#[test]
fn cost_is_separate_from_inspection_and_absence_never_becomes_zero_cost() {
    let ordinary = Fixture::new(1, 0);
    let mut service = ordinary.start();
    let denied = read(&ordinary, &mut service);
    assert_eq!(
        field(&denied, &["envelope", "reason_code"]).as_str(),
        Some("CapabilityUnsupported")
    );
    known(
        &ordinary.query(&mut service, ordinary.request(Verb::Situation)),
        "situation",
    );
    service.retire();

    let fixture = fixture(2);
    let mut service = fixture.start();
    let absent = read(&fixture, &mut service);
    let value = known_cost(&fixture, &absent);
    assert_eq!(
        field(value, &["numerical", "state"]).as_str(),
        Some("unknown")
    );
    assert_eq!(
        field(value, &["numerical", "reason"]).as_str(),
        Some("numerical_source_not_installed")
    );
    let denied = fixture.query(&mut service, fixture.request(Verb::Situation));
    assert_eq!(
        field(&denied, &["envelope", "reason_code"]).as_str(),
        Some("CapabilityUnsupported")
    );
    assert_eq!(remaining(&service), 1);
    service
        .active
        .as_mut()
        .unwrap()
        .cost
        .take()
        .unwrap()
        .revoke();
    let withdrawn = read(&fixture, &mut service);
    assert_eq!(
        field(&withdrawn, &["result", "value", "knowledge", "state"]).as_str(),
        Some("withheld")
    );
    assert_eq!(
        field(&withdrawn, &["envelope", "reason_code"]).as_str(),
        Some("DeniedByPolicy")
    );
    service.retire();
    assert!(!fixture.settings.socket.exists());
}

#[test]
fn real_operator_cost_tracks_computed_and_held_tokens_across_finite_reconnects() {
    let (mut fixture, _storage) = decoder_fixture(3);
    let original_files = fixture.files();
    let mut service = fixture.start();
    assert_eq!(fixture.files(), original_files);
    let empty = read(&fixture, &mut service);
    let value = numerical(&fixture, &empty);
    assert_eq!(field(value, &["numerical", "tokens"]).as_str(), Some("0"));
    assert_eq!(
        field(value, &["monitoring", "frame_reviews"]).as_str(),
        Some("0")
    );
    {
        let mut host = fixture.driver.supervisor_mut().host_mut().unwrap();
        assert!(matches!(
            native::forced(&mut host, 0),
            MonitoredStep::Released(_)
        ));
    }
    let computed = read(&fixture, &mut service);
    let value = numerical(&fixture, &computed);
    assert_eq!(field(value, &["numerical", "tokens"]).as_str(), Some("1"));
    {
        let mut host = fixture.driver.supervisor_mut().host_mut().unwrap();
        assert!(matches!(
            native::sampled(&mut host),
            MonitoredSampledStep::Held(_)
        ));
    }
    let held = read(&fixture, &mut service);
    let value = numerical(&fixture, &held);
    assert_eq!(field(value, &["numerical", "tokens"]).as_str(), Some("2"));
    assert_eq!(field(value, &["sampled_draws"]).as_str(), Some("1"));
    let original = fixture
        .driver
        .supervisor()
        .host()
        .unwrap()
        .decoder_inspection()
        .unwrap();
    assert_eq!(
        field(value, &["monitoring", "frame_reviews"])
            .as_str()
            .unwrap()
            .parse::<u64>()
            .unwrap(),
        original.numerical.monitoring.frame_reviews
    );
    assert_eq!(remaining(&service), 0);
    let exhausted = read(&fixture, &mut service);
    assert_eq!(
        field(&exhausted, &["envelope", "reason_code"]).as_str(),
        Some("BudgetExhausted")
    );
    assert_eq!(remaining(&service), 0);
    let publication = fixture.driver.supervisor().host().unwrap().inspect();
    assert_eq!(publication.executions, 0);
    assert_eq!(publication.control.ledger.charged, 0);
    service.retire();
    assert!(!fixture.settings.socket.exists());
}

#[test]
fn observing_cost_preserves_the_independent_one_use_admission_snapshot() {
    let mut fixture = fixture(1);
    fixture.snapshot();
    let mut service = fixture.start();
    let response = read(&fixture, &mut service);
    known_cost(&fixture, &response);
    assert_eq!(remaining(&service), 0);
    let ticket = fixture.port.submit(8, &fixture.proposal()).unwrap();
    assert_eq!(
        fixture.port.poll(&ticket),
        Knowledge::Pending { request: 8 }
    );
    assert_eq!(
        fixture
            .driver
            .supervisor()
            .host()
            .unwrap()
            .inspect()
            .executions,
        0
    );
    service.retire();
}

#[test]
fn faulted_operator_owner_has_no_cached_cost_response_or_replenished_budget() {
    let mut fixture = fixture(2);
    let mut service = fixture.start();
    let original = read(&fixture, &mut service);
    known_cost(&fixture, &original);
    assert_eq!(remaining(&service), 1);
    fs::write(
        fixture.config.store.join("delivery.pending"),
        b"occupied stage",
    )
    .unwrap();
    {
        let mut host = fixture.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        assert!(host.observe_time(revision, ElapsedTick(1_001)).is_err());
    }
    let unavailable = read(&fixture, &mut service);
    assert_eq!(
        field(&unavailable, &["result", "value", "knowledge", "state"]).as_str(),
        Some("unknown")
    );
    assert_eq!(
        field(&unavailable, &["envelope", "reason_code"]).as_str(),
        Some("LowerLayerUnverified")
    );
    assert_eq!(remaining(&service), 1);
    service.retire();
}
