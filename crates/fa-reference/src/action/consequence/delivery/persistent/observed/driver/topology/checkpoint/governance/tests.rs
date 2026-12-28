//! Original journal operations, independent labels and spent source checks.
//! Checkpoint transport supplies no substitute registration or promotion result.
use super::super::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpointResume};
use super::*;
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::StopRequest;
use crate::action::consequence::delivery::persistent::observed::{
    credibility::andon::tests as native,
    driver::{FileSupervisedDriver, topology::FileDriverTopology},
    guarded::{
        FileGuardSet, FileRecoveryRequirements,
        anchored::FileHistoryAnchor,
        evaluation::andon::FileAndonRecoveryRequirements,
        mediated::{FileMediatedBootstrap, FileMediatedRoles, FileTopologyRequirement},
        recovery::FileGuardedRecoveryStatus,
    },
    journal,
};
use crate::action::consequence::delivery::persistent::{JournalIo, RecoveryReserve};
use crate::action::consequence::mediation::CutCheck;
use crate::action::consequence::oversight::{
    credibility::{Fraction, GroundTruth},
    joint_credibility::{JointPromotionPolicy, JointReplayBudget},
};
use crate::perimeter_inventory::topology::LoadedAuthorityTopology;
use crate::round::Verdict;
use native::{Directory, config, profile, protocol};
use std::{fs, io::Cursor, path::PathBuf};

const TOPOLOGY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology.json"
));
const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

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
fn joint() -> JointPromotionPolicy {
    let zero = Fraction {
        numerator: 0,
        denominator: 1,
    };
    JointPromotionPolicy::new(71, 1, zero, zero, JointReplayBudget::default()).unwrap()
}
fn loaded() -> LoadedAuthorityTopology {
    LoadedAuthorityTopology::from_json_bytes(TOPOLOGY, INVENTORY).unwrap()
}
fn topology_path(root: &Directory) -> PathBuf {
    root.store().with_file_name("topology.json")
}
fn inventory_path(root: &Directory) -> PathBuf {
    root.store().with_file_name("inventory.json")
}
fn next_document() -> String {
    String::from_utf8(TOPOLOGY.to_vec())
        .unwrap()
        .replacen("\"generation\": 1", "\"generation\": 2", 1)
        .replace("\"inventory_generation\": 1", "\"inventory_generation\": 2")
        .replace(
            "\"complete_inventory_generation\": 1",
            "\"complete_inventory_generation\": 2",
        )
}
fn budget() -> AndonBudget {
    AndonBudget {
        window: 2,
        start: 5,
        end: 20,
        false_stops_allowed: 2,
        cost_per_stop: 7,
    }
}
fn request(host: &FileOversight) -> FileCredibilityUpdate {
    let state = host.inspect();
    FileCredibilityUpdate {
        operation: 41,
        expected_control_sequence: state.control.sequence,
        expected_authority_epoch: state.control.ledger.epoch,
        expected_evaluation_revision: host.credibility_report().unwrap().revision,
    }
}
fn seed(calibrated: bool) -> (Directory, FileOversight, FileDriverTopology) {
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
        Some(joint()),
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
    let revision = host.revision();
    let checked = source.refresh(&mut host, revision, 1).unwrap();
    assert!(checked.refusal.is_none());
    assert!(matches!(checked.checked, Some(Ok(CutCheck::Verified(_)))));
    native::case(&mut host, 1, Verdict::Hold);
    native::case(&mut host, 2, Verdict::Allow);
    if calibrated {
        native::assess(
            &mut host,
            roles.evaluator.as_ref().unwrap(),
            1,
            GroundTruth::Violation,
        )
        .unwrap();
        native::assess(
            &mut host,
            roles.evaluator.as_ref().unwrap(),
            2,
            GroundTruth::Benign,
        )
        .unwrap();
        let revision = host.credibility_report().unwrap().revision;
        assert!(host.credibility_report().unwrap().qualified());
        assert!(host.joint_credibility_report(revision).unwrap().qualified());
    }
    (root, host, FileDriverTopology::new(source))
}
fn capture(host: &FileOversight, source: &FileDriverTopology) -> TopologyCheckpoint {
    source.checkpoint(host, TOPOLOGY, INVENTORY).unwrap()
}
fn expected(host: &FileOversight, saved: &TopologyCheckpoint) -> FileAndonRecoveryRequirements {
    FileAndonRecoveryRequirements::new(
        FileRecoveryRequirements {
            guards: guards(),
            effective_policy: profile().delivery.policy,
            credential_epoch: None,
            minimum: saved.minimum(),
        },
        config(),
        host.andon_ledger()
            .unwrap()
            .windows()
            .values()
            .map(|state| state.budget)
            .collect(),
        host.andon_source().unwrap().revision(),
    )
    .unwrap()
    .require_joint(joint())
    .unwrap()
}
fn recover(
    root: &Directory,
    saved: &TopologyCheckpoint,
    expected: &FileAndonRecoveryRequirements,
) -> (FileOversight, FileMediatedRoles) {
    let before = root.bytes();
    let topology = FileTopologyRequirement {
        initial: loaded().graph().clone(),
        current: saved.expected().graph().clone(),
        available: saved.available(),
    };
    let mut run = FileOversight::begin_open_mediated_andon_guarded_anchored(
        root.store(),
        profile(),
        expected,
        &topology,
        &protocol(),
        saved.history_anchor(),
    )
    .unwrap()
    .require_recovery_reserve(RecoveryReserve::terminal())
    .unwrap();
    assert_eq!(
        run.progress().total_events as u64,
        saved.history_anchor().revision()
    );
    while run.progress().status == FileGuardedRecoveryStatus::Replaying {
        run.advance(run.progress().replayed_events, 1).unwrap();
    }
    assert_eq!(run.progress().status, FileGuardedRecoveryStatus::Ready);
    assert_eq!(root.bytes(), before);
    let (host, roles) = run.finish().unwrap();
    assert_eq!(host.revision(), saved.history_anchor().revision() + 1);
    assert!(!host.clock_ready());
    assert!(!host.mediation_snapshot().unwrap().available);
    (host, roles)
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
    let mut bytes = Vec::new();
    after
        .write_to(&mut bytes, MAX_TOPOLOGY_CHECKPOINT_BYTES)
        .unwrap();
    assert_eq!(
        TopologyCheckpoint::read_trusted(&mut Cursor::new(&bytes), bytes.len()).unwrap(),
        *after
    );
}
fn resume(
    root: &Directory,
    mut host: FileOversight,
    observer: FileMediationObserver,
    saved: &TopologyCheckpoint,
    tick: u64,
) {
    host.observe_time(host.revision(), ElapsedTick(tick))
        .unwrap();
    let text = next_document();
    fs::write(topology_path(root), &text).unwrap();
    fs::write(inventory_path(root), INVENTORY).unwrap();
    let next = LoadedAuthorityTopology::from_json_bytes(text.as_bytes(), INVENTORY).unwrap();
    let (actor, mut driver): (_, FileSupervisedDriver) = host.into_supervised_driver();
    drop(actor);
    let revision = driver.supervisor().host().unwrap().revision();
    let checked = driver
        .resume_topology_checkpoint(
            revision,
            saved.last_operation() + 1,
            observer,
            saved,
            TopologyCheckpointResume {
                topology_path: topology_path(root),
                inventory_path: inventory_path(root),
                next,
            },
        )
        .unwrap();
    assert!(checked.refusal.is_none());
    assert!(matches!(checked.checked, Some(Ok(CutCheck::Verified(_)))));
    let revision = driver.supervisor().host().unwrap().revision();
    let after = driver
        .topology_checkpoint(revision, text.as_bytes(), INVENTORY)
        .unwrap();
    assert_eq!(after.work().checks, saved.work().checks + 1);
    assert_eq!(after.last_operation(), saved.last_operation() + 2);
    assert_eq!(driver.supervisor().host().unwrap().inspect().executions, 0);
}

#[test]
fn original_window_registration_retains_source_work_and_reopens_without_live_files() {
    let (root, host, source) = seed(true);
    let original = capture(&host, &source);
    let requirements = expected(&host, &original);
    drop(source);
    drop(host);
    fs::remove_file(topology_path(&root)).unwrap();
    fs::remove_file(inventory_path(&root)).unwrap();
    let (mut host, roles) = recover(&root, &original, &requirements);
    let observer = roles.topology_observer;
    let fence = observer
        .registered_andon_window_topology_checkpoint(&host, &original, budget())
        .unwrap();
    same_source(&original, &fence);
    assert!(
        host.register_andon_window(host.revision(), budget())
            .unwrap()
    );
    assert!(
        !host.clock_ready(),
        "window registration needs no invented clock observation"
    );
    assert_eq!(host.andon_ledger().unwrap().windows()[&2].budget, budget());
    let before = root.bytes();
    let saved = observer
        .registered_andon_window_topology_checkpoint(&host, &original, budget())
        .unwrap();
    same_source(&original, &saved);
    assert_eq!(saved.history_anchor(), &host.history_anchor().unwrap());
    assert!(
        observer
            .evaluated_topology_checkpoint(&host, &original)
            .is_err()
    );
    for field in ["window", "start", "end", "allowance", "cost"] {
        let mut wrong = budget();
        match field {
            "window" => wrong.window += 1,
            "start" => wrong.start += 1,
            "end" => wrong.end += 1,
            "allowance" => wrong.false_stops_allowed += 1,
            "cost" => wrong.cost_per_stop += 1,
            _ => unreachable!(),
        }
        assert_eq!(
            observer.registered_andon_window_topology_checkpoint(&host, &original, wrong),
            Err(JournalError::Contract(Error::Binding)),
            "{field}"
        );
    }
    assert_eq!(root.bytes(), before);
    let requirements = expected(&host, &saved);
    drop(host);
    let (mut host, roles) = recover(&root, &saved, &requirements);
    let before = root.bytes();
    assert!(
        !host
            .register_andon_window(host.revision(), budget())
            .unwrap()
    );
    assert_eq!(
        root.bytes(),
        before,
        "exact original registration retries append nothing"
    );
    let retry = roles
        .topology_observer
        .registered_andon_window_topology_checkpoint(&host, &saved, budget())
        .unwrap();
    same_source(&saved, &retry);
    resume(&root, host, roles.topology_observer, &retry, 2);
}

#[test]
fn qualified_original_joint_promotion_retains_receipt_floors_and_cumulative_source_work() {
    let (root, host, source) = seed(true);
    let original = capture(&host, &source);
    let requirements = expected(&host, &original);
    drop(source);
    drop(host);
    fs::remove_file(topology_path(&root)).unwrap();
    fs::remove_file(inventory_path(&root)).unwrap();
    let (mut host, roles) = recover(&root, &original, &requirements);
    let observer = roles.topology_observer;
    let update = request(&host);
    let before = root.bytes();
    assert!(host.promote_credibility(host.revision(), &update).is_err());
    let refused = observer
        .promoted_credibility_topology_checkpoint(&host, &original, &update)
        .unwrap();
    same_source(&original, &refused);
    assert_eq!(root.bytes(), before);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let timed = observer
        .promoted_credibility_topology_checkpoint(&host, &original, &update)
        .unwrap();
    same_source(&original, &timed);
    let report = host
        .joint_credibility_report(update.expected_evaluation_revision)
        .unwrap();
    assert!(report.qualified());
    let receipt = host.promote_credibility(host.revision(), &update).unwrap();
    assert_eq!(receipt.change.previous.members["reviewer"].weight, 1);
    assert_eq!(receipt.change.current.members["reviewer"].weight, 2);
    assert_eq!(
        host.joint_credibility_promotion(update.operation).unwrap(),
        &report
    );
    let before = root.bytes();
    let saved = observer
        .promoted_credibility_topology_checkpoint(&host, &original, &update)
        .unwrap();
    same_source(&original, &saved);
    assert_eq!(saved.history_anchor(), &host.history_anchor().unwrap());
    assert_eq!(
        saved.minimum().control_sequence,
        host.inspect().control.sequence
    );
    assert_eq!(
        saved.minimum().authority_epoch,
        host.inspect().control.ledger.epoch
    );
    assert!(saved.minimum().authority_epoch > timed.minimum().authority_epoch);
    assert!(
        observer
            .evaluated_topology_checkpoint(&host, &original)
            .is_err()
    );
    for field in ["operation", "control", "epoch", "evaluation"] {
        let mut wrong = update.clone();
        match field {
            "operation" => wrong.operation += 1,
            "control" => wrong.expected_control_sequence += 1,
            "epoch" => wrong.expected_authority_epoch += 1,
            "evaluation" => wrong.expected_evaluation_revision += 1,
            _ => unreachable!(),
        }
        assert_eq!(
            observer.promoted_credibility_topology_checkpoint(&host, &original, &wrong),
            Err(JournalError::Contract(Error::Binding)),
            "{field}"
        );
    }
    assert_eq!(root.bytes(), before);
    let requirements = expected(&host, &saved);
    drop(host);
    let (mut host, roles) = recover(&root, &saved, &requirements);
    let before = root.bytes();
    assert_eq!(
        host.promote_credibility(host.revision(), &update).unwrap(),
        receipt
    );
    assert_eq!(
        root.bytes(),
        before,
        "exact native promotion retry needs no clock or new authority change"
    );
    let retry = roles
        .topology_observer
        .promoted_credibility_topology_checkpoint(&host, &saved, &update)
        .unwrap();
    same_source(&saved, &retry);
    resume(&root, host, roles.topology_observer, &retry, 3);
}

#[test]
fn governance_intervals_reject_crossed_owners_graphs_prefixes_and_regressing_floors() {
    let (root, host, mut source) = seed(false);
    let old = capture(&host, &source);
    let mut host = host;
    let revision = host.revision();
    source.source.refresh(&mut host, revision, 2).unwrap();
    let saved = capture(&host, &source);
    let requirements = expected(&host, &saved);
    drop(source);
    drop(host);
    let (host, roles) = recover(&root, &saved, &requirements);
    let (foreign_root, foreign_host, foreign_source) = seed(false);
    let foreign = capture(&foreign_host, &foreign_source);
    let foreign_requirements = expected(&foreign_host, &foreign);
    drop(foreign_source);
    drop(foreign_host);
    let (_foreign_host, foreign_roles) = recover(&foreign_root, &foreign, &foreign_requirements);
    let before = root.bytes();
    let update = request(&host);
    for wrong in [&old, &foreign] {
        assert!(
            roles
                .topology_observer
                .registered_andon_window_topology_checkpoint(&host, wrong, budget())
                .is_err()
        );
        assert!(
            roles
                .topology_observer
                .promoted_credibility_topology_checkpoint(&host, wrong, &update)
                .is_err()
        );
    }
    assert!(
        foreign_roles
            .topology_observer
            .registered_andon_window_topology_checkpoint(&host, &saved, budget())
            .is_err()
    );
    assert!(
        foreign_roles
            .topology_observer
            .promoted_credibility_topology_checkpoint(&host, &saved, &update)
            .is_err()
    );
    for change in [
        "graph",
        "availability",
        "control",
        "epoch",
        "profile",
        "equal-counter-fork",
    ] {
        let mut wrong = saved.clone();
        match change {
            "graph" => {
                wrong.expected =
                    LoadedAuthorityTopology::from_json_bytes(next_document().as_bytes(), INVENTORY)
                        .unwrap()
            }
            "availability" => wrong.available = !saved.available,
            "control" => wrong.control_sequence = u64::MAX,
            "epoch" => wrong.authority_epoch = u64::MAX,
            "profile" | "equal-counter-fork" => {
                let mut selected = profile();
                let mut events = saved
                    .history
                    .decoded_events(&selected, host.store.identity())
                    .unwrap();
                if change == "profile" {
                    selected.delivery.total += 1;
                } else {
                    let event = events
                        .iter_mut()
                        .find(|event| matches!(event, Event::Core(BaseEvent::Time(_))))
                        .unwrap();
                    let Event::Core(BaseEvent::Time(tick)) = event else {
                        unreachable!()
                    };
                    *tick = ElapsedTick(2);
                }
                wrong.history = FileHistoryAnchor::from_acknowledged(
                    events.len(),
                    journal::encode(&selected, host.store.identity(), &events).unwrap(),
                );
                assert_eq!(wrong.minimum(), saved.minimum());
            }
            _ => unreachable!(),
        }
        assert!(
            roles
                .topology_observer
                .registered_andon_window_topology_checkpoint(&host, &wrong, budget())
                .is_err(),
            "{change}"
        );
        assert!(
            roles
                .topology_observer
                .promoted_credibility_topology_checkpoint(&host, &wrong, &update)
                .is_err(),
            "{change}"
        );
    }
    let fence = roles
        .topology_observer
        .registered_andon_window_topology_checkpoint(&host, &saved, budget())
        .unwrap();
    same_source(&saved, &fence);
    assert!(
        roles
            .topology_observer
            .registered_andon_window_topology_checkpoint(&host, &fence, budget())
            .is_err()
    );
    assert!(
        roles
            .topology_observer
            .promoted_credibility_topology_checkpoint(&host, &fence, &update)
            .is_err()
    );
    assert_eq!(root.bytes(), before);
}

#[test]
fn governance_intervals_refuse_extra_clocks_assessments_operations_and_terminal_work() {
    for extra in [
        "second-fence",
        "second-time",
        "assessment",
        "window-time",
        "second-window",
        "promotion-time",
        "stop",
    ] {
        let (root, host, source) = seed(extra == "promotion-time");
        let saved = capture(&host, &source);
        let requirements = expected(&host, &saved);
        drop(source);
        drop(host);
        let (mut host, roles) = recover(&root, &saved, &requirements);
        let update = request(&host);
        match extra {
            "second-fence" => host.fence(host.revision()).unwrap(),
            "second-window" => {
                host.register_andon_window(host.revision(), budget())
                    .unwrap();
                host.register_andon_window(
                    host.revision(),
                    AndonBudget {
                        window: 3,
                        start: 20,
                        end: 30,
                        ..budget()
                    },
                )
                .unwrap();
            }
            "window-time" => {
                host.register_andon_window(host.revision(), budget())
                    .unwrap();
                host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
            }
            _ => {
                host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
                match extra {
                    "second-time" => host.observe_time(host.revision(), ElapsedTick(3)).unwrap(),
                    "assessment" => {
                        native::assess(
                            &mut host,
                            roles.evaluator.as_ref().unwrap(),
                            1,
                            GroundTruth::Censored,
                        )
                        .unwrap();
                    }
                    "promotion-time" => {
                        host.promote_credibility(host.revision(), &update).unwrap();
                        host.observe_time(host.revision(), ElapsedTick(3)).unwrap();
                    }
                    "stop" => {
                        let state = host.inspect();
                        host.request_stop(
                            host.revision(),
                            StopRequest {
                                operation: 71,
                                expected_control_sequence: state.control.sequence,
                                expected_authority_epoch: state.control.ledger.epoch,
                            },
                        )
                        .unwrap();
                    }
                    _ => unreachable!(),
                }
            }
        }
        let before = root.bytes();
        assert!(
            roles
                .topology_observer
                .registered_andon_window_topology_checkpoint(&host, &saved, budget())
                .is_err(),
            "{extra}"
        );
        assert!(
            roles
                .topology_observer
                .promoted_credibility_topology_checkpoint(&host, &saved, &update)
                .is_err(),
            "{extra}"
        );
        assert_eq!(root.bytes(), before);
    }
}

#[test]
fn original_stopped_prefix_only_retains_a_sole_recovery_fence() {
    let (root, mut host, source) = seed(false);
    let state = host.inspect();
    host.request_stop(
        host.revision(),
        StopRequest {
            operation: 71,
            expected_control_sequence: state.control.sequence,
            expected_authority_epoch: state.control.ledger.epoch,
        },
    )
    .unwrap();
    let saved = capture(&host, &source);
    let requirements = expected(&host, &saved);
    drop(source);
    drop(host);
    let (mut host, roles) = recover(&root, &saved, &requirements);
    let update = request(&host);
    let before = root.bytes();
    let window = roles
        .topology_observer
        .registered_andon_window_topology_checkpoint(&host, &saved, budget())
        .unwrap();
    let promotion = roles
        .topology_observer
        .promoted_credibility_topology_checkpoint(&host, &saved, &update)
        .unwrap();
    assert_eq!(window, promotion);
    same_source(&saved, &window);
    assert_eq!(root.bytes(), before);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    assert!(
        roles
            .topology_observer
            .registered_andon_window_topology_checkpoint(&host, &saved, budget())
            .is_err()
    );
    assert!(
        roles
            .topology_observer
            .promoted_credibility_topology_checkpoint(&host, &saved, &update)
            .is_err()
    );
}

#[test]
fn unacknowledged_governance_or_time_candidates_never_export_a_successor_cut() {
    for window in [false, true] {
        for barrier in native::BARRIERS {
            let (root, host, source) = seed(false);
            let saved = capture(&host, &source);
            let requirements = expected(&host, &saved);
            drop(source);
            drop(host);
            let (mut host, roles) = recover(&root, &saved, &requirements);
            let update = request(&host);
            let fenced = roles
                .topology_observer
                .promoted_credibility_topology_checkpoint(&host, &saved, &update)
                .unwrap();
            let before = root.bytes();
            host.store.fail_once(barrier);
            let result = if window {
                host.register_andon_window(host.revision(), budget())
                    .map(|_| ())
            } else {
                host.observe_time(host.revision(), ElapsedTick(2))
            };
            assert!(
                matches!(result, Err(JournalError::Io(failure)) if failure.operation == barrier)
            );
            assert!(host.storage_failure().is_some());
            assert_eq!(
                roles
                    .topology_observer
                    .registered_andon_window_topology_checkpoint(&host, &saved, budget()),
                Err(JournalError::Unavailable)
            );
            assert_eq!(
                roles
                    .topology_observer
                    .promoted_credibility_topology_checkpoint(&host, &saved, &update),
                Err(JournalError::Unavailable)
            );
            same_source(&saved, &fenced);
            if barrier == JournalIo::DirectorySync {
                assert_ne!(
                    root.bytes(),
                    before,
                    "a visible canonical candidate is still unacknowledged"
                );
            } else {
                assert_eq!(root.bytes(), before);
            }
        }
    }
}
