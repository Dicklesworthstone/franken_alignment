//! Original mediation Verify is conditional evidence, never a live cut grant.
#![cfg(unix)]
#![forbid(unsafe_code)]

#[path = "support/file_mediation.rs"]
mod graph;
#[path = "support/file_oversight_actor.rs"]
mod support;

use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::mediation::{
    FileMediationObserver, FileMediationUpdate,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileMediationVerificationOutcome as Outcome, FileMediationVerificationPin as Pin,
    FileMediationVerificationRejection as Rejection, FileMediationVerificationSnapshot,
    FileMediationVerificationUnknownReason as VerificationUnknown,
    FileSupervisorMediationVerificationGrant,
};
use fa_reference::action::consequence::mediation::{
    AuthorityGraph, Completeness, MAX_CHECK_EDGE_VISITS, MAX_CUT_NODES,
};
use fa_reference::action::consequence::oversight::actor::{
    ActorError, Knowledge as NativeKnowledge, UnknownReason as NativeUnknown,
};
use fa_reference::address_resolver::{Address, CallerScope, Noun};
use fa_reference::knowledge_surface::KNOWLEDGE_JSON_LIMITS;
use fa_reference::observation_algebra::{Knowledge, UnknownReason};
use fa_reference::strict_json::{self, Json};
use fa_reference::tower::publication::{
    PublicationLimits, PublicationResponse, PublicationResult, PublicationTower,
};
use fa_reference::tower::{
    ReadArguments, ReasonCode, ResponseStatus, TowerAccess, TowerDecodingError, TowerEncodingError,
    TowerInstallError, TowerRequest, Verb, VerbClass, decode_request, encode_request,
};
use support::{Port, Supervisor};

fn mount() -> Address {
    Address::new("1", Noun::Run, "3", Some(41)).unwrap()
}

fn access(operator: bool) -> TowerAccess {
    TowerAccess::new(
        CallerScope::full_tenant_access("1"),
        operator,
        Vec::new(),
        0,
    )
}

fn query() -> TowerRequest {
    let mut request = TowerRequest::new("original-mediation-cut", mount(), Verb::Verify);
    request.arguments = ReadArguments::MediationVerification {
        expected: Pin {
            graph_generation: 1,
            inventory_generation: 1,
            authority_epoch: 0,
        },
        enforcers: vec![2],
    };
    request
}

fn create(root: &support::Directory, variant: u8) -> (Port, Supervisor, FileMediationObserver) {
    let (mut host, _) = FileOversight::create(root.store(), support::profile()).unwrap();
    let graph = graph::graph(
        support::profile().delivery.scope,
        host.inspect().target,
        1,
        variant == 1,
    );
    let mut spec = graph.spec().clone();
    match variant {
        1 => {
            // The bypass path decreases numerically. Path order is evidence,
            // not a canonical set that the wire may sort.
            let reverse = |id| match id {
                1 => 3,
                3 => 1,
                other => other,
            };
            for node in &mut spec.nodes {
                node.id = reverse(node.id);
            }
            for edge in &mut spec.edges {
                edge.from = reverse(edge.from);
                edge.to = reverse(edge.to);
            }
        }
        2 => spec.edges.retain(|edge| edge.to != 3),
        3 => spec.completeness = Completeness::Unknown,
        4 => {
            spec.completeness = Completeness::DeclaredComplete {
                inventory_generation: 2,
            }
        }
        _ => {}
    }
    let observer = host
        .enable_mediation(host.revision(), AuthorityGraph::new(spec).unwrap())
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let (actor, supervisor) = host.into_actor_gateway();
    (actor, supervisor, observer)
}

fn install(
    actor: Port,
    supervisor: &Supervisor,
    queries: usize,
    checker_budget: usize,
) -> (PublicationTower, FileSupervisorMediationVerificationGrant) {
    let (port, grant) = supervisor
        .mediation_verification_port(queries, checker_budget)
        .unwrap();
    let mut tower =
        PublicationTower::new_control_operator(mount(), actor, PublicationLimits::default())
            .unwrap();
    tower.set_mediation_verification(Some(port)).unwrap();
    (tower, grant)
}

fn observed(response: &PublicationResponse) -> &FileMediationVerificationSnapshot {
    let PublicationResult::MediationVerification(linked) = &response.result else {
        panic!("expected original verification: {response:?}");
    };
    let Ok(NativeKnowledge::Known { value, basis }) = linked.native() else {
        panic!("expected original acknowledged observation: {response:?}");
    };
    assert_eq!(value.basis(), *basis);
    assert_eq!(value.request(), linked.query());
    assert_eq!(linked.registration(), &mount());
    value
}

fn field<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter()
        .fold(value, |value, name| value.get(name).unwrap())
}

fn json(response: &PublicationResponse) -> Json {
    strict_json::parse(
        response.to_json().unwrap().as_bytes(),
        KNOWLEDGE_JSON_LIMITS,
    )
    .unwrap()
}

#[test]
fn verify_request_is_read_only_canonical_and_full_width() {
    assert_eq!(Verb::Verify.class(), VerbClass::Read);
    let mut request = query();
    request.arguments = ReadArguments::MediationVerification {
        expected: Pin {
            graph_generation: u64::MAX,
            inventory_generation: u64::MAX - 1,
            authority_epoch: u64::MAX,
        },
        enforcers: vec![2, u64::MAX],
    };
    let encoded = encode_request(&request).unwrap();
    assert_eq!(decode_request(encoded.as_bytes()).unwrap(), request);
    let original = encode_request(&query()).unwrap();
    assert!(original.contains(r#""enforcers":["2"]"#));
    for replacement in [
        r#""enforcers":[]"#,
        r#""enforcers":["0"]"#,
        r#""enforcers":["2","2"]"#,
        r#""enforcers":["3","2"]"#,
        r#""enforcers":[2]"#,
        r#""enforcers":["02"]"#,
        r#""enforcers":["18446744073709551616"]"#,
    ] {
        let malformed = original.replace(r#""enforcers":["2"]"#, replacement);
        assert_eq!(
            decode_request(malformed.as_bytes()),
            Err(TowerDecodingError::MalformedRequest)
        );
    }
    for (before, after) in [
        (r#""kind":"mediation_cut""#, r#""kind":"certify""#),
        (r#""graph_generation":"1""#, r#""graph_generation":"0""#),
        (
            r#""inventory_generation":"1""#,
            r#""inventory_generation":1"#,
        ),
        (r#""authority_epoch":"0""#, r#""authority_epoch":"00""#),
    ] {
        assert_eq!(
            decode_request(original.replace(before, after).as_bytes()),
            Err(TowerDecodingError::MalformedRequest)
        );
    }
    let mut oversized = query();
    let ReadArguments::MediationVerification { enforcers, .. } = &mut oversized.arguments else {
        unreachable!()
    };
    *enforcers = (1..=MAX_CUT_NODES as u64 + 1).collect();
    assert_eq!(
        encode_request(&oversized),
        Err(TowerDecodingError::Capacity)
    );
    let mut wrong_verb = query();
    wrong_verb.verb = Verb::Get;
    assert_eq!(
        encode_request(&wrong_verb),
        Err(TowerDecodingError::MalformedRequest)
    );
    let empty = TowerRequest::new("missing-cut", mount(), Verb::Verify);
    assert_eq!(
        encode_request(&empty),
        Err(TowerDecodingError::MalformedRequest)
    );
}

#[test]
fn verified_wire_retains_the_exact_original_cut_without_certifying_or_publishing() {
    let root = support::Directory::new();
    let (actor, supervisor, _observer) = create(&root, 0);
    let before = supervisor.host().unwrap().inspect();
    let topology = supervisor.host().unwrap().mediation_snapshot().unwrap();
    assert!(topology.accepted.is_none() && topology.last_check.is_none());
    let bytes = std::fs::read(root.store().join("delivery.bin")).unwrap();
    let (mut tower, grant) = install(actor, &supervisor, 1, MAX_CHECK_EDGE_VISITS);
    let response = tower.dispatch(&access(true), query());
    let snapshot = observed(&response);
    let Outcome::Verified(cut) = snapshot.outcome() else {
        panic!("conditional verified cut");
    };
    assert_eq!(cut.gates(), &[2]);
    assert_eq!(cut.reachable(), &[1]);
    assert!(cut.edge_visits() > 0);
    assert_eq!(snapshot.basis().journal_revision, before.revision);
    assert_eq!(snapshot.basis().control_sequence, before.control.sequence);
    assert_eq!(
        snapshot.basis().authority_epoch,
        before.control.ledger.epoch
    );
    assert_eq!(snapshot.basis().recorded_at, before.control.ledger.elapsed);
    assert_eq!(response.envelope.status, ResponseStatus::Ok);
    assert_eq!(response.envelope.reason_code, None);
    let document = json(&response);
    assert_eq!(
        field(&document, &["result", "kind"]).as_str(),
        Some("mediation-verification")
    );
    let body = field(&document, &["result", "value"]);
    assert_eq!(
        field(body, &["schema"]).as_str(),
        Some("fa.mediation-verification/1")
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
    assert_eq!(
        field(body, &["expected", "authority_epoch"]).as_str(),
        Some("0")
    );
    assert_eq!(
        field(body, &["knowledge", "value", "outcome", "kind"]).as_str(),
        Some("verified")
    );
    let disclosed_graph = field(body, &["knowledge", "value", "graph"]);
    for absent in ["routes", "credentials", "family", "provenance", "accepted"] {
        assert!(disclosed_graph.get(absent).is_none());
    }
    assert_eq!(
        supervisor.host().unwrap().mediation_snapshot().unwrap(),
        topology
    );
    assert_eq!(supervisor.host().unwrap().inspect(), before);
    assert_eq!(
        std::fs::read(root.store().join("delivery.bin")).unwrap(),
        bytes
    );
    assert_eq!(before.executions, 0);
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn bypass_path_order_disconnection_and_inventory_gaps_remain_distinct() {
    for (variant, kind, reason) in [
        (1, "bypass", None),
        (2, "unreachable", None),
        (3, "unknown", Some(ReasonCode::LowerLayerUnverified)),
        (4, "unknown", Some(ReasonCode::LowerLayerUnverified)),
    ] {
        let root = support::Directory::new();
        let (actor, supervisor, _observer) = create(&root, variant);
        let before = supervisor.host().unwrap().mediation_snapshot().unwrap();
        let (mut tower, grant) = install(actor, &supervisor, 1, MAX_CHECK_EDGE_VISITS);
        let response = tower.dispatch(&access(true), query());
        let document = json(&response);
        let outcome = field(
            &document,
            &["result", "value", "knowledge", "value", "outcome"],
        );
        assert_eq!(field(outcome, &["kind"]).as_str(), Some(kind));
        assert_eq!(response.envelope.reason_code, reason);
        match variant {
            1 => {
                let Outcome::Bypass(path) = observed(&response).outcome() else {
                    unreachable!()
                };
                assert_eq!(path.nodes, [3, 1]);
                assert_eq!(path.edges, [3]);
                assert_eq!(
                    field(outcome, &["nodes"]).as_array().unwrap()[0].as_str(),
                    Some("3")
                );
                assert_eq!(
                    field(outcome, &["nodes"]).as_array().unwrap()[1].as_str(),
                    Some("1")
                );
            }
            2 => assert_eq!(
                observed(&response).outcome(),
                &Outcome::Unreachable { sinks: vec![3] }
            ),
            3 => assert_eq!(
                field(outcome, &["reason"]).as_str(),
                Some("incomplete_inventory")
            ),
            4 => assert_eq!(
                field(outcome, &["reason"]).as_str(),
                Some("stale_inventory")
            ),
            _ => unreachable!(),
        }
        assert_eq!(
            supervisor.host().unwrap().mediation_snapshot().unwrap(),
            before
        );
        assert_eq!(grant.remaining_queries(), 0);
    }
}

#[test]
fn absent_withdrawn_and_stale_sources_never_turn_into_verified_coverage() {
    let absent = support::Directory::new();
    let (host, _) = support::oversight::create(&absent);
    let (actor, supervisor) = host.into_actor_gateway();
    let (mut tower, grant) = install(actor, &supervisor, 1, MAX_CHECK_EDGE_VISITS);
    let response = tower.dispatch(&access(true), query());
    assert_eq!(
        observed(&response).outcome(),
        &Outcome::Unknown {
            reason: VerificationUnknown::SourceNotInstalled,
        }
    );
    let document = json(&response);
    for path in [
        &["result", "value", "knowledge", "basis", "graph_generation"][..],
        &[
            "result",
            "value",
            "knowledge",
            "basis",
            "inventory_generation",
        ][..],
        &["result", "value", "knowledge", "value", "graph"][..],
        &["result", "value", "knowledge", "value", "available"][..],
    ] {
        assert!(field(&document, path).is_null());
    }
    assert_eq!(grant.remaining_queries(), 0);

    let root = support::Directory::new();
    let (actor, mut supervisor, observer) = create(&root, 0);
    let (mut tower, grant) = install(actor, &supervisor, 4, MAX_CHECK_EDGE_VISITS);
    for coordinate in 0..3 {
        let mut request = query();
        let ReadArguments::MediationVerification { expected, .. } = &mut request.arguments else {
            unreachable!()
        };
        match coordinate {
            0 => expected.graph_generation = 2,
            1 => expected.inventory_generation = 2,
            _ => expected.authority_epoch = 1,
        }
        let response = tower.dispatch(&access(true), request);
        assert_eq!(observed(&response).outcome(), &Outcome::Stale);
        assert_eq!(
            response.envelope.reason_code,
            Some(ReasonCode::StaleGeneration)
        );
        response.to_json().unwrap();
    }
    {
        let mut host = supervisor.host_mut().unwrap();
        let update = FileMediationUpdate {
            operation: 1,
            expected_generation: 1,
            expected_authority_epoch: host.inspect().control.ledger.epoch,
            next: None,
        };
        let revision = host.revision();
        observer.update(&mut host, revision, &update).unwrap();
    }
    let before = supervisor.host().unwrap().inspect();
    let response = tower.dispatch(&access(true), query());
    assert_eq!(
        observed(&response).outcome(),
        &Outcome::Unknown {
            reason: VerificationUnknown::SourceWithdrawn,
        }
    );
    assert_eq!(observed(&response).available(), Some(false));
    assert_eq!(
        observed(&response).basis().authority_epoch,
        before.control.ledger.epoch
    );
    assert_eq!(
        response.envelope.reason_code,
        Some(ReasonCode::LowerLayerUnverified)
    );
    response.to_json().unwrap();
    assert_eq!(supervisor.host().unwrap().inspect(), before);
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn checker_failure_and_facade_reinstallation_cannot_refund_finite_queries() {
    let root = support::Directory::new();
    let (actor, supervisor, _observer) = create(&root, 0);
    let (port, grant) = supervisor.mediation_verification_port(2, 1).unwrap();
    let mut tower =
        PublicationTower::new_reconciliation_operator(mount(), actor, PublicationLimits::default())
            .unwrap();
    tower
        .set_mediation_verification(Some(port.clone()))
        .unwrap();
    let before = supervisor.host().unwrap().inspect();
    let response = tower.dispatch(&access(true), query());
    assert_eq!(
        observed(&response).outcome(),
        &Outcome::Rejected {
            reason: Rejection::CheckerBudgetExhausted,
        }
    );
    assert_eq!(
        response.envelope.reason_code,
        Some(ReasonCode::BudgetExhausted)
    );
    response.to_json().unwrap();
    tower.set_mediation_verification(None).unwrap();
    assert_eq!(
        tower.dispatch(&access(true), query()).envelope.reason_code,
        Some(ReasonCode::CapabilityUnsupported)
    );
    tower.set_mediation_verification(Some(port)).unwrap();
    let mut unregistered = query();
    let ReadArguments::MediationVerification { enforcers, .. } = &mut unregistered.arguments else {
        unreachable!()
    };
    *enforcers = vec![99];
    let response = tower.dispatch(&access(true), unregistered);
    assert_eq!(
        observed(&response).outcome(),
        &Outcome::Rejected {
            reason: Rejection::UnregisteredGates,
        }
    );
    assert_eq!(
        response.envelope.reason_code,
        Some(ReasonCode::IntegrityFailure)
    );
    response.to_json().unwrap();
    let exhausted = tower.dispatch(&access(true), query());
    let PublicationResult::MediationVerification(linked) = &exhausted.result else {
        unreachable!()
    };
    assert_eq!(linked.native(), &Err(ActorError::Capacity));
    exhausted.to_json().unwrap();
    assert_eq!(grant.remaining_queries(), 0);
    assert_eq!(supervisor.host().unwrap().inspect(), before);
}

#[test]
fn unauthorized_malformed_and_wrong_owner_queries_cannot_spend_custody() {
    let root = support::Directory::new();
    let other = support::Directory::new();
    let (actor, supervisor, _observer) = create(&root, 0);
    let (_, foreign, _foreign_observer) = create(&other, 0);
    let (port, grant) = supervisor
        .mediation_verification_port(1, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let (foreign_port, foreign_grant) = foreign
        .mediation_verification_port(1, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let mut tower =
        PublicationTower::new_control_operator(mount(), actor, PublicationLimits::default())
            .unwrap();
    tower
        .set_mediation_verification(Some(port.clone()))
        .unwrap();
    assert!(matches!(
        tower.dispatch(&access(false), query()).result,
        PublicationResult::Refused(Knowledge::Withheld { .. })
    ));
    let other_tenant = TowerAccess::new(CallerScope::full_tenant_access("2"), true, Vec::new(), 0);
    assert!(matches!(
        tower.dispatch(&other_tenant, query()).result,
        PublicationResult::Refused(Knowledge::Withheld { .. })
    ));
    for (address, reason) in [
        (
            Address::new("1", Noun::Run, "3", Some(40)).unwrap(),
            ReasonCode::StaleGeneration,
        ),
        (
            Address::new("1", Noun::Run, "9", Some(41)).unwrap(),
            ReasonCode::MissingRequiredObservation,
        ),
    ] {
        let mut request = query();
        request.address = address;
        assert_eq!(
            tower.dispatch(&access(true), request).envelope.reason_code,
            Some(reason)
        );
    }
    let mut malformed = query();
    malformed.arguments = ReadArguments::None;
    assert_eq!(
        tower
            .dispatch(&access(true), malformed)
            .envelope
            .reason_code,
        Some(ReasonCode::IntegrityFailure)
    );
    assert_eq!(
        tower.set_mediation_verification(Some(foreign_port)),
        Err(TowerInstallError::SnapshotMismatch)
    );
    assert_eq!(
        tower.dispatch(&access(true), query()).envelope.reason_code,
        Some(ReasonCode::CapabilityUnsupported)
    );
    assert_eq!(grant.remaining_queries(), 1);
    assert_eq!(foreign_grant.remaining_queries(), 1);
    tower.set_mediation_verification(Some(port)).unwrap();
    let mut generationless = query();
    generationless.address.generation = None;
    let response = tower.dispatch(&access(true), generationless);
    assert!(matches!(
        observed(&response).outcome(),
        Outcome::Verified(_)
    ));
    response.to_json().unwrap();
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn borrowed_dropped_and_revoked_custody_remains_unavailable_without_cached_graphs() {
    let root = support::Directory::new();
    let (actor, mut supervisor, _observer) = create(&root, 0);
    let (mut tower, grant) = install(actor, &supervisor, 2, MAX_CHECK_EDGE_VISITS);
    {
        let _borrow = supervisor.host_mut().unwrap();
        let response = tower.dispatch(&access(true), query());
        let PublicationResult::MediationVerification(linked) = &response.result else {
            unreachable!()
        };
        assert_eq!(
            linked.native(),
            &Ok(NativeKnowledge::Unknown {
                reason: NativeUnknown::ControllerUnavailable,
            })
        );
        response.to_json().unwrap();
    }
    assert_eq!(grant.remaining_queries(), 2);
    observed(&tower.dispatch(&access(true), query()));
    drop(supervisor);
    let unavailable = tower.dispatch(&access(true), query());
    assert_eq!(
        unavailable.envelope.reason_code,
        Some(ReasonCode::LowerLayerUnverified)
    );
    unavailable.to_json().unwrap();
    assert_eq!(grant.remaining_queries(), 1);
    grant.revoke();
    let revoked = tower.dispatch(&access(true), query());
    assert_eq!(
        revoked.envelope.reason_code,
        Some(ReasonCode::DeniedByPolicy)
    );
    revoked.to_json().unwrap();
}

#[test]
fn sealed_proofs_reject_envelope_rebinding_and_do_not_retry_failed_encoding() {
    let root = support::Directory::new();
    let (actor, supervisor, _observer) = create(&root, 0);
    let (mut tower, grant) = install(actor, &supervisor, 1, MAX_CHECK_EDGE_VISITS);
    let response = tower.dispatch(&access(true), query());
    for change in 0..11 {
        let mut forged = response.clone();
        match change {
            0 => forged.envelope.address.tenant = "2".into(),
            1 => forged.envelope.address.id = "9".into(),
            2 => forged.envelope.address.generation = Some(42),
            3 => forged.envelope.operation_id = "different-query".into(),
            4 => forged.envelope.idempotency_key = Some("different-key".into()),
            5 => forged.envelope.generation = Knowledge::unknown(UnknownReason::Incomplete),
            6 => forged.envelope.reason_code = Some(ReasonCode::BudgetExhausted),
            7 => forged.envelope.status = ResponseStatus::Error,
            8 => forged.envelope.retry_safe = false,
            9 => forged.envelope.missing = vec![mount()],
            _ => forged.envelope.would_change_this = vec![mount()],
        }
        assert_eq!(forged.to_json(), Err(TowerEncodingError::InvalidKnowledge));
    }
    let mut too_small = response;
    too_small.envelope.limits.max_response_bytes = 64;
    assert_eq!(too_small.to_json(), Err(TowerEncodingError::OutputLimit));
    assert_eq!(grant.remaining_queries(), 0);
}
