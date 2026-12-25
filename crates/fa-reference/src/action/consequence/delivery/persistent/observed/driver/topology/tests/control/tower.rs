//! Real original source through strict operator Tower intake and sealed output.
use super::*;
use crate::address_resolver::{Address, CallerScope, Noun};
use crate::tower::publication::{PublicationLimits, PublicationResult, PublicationTower};
use crate::tower::{
    ReadArguments, TowerAccess, TowerRequest, Verb, decode_request, encode_request,
};
use crate::typestate_cx::PurposeTag;

fn mount() -> Address {
    Address::new("1", Noun::Run, "3", Some(41)).unwrap()
}
fn access(operator: bool) -> TowerAccess {
    TowerAccess::new(
        CallerScope::full_tenant_access("1"),
        operator,
        vec![PurposeTag::Permit],
        0,
    )
}
fn query(id: u64, action: Action) -> TowerRequest {
    let mut request = TowerRequest::new("source-plan", mount(), Verb::Next);
    request.arguments = ReadArguments::TopologyNext {
        operation: id,
        action,
    };
    request
}
fn next_action(tower: &mut PublicationTower, request: TowerRequest) -> TowerRequest {
    let response = tower.dispatch(&access(true), request);
    assert!(response.to_json().is_ok());
    let PublicationResult::TopologyNext(linked) = response.result else {
        panic!("typed topology plan");
    };
    linked.action().unwrap().unwrap()
}

#[test]
fn original_tower_queue_rebind_and_completion_keep_effect_and_current_eligibility_unobserved() {
    let mut case = Case::new(8);
    let next = replacement(2, 8, 0);
    let (port, grant) = case
        .driver
        .topology_control_port(8, 1, vec![(7, loaded(&next))])
        .unwrap();
    let mut tower = PublicationTower::new_control_operator(
        mount(),
        case.port.clone(),
        PublicationLimits::default(),
    )
    .unwrap();
    tower.set_topology_control(Some(port)).unwrap();
    open(&mut case);
    let action = next_action(&mut tower, query(60, Action::Rebind { selection: 7 }));
    let encoded = encode_request(&action).unwrap();
    assert_eq!(decode_request(encoded.as_bytes()).unwrap(), action);
    let bytes = case.root.bytes();
    let response = tower.dispatch(&access(true), action.clone());
    assert!(response.to_json().is_ok());
    assert_eq!(case.root.bytes(), bytes);
    let PublicationResult::TopologyControl(linked) = response.result else {
        panic!("queued topology");
    };
    assert!(
        matches!(linked.native(), Ok(Knowledge::Known { value, .. }) if value.outcome() == Outcome::Pending)
    );
    fs::write(case.root.topology(), &next).unwrap();
    case.driver.advance_topology_control().unwrap();
    let rebound = tower.dispatch(&access(true), action.clone());
    assert!(rebound.to_json().is_ok());
    case.driver.advance_topology_control().unwrap();
    let completed = tower.dispatch(&access(true), action);
    let encoded = completed.to_json().unwrap();
    assert!(encoded.contains("\"phase\":\"completed\""));
    assert!(encoded.contains("\"check\":\"verified\""));
    assert!(encoded.contains("\"effect_authority\":false"));
    assert!(encoded.contains("\"reason\":\"not_observed\""));
    assert_eq!(grant.remaining_operations(), 0);
    let mut changed = completed;
    changed.envelope.retry_safe = true;
    assert!(changed.to_json().is_err());
}

#[test]
fn actor_observer_wrong_generation_and_missing_permit_purpose_spend_no_topology_query() {
    let mut case = Case::new(8);
    let (port, grant) = case.driver.topology_control_port(8, 1, Vec::new()).unwrap();
    let mut tower = PublicationTower::new_control_operator(
        mount(),
        case.port.clone(),
        PublicationLimits::default(),
    )
    .unwrap();
    tower.set_topology_control(Some(port.clone())).unwrap();
    open(&mut case);
    let before = grant.remaining_queries();
    let _ = tower.dispatch(&access(false), query(61, Action::Refresh));
    let mut stale = query(61, Action::Refresh);
    stale.address.generation = Some(40);
    let _ = tower.dispatch(&access(true), stale);
    let denied = TowerAccess::new(CallerScope::full_tenant_access("1"), true, Vec::new(), 0);
    let _ = tower.dispatch(&denied, query(61, Action::Refresh));
    let mut actor =
        PublicationTower::new(mount(), case.port.clone(), PublicationLimits::default()).unwrap();
    actor.set_topology_control(Some(port)).unwrap();
    let _ = actor.dispatch(&access(true), query(61, Action::Refresh));
    assert_eq!(grant.remaining_queries(), before);
    assert_eq!(grant.remaining_operations(), 1);
    let mut discovery = TowerRequest::new("capabilities", mount(), Verb::Capabilities);
    discovery.arguments = ReadArguments::OperatorCapabilities;
    let response = tower.dispatch(&access(true), discovery);
    let json = response.to_json().unwrap();
    assert!(json.contains("\"capability\":\"topology_control\""));
    assert_eq!(grant.remaining_queries(), before);
}

#[test]
fn strict_topology_syntax_rejects_graph_upload_extra_fields_zero_selection_and_altered_audience() {
    let mut case = Case::new(8);
    let (port, _grant) = case.driver.topology_control_port(8, 1, Vec::new()).unwrap();
    let mut tower = PublicationTower::new_control_operator(
        mount(),
        case.port.clone(),
        PublicationLimits::default(),
    )
    .unwrap();
    tower.set_topology_control(Some(port)).unwrap();
    open(&mut case);
    let action = next_action(&mut tower, query(62, Action::Refresh));
    let encoded = encode_request(&action).unwrap();
    for damaged in [
        encoded.replace(
            "\"kind\":\"topology_refresh\"",
            "\"kind\":\"topology_refresh\",\"graph\":{}",
        ),
        encoded.replace(
            "\"kind\":\"topology_refresh\"",
            "\"kind\":\"topology_rebind\",\"selection\":\"0\"",
        ),
        encoded.replace("\"source_checks\":\"1\"", "\"source_checks\":\"01\""),
        encoded.replace("\"fa://1/run/3@41\"", "\"fa://1/run/4@41\""),
        encoded.replace("\"idempotency_key\":\"62\"", "\"idempotency_key\":\"63\""),
    ] {
        assert_ne!(damaged, encoded);
        assert!(decode_request(damaged.as_bytes()).is_err());
    }
    let mut bad = action;
    let ReadArguments::TopologyControl { request } = bad.arguments else {
        unreachable!();
    };
    let mut expected = request.expected();
    expected.source_checks += 1;
    bad.arguments = ReadArguments::TopologyControl {
        request: FileTopologyRequest::new(request.operation(), expected, request.action()).unwrap(),
    };
    let response = tower.dispatch(&access(true), bad);
    assert!(response.to_json().is_ok());
    let PublicationResult::TopologyControl(linked) = response.result else {
        panic!("native stale predecessor");
    };
    assert_eq!(linked.native(), &Err(Fault::StalePredecessor));
}

#[test]
fn foreign_installation_withdraws_prior_route_without_spending_either_grant() {
    let case = Case::new(8);
    let other = Case::new(8);
    let (port, grant) = case.driver.topology_control_port(4, 1, Vec::new()).unwrap();
    let (foreign, other_grant) = other
        .driver
        .topology_control_port(4, 1, Vec::new())
        .unwrap();
    let mut tower = PublicationTower::new_control_operator(
        mount(),
        case.port.clone(),
        PublicationLimits::default(),
    )
    .unwrap();
    tower.set_topology_control(Some(port)).unwrap();
    assert!(tower.set_topology_control(Some(foreign)).is_err());
    assert!(!matches!(
        tower
            .dispatch(&access(true), query(63, Action::Refresh))
            .result,
        PublicationResult::TopologyNext(_)
    ));
    assert_eq!(grant.remaining_queries(), 4);
    assert_eq!(other_grant.remaining_queries(), 4);
}
