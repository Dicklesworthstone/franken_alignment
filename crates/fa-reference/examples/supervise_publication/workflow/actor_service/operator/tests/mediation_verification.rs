//! Authenticated original-owner Verify remains separate from certification.
//! Every response is checked against actual durable state and finite custody.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::mediation::{
    FileMediationObserver, FileMediationUpdate,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileMediationVerificationPin, MAX_MEDIATION_VERIFICATION_EDGE_VISITS,
    MAX_MEDIATION_VERIFICATION_QUERIES,
};
use fa_reference::action::consequence::mediation::{CutCheck, MAX_CHECK_EDGE_VISITS};

#[path = "../../../../../../tests/support/file_mediation.rs"]
mod topology;

fn with_verification(profile: &str, selected: &str) -> String {
    profile.replacen('{', &format!("{{\"mediation_verification\":{selected},"), 1)
}

fn selection(queries: usize, budget: usize) -> String {
    format!(
        r#"{{"queries":{queries},"checker_edge_budget":{budget},"disclosure":"declared_graph_cut"}}"#
    )
}

fn fixture(queries: usize, budget: usize) -> Fixture {
    let mut fixture = Fixture::new(1, 0);
    fixture.settings = Settings::decode(
        with_verification(
            &profile_json(&fixture.settings.socket, fixture.settings.operator, 0, 0),
            &selection(queries, budget),
        )
        .as_bytes(),
    )
    .unwrap();
    fixture.settings.connection_limit = 8;
    fixture
}

fn mediated(queries: usize, budget: usize) -> (Fixture, FileMediationObserver) {
    let mut fixture = fixture(queries, budget);
    let graph = topology::graph(
        fixture.config.profile.delivery.scope,
        fixture.config.profile.delivery.target,
        1,
        false,
    );
    // Register the graph before any clock/control event or actor request.
    // This original owner replaces only the unused ordinary fixture owner.
    let store = fixture._root.0.join("mediation-store");
    let (mut host, human) = FileOversight::create(&store, fixture.config.profile.clone()).unwrap();
    let observer = host.enable_mediation(host.revision(), graph).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1_000))
        .unwrap();
    let (port, driver) = host.into_supervised_driver();
    fixture.config.store = store;
    fixture.port = port;
    fixture.driver = driver;
    fixture.human = human;
    (fixture, observer)
}

fn request(fixture: &Fixture, generation: u64, epoch: u64) -> TowerRequest {
    let mut request = fixture.request(Verb::Verify);
    request.arguments = ReadArguments::MediationVerification {
        expected: FileMediationVerificationPin {
            graph_generation: generation,
            inventory_generation: generation,
            authority_epoch: epoch,
        },
        enforcers: vec![2],
    };
    request
}

fn remaining(service: &Service) -> usize {
    service
        .active
        .as_ref()
        .unwrap()
        .mediation_verification
        .as_ref()
        .unwrap()
        .remaining_queries()
}

fn read(fixture: &Fixture, service: &mut Service, request: TowerRequest) -> Json {
    let before = fixture.files();
    let original = fixture.driver.supervisor().host().unwrap().inspect();
    let topology = fixture
        .driver
        .supervisor()
        .host()
        .unwrap()
        .mediation_snapshot()
        .ok();
    let response = fixture.query(service, request);
    assert_eq!(fixture.files(), before);
    assert_eq!(
        fixture.driver.supervisor().host().unwrap().inspect(),
        original
    );
    assert_eq!(
        fixture
            .driver
            .supervisor()
            .host()
            .unwrap()
            .mediation_snapshot()
            .ok(),
        topology
    );
    assert_eq!(fixture.config.source.status().read_attempts, 0);
    response
}

fn outcome<'a>(fixture: &Fixture, response: &'a Json, expected: &str) -> &'a Json {
    known(response, "mediation-verification");
    let body = field(response, &["result", "value"]);
    assert_eq!(
        field(body, &["schema"]).as_str(),
        Some("fa.mediation-verification/1")
    );
    assert_eq!(field(body, &["operation"]).as_str(), Some("verify"));
    assert_eq!(
        field(body, &["disclosure"]).as_str(),
        Some("declared_graph_cut")
    );
    assert_eq!(
        field(body, &["claim_scope"]).as_str(),
        Some("declared_graph_only")
    );
    assert_eq!(field(body, &["effect_authority"]).as_bool(), Some(false));
    assert_eq!(
        field(body, &["enforcer_certification"]).as_bool(),
        Some(false)
    );
    let original = fixture.driver.supervisor().host().unwrap().inspect();
    let basis = field(body, &["knowledge", "basis"]);
    for (name, selected) in [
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
            selected
        );
    }
    let value = field(body, &["knowledge", "value"]);
    assert_eq!(field(value, &["outcome", "kind"]).as_str(), Some(expected));
    value
}

#[test]
fn verification_profile_requires_explicit_bounded_graph_disclosure_and_checker_work() {
    let identity = PeerPolicy::new(1, 2, Some(3)).unwrap();
    let socket = Path::new("/operator/verification.sock");
    let original = profile_json(socket, identity, 1, 1);
    for compatible in [original.clone(), with_verification(&original, "null")] {
        assert!(
            Settings::decode(compatible.as_bytes())
                .unwrap()
                .mediation_verification
                .is_none()
        );
    }
    for (queries, budget) in [
        (1, 1),
        (
            MAX_MEDIATION_VERIFICATION_QUERIES,
            MAX_MEDIATION_VERIFICATION_EDGE_VISITS,
        ),
    ] {
        let decoded = Settings::decode(
            with_verification(
                &profile_json(socket, identity, 0, 0),
                &selection(queries, budget),
            )
            .as_bytes(),
        )
        .unwrap();
        decoded.check_generated_operator().unwrap();
        decoded.check_learned_operator().unwrap();
        let selected = decoded.mediation_verification.unwrap();
        assert_eq!(
            (selected.queries, selected.checker_edge_budget),
            (queries, budget)
        );
        assert_eq!(selected.disclosure, "declared_graph_cut");
    }
    for invalid in [
        "{}".to_owned(),
        "[]".into(),
        "false".into(),
        selection(0, 1),
        selection(MAX_MEDIATION_VERIFICATION_QUERIES + 1, 1),
        selection(1, 0),
        selection(1, MAX_MEDIATION_VERIFICATION_EDGE_VISITS + 1),
        selection(1, 64).replace("declared_graph_cut", "certified_enforcement"),
        selection(1, 64).replace("\"queries\":1", "\"queries\":\"1\""),
        selection(1, 64).replace("\"checker_edge_budget\":64", "\"checker_edge_budget\":64.5"),
        selection(1, 64).replacen('{', "{\"queries\":1,", 1),
        selection(1, 64).replacen('{', "{\"effect_authority\":true,", 1),
        selection(1, 64).replacen('{', "{\"source_refresh\":true,", 1),
    ] {
        assert!(
            Settings::decode(with_verification(&original, &invalid).as_bytes()).is_err(),
            "accepted {invalid}"
        );
    }
    assert!(
        Settings::decode(
            with_verification(&profile_json(socket, identity, 0, 0), "null",).as_bytes()
        )
        .is_err()
    );
    let duplicate = with_verification(
        &with_verification(&original, &selection(1, 64)),
        &selection(2, 128),
    );
    assert!(Settings::decode(duplicate.as_bytes()).is_err());
}

#[test]
fn original_uncertified_graph_verifies_over_finite_operator_reconnects_without_installing_a_cut() {
    let (fixture, _observer) = mediated(2, 64);
    let mut service = fixture.start();
    let first = read(&fixture, &mut service, request(&fixture, 1, 0));
    let value = outcome(&fixture, &first, "verified");
    assert_eq!(field(value, &["available"]).as_bool(), Some(true));
    assert_eq!(field(value, &["checker_edge_budget"]).as_str(), Some("64"));
    assert_eq!(remaining(&service), 1);
    let original = fixture
        .driver
        .supervisor()
        .host()
        .unwrap()
        .mediation_snapshot()
        .unwrap();
    assert!(original.accepted.is_none() && original.last_check.is_none());

    let stale = read(&fixture, &mut service, request(&fixture, 2, 0));
    outcome(&fixture, &stale, "stale");
    assert_eq!(
        field(&stale, &["envelope", "reason_code"]).as_str(),
        Some("StaleGeneration")
    );
    assert_eq!(remaining(&service), 0);
    let exhausted = read(&fixture, &mut service, request(&fixture, 1, 0));
    assert_eq!(
        field(&exhausted, &["envelope", "reason_code"]).as_str(),
        Some("BudgetExhausted")
    );
    assert_eq!(remaining(&service), 0);
    let actual = fixture
        .driver
        .supervisor()
        .host()
        .unwrap()
        .mediation_snapshot()
        .unwrap();
    assert!(actual.accepted.is_none() && actual.last_check.is_none());
    service.retire();
    assert!(!fixture.settings.socket.exists());
}

#[test]
fn independent_certification_and_one_use_admission_remain_separate_from_verification() {
    let (mut fixture, observer) = mediated(1, 64);
    {
        let mut host = fixture.driver.supervisor_mut().host_mut().unwrap();
        let proposal = host
            .mediation_snapshot()
            .unwrap()
            .graph
            .propose_cut(&[2])
            .unwrap();
        let revision = host.revision();
        let epoch = host.inspect().control.ledger.epoch;
        assert!(matches!(
            observer
                .certify(&mut host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS,)
                .unwrap()
                .unwrap(),
            CutCheck::Verified(_)
        ));
    }
    fixture.snapshot();
    let mut service = fixture.start();
    let response = read(&fixture, &mut service, request(&fixture, 1, 0));
    outcome(&fixture, &response, "verified");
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
fn withdrawn_source_cannot_be_requalified_by_reading_its_retained_graph() {
    let (mut fixture, observer) = mediated(3, 64);
    let mut service = fixture.start();
    let first = read(&fixture, &mut service, request(&fixture, 1, 0));
    outcome(&fixture, &first, "verified");
    {
        let mut host = fixture.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        observer
            .update(
                &mut host,
                revision,
                &FileMediationUpdate {
                    operation: 1,
                    expected_generation: 1,
                    expected_authority_epoch: 0,
                    next: None,
                },
            )
            .unwrap();
    }
    let epoch = fixture
        .driver
        .supervisor()
        .host()
        .unwrap()
        .inspect()
        .control
        .ledger
        .epoch;
    let withdrawn = read(&fixture, &mut service, request(&fixture, 1, epoch));
    let value = outcome(&fixture, &withdrawn, "unknown");
    assert_eq!(field(value, &["available"]).as_bool(), Some(false));
    assert_eq!(
        field(value, &["outcome", "reason"]).as_str(),
        Some("source_withdrawn")
    );
    assert_eq!(
        field(&withdrawn, &["envelope", "reason_code"]).as_str(),
        Some("LowerLayerUnverified")
    );
    {
        let graph = topology::graph(
            fixture.config.profile.delivery.scope,
            fixture.config.profile.delivery.target,
            2,
            false,
        );
        let mut host = fixture.driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        observer
            .update(
                &mut host,
                revision,
                &FileMediationUpdate {
                    operation: 2,
                    expected_generation: 1,
                    expected_authority_epoch: epoch,
                    next: Some(graph),
                },
            )
            .unwrap();
    }
    let epoch = fixture
        .driver
        .supervisor()
        .host()
        .unwrap()
        .inspect()
        .control
        .ledger
        .epoch;
    let current = read(&fixture, &mut service, request(&fixture, 2, epoch));
    outcome(&fixture, &current, "verified");
    assert!(
        fixture
            .driver
            .supervisor()
            .host()
            .unwrap()
            .mediation_snapshot()
            .unwrap()
            .accepted
            .is_none()
    );
    assert_eq!(remaining(&service), 0);
    service.retire();
}

#[test]
fn absent_source_absent_grant_and_revocation_keep_their_original_distinct_meanings() {
    let ordinary = Fixture::new(1, 0);
    let mut service = ordinary.start();
    let unsupported = read(&ordinary, &mut service, request(&ordinary, 1, 0));
    assert_eq!(
        field(&unsupported, &["envelope", "reason_code"]).as_str(),
        Some("CapabilityUnsupported")
    );
    service.retire();

    let fixture = fixture(2, 64);
    let mut service = fixture.start();
    let absent = read(&fixture, &mut service, request(&fixture, 1, 0));
    let value = outcome(&fixture, &absent, "unknown");
    assert!(matches!(field(value, &["graph"]), Json::Null));
    assert!(matches!(field(value, &["available"]), Json::Null));
    assert_eq!(
        field(value, &["outcome", "reason"]).as_str(),
        Some("source_not_installed")
    );
    assert_eq!(remaining(&service), 1);
    service
        .active
        .as_mut()
        .unwrap()
        .mediation_verification
        .take()
        .unwrap()
        .revoke();
    let revoked = read(&fixture, &mut service, request(&fixture, 1, 0));
    assert_eq!(
        field(&revoked, &["result", "value", "knowledge", "state"]).as_str(),
        Some("withheld")
    );
    assert_eq!(
        field(&revoked, &["envelope", "reason_code"]).as_str(),
        Some("DeniedByPolicy")
    );
    service.retire();
}

#[test]
fn faulted_original_owner_has_no_cached_verification_or_refunded_queries() {
    let (mut fixture, _observer) = mediated(2, 64);
    let mut service = fixture.start();
    let original = read(&fixture, &mut service, request(&fixture, 1, 0));
    outcome(&fixture, &original, "verified");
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
    let unavailable = read(&fixture, &mut service, request(&fixture, 1, 0));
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
