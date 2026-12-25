//! Historical assessment keeps the original source and effect expenditures.
//! These are real native owners, source checks, reviews and independent labels.
use super::*;
use crate::action::consequence::delivery::StopRequest;
use crate::action::consequence::delivery::persistent::observed::{
    credibility::FileIndependentEvaluator,
    driver::{
        FileSupervisedDriver,
        topology::{
            FileDriverTopology,
            checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpointResume},
        },
    },
};
use crate::perimeter_inventory::topology::LoadedAuthorityTopology;
use std::io::Cursor;

#[path = "../../../reconciled/fixture.rs"]
mod effects;

const TOPOLOGY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology.json"
));
const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

fn loaded() -> LoadedAuthorityTopology {
    LoadedAuthorityTopology::from_json_bytes(TOPOLOGY, INVENTORY).unwrap()
}
fn topology_path(root: &Directory) -> std::path::PathBuf {
    root.store().with_file_name("topology.json")
}
fn inventory_path(root: &Directory) -> std::path::PathBuf {
    root.store().with_file_name("inventory.json")
}
fn revision(driver: &FileSupervisedDriver) -> u64 {
    driver.supervisor().host().unwrap().revision()
}
fn capture(driver: &FileSupervisedDriver) -> TopologyCheckpoint {
    driver
        .topology_checkpoint(revision(driver), TOPOLOGY, INVENTORY)
        .unwrap()
}
fn round_trip(saved: &TopologyCheckpoint) -> TopologyCheckpoint {
    let mut bytes = Vec::new();
    saved
        .write_to(&mut bytes, MAX_TOPOLOGY_CHECKPOINT_BYTES)
        .unwrap();
    TopologyCheckpoint::read_trusted(&mut Cursor::new(&bytes), bytes.len()).unwrap()
}
fn same_source(before: &TopologyCheckpoint, after: &TopologyCheckpoint) {
    assert_eq!(after.expected(), before.expected());
    assert_eq!(after.topology_bytes(), before.topology_bytes());
    assert_eq!(after.inventory_bytes(), before.inventory_bytes());
    assert_eq!(after.work(), before.work());
    assert_eq!(after.last_operation(), before.last_operation());
    assert!(!after.available());
    assert!(after.minimum().control_sequence >= before.minimum().control_sequence);
    assert!(after.minimum().authority_epoch >= before.minimum().authority_epoch);
}

fn seed(
    unknown: bool,
    joint_policy: bool,
) -> (Directory, FileSupervisedDriver, FileIndependentEvaluator) {
    let root = Directory::new();
    fs::write(topology_path(&root), TOPOLOGY).unwrap();
    fs::write(inventory_path(&root), INVENTORY).unwrap();
    let (mut host, roles) = FileOversight::create_mediated_andon_guarded_reserved(
        root.store(),
        profile(),
        &guards(),
        None,
        FileMediatedBootstrap {
            topology: loaded().graph().clone(),
            reserve: RecoveryReserve::terminal(),
            publication: None,
        },
        protocol(),
        joint_policy.then(joint),
        &config(),
    )
    .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let mut source = roles
        .topology_observer
        .bind_topology_source(
            &host,
            host.revision(),
            topology_path(&root),
            inventory_path(&root),
            loaded(),
        )
        .unwrap();
    let current = host.revision();
    let checked = source.refresh(&mut host, current, 1).unwrap();
    assert!(checked.refusal.is_none());
    assert!(matches!(checked.checked, Some(Ok(CutCheck::Verified(_)))));
    native::case(&mut host, 1, Verdict::Hold);
    let evaluator = roles.evaluator.unwrap();
    if unknown {
        let mut effect =
            effects::Ready::from_owner(host, roles.oversight.human, 2, 102, ElapsedTick(1));
        effect.dispatch();
        host = effect.host;
        assert_eq!(host.inspect().control.ledger.charged, 16);
        assert_eq!(host.inspect().executions, 0);
    }
    let (actor, mut driver) = host.into_supervised_driver();
    drop(actor);
    driver
        .require_topology(revision(&driver), FileDriverTopology::new(source))
        .unwrap();
    (root, driver, evaluator)
}

fn expected(
    saved: &TopologyCheckpoint,
    evaluation_revision: u64,
    joint_policy: bool,
) -> (FileAndonRecoveryRequirements, FileTopologyRequirement) {
    let mut requirements = FileAndonRecoveryRequirements::new(
        FileRecoveryRequirements {
            guards: guards(),
            effective_policy: profile().delivery.policy,
            credential_epoch: None,
            minimum: saved.minimum(),
        },
        config(),
        config().windows().to_vec(),
        evaluation_revision,
    )
    .unwrap();
    if joint_policy {
        requirements = requirements.require_joint(joint()).unwrap();
    }
    (
        requirements,
        FileTopologyRequirement {
            initial: loaded().graph().clone(),
            current: saved.expected().graph().clone(),
            available: saved.available(),
        },
    )
}
fn recover(
    root: &Directory,
    saved: &TopologyCheckpoint,
    evaluation_revision: u64,
    joint_policy: bool,
) -> (FileOversight, FileMediatedRoles) {
    let (requirements, topology) = expected(saved, evaluation_revision, joint_policy);
    let before = root.bytes();
    let mut run = begin(root, &requirements, &topology, saved.history_anchor()).unwrap();
    ready(&mut run).unwrap();
    assert_eq!(
        root.bytes(),
        before,
        "verified replay performs no Fence or source work"
    );
    let (host, roles) = run.finish().unwrap();
    assert_eq!(host.revision(), saved.history_anchor().revision() + 1);
    assert!(matches!(
        host.events.last(),
        Some(Event::Core(BaseEvent::Fence))
    ));
    assert!(!host.clock_ready());
    assert!(!host.mediation_snapshot().unwrap().available);
    assert!(host.mediation_snapshot().unwrap().accepted.is_none());
    (host, roles)
}

#[test]
fn late_accounted_labels_preserve_unknown_effects_and_source_work_across_missing_files() {
    for joint_policy in [false, true] {
        let (root, driver, old_evaluator) = seed(true, joint_policy);
        let original = round_trip(&capture(&driver));
        let before = driver.supervisor().host().unwrap().inspect();
        drop(driver);
        fs::remove_file(topology_path(&root)).unwrap();
        fs::remove_file(inventory_path(&root)).unwrap();
        let (mut host, roles) = recover(&root, &original, 0, joint_policy);
        assert_eq!(
            host.inspect().control.ledger.charged,
            before.control.ledger.charged
        );
        assert_eq!(host.inspect().executions, before.executions);
        let observer = roles.topology_observer;
        let evaluator = roles.evaluator.unwrap();
        let fenced = observer
            .evaluated_topology_checkpoint(&host, &original)
            .unwrap();
        same_source(&original, &fenced);
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        let control = host.inspect().control;
        let bytes = root.bytes();
        assert_eq!(
            native::assess(&mut host, &old_evaluator, 1, GroundTruth::Benign),
            Err(JournalError::Contract(Error::Binding))
        );
        assert_eq!(root.bytes(), bytes);
        native::assess(&mut host, &evaluator, 1, GroundTruth::Censored).unwrap();
        assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 0);
        native::assess(&mut host, &evaluator, 1, GroundTruth::Benign).unwrap();
        assert_eq!(host.evaluation_history(101).unwrap().len(), 2);
        assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 1);
        assert_eq!(
            host.inspect().control,
            control,
            "a label neither refunds nor widens authority"
        );
        let ledger = host.andon_ledger().unwrap().clone();
        let evaluation_revision = host.andon_source().unwrap().revision();
        let bytes = root.bytes();
        let saved = round_trip(
            &observer
                .evaluated_topology_checkpoint(&host, &original)
                .unwrap(),
        );
        same_source(&original, &saved);
        assert_eq!(saved.history_anchor(), &host.history_anchor().unwrap());
        assert_eq!(root.bytes(), bytes);
        assert_eq!(host.inspect().control.ledger.charged, 16);
        assert_eq!(host.inspect().executions, 0);
        drop(host);

        // The genuinely retained pair remains a usable successor, with the
        // original two labels and the same unresolved delivery liability.
        let (mut host, roles) = recover(&root, &saved, evaluation_revision, joint_policy);
        assert_eq!(host.andon_ledger().unwrap(), &ledger);
        assert_eq!(host.evaluation_history(101).unwrap().len(), 2);
        assert_eq!(host.inspect().control.ledger.charged, 16);
        host.observe_time(host.revision(), ElapsedTick(3)).unwrap();
        let text = String::from_utf8(TOPOLOGY.to_vec())
            .unwrap()
            .replacen("\"generation\": 1", "\"generation\": 2", 1)
            .replace("\"inventory_generation\": 1", "\"inventory_generation\": 2")
            .replace(
                "\"complete_inventory_generation\": 1",
                "\"complete_inventory_generation\": 2",
            );
        fs::write(topology_path(&root), &text).unwrap();
        fs::write(inventory_path(&root), INVENTORY).unwrap();
        let next = LoadedAuthorityTopology::from_json_bytes(text.as_bytes(), INVENTORY).unwrap();
        let (actor, mut driver) = host.into_supervised_driver();
        drop(actor);
        let checked = driver
            .resume_topology_checkpoint(
                revision(&driver),
                2,
                roles.topology_observer,
                &saved,
                TopologyCheckpointResume {
                    topology_path: topology_path(&root),
                    inventory_path: inventory_path(&root),
                    next,
                },
            )
            .unwrap();
        assert!(checked.refusal.is_none());
        assert!(matches!(checked.checked, Some(Ok(CutCheck::Verified(_)))));
        let after = driver
            .topology_checkpoint(revision(&driver), text.as_bytes(), INVENTORY)
            .unwrap();
        assert_eq!(after.work().checks, original.work().checks + 1);
        assert_eq!(after.last_operation(), 3);
        assert_eq!(
            driver
                .supervisor()
                .host()
                .unwrap()
                .inspect()
                .control
                .ledger
                .charged,
            16
        );
    }
}

#[test]
fn historical_accounted_source_custody_rejects_foreign_and_crossed_cuts() {
    let (root, mut driver, _) = seed(false, false);
    let old = capture(&driver);
    let checked = driver.refresh_topology(revision(&driver)).unwrap();
    assert!(checked.refusal.is_none());
    let current = capture(&driver);
    assert_eq!(current.work().checks, old.work().checks + 1);
    drop(driver);
    let (host, roles) = recover(&root, &current, 0, false);
    let (foreign_root, foreign_driver, _) = seed(false, false);
    let foreign = capture(&foreign_driver);
    drop(foreign_driver);
    let (_foreign_host, foreign_roles) = recover(&foreign_root, &foreign, 0, false);
    let before = root.bytes();
    assert!(
        roles
            .topology_observer
            .evaluated_topology_checkpoint(&host, &old)
            .is_err()
    );
    assert!(
        roles
            .topology_observer
            .evaluated_topology_checkpoint(&host, &foreign)
            .is_err()
    );
    assert!(
        foreign_roles
            .topology_observer
            .evaluated_topology_checkpoint(&host, &current)
            .is_err()
    );
    let saved = roles
        .topology_observer
        .evaluated_topology_checkpoint(&host, &current)
        .unwrap();
    same_source(&current, &saved);
    assert_eq!(root.bytes(), before);
}

#[test]
fn historical_accounted_interval_ends_at_native_stop_without_refunding_unknowns() {
    let (root, driver, _) = seed(true, false);
    let original = capture(&driver);
    drop(driver);
    let (mut host, roles) = recover(&root, &original, 0, false);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let state = host.inspect();
    let request = StopRequest {
        operation: 71,
        expected_control_sequence: state.control.sequence,
        expected_authority_epoch: state.control.ledger.epoch,
    };
    host.request_stop(host.revision(), request).unwrap();
    host.fence(host.revision()).unwrap();
    // Expired endpoint retention cannot supply a nonexecution receipt. A
    // still-retained missing dispatch could legitimately be sealed and refunded.
    host.progress_stop(host.revision(), ElapsedTick(2000))
        .unwrap();
    // Expiry leaves the effect Unknown; only an explicit abandonment makes it
    // irrecoverable.
    let progress = host.stop_progress().unwrap();
    assert_eq!(progress.unresolved, vec![2]);
    assert!(progress.irrecoverable.is_empty());
    assert!(!progress.drained());
    let before = root.bytes();
    let stopped = roles
        .topology_observer
        .evaluated_topology_checkpoint(&host, &original)
        .unwrap();
    same_source(&original, &stopped);
    assert_eq!(stopped.history_anchor(), &host.history_anchor().unwrap());
    assert_eq!(host.inspect().control.ledger.charged, 16);
    assert_eq!(host.inspect().executions, 0);
    assert_eq!(root.bytes(), before);
    // Native delayed labels remain possible under independent custody, but a
    // stopped evaluation-only service cannot include work after its Stop.
    native::assess(
        &mut host,
        roles.evaluator.as_ref().unwrap(),
        1,
        GroundTruth::Benign,
    )
    .unwrap();
    assert!(
        roles
            .topology_observer
            .evaluated_topology_checkpoint(&host, &original)
            .is_err()
    );
    assert_eq!(host.inspect().control.ledger.charged, 16);
}

#[test]
fn historical_accounted_fence_failures_release_no_owner_or_successor_source_cut() {
    for barrier in native::BARRIERS {
        let (root, driver, _) = seed(false, false);
        let original = capture(&driver);
        let before = root.bytes();
        let (requirements, topology) = expected(&original, 0, false);
        drop(driver);
        let mut run = begin(&root, &requirements, &topology, original.history_anchor()).unwrap();
        ready(&mut run).unwrap();
        run.inner.store.fail_once(barrier);
        assert!(matches!(run.finish(), Err(JournalError::Io(failure))
            if failure.operation == barrier));
        if barrier == JournalIo::DirectorySync {
            let identity = storage::identity(&root.store()).unwrap();
            let events = journal::decode(&profile(), &identity, &root.bytes()).unwrap();
            assert_eq!(
                events.len() as u64,
                original.history_anchor().revision() + 1
            );
            assert!(matches!(events.last(), Some(Event::Core(BaseEvent::Fence))));
        } else {
            assert_eq!(root.bytes(), before);
            let (host, roles) = recover(&root, &original, 0, false);
            let saved = roles
                .topology_observer
                .evaluated_topology_checkpoint(&host, &original)
                .unwrap();
            same_source(&original, &saved);
        }
    }
}
