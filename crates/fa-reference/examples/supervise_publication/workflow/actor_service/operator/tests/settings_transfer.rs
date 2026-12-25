//! Frozen configuration can move to a client task without transferring a live
//! owner or losing the complete independently selected topology declaration.
use super::*;
use fa_reference::action::consequence::mediation::{AuthorityGraph, CutCheck};
use fa_reference::perimeter_inventory::topology::LoadedAuthorityTopology;
use std::thread;

const TOPOLOGY: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology.json"
));
const INVENTORY: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

fn assert_send<T: Send>() {}
fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn frozen_operator_settings_cross_threads_without_rereading_successor_inputs() {
    assert_send_sync::<AuthorityGraph>();
    assert_send_sync::<LoadedAuthorityTopology>();
    // Settings owns its preparation cell. Moving the whole configuration is
    // supported; sharing its mutable preparation cell between threads is not.
    assert_send::<Settings>();

    let fixture = Fixture::new(1, 0);
    let before = fixture.files();
    let topology_path = fixture._root.0.join("selected-topology.json");
    let inventory_path = fixture._root.0.join("selected-inventory.json");
    fs::write(&topology_path, TOPOLOGY).unwrap();
    fs::write(&inventory_path, INVENTORY).unwrap();
    let profile = profile_json(&fixture.settings.socket, fixture.settings.operator, 0, 0);
    let topology_control = format!(
        r#"{{"topology_control":{{"queries":4,"operations":1,"pause_after_sampled_draws":0,"successors":[{{"id":7,"topology_path":"{}","inventory_path":"{}"}}],"authority":"control_original_topology"}},"#,
        topology_path.display(),
        inventory_path.display(),
    );
    let settings =
        Settings::decode(profile.replacen('{', &topology_control, 1).as_bytes()).unwrap();
    settings
        .check_learned_host(&fixture.config, &fixture.actor, &fixture.reviewer, &[])
        .unwrap();
    let control = settings.topology_control.as_ref().unwrap();
    assert!(control.selections().is_err());
    control
        .prepare(
            &fixture.config,
            &[settings.socket.as_path(), fixture.actor.socket.as_path()],
        )
        .unwrap();

    // Decode independently so equality must compare complete declaration
    // contents, not the identity of the shared graph allocation.
    let expected =
        LoadedAuthorityTopology::from_json_bytes(TOPOLOGY.as_bytes(), INVENTORY.as_bytes())
            .unwrap();
    assert!(matches!(expected.check(), Ok(CutCheck::Verified(_))));
    assert_eq!(control.selections().unwrap(), vec![(7, expected.clone())]);
    let changed = [
        (
            TOPOLOGY.replace("\"checks\": 4096", "\"checks\": 4095"),
            INVENTORY.to_owned(),
        ),
        (
            TOPOLOGY.replace("\"check_edge_budget\": 4096", "\"check_edge_budget\": 4095"),
            INVENTORY.to_owned(),
        ),
        (
            TOPOLOGY.to_owned(),
            INVENTORY.replace("reference-publication", "changed-publication"),
        ),
    ]
    .into_iter()
    .map(|(topology, inventory)| {
        let other =
            LoadedAuthorityTopology::from_json_bytes(topology.as_bytes(), inventory.as_bytes())
                .unwrap();
        assert_eq!(other.graph(), expected.graph());
        assert_ne!(other, expected);
        assert!(matches!(other.check(), Ok(CutCheck::Verified(_))));
        other
    })
    .collect::<Vec<_>>();

    let transferred = settings.clone();
    fs::remove_file(&topology_path).unwrap();
    fs::remove_file(&inventory_path).unwrap();
    let returned = thread::spawn(move || {
        let frozen = transferred.topology_control.as_ref().unwrap();
        assert_eq!(frozen.selections().unwrap(), vec![(7, expected.clone())]);
        assert_eq!(
            frozen.retained_inputs(&expected),
            Some((TOPOLOGY.as_bytes(), INVENTORY.as_bytes())),
        );
        for other in &changed {
            // The exact same graph does not excuse changed work ceilings or
            // changed inventory metadata at the checkpoint retention boundary.
            assert!(frozen.retained_inputs(other).is_none());
        }
        assert_eq!(
            frozen.retained_inputs(&expected),
            Some((TOPOLOGY.as_bytes(), INVENTORY.as_bytes())),
        );
        assert!(matches!(expected.check(), Ok(CutCheck::Verified(_))));
        // Returning the whole value also prevents disjoint-field capture from
        // hiding a non-Send field in otherwise unused optional settings.
        transferred
    })
    .join()
    .unwrap();

    assert_eq!(
        returned
            .topology_control
            .as_ref()
            .unwrap()
            .selections()
            .unwrap(),
        control.selections().unwrap(),
    );
    assert_eq!(fixture.files(), before);
    assert!(!settings.socket.exists());
    assert!(!topology_path.exists() && !inventory_path.exists());
}
