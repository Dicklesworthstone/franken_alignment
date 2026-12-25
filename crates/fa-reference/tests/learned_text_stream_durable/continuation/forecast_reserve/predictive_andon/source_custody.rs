//! Original file-source work remains cumulative beside raw/owned prediction
//! and independent Andon labels, including offline recovery and terminal Stop.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::{
    driver::topology::{FileDriverTopology, checkpoint::TopologyCheckpoint},
    guarded::{
        evaluation::andon::learned::FilePredictiveMediatedAndonLearnedRecovery,
        mediated::{FileMediatedRoles, FileTopologyRequirement},
    },
    mediation::{
        FileMediationObserver,
        source::{
            FileTopologySource, TOPOLOGY_REFRESH_READ_BYTES, TopologySourceRecovery,
            TopologySourceRefusal,
        },
    },
};
use fa_reference::action::consequence::mediation::CutCheck;
use fa_reference::perimeter_inventory::topology::LoadedAuthorityTopology;

const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

fn document(generation: u64, checks: u64) -> String {
    let read_bytes = checks * TOPOLOGY_REFRESH_READ_BYTES;
    format!(
        r#"{{"schema":"fa.authority-topology/1","generation":{generation},
      "inventory_generation":{generation},"complete_inventory_generation":{generation},
      "scope":{{"tenant":1,"principal":2,"run":3,"branch":4,"authority":5,"purpose":"effect"}},
      "target":{{"adapter":10,"object":11,"contract_version":1,"expected_version":1,"generation":1}},
      "inventory_scope":{{"tenant":1,"principal":2,"purpose":1}},"family":"file-publication",
      "nodes":[{{"id":1,"kind":"actor"}},{{"id":2,"kind":"enforcer"}},{{"id":4,"kind":"sink"}}],
      "edges":[{{"id":1,"from":1,"to":2,"channel":"dispatch","route":"publication","provenance":101}},
        {{"id":2,"from":2,"to":4,"channel":"dispatch","route":"publication","provenance":102}}],
      "enforcers":[{{"node":2,"adapter":10,"contract_version":1,"generation":1,"provenance":102}}],
      "gates":[2],"check_edge_budget":65536,
      "source_limits":{{"checks":{checks},"read_bytes":{read_bytes}}}}}"#
    )
}

fn loaded_topology(generation: u64, checks: u64) -> LoadedAuthorityTopology {
    LoadedAuthorityTopology::from_json_bytes(document(generation, checks).as_bytes(), INVENTORY)
        .unwrap()
}

fn create_mediated(
    root: &Directory,
    selected_profile: FileOversightProfile,
    config: &FileLearnedConfig,
    joint: Option<JointPromotionPolicy>,
    checks: u64,
) -> (FileOversight, FileMediatedRoles) {
    FileOversight::create_predictive_mediated_andon_guarded_with_learned_generation_reserved(
        root.store(),
        selected_profile,
        &guards(config),
        None,
        loaded_topology(1, checks).graph().clone(),
        predictor(config),
        protocol(),
        joint,
        &accounting(),
        config.clone(),
        RecoveryReserve::terminal(),
    )
    .unwrap()
}

fn split_roles(roles: FileMediatedRoles) -> (FileMediationObserver, FilePredictiveRoles) {
    (
        roles.topology_observer,
        FilePredictiveRoles {
            oversight: roles.oversight,
            consistency_observer: roles
                .consistency_observer
                .expect("original predictor custody"),
            evaluator: Some(roles.evaluator.expect("separate independent evaluator")),
        },
    )
}

fn bind_source(
    root: &Directory,
    host: &FileOversight,
    observer: FileMediationObserver,
    checks: u64,
) -> FileTopologySource {
    let directory = root.store().parent().unwrap().to_owned();
    std::fs::write(directory.join("topology.json"), document(1, checks)).unwrap();
    std::fs::write(directory.join("inventory.json"), INVENTORY).unwrap();
    observer
        .bind_topology_source(
            host,
            host.revision(),
            directory.join("topology.json"),
            directory.join("inventory.json"),
            loaded_topology(1, checks),
        )
        .unwrap()
}

fn refresh(source: &mut FileTopologySource, host: &mut FileOversight, operation: u64) {
    let revision = host.revision();
    let result = source.refresh(host, revision, operation).unwrap();
    assert!(result.refusal.is_none());
    assert!(matches!(result.checked, Some(Ok(CutCheck::Verified(_)))));
}

fn topology_requirements(host: &FileOversight, checks: u64) -> FileTopologyRequirement {
    let current = host.mediation_snapshot().unwrap();
    FileTopologyRequirement {
        initial: loaded_topology(1, checks).graph().clone(),
        current: current.graph,
        available: current.available,
    }
}

fn begin_mediated(
    root: &Directory,
    selected_profile: &FileOversightProfile,
    config: &FileLearnedConfig,
    expected: &FileAndonRecoveryRequirements,
    topology: &FileTopologyRequirement,
    anchor: &FileHistoryAnchor,
) -> Result<FilePredictiveMediatedAndonLearnedRecovery, JournalError> {
    FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
        root.store(),
        selected_profile.clone(),
        expected,
        topology,
        &protocol(),
        &predictor(config),
        config,
        anchor,
    )
}

fn drive_mediated(
    run: &mut FilePredictiveMediatedAndonLearnedRecovery,
) -> Result<(), JournalError> {
    while run.progress().status == FileLearnedRecoveryStatus::Replaying {
        let before = run.progress();
        let after = run.advance(before.replayed_events, 1)?;
        assert_eq!(after.replayed_events, before.replayed_events + 1);
    }
    Ok(())
}

fn same_source(before: &TopologyCheckpoint, after: &TopologyCheckpoint) {
    assert_eq!(before.expected(), after.expected());
    assert_eq!(before.topology_bytes(), after.topology_bytes());
    assert_eq!(before.inventory_bytes(), after.inventory_bytes());
    assert_eq!(before.work(), after.work());
    assert_eq!(before.last_operation(), after.last_operation());
}

#[test]
fn anchored_replay_preserves_source_work_and_late_labels_without_live_input_files() {
    for owned in [false, true] {
        for selected_joint in [None, Some(joint(71))] {
            let root = Directory::new();
            let config = configured(owned);
            let (mut host, roles) = create_mediated(&root, profile(), &config, selected_joint, 4);
            let (observer, old) = split_roles(roles);
            let mut source = bind_source(&root, &host, observer, 4);
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
            refresh(&mut source, &mut host, 1);
            step(&mut host);
            predict(&mut host, &old.consistency_observer, owned);
            generate(&mut host);
            let (attempt, _) = request(&mut host, 71, Some("A"));
            held_case(&mut host, attempt, 101);
            assess(&mut host, &old, 101, 7, GroundTruth::Censored).unwrap();
            let source = FileDriverTopology::new(source);
            let saved = source
                .checkpoint(&host, document(1, 4).as_bytes(), INVENTORY)
                .unwrap();
            let expected = retained(&host, &profile(), &config, selected_joint);
            let topology = topology_requirements(&host, 4);
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let evidence = host.action_consistency_snapshot().unwrap().evidence;
            let predictor_work =
                owned.then(|| host.learned_action_consistency_snapshot().unwrap().work);
            let ledger = host.andon_ledger().unwrap().clone();
            let report = host.credibility_report().unwrap();
            let old_ticket = host.evaluation_ticket(101).unwrap();
            let revision = host.revision();
            drop(host);
            let directory = root.store().parent().unwrap().to_owned();
            std::fs::remove_file(directory.join("topology.json")).unwrap();
            std::fs::remove_file(directory.join("inventory.json")).unwrap();
            std::fs::write(
                root.store().join("delivery.pending"),
                b"preserve until acknowledged",
            )
            .unwrap();
            let before = root.files();
            assert_eq!(
                begin(
                    &root,
                    &profile(),
                    &config,
                    &expected,
                    saved.history_anchor()
                )
                .err(),
                Some(Error::Binding.into()),
            );
            assert_eq!(
                FileOversight::begin_open_mediated_andon_guarded_anchored_with_learned_generation(
                    root.store(),
                    profile(),
                    &expected,
                    &topology,
                    &protocol(),
                    &config,
                    saved.history_anchor(),
                )
                .err(),
                Some(Error::Binding.into()),
            );
            let mut run = begin_mediated(
                &root,
                &profile(),
                &config,
                &expected,
                &topology,
                saved.history_anchor(),
            )
            .unwrap()
            .require_recovery_reserve(RecoveryReserve::terminal())
            .unwrap();
            drive_mediated(&mut run).unwrap();
            run.learned_text_stream_message_request(71).unwrap();
            assert_eq!(root.files(), before);
            drop(run);
            assert_eq!(root.files(), before);
            let mut run = begin_mediated(
                &root,
                &profile(),
                &config,
                &expected,
                &topology,
                saved.history_anchor(),
            )
            .unwrap();
            drive_mediated(&mut run).unwrap();
            let (mut host, roles) = run.finish().unwrap();
            let (observer, roles) = split_roles(roles);
            assert_eq!(host.revision(), revision + 1);
            assert!(!host.mediation_snapshot().unwrap().available);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert_eq!(
                host.action_consistency_snapshot().unwrap().evidence,
                evidence
            );
            if let Some(work) = predictor_work {
                assert_eq!(
                    host.learned_action_consistency_snapshot().unwrap().work,
                    work
                );
            }
            assert_eq!(host.andon_ledger().unwrap(), &ledger);
            assert_eq!(host.credibility_report().unwrap(), report);
            let fenced = observer
                .recovered_topology_checkpoint(&host, &saved)
                .unwrap();
            same_source(&saved, &fenced);
            assert!(!fenced.available());
            assert_eq!(fenced.history_anchor(), &host.history_anchor().unwrap());
            assert_eq!(
                source
                    .checkpoint(&host, document(1, 4).as_bytes(), INVENTORY)
                    .err(),
                Some(Error::Binding.into())
            );
            assert_eq!(
                old.evaluator.as_ref().unwrap().check_owner(&host).err(),
                Some(Error::Binding.into())
            );
            let current = host.revision();
            assert_eq!(
                roles
                    .evaluator
                    .as_ref()
                    .unwrap()
                    .assess(
                        &mut host,
                        current,
                        &old_ticket,
                        Assessment {
                            origin: 201,
                            evidence_id: [8; 32],
                            truth: GroundTruth::Benign
                        },
                    )
                    .err(),
                Some(Error::Binding.into())
            );
            let rejected = if owned {
                old.consistency_observer
                    .forecast_owned_learned_request(
                        &mut host,
                        current,
                        72,
                        numerical.actor_revision,
                    )
                    .err()
            } else {
                old.consistency_observer
                    .forecast_hosted_request(&mut host, current, 72, numerical.actor_revision)
                    .err()
            };
            assert_eq!(rejected, Some(Error::Binding.into()));
            host.observe_time(host.revision(), ElapsedTick(101))
                .unwrap();
            assess(&mut host, &roles, 101, 8, GroundTruth::Benign).unwrap();
            assert_eq!(host.andon_ledger().unwrap().windows()[&1].total_cost, 7);
            let evaluated = observer
                .evaluated_topology_checkpoint(&host, &saved)
                .unwrap();
            same_source(&saved, &evaluated);
            assert!(!evaluated.available());
            assert_eq!(evaluated.history_anchor(), &host.history_anchor().unwrap());
            assert!(!directory.join("topology.json").exists());
            assert!(!directory.join("inventory.json").exists());
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(host.inspect().executions, 0);
        }
    }
}

#[test]
fn fresh_source_and_forecast_resume_original_work_without_replenishing_either_budget() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, roles) = create_mediated(&root, profile(), &config, None, 2);
        let (observer, _) = split_roles(roles);
        let mut source = bind_source(&root, &host, observer, 2);
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        refresh(&mut source, &mut host, 1);
        step(&mut host);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let source = FileDriverTopology::new(source);
        let saved = source
            .checkpoint(&host, document(1, 2).as_bytes(), INVENTORY)
            .unwrap();
        let expected = retained(&host, &profile(), &config, None);
        let topology = topology_requirements(&host, 2);
        drop(source);
        drop(host);
        let mut run = begin_mediated(
            &root,
            &profile(),
            &config,
            &expected,
            &topology,
            saved.history_anchor(),
        )
        .unwrap();
        drive_mediated(&mut run).unwrap();
        let (mut host, roles) = run.finish().unwrap();
        let (observer, roles) = split_roles(roles);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert!(!host.action_consistency_snapshot().unwrap().coverage_lost);
        let directory = root.store().parent().unwrap().to_owned();
        std::fs::write(directory.join("topology.json"), document(2, 2)).unwrap();
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        let revision = host.revision();
        let mut source = observer
            .resume_topology_source(
                &mut host,
                revision,
                saved.last_operation() + 1,
                TopologySourceRecovery {
                    topology_path: directory.join("topology.json"),
                    inventory_path: directory.join("inventory.json"),
                    previous: saved.expected().clone(),
                    next: loaded_topology(2, 2),
                    work: saved.work(),
                    last_operation: saved.last_operation(),
                },
            )
            .unwrap();
        assert_eq!(source.work(), saved.work());
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        refresh(&mut source, &mut host, saved.last_operation() + 2);
        assert_eq!(source.work().checks, 2);
        assert_eq!(
            source.work().reserved_read_bytes,
            2 * TOPOLOGY_REFRESH_READ_BYTES
        );
        host.resume_learned_generation(
            host.revision(),
            numerical.actor_revision,
            numerical.position,
        )
        .unwrap();
        predict(&mut host, &roles.consistency_observer, owned);
        generate(&mut host);
        assert_eq!(
            host.learned_text_message(LearnedEvidenceLimits::default())
                .unwrap()
                .bytes(),
            b"A"
        );
        request(&mut host, 71, Some("A"));
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            1
        );
        let revision = host.revision();
        let exhausted = source
            .refresh(&mut host, revision, saved.last_operation() + 3)
            .unwrap();
        assert_eq!(
            exhausted.refusal,
            Some(TopologySourceRefusal::BudgetExhausted)
        );
        assert_eq!(source.work().checks, 2);
        assert_eq!(
            source.work().reserved_read_bytes,
            2 * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert!(!host.mediation_snapshot().unwrap().available);
        assert_eq!(host.inspect().executions, 0);
        assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 0);
    }
}

#[test]
fn terminal_tail_preserves_unanswered_forecast_and_exact_source_checkpoint_work() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let mut limited = profile();
        limited.delivery.limits.events = 14;
        let (mut host, roles) = create_mediated(&root, limited.clone(), &config, None, 2);
        let (observer, roles) = split_roles(roles);
        let mut source = bind_source(&root, &host, observer, 2);
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        refresh(&mut source, &mut host, 1);
        step(&mut host);
        predict(&mut host, &roles.consistency_observer, owned);
        assert_eq!(host.revision(), 11);
        assert_eq!(
            host.journal_capacity().unwrap().ordinary_remaining().events,
            0
        );
        assert_eq!(host.pending_forecast_request().unwrap(), Some(71));
        let source = FileDriverTopology::new(source);
        let saved = source
            .checkpoint(&host, document(1, 2).as_bytes(), INVENTORY)
            .unwrap();
        let expected = retained(&host, &limited, &config, None);
        let mut topology = topology_requirements(&host, 2);
        drop(source);
        drop(host);
        let mut run = begin_mediated(
            &root,
            &limited,
            &config,
            &expected,
            &topology,
            saved.history_anchor(),
        )
        .unwrap()
        .require_recovery_reserve(RecoveryReserve::terminal())
        .unwrap();
        drive_mediated(&mut run).unwrap();
        let request = run.stop_request(901).unwrap();
        let calls = Cell::new(0);
        let stopped = run
            .finish_stopped_with_anchor(request, || {
                calls.set(calls.get() + 1);
                ElapsedTick(2)
            })
            .unwrap();
        assert_eq!(calls.get(), 1);
        assert_eq!(stopped.stopped().snapshot().revision, 14);
        assert_eq!(stopped.stopped().snapshot().executions, 0);
        assert!(stopped.stopped().progress().drained());
        let terminal = saved
            .after_stopped(&limited, &root.store(), &stopped)
            .unwrap();
        same_source(&saved, &terminal);
        assert!(!terminal.available());
        assert_eq!(terminal.history_anchor(), stopped.history_anchor());
        topology.available = terminal.available();
        let before = root.files();
        let mut run = begin_mediated(
            &root,
            &limited,
            &config,
            &expected,
            &topology,
            terminal.history_anchor(),
        )
        .unwrap()
        .require_recovery_reserve(RecoveryReserve::terminal())
        .unwrap();
        drive_mediated(&mut run).unwrap();
        let request = run.stop_request(901).unwrap();
        let repeated = run
            .finish_stopped_with_anchor(request, || {
                panic!("drained predictive topology retry must not acquire time")
            })
            .unwrap();
        assert_eq!(repeated.stopped().snapshot().revision, 14);
        assert_eq!(root.files(), before);
        let same = terminal
            .after_stopped(&limited, &root.store(), &repeated)
            .unwrap();
        assert_eq!(same, terminal);
    }
}
