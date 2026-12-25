//! Qualification and its loss retain the original graph, spent effects and
//! historical receipts while requiring a cut for the new authority epoch.
use super::*;
use fa_reference::action::consequence::mediation::{
    AuthorityGraph, CutCheck, MAX_CHECK_EDGE_VISITS,
};

#[path = "../support/mediation.rs"]
mod topology;

fn certify(broker: &mut DeliveryBroker, graph: &AuthorityGraph) {
    let before = broker.inspect();
    assert!(matches!(
        broker
            .certify_mediation(
                graph.spec().generation,
                before.ledger.epoch,
                &graph.propose_cut(&[3]).unwrap(),
                MAX_CHECK_EDGE_VISITS,
            )
            .unwrap(),
        CutCheck::Verified(_)
    ));
    assert_eq!(broker.inspect(), before);
}

fn mediated_pair() -> (DeliveryBroker, PublicationEndpoint, AuthorityGraph) {
    let mut endpoint =
        PublicationEndpoint::new(spec(0).target.unwrap(), Vec::new(), 200, 128).unwrap();
    let mut broker = DeliveryBroker::new(config(), &mut endpoint).unwrap();
    let graph = topology::graph(1);
    broker.enable_mediation(graph.clone()).unwrap();
    broker.observe_time(ElapsedTick(1)).unwrap();
    endpoint.observe_time(ElapsedTick(1)).unwrap();
    broker
        .confirm_fence(endpoint.install_fence(broker.fence_request()).unwrap())
        .unwrap();
    certify(&mut broker, &graph);
    // The independently supplied evidence refers to original completed review
    // sequences. Creation itself cannot manufacture that prior history.
    for id in 1..=2 {
        review(&mut broker, &endpoint, id);
        broker.cancel(id).unwrap();
    }
    (broker, endpoint, graph)
}

#[test]
fn qualification_requires_a_fresh_cut_and_preserves_unknown_effects_and_exact_retries() {
    let (mut broker, mut endpoint, graph) = mediated_pair();
    let original = send(&mut broker, &endpoint, 10);
    endpoint.deliver(&original).unwrap();
    broker.acknowledgment_lost(10).unwrap();
    let historical = broker.delivery_mediation(10).unwrap().cloned().unwrap();
    let (cancelled_action, cancelled_permit) = authorize(&mut broker, &endpoint, 11);
    let before = broker.inspect();
    let cut = broker.mediation_cut().cloned().unwrap();
    let dispatcher = broker.dispatcher_epoch();
    let request = activation(broker.controller(), 1, 2);
    let mut stale = request.clone();
    stale.expected_control_sequence += 1;
    assert_eq!(broker.activate_credibility(stale), Err(Error::Stale));
    assert_eq!(broker.inspect(), before);
    assert_eq!(broker.dispatcher_epoch(), dispatcher);
    assert!(broker.fence_confirmed());
    assert_eq!(broker.mediation_cut(), Some(&cut));

    let change = broker.activate_credibility(request.clone()).unwrap();
    let after = broker.inspect();
    assert_eq!(after.sequence, before.sequence + 1);
    assert_eq!(after.ledger.epoch, before.ledger.epoch + 1);
    assert_eq!(change.revocation_floor, after.ledger.epoch);
    assert_eq!(broker.dispatcher_epoch(), dispatcher + 1);
    assert!(!broker.fence_confirmed());
    assert_eq!(change.cancelled, vec![11]);
    assert_eq!(change.refunded_units, 5);
    assert_eq!(after.ledger.charged, before.ledger.charged);
    assert_eq!(after.ledger.reserved, 0);
    assert_eq!(after.ledger.stages[&10], ActionState::Unknown);
    assert_eq!(after.ledger.stages[&11], ActionState::Cancelled);
    assert_eq!(broker.mediation_graph(), Some(&graph));
    assert!(broker.mediation_cut().is_none());
    assert_eq!(broker.delivery_mediation(10).unwrap(), Some(&historical));
    assert!(
        broker
            .dispatch(&cancelled_permit, &cancelled_action, &snapshot())
            .is_err()
    );

    broker
        .confirm_fence(endpoint.install_fence(broker.fence_request()).unwrap())
        .unwrap();
    let mut proposed = spec(after.ledger.epoch);
    proposed.target = Some(endpoint.target());
    assert_eq!(
        broker.propose(12, proposed, &snapshot()).unwrap_err(),
        Error::Incomplete
    );
    assert_eq!(broker.inspect(), after);
    assert_eq!(
        broker.certify_mediation(
            graph.spec().generation,
            before.ledger.epoch,
            &graph.propose_cut(&[3]).unwrap(),
            MAX_CHECK_EDGE_VISITS,
        ),
        Err(Error::Stale)
    );
    certify(&mut broker, &graph);
    let fresh = broker.mediation_cut().cloned().unwrap();
    assert_eq!(
        broker.activate_credibility(request.clone()).unwrap(),
        change
    );
    assert_eq!(broker.inspect(), after);
    assert_eq!(broker.mediation_cut(), Some(&fresh));
    assert_eq!(broker.dispatcher_epoch(), dispatcher + 1);
    assert!(broker.fence_confirmed());
    let mut conflicting_retry = request;
    conflicting_retry.expected_epoch += 1;
    assert_eq!(
        broker.activate_credibility(conflicting_retry),
        Err(Error::Binding)
    );
    assert_eq!(broker.inspect(), after);
    assert_eq!(broker.mediation_cut(), Some(&fresh));

    let next = send(&mut broker, &endpoint, 12);
    broker
        .accept_receipt(endpoint.deliver(&next).unwrap())
        .unwrap();
    assert_eq!(endpoint.execution_count(), 2);
    assert_eq!(broker.inspect().ledger.charged, before.ledger.charged + 5);
    assert_eq!(broker.inspect().ledger.stages[&10], ActionState::Unknown);
    assert_eq!(
        broker.inspect().ledger.available + broker.inspect().ledger.charged,
        100
    );
    assert_eq!(broker.delivery_mediation(10).unwrap(), Some(&historical));
    assert_eq!(broker.delivery_mediation(12).unwrap(), Some(&fresh));
}

#[test]
fn credibility_withdrawal_retires_its_cut_and_old_retries_preserve_later_qualification() {
    let (mut broker, mut endpoint, graph) = mediated_pair();
    let first_request = activation(broker.controller(), 1, 2);
    let first = broker.activate_credibility(first_request.clone()).unwrap();
    broker
        .confirm_fence(endpoint.install_fence(broker.fence_request()).unwrap())
        .unwrap();
    certify(&mut broker, &graph);
    let before = broker.inspect();
    let cut = broker.mediation_cut().cloned().unwrap();
    let request = CredibilityWithdrawalRequest {
        operation: 20,
        expected_control_sequence: before.sequence,
        expected_epoch: before.ledger.epoch,
    };
    let mut stale = request.clone();
    stale.expected_epoch += 1;
    assert_eq!(broker.withdraw_credibility(stale), Err(Error::Stale));
    assert_eq!(broker.inspect(), before);
    assert_eq!(broker.mediation_cut(), Some(&cut));
    let withdrawal = broker.withdraw_credibility(request.clone()).unwrap();
    let lost = broker.inspect();
    assert_eq!(lost.sequence, before.sequence + 1);
    assert_eq!(lost.ledger.epoch, before.ledger.epoch + 1);
    assert_eq!(withdrawal.revocation_floor, lost.ledger.epoch);
    assert_eq!(broker.mediation_graph(), Some(&graph));
    assert!(broker.mediation_cut().is_none());
    broker
        .confirm_fence(endpoint.install_fence(broker.fence_request()).unwrap())
        .unwrap();
    certify(&mut broker, &graph);
    let recertified = broker.mediation_cut().cloned().unwrap();
    let mut proposed = spec(lost.ledger.epoch);
    proposed.target = Some(endpoint.target());
    assert!(broker.propose(10, proposed, &snapshot()).is_err());
    assert_eq!(broker.inspect(), lost);
    assert_eq!(broker.mediation_cut(), Some(&recertified));

    let fresh_request = activation(broker.controller(), 2, 3);
    broker.activate_credibility(fresh_request).unwrap();
    assert!(broker.mediation_cut().is_none());
    broker
        .confirm_fence(endpoint.install_fence(broker.fence_request()).unwrap())
        .unwrap();
    certify(&mut broker, &graph);
    let current = broker.inspect();
    let fresh_cut = broker.mediation_cut().cloned().unwrap();
    let dispatcher = broker.dispatcher_epoch();
    assert_eq!(broker.withdraw_credibility(request).unwrap(), withdrawal);
    assert_eq!(broker.activate_credibility(first_request).unwrap(), first);
    assert_eq!(broker.inspect(), current);
    assert_eq!(broker.mediation_cut(), Some(&fresh_cut));
    assert_eq!(broker.dispatcher_epoch(), dispatcher);
    assert!(broker.fence_confirmed());
    let next = send(&mut broker, &endpoint, 10);
    broker
        .accept_receipt(endpoint.deliver(&next).unwrap())
        .unwrap();
    assert_eq!(endpoint.execution_count(), 1);
    assert_eq!(broker.inspect().ledger.charged, 5);
}
