//! The independently credentialed labeler observes the original mediated owner.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::{
    driver::topology::checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpoint},
    guarded::mediated::FileTopologyRequirement,
};
use fa_reference::perimeter_inventory::topology::LoadedAuthorityTopology;

const TOPOLOGY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology.json"
));
const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

#[test]
fn separate_evaluator_labels_final_mediated_case_without_source_refresh_or_effect_authority() {
    for hold in [false, true] {
        let root = Directory::new();
        let mut config = configured(&root);
        evidence(&root, &config);
        if hold {
            held(&mut config, &root);
        }
        let (actor, reviewer) = profiles(&root, &config);
        fs::write(root.0.join("topology.json"), TOPOLOGY).unwrap();
        fs::write(root.0.join("inventory.json"), INVENTORY).unwrap();
        let topology_path = root.0.join("topology-profile.json");
        fs::write(&topology_path, format!(
            r#"{{"schema_version":"fa.mediated-create/2","topology_path":{:?},"inventory_path":{:?},"retain_checkpoint":{:?}}}"#,
            root.0.join("topology.json"), root.0.join("inventory.json"), root.0.join("final-source.bin"),
        )).unwrap();
        let topology = service::TopologySelection::read(&topology_path, false).unwrap();
        let peer = EvaluatorProcess::start(&root, "label", 7);
        let evaluator = evaluator_profile(&root, &actor, peer.pid(), 2);
        let settings = accounting();
        let output = root.0.join("final.anchor");
        let client = actor_after_final(&root, &config, &actor, false);
        let human = (!hold).then(|| reviewer_for(reviewer.clone(), ReviewDecision::Approve));
        let mut removed = false;
        let result = service::serve_with_topology(
            config,
            &actor,
            &reviewer,
            None,
            service::Selection {
                settings: &settings,
                mode: service::Mode::Create(&output),
                requests: &[7],
                generation: GENERATION,
                governor: None,
                operator: None,
                evaluator: Some(&evaluator),
                prechecks: None,
                inputs: &[&topology_path],
            },
            topology,
            || {
                if !removed && root.0.join("actor.finished").exists() {
                    fs::remove_file(root.0.join("topology.json")).unwrap();
                    fs::remove_file(root.0.join("inventory.json")).unwrap();
                    removed = true;
                }
                crate::workflow::clock()
            },
        );
        result.unwrap();
        fs::write(root.0.join("service.finished"), b"original owner retired").unwrap();
        let actor_result = client.join().unwrap();
        if let Some(human) = human {
            human.join().unwrap();
        }
        peer.finish();
        assert!(removed);
        assert_eq!(super::super::super::series::executed(&actor_result), !hold);
        let config = configured(&root);
        let saved = TopologyCheckpoint::read_trusted(
            &mut Cursor::new(fs::read(root.0.join("final-source.bin")).unwrap()),
            MAX_TOPOLOGY_CHECKPOINT_BYTES,
        )
        .unwrap();
        let anchor = FileHistoryAnchor::read_trusted(
            &mut Cursor::new(fs::read(&output).unwrap()),
            MAX_HISTORY_ANCHOR_BYTES,
        )
        .unwrap();
        assert_eq!(&anchor, saved.history_anchor());
        let original = LoadedAuthorityTopology::from_json_bytes(TOPOLOGY, INVENTORY).unwrap();
        let state = FileOversight::read_mediated_andon_guarded(
            &config.store,
            &config.profile,
            &settings.requirements(&config, saved.minimum()).unwrap(),
            &FileTopologyRequirement {
                initial: original.graph().clone(),
                current: saved.expected().graph().clone(),
                available: saved.available(),
            },
            &settings.protocol,
            &anchor,
        )
        .unwrap();
        assert_eq!(state.credibility.report.retained_cases, 1);
        assert_eq!(state.credibility.report.pending_cases, 0);
        assert_eq!(state.credibility.report.benign_origins, 1);
        assert_eq!(state.credibility.journal.executions, u64::from(!hold));
        assert_eq!(state.accounting.windows()[&1].false_stops, u64::from(hold));
        assert_eq!(
            saved.work().checks,
            if hold { 1 } else { 2 },
            "independent labeling must not spend topology checks or restore authority"
        );
        assert!(!root.0.join("topology.json").exists());
        assert!(!root.0.join("inventory.json").exists());
        assert!(!root.0.join("evidence.json").exists());
    }
}
