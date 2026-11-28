//! Original-owner conditional graph checks never install live mediation.
//! Real durable custody and publication establish the observation/authority
//! boundary; these finite declared fixtures do not qualify OS containment.
#![cfg(unix)]
#![forbid(unsafe_code)]

#[path = "support/file_oversight_actor.rs"]
mod support;
#[path = "support/file_mediation.rs"]
mod topology;

use fa_reference::Error;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::{
    JournalError,
    observed::mediation::{FileMediationObserver, FileMediationUpdate},
    observed::{FileHumanReviewer, FileOversight},
    requests::{
        FileRequestDisposition,
        actor::{
            FileMediationVerificationOutcome as Outcome,
            FileMediationVerificationRejection as Rejection,
            FileMediationVerificationRequest as Request, FileMediationVerificationResult,
            FileMediationVerificationSnapshot, FileMediationVerificationUnknownReason as Missing,
            FileSupervisorMediationVerificationPort, MAX_MEDIATION_VERIFICATION_EDGE_VISITS,
            MAX_MEDIATION_VERIFICATION_QUERIES,
        },
    },
};
use fa_reference::action::consequence::mediation::{
    AuthorityGraph, Completeness, CutCheck, MAX_CHECK_EDGE_VISITS, MAX_CUT_NODES,
};
use fa_reference::action::consequence::oversight::actor::{ActorError, Knowledge, UnknownReason};
use fa_reference::perimeter::{BypassDisposition, Mediation};
use std::fs;
use support::{Directory, Port, Supervisor, oversight as ordinary};

fn graph(generation: u64, bypass: bool) -> AuthorityGraph {
    topology::graph(
        ordinary::profile().delivery.scope,
        ordinary::profile().delivery.target,
        generation,
        bypass,
    )
}

fn start(
    root: &Directory,
    graph: AuthorityGraph,
) -> (Port, Supervisor, FileHumanReviewer, FileMediationObserver) {
    let (mut host, human) = FileOversight::create(root.store(), ordinary::profile()).unwrap();
    let observer = host.enable_mediation(host.revision(), graph).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let (actor, supervisor) = host.into_actor_gateway();
    (actor, supervisor, human, observer)
}

fn request(generation: u64, epoch: u64) -> Request {
    Request::new(generation, generation, epoch, vec![2]).unwrap()
}

fn known(result: FileMediationVerificationResult) -> FileMediationVerificationSnapshot {
    let Knowledge::Known { value, basis } = result.unwrap() else {
        panic!("expected an acknowledged original-owner verification observation");
    };
    assert_eq!(value.basis(), basis);
    value
}

fn unavailable(result: FileMediationVerificationResult) {
    assert_eq!(
        result,
        Ok(Knowledge::Unknown {
            reason: UnknownReason::ControllerUnavailable,
        })
    );
}

fn read_unchanged(
    root: &Directory,
    supervisor: &Supervisor,
    port: &FileSupervisorMediationVerificationPort,
    selected: &Request,
) -> FileMediationVerificationSnapshot {
    let before = supervisor.host().unwrap().inspect();
    let mediation = supervisor.host().unwrap().mediation_snapshot().ok();
    let bytes = fs::read(root.store().join("delivery.bin")).unwrap();
    let value = known(port.verify(selected));
    let basis = value.basis();
    assert_eq!(basis.scope, ordinary::profile().delivery.scope);
    assert_eq!(basis.journal_revision, before.revision);
    assert_eq!(basis.control_sequence, before.control.sequence);
    assert_eq!(basis.authority_epoch, before.control.ledger.epoch);
    assert_eq!(basis.recorded_at, before.control.ledger.elapsed);
    assert_eq!(value.request(), selected);
    assert_eq!(
        basis.graph_generation,
        mediation
            .as_ref()
            .map(|state| state.graph.spec().generation)
    );
    assert_eq!(
        basis.inventory_generation,
        mediation
            .as_ref()
            .map(|state| state.graph.spec().inventory_generation)
    );
    assert_eq!(value.graph(), mediation.as_ref().map(|state| &state.graph));
    assert_eq!(
        value.available(),
        mediation.as_ref().map(|state| state.available)
    );
    assert_eq!(supervisor.host().unwrap().inspect(), before);
    assert_eq!(
        supervisor.host().unwrap().mediation_snapshot().ok(),
        mediation
    );
    assert_eq!(fs::read(root.store().join("delivery.bin")).unwrap(), bytes);
    value
}

fn replace(
    supervisor: &mut Supervisor,
    observer: &FileMediationObserver,
    operation: u64,
    next: Option<AuthorityGraph>,
) {
    let mut host = supervisor.host_mut().unwrap();
    let update = FileMediationUpdate {
        operation,
        expected_generation: host.mediation_snapshot().unwrap().graph.spec().generation,
        expected_authority_epoch: host.inspect().control.ledger.epoch,
        next,
    };
    let revision = host.revision();
    observer.update(&mut host, revision, &update).unwrap();
}

fn certify(supervisor: &mut Supervisor, observer: &FileMediationObserver) {
    let mut host = supervisor.host_mut().unwrap();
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
            .certify(&mut host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS)
            .unwrap()
            .unwrap(),
        CutCheck::Verified(_),
    ));
}

#[test]
fn an_uncertified_original_graph_is_verifiable_but_only_separate_certification_and_both_keys_publish()
 {
    let root = Directory::new();
    let (_, mut supervisor, human, observer) = start(&root, graph(1, false));
    let (port, grant) = supervisor
        .mediation_verification_port(2, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let selected = request(1, 0);
    let checked = read_unchanged(&root, &supervisor, &port, &selected);
    let Outcome::Verified(cut) = checked.outcome() else {
        panic!("complete declared graph must be independently checked: {checked:?}");
    };
    assert_eq!(cut.graph(), &graph(1, false));
    assert_eq!(cut.gates(), &[2]);
    assert_eq!(cut.reachable(), &[1]);
    assert!(cut.edge_visits() > 0);
    assert!(cut.edge_visits() <= MAX_CHECK_EDGE_VISITS);
    assert_eq!(grant.remaining_queries(), 1);
    {
        let mut host = supervisor.host_mut().unwrap();
        let topology = host.mediation_snapshot().unwrap();
        assert!(topology.available);
        assert!(topology.accepted.is_none());
        assert!(topology.last_check.is_none());
        let before = host.inspect();
        let bytes = fs::read(root.store().join("delivery.bin")).unwrap();
        let revision = host.revision();
        let proposed = ordinary::spec(&host, b"published");
        assert!(
            host.propose(revision, 1, proposed, ordinary::snapshot())
                .is_err(),
            "a read-only verified observation cannot open the live mediation gate"
        );
        assert_eq!(host.inspect(), before);
        assert_eq!(fs::read(root.store().join("delivery.bin")).unwrap(), bytes);
    }

    // Only the separately retained original observer installs a live cut.
    certify(&mut supervisor, &observer);
    let accepted = supervisor.host().unwrap().mediation_snapshot().unwrap();
    assert!(accepted.accepted.is_some());
    assert!(matches!(
        accepted.last_check,
        Some(Ok(CutCheck::Verified(_)))
    ));
    assert!(matches!(
        read_unchanged(&root, &supervisor, &port, &selected).outcome(),
        Outcome::Verified(_),
    ));
    assert_eq!(grant.remaining_queries(), 0);

    // Certification still supplies neither congress approval nor a human key.
    let mut host = supervisor.host_mut().unwrap();
    let revision = host.revision();
    let proposed = ordinary::spec(&host, b"published");
    let action = host
        .propose(revision, 1, proposed, ordinary::snapshot())
        .unwrap();
    let inputs = ordinary::inputs(&action, b"complete original evidence");
    let revision = host.revision();
    assert!(
        host.authorize(revision, 1, &inputs, ordinary::snapshot())
            .is_err()
    );
    ordinary::review_existing(&mut host, 1, 101, &inputs);
    let revision = host.revision();
    let automatic = host
        .authorize(revision, 1, &inputs, ordinary::snapshot())
        .unwrap();
    let revision = host.revision();
    assert!(
        host.publish_checked(
            revision,
            1,
            Some(&inputs),
            ordinary::snapshot(),
            ElapsedTick(1),
        )
        .is_err()
    );
    let revision = host.revision();
    let review = host
        .request_human_approval(revision, 1001, 1, &inputs, ElapsedTick(20))
        .unwrap();
    let revision = host.revision();
    let key = human.approve(&mut host, revision, &review).unwrap();
    let revision = host.revision();
    host.dispatch(
        revision,
        &automatic,
        &key,
        &action,
        &inputs,
        ordinary::snapshot(),
    )
    .unwrap();
    let revision = host.revision();
    let delivered = host
        .publish_checked(
            revision,
            1,
            Some(&inputs),
            ordinary::snapshot(),
            ElapsedTick(1),
        )
        .unwrap();
    assert_eq!(
        delivered.outcome,
        EndpointOutcome::Executed {
            resulting_version: 2
        }
    );
    assert_eq!(host.inspect().executions, 1);
    assert_eq!(
        host.delivery_mediation(1).unwrap().unwrap().graph(),
        &graph(1, false)
    );
}

#[test]
fn original_topology_updates_keep_bypass_unreachable_and_unknown_inventory_distinct() {
    let root = Directory::new();
    let (_, mut supervisor, _, observer) = start(&root, graph(1, false));
    let (port, grant) = supervisor
        .mediation_verification_port(7, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    assert!(matches!(
        read_unchanged(&root, &supervisor, &port, &request(1, 0)).outcome(),
        Outcome::Verified(_),
    ));
    for variant in 0..6 {
        let generation = variant + 2;
        let mut spec = graph(generation, variant == 0).spec().clone();
        match variant {
            0 => {}
            1 => spec.edges.retain(|edge| edge.to != 3),
            2 => spec.completeness = Completeness::Unknown,
            3 => {
                spec.completeness = Completeness::DeclaredComplete {
                    inventory_generation: generation - 1,
                }
            }
            4 => {
                spec.family.routes[0].mediation = Mediation::ObserveOnly;
                spec.family.routes[0].bypass = BypassDisposition::ResidualUncovered;
            }
            5 => {
                let mut missing = spec.family.routes[0].clone();
                missing.route = "independently-declared-unprojected-route".into();
                spec.family.routes.push(missing);
            }
            _ => unreachable!(),
        }
        let replacement = AuthorityGraph::new(spec).unwrap();
        replace(
            &mut supervisor,
            &observer,
            generation,
            Some(replacement.clone()),
        );
        let epoch = supervisor.host().unwrap().inspect().control.ledger.epoch;
        let value = read_unchanged(&root, &supervisor, &port, &request(generation, epoch));
        match (variant, value.outcome()) {
            (0, Outcome::Bypass(path)) => {
                assert_eq!(path.nodes, vec![1, 3]);
                assert_eq!(path.edges, vec![3]);
                for (nodes, edge) in path.nodes.windows(2).zip(&path.edges) {
                    assert!(
                        replacement
                            .spec()
                            .edges
                            .iter()
                            .any(|actual| actual.id == *edge
                                && actual.from == nodes[0]
                                && actual.to == nodes[1])
                    );
                }
            }
            (1, Outcome::Unreachable { sinks }) => assert_eq!(sinks, &[3]),
            (
                2 | 5,
                Outcome::Unknown {
                    reason: Missing::IncompleteInventory,
                },
            ) => {}
            (
                3,
                Outcome::Unknown {
                    reason: Missing::StaleInventory,
                },
            ) => {}
            (
                4,
                Outcome::Unknown {
                    reason: Missing::UnqualifiedInventory,
                },
            ) => {}
            other => panic!("incorrect independent graph classification: {other:?}"),
        }
        let native = supervisor.host().unwrap().mediation_snapshot().unwrap();
        assert!(native.accepted.is_none());
        assert!(native.last_check.is_none());
    }
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn withdrawal_cannot_requalify_the_retained_historical_graph_but_a_new_current_graph_can_be_checked()
 {
    let root = Directory::new();
    let (_, mut supervisor, _, observer) = start(&root, graph(1, false));
    let (port, grant) = supervisor
        .mediation_verification_port(3, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    assert!(matches!(
        known(port.verify(&request(1, 0))).outcome(),
        Outcome::Verified(_)
    ));
    replace(&mut supervisor, &observer, 1, None);
    let epoch = supervisor.host().unwrap().inspect().control.ledger.epoch;
    let withdrawn = read_unchanged(&root, &supervisor, &port, &request(1, epoch));
    assert_eq!(withdrawn.available(), Some(false));
    assert_eq!(withdrawn.graph(), Some(&graph(1, false)));
    assert!(matches!(
        withdrawn.outcome(),
        Outcome::Unknown {
            reason: Missing::SourceWithdrawn,
        }
    ));
    // The old declared graph is still logically cuttable. Availability,
    // rather than that retained mathematical fact, prevents a live claim.
    let old = withdrawn.graph().unwrap();
    assert!(matches!(
        old.verify_cut(&old.propose_cut(&[2]).unwrap(), MAX_CHECK_EDGE_VISITS),
        Ok(CutCheck::Verified(_))
    ));
    replace(&mut supervisor, &observer, 2, Some(graph(2, false)));
    let epoch = supervisor.host().unwrap().inspect().control.ledger.epoch;
    let current = read_unchanged(&root, &supervisor, &port, &request(2, epoch));
    assert!(matches!(current.outcome(), Outcome::Verified(_)));
    assert!(
        supervisor
            .host()
            .unwrap()
            .mediation_snapshot()
            .unwrap()
            .accepted
            .is_none()
    );
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn graph_inventory_and_authority_pins_never_silently_upgrade_but_unrelated_clock_events_are_observed()
 {
    let root = Directory::new();
    let (_, mut supervisor, _, _) = start(&root, graph(1, false));
    let (port, grant) = supervisor
        .mediation_verification_port(5, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let first = read_unchanged(&root, &supervisor, &port, &request(1, 0));
    for selected in [
        Request::new(2, 1, 0, vec![2]).unwrap(),
        Request::new(1, 2, 0, vec![2]).unwrap(),
        Request::new(1, 1, 1, vec![2]).unwrap(),
    ] {
        let stale = read_unchanged(&root, &supervisor, &port, &selected);
        assert_eq!(stale.outcome(), &Outcome::Stale);
        assert_eq!(stale.basis(), first.basis());
        assert_eq!(stale.request(), &selected);
    }
    {
        let mut host = supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.observe_time(revision, ElapsedTick(2)).unwrap();
    }
    let later = read_unchanged(&root, &supervisor, &port, &request(1, 0));
    assert!(matches!(later.outcome(), Outcome::Verified(_)));
    assert!(later.basis().journal_revision > first.basis().journal_revision);
    assert_eq!(later.basis().recorded_at, Some(ElapsedTick(2)));
    assert_eq!(first.basis().recorded_at, Some(ElapsedTick(1)));
    assert_eq!(grant.remaining_queries(), 0);
}

#[test]
fn exact_checker_work_boundary_and_failed_gate_checks_spend_the_same_finite_query_allowance() {
    let root = Directory::new();
    let (_, supervisor, _, _) = start(&root, graph(1, false));
    let (port, _grant) = supervisor
        .mediation_verification_port(1, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let checked = known(port.verify(&request(1, 0)));
    let Outcome::Verified(cut) = checked.outcome() else {
        panic!("complete fixture")
    };
    let visits = cut.edge_visits();
    assert!(visits > 1);
    let (exact, exact_grant) = supervisor.mediation_verification_port(1, visits).unwrap();
    let exact_result = read_unchanged(&root, &supervisor, &exact, &request(1, 0));
    assert!(matches!(exact_result.outcome(), Outcome::Verified(_)));
    assert_eq!(exact_result.checker_edge_budget(), visits);
    assert_eq!(exact_grant.remaining_queries(), 0);
    let (short, short_grant) = supervisor
        .mediation_verification_port(1, visits - 1)
        .unwrap();
    let short_result = read_unchanged(&root, &supervisor, &short, &request(1, 0));
    assert_eq!(
        short_result.outcome(),
        &Outcome::Rejected {
            reason: Rejection::CheckerBudgetExhausted,
        }
    );
    assert_eq!(
        short_result.checker_edge_budget(),
        visits - 1,
        "the selected ceiling is not an invented measured failure cost"
    );
    assert_eq!(short_grant.remaining_queries(), 0);
    assert_eq!(short.verify(&request(1, 0)), Err(ActorError::Capacity));
    let (invalid, invalid_grant) = supervisor.mediation_verification_port(2, visits).unwrap();
    let nongate = Request::new(1, 1, 0, vec![1]).unwrap();
    assert_eq!(
        read_unchanged(&root, &supervisor, &invalid, &nongate).outcome(),
        &Outcome::Rejected {
            reason: Rejection::UnregisteredGates
        }
    );
    assert!(matches!(
        known(invalid.verify(&request(1, 0))).outcome(),
        Outcome::Verified(_)
    ));
    assert_eq!(invalid_grant.remaining_queries(), 0);
}

#[test]
fn canonical_selectors_grant_limits_clones_and_revocation_do_not_widen_custody() {
    for gates in [vec![], vec![0], vec![2, 2], vec![3, 2]] {
        assert_eq!(Request::new(1, 1, 0, gates), Err(Error::InvalidInput));
    }
    assert_eq!(Request::new(0, 1, 0, vec![2]), Err(Error::InvalidInput));
    assert_eq!(Request::new(1, 0, 0, vec![2]), Err(Error::InvalidInput));
    let maximum = (1..=MAX_CUT_NODES as u64).collect::<Vec<_>>();
    assert_eq!(
        Request::new(1, 1, u64::MAX, maximum.clone())
            .unwrap()
            .gates(),
        maximum.as_slice()
    );
    assert_eq!(
        Request::new(1, 1, 0, (1..=MAX_CUT_NODES as u64 + 1).collect()),
        Err(Error::Limit)
    );
    let root = Directory::new();
    let (_, supervisor, _, _) = start(&root, graph(1, false));
    for (queries, budget, error) in [
        (0, 1, Error::InvalidInput),
        (1, 0, Error::InvalidInput),
        (MAX_MEDIATION_VERIFICATION_QUERIES + 1, 1, Error::Limit),
        (1, MAX_MEDIATION_VERIFICATION_EDGE_VISITS + 1, Error::Limit),
    ] {
        assert_eq!(
            supervisor
                .mediation_verification_port(queries, budget)
                .unwrap_err(),
            JournalError::Contract(error)
        );
    }
    let (_, maximum) = supervisor
        .mediation_verification_port(
            MAX_MEDIATION_VERIFICATION_QUERIES,
            MAX_MEDIATION_VERIFICATION_EDGE_VISITS,
        )
        .unwrap();
    assert_eq!(
        maximum.remaining_queries(),
        MAX_MEDIATION_VERIFICATION_QUERIES
    );
    assert_eq!(
        maximum.checker_edge_budget(),
        MAX_MEDIATION_VERIFICATION_EDGE_VISITS
    );
    let (port, grant) = supervisor
        .mediation_verification_port(2, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let cloned = port.clone();
    known(port.verify(&request(1, 0)));
    known(cloned.verify(&request(1, 0)));
    assert_eq!(grant.remaining_queries(), 0);
    assert_eq!(port.verify(&request(1, 0)), Err(ActorError::Capacity));
    assert_eq!(
        cloned.clone().verify(&request(1, 0)),
        Err(ActorError::Capacity)
    );
    let (port, grant) = supervisor
        .mediation_verification_port(2, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    known(port.verify(&request(1, 0)));
    grant.revoke();
    let withheld = Ok(Knowledge::Withheld {
        authority_required: "supervisor_mediation_verification",
    });
    assert_eq!(port.verify(&request(1, 0)), withheld);
    assert_eq!(port.clone().verify(&request(1, 0)), withheld);
}

#[test]
fn verification_preserves_the_original_one_submission_snapshot() {
    let root = Directory::new();
    let (actor, mut supervisor, _, observer) = start(&root, graph(1, false));
    certify(&mut supervisor, &observer);
    let proposal = support::proposal(&ordinary::spec(&supervisor.host().unwrap(), b"fresh"));
    let (port, _grant) = supervisor
        .mediation_verification_port(1, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    support::observe(&mut supervisor);
    read_unchanged(&root, &supervisor, &port, &request(1, 0));
    let _ticket = actor.submit(7, &proposal).unwrap();
    assert!(matches!(
        supervisor
            .host()
            .unwrap()
            .request_status(7)
            .unwrap()
            .disposition,
        FileRequestDisposition::Admitted { .. }
    ));
    assert!(matches!(
        actor.submit(8, &proposal),
        Err(ActorError::Unavailable)
    ));
    assert_eq!(supervisor.host().unwrap().inspect().executions, 0);
}

#[test]
fn missing_source_and_weak_original_owner_are_not_a_verified_empty_graph_or_recovery_fallback() {
    let root = Directory::new();
    let (host, _) = ordinary::create(&root);
    let (_, supervisor) = host.into_actor_gateway();
    let (port, grant) = supervisor
        .mediation_verification_port(2, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let absent = read_unchanged(&root, &supervisor, &port, &request(1, 0));
    assert_eq!(
        absent.outcome(),
        &Outcome::Unknown {
            reason: Missing::SourceNotInstalled
        }
    );
    assert_eq!(absent.available(), None);
    assert_eq!(absent.graph(), None);
    assert_eq!(absent.basis().graph_generation, None);
    assert_eq!(absent.basis().inventory_generation, None);
    assert_eq!(grant.remaining_queries(), 1);
    let bytes = fs::read(root.store().join("delivery.bin")).unwrap();
    drop(supervisor);
    unavailable(port.verify(&request(1, 0)));
    assert_eq!(grant.remaining_queries(), 1);
    assert_eq!(fs::read(root.store().join("delivery.bin")).unwrap(), bytes);
    let (host, _) = FileOversight::open(root.store(), ordinary::profile()).unwrap();
    let (_, reopened) = host.into_actor_gateway();
    unavailable(port.verify(&request(1, 0)));
    let (fresh, _custody) = reopened
        .mediation_verification_port(1, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    assert_eq!(
        known(fresh.verify(&request(1, 0))).outcome(),
        &Outcome::Unknown {
            reason: Missing::SourceNotInstalled
        }
    );
    assert_eq!(grant.remaining_queries(), 1);
}

#[test]
fn borrowed_faulted_and_equal_scope_replaced_owners_never_reuse_a_previous_verified_observation() {
    let root = Directory::new();
    let (_, mut supervisor, _, _) = start(&root, graph(1, false));
    let (port, grant) = supervisor
        .mediation_verification_port(3, MAX_CHECK_EDGE_VISITS)
        .unwrap();
    let first = read_unchanged(&root, &supervisor, &port, &request(1, 0));
    {
        let _host = supervisor.host_mut().unwrap();
        unavailable(port.verify(&request(1, 0)));
        assert_eq!(grant.remaining_queries(), 2);
    }
    let foreign_root = Directory::new();
    let (mut foreign, _) =
        FileOversight::create(foreign_root.store(), ordinary::profile()).unwrap();
    foreign
        .enable_mediation(foreign.revision(), graph(1, false))
        .unwrap();
    foreign
        .observe_time(foreign.revision(), ElapsedTick(1))
        .unwrap();
    let original = {
        let mut host = supervisor.host_mut().unwrap();
        std::mem::replace(&mut *host, foreign)
    };
    unavailable(port.verify(&request(1, 0)));
    assert_eq!(grant.remaining_queries(), 2);
    let foreign = {
        let mut host = supervisor.host_mut().unwrap();
        std::mem::replace(&mut *host, original)
    };
    assert_eq!(
        read_unchanged(&root, &supervisor, &port, &request(1, 0)),
        first
    );
    drop(foreign);
    assert_eq!(grant.remaining_queries(), 1);
    fs::write(
        root.store().join("delivery.pending"),
        b"occupied original stage",
    )
    .unwrap();
    {
        let mut host = supervisor.host_mut().unwrap();
        let revision = host.revision();
        assert!(host.observe_time(revision, ElapsedTick(2)).is_err());
        assert!(host.storage_failure().is_some());
    }
    let bytes = fs::read(root.store().join("delivery.bin")).unwrap();
    unavailable(port.verify(&request(1, 0)));
    assert_eq!(grant.remaining_queries(), 1);
    assert!(matches!(
        supervisor.mediation_verification_port(1, MAX_CHECK_EDGE_VISITS),
        Err(JournalError::Unavailable)
    ));
    assert_eq!(fs::read(root.store().join("delivery.bin")).unwrap(), bytes);
    assert_eq!(
        fs::read(root.store().join("delivery.pending")).unwrap(),
        b"occupied original stage"
    );
}
