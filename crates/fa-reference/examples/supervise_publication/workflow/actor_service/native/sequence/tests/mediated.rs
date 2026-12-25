//! Original source, generation, human socket, paired output and recovery Fence.
use super::*;
use crate::workflow::actor_service::learned::anchors as archive;
use fa_reference::action::consequence::delivery::persistent::observed::{
    driver::topology::checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpoint},
    mediation::source::TOPOLOGY_REFRESH_READ_BYTES,
};
use std::fs;

#[path = "mediated/topology_control.rs"]
mod topology_control;

const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));
const GRAPH: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology.json"
));

pub(super) fn graph(generation: u64) -> String {
    // Target and enforcer generations stay pinned across graph replacement.
    GRAPH
        .replacen(
            "\"generation\": 1",
            &format!("\"generation\": {generation}"),
            1,
        )
        .replace(
            "generation\": 1,\n",
            &format!("generation\": {generation},\n"),
        )
        .replace(
            "\"checks\": 4096, \"read_bytes\": 16777216",
            &format!(
                "\"checks\": 32, \"read_bytes\": {}",
                32 * TOPOLOGY_REFRESH_READ_BYTES
            ),
        )
}

pub(super) fn checkpoint(root: &Root, cut: u64) -> TopologyCheckpoint {
    let path = root.0.join(format!("source-{cut}"));
    let source = TopologyCheckpoint::read_trusted(
        &mut fs::File::open(path).unwrap(),
        MAX_TOPOLOGY_CHECKPOINT_BYTES,
    )
    .unwrap();
    assert_eq!(
        source.history_anchor(),
        &archive::load(&root.0.join(format!("history-{cut}"))).unwrap()
    );
    assert_eq!(
        source.work().reserved_read_bytes,
        source.work().checks * TOPOLOGY_REFRESH_READ_BYTES
    );
    source
}

pub(super) fn selection(
    root: &Root,
    config: &Config,
    mode: Mode,
    available: bool,
) -> mediated::Selection {
    selection_with_publication(root, config, mode, available, None)
}

pub(super) fn selection_with_publication(
    root: &Root,
    config: &Config,
    mode: Mode,
    available: bool,
    publication: Option<&PublicationProfile>,
) -> mediated::Selection {
    let open = mode.is_recovery();
    let cut = if open { 2 } else { 1 };
    let graph_path = root.0.join(format!("graph-{cut}.json"));
    let inventory_path = root.0.join(format!("inventory-{cut}.json"));
    if available {
        fs::write(&graph_path, graph(cut)).unwrap();
        fs::write(&inventory_path, INVENTORY).unwrap();
    }
    let source = root.0.join(format!("source-{cut}"));
    let contract = if open {
        let saved = checkpoint(root, 1);
        format!(
            r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":"{}","inventory_path":"{}"}},"source_checkpoint":"{}","next":{{"topology_path":"{}","inventory_path":"{}"}},"operation":{},"retain_checkpoint":"{}"}}"#,
            root.0.join("graph-1.json").display(),
            root.0.join("inventory-1.json").display(),
            root.0.join("source-1").display(),
            graph_path.display(),
            inventory_path.display(),
            saved.last_operation() + 1,
            source.display()
        )
    } else {
        format!(
            r#"{{"schema_version":"fa.mediated-create/2","topology_path":"{}","inventory_path":"{}","retain_checkpoint":"{}"}}"#,
            graph_path.display(),
            inventory_path.display(),
            source.display()
        )
    };
    let path = root.0.join(format!("topology-{cut}.json"));
    fs::write(&path, contract).unwrap();
    let history = super::super::super::anchors::Options::from_paths(
        open.then(|| root.0.join("history-1").display().to_string()),
        Some(root.0.join(format!("history-{cut}")).display().to_string()),
    )
    .unwrap()
    .admit(config, open)
    .unwrap()
    .unwrap();
    mediated::Selection::read(config, &path, mode, history, publication).unwrap()
}

#[test]
fn resident_topology_checks_each_release_and_keeps_the_confirmed_prefix_on_source_loss() {
    for lost in [false, true] {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let reader = Reader::new(&config, &entries[0]);
        let mut humans = Humans::new(&peers, &reader, [Some(ReviewDecision::Approve); 3]);
        let custody = selection(&root, &config, Mode::Create, true);
        let mut output = Output::new(&entries);
        let mut withdrawn = false;
        let result = mediated::run(
            config,
            entries,
            &peers,
            None,
            Mode::Create,
            &custody,
            || {
                humans.poll();
                if lost && !withdrawn && peers.socket(REQUESTS[1]).exists() {
                    fs::remove_file(root.0.join("graph-1.json")).unwrap();
                    withdrawn = true;
                }
                ElapsedTick(1000)
            },
            &mut output,
        );
        let packets = humans.join();
        let replies = output.join();
        let source = checkpoint(&root, 1);
        assert!(source.work().checks >= 4);
        if lost {
            assert!(withdrawn);
            assert!(result.is_err());
            assert_eq!(reader.publication().executions, 1);
            assert_eq!(reader.publication().payload, b"A");
            assert_eq!(replies.len(), 2);
            assert!(executed(&replies[0]));
            assert!(!executed(&replies[1]));
            assert!(packets[2].is_none());
            assert!(!source.available());
        } else {
            result.unwrap();
            complete(&reader, &replies, &packets);
            assert!(source.work().checks >= 6);
        }
    }
}

#[test]
fn resident_recovery_reuses_the_paired_cut_for_finish_or_retains_the_uncertified_fence() {
    for available in [false, true] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let reader = Reader::new(&config, &entries[0]);
        let finish = entries.split_off(2);
        let first = selection(&root, &config, Mode::Create, true);
        let mut humans = Humans::new(&peers, &reader, [Some(ReviewDecision::Approve); 3]);
        let mut output = Output::new(&entries);
        mediated::run(
            config,
            entries,
            &peers,
            None,
            Mode::Create,
            &first,
            || {
                humans.poll();
                ElapsedTick(1000)
            },
            &mut output,
        )
        .unwrap();
        assert!(output.join().iter().all(executed));
        humans.join();
        let before = checkpoint(&root, 1);
        let mode = Mode::AfterMessage(REQUESTS[1]);
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        config.programs =
            fixture::native_programs_at_epoch(&root, before.minimum().authority_epoch + 3);
        let recovered = selection(&root, &config, mode, available);
        let mut humans = Humans::new(&peers, &reader, [None, None, Some(ReviewDecision::Approve)]);
        let mut output = Output::new(&finish);
        let result = mediated::run(
            config,
            finish,
            &peers,
            None,
            mode,
            &recovered,
            || {
                humans.poll();
                ElapsedTick(1001)
            },
            &mut output,
        );
        let after = checkpoint(&root, 2);
        assert!(after.history_anchor().revision() > before.history_anchor().revision());
        assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
        if available {
            result.unwrap();
            assert!(executed(&output.join()[0]));
            assert!(humans.join()[2].is_some());
            assert!(after.work().checks >= before.work().checks + 2);
            assert_eq!(reader.publication().executions, 3);
            assert!(reader.stream().confirmed.finished());
        } else {
            assert!(result.is_err());
            assert!(output.documents.is_empty());
            assert_eq!(after.work(), before.work());
            assert!(!after.available());
            assert_eq!(reader.publication().executions, 2);
        }
    }
}

#[test]
fn later_actor_cannot_bind_a_retained_checkpoint_destination() {
    let root = Root::new();
    let (config, mut entries, peers) = selected(&root, true);
    let custody = selection(&root, &config, Mode::Create, true);
    entries[2].actor.socket = root.0.join("source-1");
    let store = config.store.clone();
    let result = mediated::run(
        config,
        entries,
        &peers,
        None,
        Mode::Create,
        &custody,
        || panic!("aliased output sampled time"),
        &mut Vec::new(),
    );
    assert!(
        result
            .unwrap_err()
            .contains("aliases a selected input or endpoint")
    );
    assert!(!store.exists());
}

#[path = "mediated/accounting.rs"]
mod accounting;

#[path = "mediated/governance.rs"]
mod governance;

#[path = "mediated/qualification.rs"]
mod qualification;

#[path = "mediated/supervision.rs"]
mod supervision;

#[path = "mediated/credibility.rs"]
mod credibility;

#[path = "mediated/narrowing.rs"]
mod narrowing;
