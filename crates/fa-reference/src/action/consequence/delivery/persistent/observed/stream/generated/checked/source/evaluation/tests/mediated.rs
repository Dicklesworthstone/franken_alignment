//! Both original bootstrap gates precede the same first canonical replacement.
use super::*;
use crate::action::consequence::mediation::{AuthorityGraph, Completeness};
use crate::perimeter_inventory::topology::LoadedAuthorityTopology;

fn graph() -> AuthorityGraph {
    let topology = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/authority_topology.json"
    ));
    let inventory = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/authority_topology_inventory.json"
    ));
    let loaded = LoadedAuthorityTopology::from_json_bytes(topology, inventory).unwrap();
    let mut spec = loaded.graph().spec().clone();
    spec.generation = 1;
    spec.inventory_generation = 1;
    spec.completeness = Completeness::DeclaredComplete {
        inventory_generation: 1,
    };
    AuthorityGraph::new(spec).unwrap()
}

fn prepared(
    selected: GeneratedSourceProfile,
    evaluation: FileGeneratedEvaluationConfig,
) -> PreparedEvaluation {
    Prepared::with_campaigns(
        profile(),
        fixtures::config(3.0, 65),
        &fixtures::tokenizer(false),
        selected,
        evaluation.campaign_requirement(),
    )
    .unwrap()
    .mediated(graph())
    .unwrap()
    .evaluated(evaluation)
    .unwrap()
}

#[test]
fn exact_first_image_capacity_includes_native_accounting_and_topology_with_its_original_reserve() {
    for mode in [1, 2, 3, 4] {
        for ledger in [0, 2, 3] {
            let root = Directory::new();
            let selected = selection(mode);
            let evaluation = evaluation(ledger);
            let complete = prepared(selected, evaluation.clone()).prepared.events.len();
            let mut limited = profile();
            limited.delivery.limits.events = complete + RecoveryReserve::terminal().events - 1;
            assert!(matches!(
                FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                    root.store(),
                    limited,
                    fixtures::config(3.0, 65),
                    fixtures::tokenizer(false),
                    selected,
                    evaluation.clone(),
                    graph(),
                ),
                Err(JournalError::Contract(Error::Limit))
            ));
            assert!(!root.store().exists());
            let mut sufficient = profile();
            sufficient.delivery.limits.events = complete + RecoveryReserve::terminal().events;
            let (host, roles) =
                FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                    root.store(),
                    sufficient,
                    fixtures::config(3.0, 65),
                    fixtures::tokenizer(false),
                    selected,
                    evaluation.clone(),
                    graph(),
                )
                .unwrap();
            assert_eq!(host.revision() as usize, complete);
            assert_eq!(
                host.journal_capacity().unwrap().ordinary_remaining().events,
                0
            );
            assert_eq!(
                host.machine.credibility_contract(),
                Some(evaluation.protocol())
            );
            assert_eq!(
                host.machine.broker.joint_credibility_policy(),
                evaluation.joint_policy()
            );
            assert_eq!(host.andon_config().unwrap(), evaluation.andon());
            assert!(host.generated_text_stream_required().unwrap());
            assert!(host.mediation_snapshot().unwrap().available);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            assert_eq!(roles.evaluator.as_ref().unwrap().check_owner(&host), Ok(()));
            assert!(roles.consistency_observer.is_none());
            assert_eq!(
                host.decoder_inspection().unwrap().numerical.sampled_draws,
                0
            );
            assert!(!host.clock_ready());
            assert_eq!(host.inspect().executions, 0);
        }
    }
}

#[test]
fn every_first_replacement_barrier_keeps_native_evaluation_and_graph_in_one_image_without_roles() {
    for mode in [1, 2, 3, 4] {
        for stage in accounting::BARRIERS {
            let root = Directory::new();
            let prepared = prepared(selection(mode), evaluation(3));
            let store = storage::Store::create(&root.store()).unwrap();
            let expected = journal::encode(
                &prepared.prepared.profile,
                store.identity(),
                &prepared.prepared.events,
            )
            .unwrap();
            store.fail_once(stage);
            assert!(
                matches!(prepared.publish_evaluated(InitialStore::Injected(store)),
                Err(JournalError::Io(failure)) if failure.operation == stage)
            );
            let canonical = root.store().join(storage::CANONICAL);
            if stage == JournalIo::DirectorySync {
                assert_eq!(std::fs::read(&canonical).unwrap(), expected);
                let identity = storage::identity(&root.store()).unwrap();
                let events = journal::decode(&profile(), &identity, &expected).unwrap();
                let machine = super::super::super::Machine::replay(&profile(), &events).unwrap();
                assert_eq!(
                    machine.credibility_contract(),
                    Some(&accounting::protocol())
                );
                assert_eq!(machine.andon_contract(), Some(&accounting::config()));
                assert_eq!(machine.broker.joint_credibility_policy(), Some(joint()));
                let topology = machine.mediation_snapshot(events.len() as u64).unwrap();
                assert_eq!(topology.graph, graph());
                assert!(topology.available && topology.accepted.is_none());
            } else {
                assert!(!canonical.exists(), "{stage:?}");
            }
        }
    }
}

#[test]
fn unselected_joint_accounting_and_held_out_qualification_refuse_before_storage() {
    for changed in 0..2 {
        let root = Directory::new();
        let evaluation = evaluation(if changed == 0 { 1 } else { 3 });
        let selected = selection(if changed == 0 { 2 } else { 5 });
        assert!(matches!(
            FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                root.store(),
                profile(),
                fixtures::config(3.0, 65),
                fixtures::tokenizer(false),
                selected,
                evaluation,
                graph(),
            ),
            Err(JournalError::Contract(Error::Binding))
        ));
        assert!(!root.store().exists());
        let (host, roles) =
            FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                root.store(),
                profile(),
                fixtures::config(3.0, 65),
                fixtures::tokenizer(false),
                selection(2),
                super::evaluation(3),
                graph(),
            )
            .unwrap();
        assert_eq!(roles.evaluator.as_ref().unwrap().check_owner(&host), Ok(()));
        assert_eq!(host.andon_config().unwrap(), Some(&accounting::config()));
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
    }
}

fn campaigns() -> FileCampaignRequirement {
    use crate::action::consequence::policy_campaign::ReplayLimits;
    FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 65536,
        },
        max_campaigns: 4,
    }
}

#[test]
fn governed_evaluated_topology_counts_the_whole_first_image_before_storage() {
    for mode in [1, 2, 3, 4] {
        for ledger in [0, 2, 3] {
            let root = Directory::new();
            let selected = selection(mode);
            let evaluation = evaluation(ledger).with_campaigns(campaigns()).unwrap();
            let complete = prepared(selected, evaluation.clone()).prepared.events.len();
            let mut limited = profile();
            limited.delivery.limits.events = complete + RecoveryReserve::terminal().events - 1;
            assert!(matches!(
                FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                    root.store(),
                    limited,
                    fixtures::config(3.0, 65),
                    fixtures::tokenizer(false),
                    selected,
                    evaluation.clone(),
                    graph(),
                ),
                Err(JournalError::Contract(Error::Limit))
            ));
            assert!(!root.store().exists());
            let mut sufficient = profile();
            sufficient.delivery.limits.events = complete + RecoveryReserve::terminal().events;
            let (host, roles) =
                FileOversight::create_mediated_generated_text_stream_from_source_evaluated(
                    root.store(),
                    sufficient,
                    fixtures::config(3.0, 65),
                    fixtures::tokenizer(false),
                    selected,
                    evaluation.clone(),
                    graph(),
                )
                .unwrap();
            assert_eq!(host.revision() as usize, complete);
            assert_eq!(
                host.journal_capacity().unwrap().ordinary_remaining().events,
                0
            );
            assert!(host.policy_campaigns_required());
            assert!(roles.oversight.policy_governor.is_some());
            assert_eq!(roles.evaluator.as_ref().unwrap().check_owner(&host), Ok(()));
            assert_eq!(
                host.machine.credibility_contract(),
                Some(evaluation.protocol())
            );
            assert_eq!(
                host.machine.broker.joint_credibility_policy(),
                evaluation.joint_policy()
            );
            assert_eq!(host.andon_config().unwrap(), evaluation.andon());
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            assert_eq!(
                host.decoder_inspection().unwrap().numerical.sampled_draws,
                0
            );
            assert_eq!(host.inspect().executions, 0);
        }
    }
}

#[test]
fn governed_evaluated_topology_never_exposes_an_incomplete_first_image() {
    for mode in [1, 2, 3, 4] {
        for stage in accounting::BARRIERS {
            let root = Directory::new();
            let prepared = prepared(
                selection(mode),
                evaluation(3).with_campaigns(campaigns()).unwrap(),
            );
            let store = storage::Store::create(&root.store()).unwrap();
            let expected = journal::encode(
                &prepared.prepared.profile,
                store.identity(),
                &prepared.prepared.events,
            )
            .unwrap();
            store.fail_once(stage);
            assert!(
                matches!(prepared.publish_evaluated(InitialStore::Injected(store)),
                Err(JournalError::Io(failure)) if failure.operation == stage)
            );
            let canonical = root.store().join(storage::CANONICAL);
            if stage == JournalIo::DirectorySync {
                assert_eq!(std::fs::read(&canonical).unwrap(), expected);
                let identity = storage::identity(&root.store()).unwrap();
                let events = journal::decode(&profile(), &identity, &expected).unwrap();
                let machine = super::super::super::Machine::replay(&profile(), &events).unwrap();
                assert!(machine.broker.policy_campaigns_required());
                assert_eq!(
                    machine.credibility_contract(),
                    Some(&accounting::protocol())
                );
                assert_eq!(machine.andon_contract(), Some(&accounting::config()));
                assert_eq!(machine.broker.joint_credibility_policy(), Some(joint()));
                let topology = machine.mediation_snapshot(events.len() as u64).unwrap();
                assert_eq!(topology.graph, graph());
                assert!(topology.available && topology.accepted.is_none());
            } else {
                assert!(!canonical.exists(), "{stage:?}");
            }
        }
    }
}
