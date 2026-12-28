//! Original congress, labels, topology checker and two-key publication controls.
use super::*;
use crate::action::consequence::delivery::persistent::observed::{
    BaseEvent, Event,
    credibility::andon::tests as native,
    guarded::{
        FileGuardSet, FileRecoveryFloor, FileRecoveryRequirements, mediated::FileMediatedBootstrap,
    },
    mediation::FileMediationObserver,
};
use crate::action::consequence::delivery::persistent::{JournalIo, MAX_JOURNAL_EVENTS};
use crate::action::consequence::mediation::{
    AuthorityGraph, Channel, Completeness, CutCheck, Edge, Enforcer, GraphSpec,
    MAX_CHECK_EDGE_VISITS, Node, NodeKind,
};
use crate::action::consequence::oversight::{
    credibility::{Fraction, GroundTruth},
    joint_credibility::{JointPromotionPolicy, JointReplayBudget},
};
use crate::perimeter::*;
use crate::round::Verdict;
use native::{Directory, config, profile, protocol};
use std::{cell::Cell, fs};

mod history;

fn guards() -> FileGuardSet {
    FileGuardSet {
        stream: None,
        decoder: None,
        decoder_stop: None,
        source: None,
        identity: None,
        campaigns: None,
        credential: None,
        judges: Default::default(),
    }
}
fn graph(generation: u64, bypass: bool) -> AuthorityGraph {
    let p = profile().delivery;
    let mut edges = vec![
        Edge {
            id: 1,
            from: 1,
            to: 2,
            channel: Channel::Dispatch,
            route: "publication".into(),
            provenance: 1,
        },
        Edge {
            id: 2,
            from: 2,
            to: 3,
            channel: Channel::Dispatch,
            route: "publication".into(),
            provenance: 2,
        },
    ];
    if bypass {
        edges.push(Edge {
            id: 3,
            from: 1,
            to: 3,
            channel: Channel::Dispatch,
            route: "publication".into(),
            provenance: 3,
        });
    }
    AuthorityGraph::new(GraphSpec {
        generation,
        inventory_generation: generation,
        scope: p.scope,
        target: p.target,
        family: EffectFamilyRecord {
            scope: PerimeterScope {
                tenant: 1,
                principal: 2,
                purpose: 1,
            },
            family: "publication".into(),
            trust_domains: vec![
                TrustDomain::Actor,
                TrustDomain::ObservationAndAnalysis,
                TrustDomain::Enforcement,
                TrustDomain::GovernanceAndInvestigation,
            ],
            credentials: vec![CredentialExposure {
                credential: "owner".into(),
                holder: CredentialHolder::Broker,
            }],
            routes: vec![RouteRecord {
                route: "publication".into(),
                threat: Some(ThreatClass::DirectCredentialOrEgress),
                mediation: Mediation::BrokeredEffects,
                bypass: BypassDisposition::Blocked,
            }],
            residual_nonclaims: vec!["Declared topology only".into()],
        },
        completeness: Completeness::DeclaredComplete {
            inventory_generation: generation,
        },
        nodes: vec![
            Node {
                id: 1,
                kind: NodeKind::Actor,
            },
            Node {
                id: 2,
                kind: NodeKind::Enforcer,
            },
            Node {
                id: 3,
                kind: NodeKind::Sink,
            },
        ],
        edges,
        enforcers: vec![Enforcer {
            node: 2,
            adapter: p.target.adapter,
            contract_version: 1,
            generation: 1,
            provenance: 9,
        }],
    })
    .unwrap()
}
fn joint() -> JointPromotionPolicy {
    let rate = Fraction {
        numerator: 1,
        denominator: 2,
    };
    JointPromotionPolicy::new(71, 1, rate, rate, JointReplayBudget::default()).unwrap()
}
fn create(
    root: &Directory,
    policy: Option<JointPromotionPolicy>,
    bypass: bool,
) -> (FileOversight, FileMediatedRoles) {
    FileOversight::create_mediated_andon_guarded_reserved(
        root.store(),
        profile(),
        &guards(),
        None,
        FileMediatedBootstrap {
            topology: graph(1, bypass),
            reserve: RecoveryReserve::terminal(),
            publication: None,
        },
        protocol(),
        policy,
        &config(),
    )
    .unwrap()
}
fn requirements(
    host: &FileOversight,
    policy: Option<JointPromotionPolicy>,
    bypass: bool,
) -> (FileAndonRecoveryRequirements, FileTopologyRequirement) {
    let control = host.inspect().control;
    let mut expected = FileAndonRecoveryRequirements::new(
        FileRecoveryRequirements {
            guards: guards(),
            effective_policy: profile().delivery.policy,
            credential_epoch: None,
            minimum: FileRecoveryFloor {
                journal_revision: host.revision(),
                control_sequence: control.sequence,
                authority_epoch: control.ledger.epoch,
            },
        },
        config(),
        config().windows().to_vec(),
        host.andon_source().unwrap().revision(),
    )
    .unwrap();
    if let Some(policy) = policy {
        expected = expected.require_joint(policy).unwrap();
    }
    let snapshot = host.mediation_snapshot().unwrap();
    (
        expected,
        FileTopologyRequirement {
            initial: graph(1, bypass),
            current: snapshot.graph,
            available: snapshot.available,
        },
    )
}
fn begin(
    root: &Directory,
    expected: &FileAndonRecoveryRequirements,
    topology: &FileTopologyRequirement,
    anchor: &FileHistoryAnchor,
) -> Result<FileMediatedAndonRecovery, JournalError> {
    FileOversight::begin_open_mediated_andon_guarded_anchored(
        root.store(),
        profile(),
        expected,
        topology,
        &protocol(),
        anchor,
    )?
    .require_recovery_reserve(RecoveryReserve::terminal())
}
fn ready(run: &mut FileMediatedAndonRecovery) -> Result<(), JournalError> {
    while run.progress().status == FileGuardedRecoveryStatus::Replaying {
        let before = run.progress();
        let after = run.advance(before.replayed_events, 1)?;
        assert_eq!(after.replayed_events, before.replayed_events + 1);
        assert_eq!(after.attempted_events, after.replayed_events);
    }
    assert_eq!(run.progress().status, FileGuardedRecoveryStatus::Ready);
    Ok(())
}
fn certify(host: &mut FileOversight, observer: &FileMediationObserver) -> CutCheck {
    let proposal = host
        .mediation_snapshot()
        .unwrap()
        .graph
        .propose_cut(&[2])
        .unwrap();
    let revision = host.revision();
    let epoch = host.inspect().control.ledger.epoch;
    observer
        .certify(host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS)
        .unwrap()
        .unwrap()
}

#[test]
fn original_accounting_and_topology_survive_recovery_with_separate_fresh_roles() {
    for policy in [None, Some(joint())] {
        let root = Directory::new();
        let (mut host, old) = create(&root, policy, false);
        assert_eq!(host.andon_config().unwrap(), Some(&config()));
        assert_eq!(
            host.journal_capacity().unwrap().reserve(),
            Some(RecoveryReserve::terminal())
        );
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert!(old.consistency_observer.is_none());
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        assert!(matches!(
            certify(&mut host, &old.topology_observer),
            CutCheck::Verified(_)
        ));
        native::case(&mut host, 1, Verdict::Hold);
        native::assess(
            &mut host,
            old.evaluator.as_ref().unwrap(),
            1,
            GroundTruth::Censored,
        )
        .unwrap();
        let (expected, topology) = requirements(&host, policy, false);
        let anchor = host.history_anchor().unwrap();
        let original = root.bytes();
        let historical = FileOversight::read_mediated_andon_guarded(
            root.store(),
            &profile(),
            &expected,
            &topology,
            &protocol(),
            &anchor,
        )
        .unwrap();
        assert_eq!(historical.accounting, *host.andon_ledger().unwrap());
        assert_eq!(
            historical.credibility.report,
            host.credibility_report().unwrap()
        );
        assert_eq!(
            historical.source_revision,
            host.andon_source().unwrap().revision()
        );
        assert_eq!(
            root.bytes(),
            original,
            "historical inspection beside the locked owner is read-only"
        );
        drop(host);
        let mut run = begin(&root, &expected, &topology, &anchor).unwrap();
        ready(&mut run).unwrap();
        assert_eq!(root.bytes(), original);
        let clock = Cell::new(0);
        let mut recovered = run
            .finish_reconciled(|| {
                clock.set(clock.get() + 1);
                ElapsedTick(4)
            })
            .unwrap();
        assert_eq!(clock.get(), 1);
        assert!(recovered.outcomes.is_empty());
        assert!(!recovered.owner.mediation_snapshot().unwrap().available);
        assert_eq!(
            recovered.owner.credibility_report().unwrap().censored_cases,
            1
        );
        assert_eq!(
            native::assess(
                &mut recovered.owner,
                old.evaluator.as_ref().unwrap(),
                1,
                GroundTruth::Benign
            ),
            Err(JournalError::Contract(Error::Binding))
        );
        native::assess(
            &mut recovered.owner,
            recovered.roles.evaluator.as_ref().unwrap(),
            1,
            GroundTruth::Benign,
        )
        .unwrap();
        assert_eq!(
            recovered.owner.andon_ledger().unwrap().windows()[&1].false_stops,
            1
        );
        assert!(
            !recovered.owner.mediation_snapshot().unwrap().available,
            "an independent benign label cannot restore source certification"
        );
        let proposal = graph(1, false).propose_cut(&[2]).unwrap();
        let revision = recovered.owner.revision();
        let epoch = recovered.owner.inspect().control.ledger.epoch;
        assert!(
            old.topology_observer
                .certify(
                    &mut recovered.owner,
                    revision,
                    epoch,
                    &proposal,
                    MAX_CHECK_EDGE_VISITS
                )
                .is_err()
        );
        assert_eq!(recovered.owner.revision(), revision);
    }
}

#[test]
fn omitted_accounting_and_wrong_topology_cannot_fence_or_call_the_clock() {
    let root = Directory::new();
    let (mut host, roles) = create(&root, Some(joint()), false);
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    certify(&mut host, &roles.topology_observer);
    let (expected, topology) = requirements(&host, Some(joint()), false);
    let (without_joint, _) = requirements(&host, None, false);
    let anchor = host.history_anchor().unwrap();
    let before = root.bytes();
    drop(host);
    assert!(begin(&root, &without_joint, &topology, &anchor).is_err());
    for changed in [
        "initial",
        "current",
        "availability",
        "evaluation_floor",
        "protocol",
    ] {
        let mut wrong = expected.clone();
        let mut graph = topology.clone();
        let mut protocol = protocol();
        match changed {
            "initial" => graph.initial = self::graph(2, false),
            "current" => graph.current = self::graph(2, false),
            "availability" => graph.available = false,
            "evaluation_floor" => {
                wrong = FileAndonRecoveryRequirements::new(
                    expected.base().clone(),
                    expected.config().clone(),
                    expected.windows().to_vec(),
                    expected.minimum_evaluation_revision() + 1,
                )
                .unwrap()
                .require_joint(joint())
                .unwrap()
            }
            "protocol" => protocol.period += 1,
            _ => unreachable!(),
        }
        if let Ok(mut run) = FileOversight::begin_open_mediated_andon_guarded_anchored(
            root.store(),
            profile(),
            &wrong,
            &graph,
            &protocol,
            &anchor,
        ) {
            assert!(ready(&mut run).is_err(), "{changed}");
            assert!(
                run.finish_reconciled(|| panic!("wrong requirements reached clock"))
                    .is_err()
            );
        }
        assert_eq!(root.bytes(), before, "{changed}");
    }
    let mut run = begin(&root, &expected, &topology, &anchor).unwrap();
    ready(&mut run).unwrap();
    let recovered = run.finish_reconciled(|| ElapsedTick(2)).unwrap();
    assert!(recovered.roles.evaluator.is_some());
}

#[test]
fn native_bypass_refusal_is_preserved_beside_accounting() {
    let root = Directory::new();
    let (mut host, roles) = create(&root, None, true);
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    assert!(!matches!(
        certify(&mut host, &roles.topology_observer),
        CutCheck::Verified(_)
    ));
    assert!(host.mediation_snapshot().unwrap().accepted.is_none());
    assert_eq!(host.andon_config().unwrap(), Some(&config()));
    assert_eq!(host.inspect().executions, 0);
}

#[test]
fn complete_accounted_replay_keeps_original_canonical_and_failure_boundaries() {
    for barrier in native::BARRIERS {
        let root = Directory::new();
        let (mut host, roles) = create(&root, None, false);
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        certify(&mut host, &roles.topology_observer);
        native::case(&mut host, 1, Verdict::Hold);
        native::assess(
            &mut host,
            roles.evaluator.as_ref().unwrap(),
            1,
            GroundTruth::Benign,
        )
        .unwrap();
        let (expected, topology) = requirements(&host, None, false);
        let anchor = host.history_anchor().unwrap();
        let before = root.bytes();
        let mut events = host.events.clone();
        events.extend([
            Event::Core(BaseEvent::Fence),
            Event::Core(BaseEvent::Time(ElapsedTick(3))),
            Event::Core(BaseEvent::Sweep),
        ]);
        let oracle = Machine::replay(&profile(), &events).unwrap();
        let expected_bytes = journal::encode(&profile(), host.store.identity(), &events).unwrap();
        let expected_state = oracle.snapshot(events.len());
        drop(host);
        let mut run = begin(&root, &expected, &topology, &anchor).unwrap();
        assert!(run.advance(1, MAX_JOURNAL_EVENTS).is_err());
        assert_eq!(run.progress().attempted_events, 0);
        ready(&mut run).unwrap();
        run.inner.store.fail_once(barrier);
        assert!(
            matches!(run.finish_reconciled(|| ElapsedTick(3)), Err(JournalError::Io(failure))
            if failure.operation == barrier)
        );
        if barrier == JournalIo::DirectorySync {
            assert_eq!(root.bytes(), expected_bytes);
        } else {
            assert_eq!(root.bytes(), before);
        }
        // Independent controlled repetition from the exact original image.
        fs::write(root.store().join("delivery.bin"), &before).unwrap();
        let mut run = begin(&root, &expected, &topology, &anchor).unwrap();
        ready(&mut run).unwrap();
        let recovered = run.finish_reconciled(|| ElapsedTick(3)).unwrap();
        assert_eq!(root.bytes(), expected_bytes);
        assert_eq!(recovered.owner.inspect(), expected_state);
        assert_eq!(
            recovered.owner.andon_ledger().unwrap().windows()[&1].false_stops,
            1
        );
    }
}
