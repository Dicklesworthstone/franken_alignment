//! Tower reset uses the original learned owner and explicit supervisor scheduling.
//! Synthetic controls exercise custody and wire semantics, not restart qualification.
use super::*;
use crate::action::consequence::delivery::persistent::requests::actor::{
    FileActorSupervisor, FileStreamResetBlockReason, FileStreamResetOutcome,
    FileStreamResetReceipt, FileStreamResetSelection, FileSupervisorStreamResetGrant,
};
use crate::action::consequence::oversight::actor::Knowledge as NativeKnowledge;
use crate::address_resolver::{Address, CallerScope, Noun};
use crate::knowledge_surface::KNOWLEDGE_JSON_LIMITS;
use crate::strict_json;
use crate::tower::publication::{
    OperatorCapabilityKind, PublicationLimits, PublicationResponse, PublicationResult,
    PublicationTower,
};
use crate::tower::{
    ReadArguments, ReasonCode, TowerAccess, TowerEncodingError, TowerInstallError, TowerRequest,
    Verb, decode_request, encode_request,
};
use crate::typestate_cx::PurposeTag;

type Supervisor = FileActorSupervisor<FileOversight>;

fn mount() -> Address {
    let scope = stream_delivery_profile().delivery.scope;
    Address::new(
        scope.tenant.to_string(),
        Noun::Run,
        scope.run.to_string(),
        Some(41),
    )
    .unwrap()
}

fn access(operator: bool, permit: bool) -> TowerAccess {
    TowerAccess::new(
        CallerScope::full_tenant_access(&mount().tenant),
        operator,
        if permit {
            vec![PurposeTag::Permit]
        } else {
            Vec::new()
        },
        0,
    )
}

fn mounted(
    root: &Directory,
) -> (
    PublicationTower,
    Supervisor,
    FileSupervisorStreamResetGrant,
    TowerRequest,
    usize,
) {
    let config = stream_config();
    let (host, _, first_incident) = prepared(root, &config);
    let allowance = budget(&host);
    let selected = FileStreamResetSelection::new(
        1,
        first_incident,
        instruction(&host, 900).binding,
        vec![host.inspect().target],
        allowance,
    )
    .unwrap();
    let maximum = usize::try_from(host.revision()).unwrap() + 8;
    let (actor, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let (port, grant) = supervisor
        .learned_stream_reset_port(16, 1, maximum, 2 * maximum, allowance)
        .unwrap();
    let mut facade = PublicationTower::new_learned_control_operator(
        mount(),
        actor,
        PublicationLimits::default(),
    )
    .unwrap();
    facade.set_stream_reset(Some(port)).unwrap();
    let mut query = TowerRequest::new("select-original-stream-reset", mount(), Verb::Next);
    query.arguments = ReadArguments::StreamResetNext {
        operation: 900,
        selection: selected,
    };
    (facade, supervisor, grant, query, maximum)
}

fn exchange(facade: &mut PublicationTower, request: &TowerRequest) -> PublicationResponse {
    let encoded = encode_request(request).unwrap();
    assert_eq!(decode_request(encoded.as_bytes()).unwrap(), *request);
    let response = facade.exchange(&access(true, true), encoded.as_bytes());
    strict_json::parse(
        response.to_json().unwrap().as_bytes(),
        KNOWLEDGE_JSON_LIMITS,
    )
    .unwrap();
    response
}

fn action(response: &PublicationResponse) -> TowerRequest {
    let PublicationResult::StreamResetNext(linked) = &response.result else {
        panic!("original reset plan expected: {response:?}");
    };
    linked.action().unwrap().unwrap()
}

fn receipt(response: &PublicationResponse) -> &FileStreamResetReceipt {
    let PublicationResult::StreamReset(linked) = &response.result else {
        panic!("original reset progress expected: {response:?}");
    };
    let Ok(NativeKnowledge::Known { value, basis }) = linked.native() else {
        panic!("known original reset progress expected: {response:?}");
    };
    assert_eq!(
        value.after().unwrap_or(linked.attempted().expected()),
        *basis
    );
    assert_eq!(response.envelope.reason_code, None);
    assert!(!response.envelope.retry_safe);
    value
}

#[test]
fn tower_queue_requires_explicit_window_and_original_owner_advancement() {
    let root = Directory::new();
    let (mut facade, mut supervisor, grant, query, maximum) = mounted(&root);
    let before = bytes(&supervisor.host().unwrap());

    // Discovery reveals custody without spending a query or opening a window.
    let mut capabilities = TowerRequest::new("discover-stream-reset", mount(), Verb::Capabilities);
    capabilities.arguments = ReadArguments::OperatorCapabilities;
    let discovered = exchange(&mut facade, &capabilities);
    let PublicationResult::OperatorCapabilities(linked) = discovered.result else {
        panic!("capabilities");
    };
    let entry = linked
        .entries()
        .iter()
        .find(|entry| entry.kind() == OperatorCapabilityKind::StreamReset)
        .unwrap();
    assert!(entry.configured() && entry.route_connected() && entry.purpose_allowed());
    let Some(NativeKnowledge::Known { value, .. }) = entry.native() else {
        panic!("original grant");
    };
    assert_eq!(
        value.limits()["remaining_numerical_replay_events"],
        2 * maximum
    );
    assert_eq!(grant.remaining_queries(), 16);

    let closed = exchange(&mut facade, &query);
    let PublicationResult::StreamResetNext(linked) = &closed.result else {
        panic!("plan");
    };
    let Ok(NativeKnowledge::Known { value, .. }) = linked.native() else {
        panic!("known");
    };
    assert_eq!(
        value.block_reason(),
        Some(FileStreamResetBlockReason::OutsideOpportunity)
    );
    assert!(linked.action().unwrap().is_none());
    assert_eq!(bytes(&supervisor.host().unwrap()), before);
    assert_eq!(grant.remaining_operations(), 1);

    supervisor.set_stream_reset_opportunity(true).unwrap();
    let request = action(&exchange(&mut facade, &query));
    let queued = exchange(&mut facade, &request);
    assert_eq!(receipt(&queued).outcome(), FileStreamResetOutcome::Pending);
    assert_eq!(receipt(&queued).replayed_events(), 0);
    assert_eq!(bytes(&supervisor.host().unwrap()), before);
    assert!(
        supervisor
            .host()
            .unwrap()
            .pending_learned_reset()
            .unwrap()
            .is_none()
    );
    assert_eq!(grant.remaining_operations(), 0);
    assert_eq!(grant.remaining_numerical_replay_events(), 0);
    assert_eq!(receipt(&exchange(&mut facade, &request)), receipt(&queued));

    let mut completed = None;
    for _ in 0..(4 * maximum + 16) {
        let original = supervisor.advance_stream_reset(1).unwrap().unwrap();
        let observed = exchange(&mut facade, &request);
        assert_eq!(receipt(&observed), &original);
        if original.outcome() == FileStreamResetOutcome::Completed {
            completed = Some(observed);
            break;
        }
        assert_ne!(original.outcome(), FileStreamResetOutcome::Failed);
        assert!(original.completion().is_none() && original.after().is_none());
    }
    let completed = completed.expect("finite original reset completed");
    assert!(
        receipt(&completed)
            .completion()
            .unwrap()
            .as_ref()
            .unwrap()
            .control()
            .restored
    );
    supervisor.set_stream_reset_opportunity(false).unwrap();
    let image = bytes(&supervisor.host().unwrap());
    assert_eq!(
        receipt(&exchange(&mut facade, &request)),
        receipt(&completed)
    );
    assert_eq!(bytes(&supervisor.host().unwrap()), image);
    assert_eq!(
        supervisor
            .host()
            .unwrap()
            .actor_snapshot()
            .unwrap()
            .incident_count,
        1
    );
    no_publication(&supervisor.host().unwrap());

    grant.revoke();
    let withheld = exchange(&mut facade, &request);
    assert_eq!(
        withheld.envelope.reason_code,
        Some(ReasonCode::DeniedByPolicy)
    );
    assert_eq!(bytes(&supervisor.host().unwrap()), image);
}

#[test]
fn reset_wire_rejects_noncanonical_selection_and_rebound_response_envelopes() {
    let root = Directory::new();
    let (mut facade, mut supervisor, _grant, query, _) = mounted(&root);
    let encoded = encode_request(&query).unwrap();
    for malformed in [
        encoded.replace("\"checkpoint\":\"1\"", "\"checkpoint\":\"01\""),
        encoded.replace("\"checkpoint\":\"1\"", "\"checkpoint\":1"),
        encoded.replace(
            "\"checkpoint\":\"1\"",
            "\"checkpoint\":\"1\",\"checkpoint\":\"1\"",
        ),
        encoded.replace("\"binding\":{", "\"unexpected\":true,\"binding\":{"),
        encoded.replace(
            "\"evidence_root_hex\":\"0808",
            "\"evidence_root_hex\":\"ZZ08",
        ),
    ] {
        assert_ne!(malformed, encoded, "fixture mutation must enter the wire");
        assert!(decode_request(malformed.as_bytes()).is_err());
    }
    supervisor.set_stream_reset_opportunity(true).unwrap();
    let planned = exchange(&mut facade, &query);
    let request = action(&planned);
    let encoded = encode_request(&request).unwrap();
    let wrong_kind = encoded.replace("\"kind\":\"learned_stream\"", "\"kind\":\"sample\"");
    assert_ne!(wrong_kind, encoded);
    assert!(decode_request(wrong_kind.as_bytes()).is_err());
    let mut missing_generation = request.clone();
    missing_generation.address.generation = None;
    assert!(encode_request(&missing_generation).is_err());
    let mut wrong_key = request.clone();
    wrong_key.idempotency_key = Some("901".into());
    assert!(encode_request(&wrong_key).is_err());

    let queued = exchange(&mut facade, &request);
    for original in [&planned, &queued] {
        let mut rebound = original.clone();
        rebound.envelope.operation_id.push_str("-other");
        assert_eq!(
            rebound.to_json().err(),
            Some(TowerEncodingError::InvalidKnowledge)
        );
        let mut rebound = original.clone();
        rebound.envelope.address.generation = Some(42);
        assert_eq!(
            rebound.to_json().err(),
            Some(TowerEncodingError::InvalidKnowledge)
        );
        let mut rebound = original.clone();
        rebound.envelope.retry_safe = !rebound.envelope.retry_safe;
        assert_eq!(
            rebound.to_json().err(),
            Some(TowerEncodingError::InvalidKnowledge)
        );
        let mut rebound = original.clone();
        rebound.envelope.reason_code = Some(ReasonCode::BudgetExhausted);
        assert_eq!(
            rebound.to_json().err(),
            Some(TowerEncodingError::InvalidKnowledge)
        );
    }
}

#[test]
fn reset_caller_and_owner_boundaries_precede_spending_or_disclosure() {
    let root = Directory::new();
    let (mut facade, mut supervisor, grant, query, _) = mounted(&root);
    let before = bytes(&supervisor.host().unwrap());
    for scope in [access(false, true), access(true, false)] {
        let response = facade.exchange(&scope, encode_request(&query).unwrap().as_bytes());
        assert!(matches!(response.result, PublicationResult::Refused(_)));
    }
    assert_eq!(grant.remaining_queries(), 16);
    assert_eq!(bytes(&supervisor.host().unwrap()), before);
    supervisor.set_stream_reset_opportunity(true).unwrap();
    let request = action(&exchange(&mut facade, &query));
    {
        let mut host = supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    let stale = exchange(&mut facade, &request);
    assert_eq!(
        stale.envelope.reason_code,
        Some(ReasonCode::StaleGeneration)
    );
    assert_eq!(grant.remaining_operations(), 1);
    assert!(
        supervisor
            .host()
            .unwrap()
            .pending_learned_reset()
            .unwrap()
            .is_none()
    );

    let foreign_root = Directory::new();
    let config = stream_config();
    let (foreign, _, _) = prepared(&foreign_root, &config);
    let allowance = budget(&foreign);
    let (_, foreign_supervisor) = foreign.into_learned_text_stream_actor_gateway().unwrap();
    let (foreign_port, foreign_grant) = foreign_supervisor
        .learned_stream_reset_port(4, 1, 4096, 8192, allowance)
        .unwrap();
    assert_eq!(
        facade.set_stream_reset(Some(foreign_port)).err(),
        Some(TowerInstallError::SnapshotMismatch)
    );
    let missing = exchange(&mut facade, &query);
    assert_eq!(
        missing.envelope.reason_code,
        Some(ReasonCode::CapabilityUnsupported)
    );
    assert_eq!(foreign_grant.remaining_queries(), 4);
    assert_eq!(grant.remaining_queries(), 15);
    no_publication(&supervisor.host().unwrap());
}
