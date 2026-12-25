//! The original source bootstrap and Store barriers, with topology in that image.
use super::*;
use crate::action::consequence::delivery::persistent::observed::mediation::MediationEvent;
use crate::action::consequence::mediation::AuthorityGraph;
use crate::perimeter_inventory::topology::LoadedAuthorityTopology;

fn graph() -> AuthorityGraph {
    LoadedAuthorityTopology::from_json_bytes(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/authority_topology.json"
        )),
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/authority_topology_inventory.json"
        )),
    )
    .unwrap()
    .graph()
    .clone()
}

#[test]
fn every_native_initial_replacement_failure_exposes_no_partial_topology_or_generated_contract() {
    for mode in [1, 2] {
        for barrier in [
            JournalIo::Stage,
            JournalIo::Write,
            JournalIo::FileSync,
            JournalIo::Rename,
            JournalIo::DirectorySync,
        ] {
            let root = Directory::new();
            let selected = selection(mode);
            let prepared = Prepared::new(
                profile(),
                fixtures::stopped_config(),
                &tokenizer(false),
                selected,
            )
            .unwrap()
            .mediated(graph())
            .unwrap();
            let store = storage::Store::create(&root.store()).unwrap();
            let identity = store.identity().to_path_buf();
            let complete = journal::encode(&prepared.profile, &identity, &prepared.events).unwrap();
            store.fail_once(barrier);
            assert!(matches!(prepared.publish(InitialStore::Injected(store)),
                Err(JournalError::Io(error)) if error.operation == barrier));
            let canonical = identity.join(storage::CANONICAL);
            if barrier == JournalIo::DirectorySync {
                assert_eq!(std::fs::read(&canonical).unwrap(), complete);
                let events = journal::decode(&profile(), &identity, &complete).unwrap();
                assert!(matches!(
                    events.first(),
                    Some(Event::GeneratedStreamBootstrap(_))
                ));
                assert!(
                    matches!(events.last(), Some(Event::Mediation(MediationEvent::Enable(actual)))
                    if actual == &graph())
                );
                selected.check(&events).unwrap();
                let machine = Machine::replay(&profile(), &events).unwrap();
                selected.check_machine(&machine).unwrap();
                let topology = machine.mediation_snapshot(events.len() as u64).unwrap();
                assert_eq!(topology.graph, graph());
                assert!(topology.available);
                assert!(topology.accepted.is_none());
            } else {
                assert!(!canonical.exists(), "{barrier:?}");
            }
        }
    }
}
