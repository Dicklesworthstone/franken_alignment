//! Original forecasts, topology custody and independent accounting in one owner.
//! Numerical output and native authority paths are real; ballots, graphs and
//! neutral forecasts are protocol fixtures, not detector or containment evidence.
use super::*;
#[path = "../../../../support/file_mediation.rs"]
mod topology_fixture;
use fa_reference::action::consequence::delivery::persistent::observed::{
    guarded::{
        evaluation::andon::learned::FilePredictiveMediatedAndonLearnedRecovery,
        mediated::{FileMediatedRoles, FileTopologyRequirement},
    },
    mediation::{FileMediationObserver, FileMediationUpdate},
};
use fa_reference::action::consequence::mediation::{
    AuthorityGraph, CutCheck, MAX_CHECK_EDGE_VISITS,
};

fn graph(generation: u64) -> AuthorityGraph {
    topology_fixture::graph(
        profile().delivery.scope,
        profile().delivery.target,
        generation,
        false,
    )
}

fn create(
    root: &Directory,
    selected_profile: FileOversightProfile,
    config: &FileLearnedConfig,
    joint: Option<JointPromotionPolicy>,
) -> (FileOversight, FileMediatedRoles) {
    FileOversight::create_predictive_mediated_andon_guarded_with_learned_generation_reserved(
        root.store(),
        selected_profile,
        &guards(config),
        None,
        graph(1),
        predictor(config),
        protocol(),
        joint,
        &accounting(),
        config.clone(),
        RecoveryReserve::terminal(),
    )
    .unwrap()
}

fn retained(
    host: &FileOversight,
    selected_profile: &FileOversightProfile,
    config: &FileLearnedConfig,
    joint: Option<JointPromotionPolicy>,
) -> (FileAndonRecoveryRequirements, FileTopologyRequirement) {
    let topology = host.mediation_snapshot().unwrap();
    (
        super::retained(host, selected_profile, config, joint),
        FileTopologyRequirement {
            initial: graph(1),
            current: topology.graph,
            available: topology.available,
        },
    )
}

fn begin(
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

fn drive(run: &mut FilePredictiveMediatedAndonLearnedRecovery) -> Result<(), JournalError> {
    while run.progress().status == FileLearnedRecoveryStatus::Replaying {
        let before = run.progress();
        let after = run.advance(before.replayed_events, 1)?;
        assert_eq!(after.replayed_events, before.replayed_events + 1);
        assert_eq!(after.total_events, before.total_events);
    }
    Ok(())
}

fn certify(host: &mut FileOversight, observer: &FileMediationObserver) {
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
            .certify(host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS)
            .unwrap()
            .unwrap(),
        CutCheck::Verified(_),
    ));
}

fn update(host: &mut FileOversight, observer: &FileMediationObserver, generation: u64) {
    let request = FileMediationUpdate {
        operation: 700 + generation,
        expected_generation: host.mediation_snapshot().unwrap().graph.spec().generation,
        expected_authority_epoch: host.inspect().control.ledger.epoch,
        next: Some(graph(generation)),
    };
    observer.update(host, host.revision(), &request).unwrap();
}

fn label(
    host: &mut FileOversight,
    roles: &FileMediatedRoles,
    round: u64,
    evidence: u8,
    truth: GroundTruth,
) -> Result<bool, JournalError> {
    let ticket = host.evaluation_ticket(round)?;
    let revision = host.revision();
    roles.evaluator.as_ref().unwrap().assess(
        host,
        revision,
        &ticket,
        Assessment {
            origin: 201,
            evidence_id: [evidence; 32],
            truth,
        },
    )
}

fn allow(host: &mut FileOversight, attempt: u64, round: u64) -> CommitteeInput {
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    let packet = host
        .begin_learned_sidecar(
            host.revision(),
            attempt,
            numerical.actor_revision,
            LearnedSidecarRequest {
                identity: SidecarIdentity {
                    object_id: 1000 + attempt,
                    generation: 1,
                    transform_id: 7,
                },
                priority: Vec::new(),
                budget: SidecarCongressBudget::default(),
            },
        )
        .unwrap();
    let input = packet.packet.input().clone();
    host.begin_review(
        host.revision(),
        attempt,
        round,
        [9; 32],
        ReviewWindow {
            commit_by: ElapsedTick(20),
            reveal_by: ElapsedTick(30),
        },
        snapshot(),
    )
    .unwrap();
    let digest = commitment(
        round,
        "reviewer",
        &[9; 32],
        Verdict::Allow,
        b"a salt for tests",
    )
    .unwrap();
    host.commit_review(host.revision(), round, "reviewer", digest)
        .unwrap();
    host.open_reveals(host.revision(), round).unwrap();
    host.reveal_review(
        host.revision(),
        round,
        "reviewer",
        Verdict::Allow,
        b"a salt for tests".to_vec(),
    )
    .unwrap();
    host.finish_review(host.revision(), round, Some(&input), snapshot())
        .unwrap()
        .unwrap();
    input
}

fn publish_message(host: &mut FileOversight, roles: &FileMediatedRoles) {
    let (attempt, action) = request(host, 71, Some("A"));
    let input = allow(host, attempt, 101);
    assert!(label(host, roles, 101, 7, GroundTruth::Benign).unwrap());
    let permit = host
        .authorize(host.revision(), attempt, &input, snapshot())
        .unwrap();
    let offer = host
        .request_human_approval(
            host.revision(),
            1000 + attempt,
            attempt,
            &input,
            ElapsedTick(40),
        )
        .unwrap();
    // Independent label, forecast and declared graph cut supply no human key.
    assert!(
        host.publish_checked(
            host.revision(),
            attempt,
            Some(&input),
            snapshot(),
            ElapsedTick(3),
        )
        .is_err()
    );
    assert_eq!(host.inspect().executions, 0);
    let revision = host.revision();
    let human = roles
        .oversight
        .human
        .approve(host, revision, &offer)
        .unwrap();
    host.dispatch(
        host.revision(),
        &permit,
        &human,
        &action,
        &input,
        snapshot(),
    )
    .unwrap();
    publish(host, attempt, &input, 3);
    host.reconcile(host.revision(), attempt).unwrap();
    assert_eq!(host.inspect().executions, 1);
    assert_eq!(host.inspect().payload, b"A");
    assert_eq!(host.inspect().control.ledger.charged, action.spec().units);
    assert_eq!(
        host.stream_snapshot()
            .unwrap()
            .confirmed
            .messages()
            .collect::<Vec<_>>(),
        ["A"]
    );
}

#[test]
fn combined_first_image_requires_original_forecast_and_separate_publication_keys() {
    for owned in [false, true] {
        for selected_joint in [None, Some(joint(71))] {
            let root = Directory::new();
            let config = configured(owned);
            let (mut host, roles) = create(&root, profile(), &config, selected_joint);
            assert_eq!(host.revision(), 6);
            assert!(roles.consistency_observer.is_some() && roles.evaluator.is_some());
            roles
                .evaluator
                .as_ref()
                .unwrap()
                .check_owner(&host)
                .unwrap();
            assert_eq!(host.andon_config().unwrap(), Some(&accounting()));
            assert_eq!(host.joint_credibility_policy().unwrap(), selected_joint);
            assert!(host.action_consistency_required());
            assert_eq!(host.owned_learned_action_consistency_required(), owned);
            assert!(host.mediation_snapshot().unwrap().accepted.is_none());
            assert!(!host.clock_ready());
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
            certify(&mut host, &roles.topology_observer);
            step(&mut host);
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let before = root.files();
            assert_eq!(
                host.advance_learned_generation(
                    host.revision(),
                    numerical.actor_revision,
                    numerical.position,
                )
                .err(),
                Some(Error::Incomplete.into())
            );
            assert_eq!(root.files(), before);
            predict(
                &mut host,
                roles.consistency_observer.as_ref().unwrap(),
                owned,
            );
            generate(&mut host);
            assert_eq!(
                host.learned_text_message(LearnedEvidenceLimits::default())
                    .unwrap()
                    .bytes(),
                b"A"
            );
            publish_message(&mut host, &roles);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                1
            );
            assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 0);
            assert_eq!(host.andon_ledger().unwrap().windows()[&1].total_cost, 0);
            assert_eq!(host.credibility_report().unwrap().benign_origins, 1);
        }
    }
}

#[test]
fn exact_recovery_retains_work_and_all_three_roles_before_fresh_publication() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, old) = create(&root, profile(), &config, Some(joint(71)));
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        certify(&mut host, &old.topology_observer);
        step(&mut host);
        update(&mut host, &old.topology_observer, 2);
        certify(&mut host, &old.topology_observer);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let owned_work = owned.then(|| host.learned_action_consistency_snapshot().unwrap().work);
        let evidence = host.action_consistency_snapshot().unwrap().evidence;
        let ledger = host.andon_ledger().unwrap().clone();
        let (expected, topology) = retained(&host, &profile(), &config, Some(joint(71)));
        let anchor = host.history_anchor().unwrap();
        drop(host);
        let pending = root.store().join("delivery.pending");
        std::fs::write(
            &pending,
            b"unacknowledged staging must survive dropped replay",
        )
        .unwrap();
        let before = root.files();
        let mut run = begin(&root, &profile(), &config, &expected, &topology, &anchor)
            .unwrap()
            .require_recovery_reserve(RecoveryReserve::terminal())
            .unwrap();
        assert_eq!(run.stop_request(901).err(), Some(Error::Incomplete.into()));
        assert_eq!(run.advance(1, 1).err(), Some(Error::Stale.into()));
        assert_eq!(
            begin(&root, &profile(), &config, &expected, &topology, &anchor).err(),
            Some(JournalError::Busy)
        );
        drive(&mut run).unwrap();
        assert_eq!(run.progress().status, FileLearnedRecoveryStatus::Ready);
        assert_eq!(root.files(), before);
        drop(run);
        assert_eq!(root.files(), before);
        let mut run = begin(&root, &profile(), &config, &expected, &topology, &anchor).unwrap();
        drive(&mut run).unwrap();
        let (mut host, fresh) = run.finish().unwrap();
        assert_eq!(
            host.revision(),
            expected.base().minimum.journal_revision + 1
        );
        assert!(!pending.exists());
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert!(host.learned_generation_inspection().unwrap().paused);
        assert_eq!(
            host.action_consistency_snapshot().unwrap().evidence,
            evidence
        );
        assert!(!host.action_consistency_snapshot().unwrap().coverage_lost);
        assert_eq!(host.andon_ledger().unwrap(), &ledger);
        if let Some(work) = owned_work {
            assert_eq!(
                host.learned_action_consistency_snapshot().unwrap().work,
                work
            );
        }
        assert_eq!(host.mediation_snapshot().unwrap().graph, graph(2));
        assert!(!host.mediation_snapshot().unwrap().available);
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert!(!host.clock_ready());
        fresh
            .evaluator
            .as_ref()
            .unwrap()
            .check_owner(&host)
            .unwrap();
        assert_eq!(
            old.evaluator.as_ref().unwrap().check_owner(&host).err(),
            Some(Error::Binding.into())
        );
        let proposal = graph(2).propose_cut(&[2]).unwrap();
        let revision = host.revision();
        let epoch = host.inspect().control.ledger.epoch;
        assert_eq!(
            old.topology_observer
                .certify(&mut host, revision, epoch, &proposal, MAX_CHECK_EDGE_VISITS,)
                .err(),
            Some(Error::Binding.into())
        );
        let stale_forecast = if owned {
            old.consistency_observer
                .as_ref()
                .unwrap()
                .forecast_owned_learned_request(&mut host, revision, 71, numerical.actor_revision)
                .err()
        } else {
            old.consistency_observer
                .as_ref()
                .unwrap()
                .forecast_hosted_request(&mut host, revision, 71, numerical.actor_revision)
                .err()
        };
        assert_eq!(stale_forecast, Some(Error::Binding.into()));
        let before = root.files();
        assert!(
            host.resume_learned_generation(
                host.revision(),
                numerical.actor_revision,
                numerical.position,
            )
            .is_err()
        );
        assert_eq!(root.files(), before);
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        update(&mut host, &fresh.topology_observer, 3);
        certify(&mut host, &fresh.topology_observer);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        host.resume_learned_generation(
            host.revision(),
            numerical.actor_revision,
            numerical.position,
        )
        .unwrap();
        predict(
            &mut host,
            fresh.consistency_observer.as_ref().unwrap(),
            owned,
        );
        generate(&mut host);
        publish_message(&mut host, &fresh);
        assert_eq!(host.mediation_snapshot().unwrap().graph, graph(3));
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            1
        );
        assert_eq!(
            host.journal_capacity().unwrap().reserve(),
            Some(RecoveryReserve::terminal())
        );
    }
}

#[test]
fn censored_case_and_original_cost_window_survive_without_a_replacement_source_cut() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, old) = create(&root, profile(), &config, Some(joint(71)));
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        certify(&mut host, &old.topology_observer);
        step(&mut host);
        predict(&mut host, old.consistency_observer.as_ref().unwrap(), owned);
        generate(&mut host);
        let (attempt, _) = request(&mut host, 71, Some("A"));
        held_case(&mut host, attempt, 101);
        assert!(label(&mut host, &old, 101, 7, GroundTruth::Censored).unwrap());
        host.register_andon_window(
            host.revision(),
            AndonBudget {
                window: 2,
                start: 100,
                end: 200,
                false_stops_allowed: 2,
                cost_per_stop: 9,
            },
        )
        .unwrap();
        let (expected, topology) = retained(&host, &profile(), &config, Some(joint(71)));
        let anchor = host.history_anchor().unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let evidence = host.action_consistency_snapshot().unwrap().evidence;
        let ledger = host.andon_ledger().unwrap().clone();
        let report = host.credibility_report().unwrap();
        let old_ticket = host.evaluation_ticket(101).unwrap();
        drop(host);
        let mut run = begin(&root, &profile(), &config, &expected, &topology, &anchor).unwrap();
        drive(&mut run).unwrap();
        run.learned_text_stream_message_request(71).unwrap();
        let (mut host, fresh) = run.finish().unwrap();
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert_eq!(
            host.action_consistency_snapshot().unwrap().evidence,
            evidence
        );
        assert_eq!(host.andon_ledger().unwrap(), &ledger);
        assert_eq!(host.credibility_report().unwrap(), report);
        assert_eq!(host.joint_credibility_policy().unwrap(), Some(joint(71)));
        let revision = host.revision();
        assert_eq!(
            fresh
                .evaluator
                .as_ref()
                .unwrap()
                .assess(
                    &mut host,
                    revision,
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
        host.observe_time(host.revision(), ElapsedTick(101))
            .unwrap();
        assert!(label(&mut host, &fresh, 101, 8, GroundTruth::Benign).unwrap());
        assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 1);
        assert_eq!(host.andon_ledger().unwrap().windows()[&1].total_cost, 7);
        assert_eq!(host.andon_ledger().unwrap().windows()[&2].false_stops, 0);
        let receipt = host.andon_receipt(101).unwrap();
        assert_eq!(
            (
                receipt.confirmation().occurred_at,
                receipt.confirmation().confirmed_at
            ),
            (1, 101)
        );
        let before = root.files();
        assert!(!label(&mut host, &fresh, 101, 8, GroundTruth::Benign).unwrap());
        assert_eq!(root.files(), before);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert!(!host.mediation_snapshot().unwrap().available);
        assert!(host.mediation_snapshot().unwrap().accepted.is_none());
        assert_eq!(host.inspect().executions, 0);
    }
}

#[test]
fn wrong_graph_predictor_accounting_joint_anchor_and_floors_cannot_fence_the_owner() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, roles) = create(&root, profile(), &config, Some(joint(71)));
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        certify(&mut host, &roles.topology_observer);
        step(&mut host);
        update(&mut host, &roles.topology_observer, 2);
        certify(&mut host, &roles.topology_observer);
        let (expected, topology) = retained(&host, &profile(), &config, Some(joint(71)));
        let anchor = host.history_anchor().unwrap();
        drop(host);
        std::fs::write(
            root.store().join("delivery.pending"),
            b"preserve every refusal",
        )
        .unwrap();
        let before = root.files();
        for variant in 0..8 {
            let mut selected_topology = topology.clone();
            let mut selected_prediction = predictor(&config);
            let mut selected_protocol = protocol();
            let mut selected_joint = Some(joint(71));
            let mut selected_accounting = accounting();
            match variant {
                0 => selected_topology.initial = graph(2),
                1 => selected_topology.current = graph(3),
                2 => selected_prediction = predictor(&configured(!owned)),
                3 => selected_protocol.period += 1,
                4 => selected_joint = None,
                5 => selected_joint = Some(joint(72)),
                6 => {
                    selected_accounting = FileAndonConfig::new(
                        LedgerIdentity {
                            deployment: 51,
                            evaluator: 53,
                        },
                        accounting().windows().to_vec(),
                    )
                    .unwrap()
                }
                7 => {
                    let mut windows = accounting().windows().to_vec();
                    windows[0].cost_per_stop += 1;
                    selected_accounting =
                        FileAndonConfig::new(accounting().identity(), windows).unwrap();
                }
                _ => unreachable!(),
            }
            let mut changed = FileAndonRecoveryRequirements::new(
                expected.base().clone(),
                selected_accounting.clone(),
                selected_accounting.windows().to_vec(),
                expected.minimum_evaluation_revision(),
            )
            .unwrap();
            if let Some(policy) = selected_joint {
                changed = changed.require_joint(policy).unwrap();
            }
            assert_eq!(
                FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
                    root.store(), profile(), &changed, &selected_topology, &selected_protocol,
                    &selected_prediction, &config, &anchor,
                ).err(),
                Some(Error::Binding.into()),
            );
            assert_eq!(root.files(), before);
        }
        // Equal event counts from an independently created fork do not identify
        // the same observed history. Only its Time observation differs.
        let foreign = Directory::new();
        let (mut fork, fork_roles) = create(&foreign, profile(), &config, Some(joint(71)));
        fork.observe_time(fork.revision(), ElapsedTick(2)).unwrap();
        certify(&mut fork, &fork_roles.topology_observer);
        step(&mut fork);
        update(&mut fork, &fork_roles.topology_observer, 2);
        certify(&mut fork, &fork_roles.topology_observer);
        let foreign_anchor = fork.history_anchor().unwrap();
        assert_eq!(foreign_anchor.revision(), anchor.revision());
        drop(fork);
        assert!(
            begin(
                &root,
                &profile(),
                &config,
                &expected,
                &topology,
                &foreign_anchor
            )
            .is_err()
        );
        assert_eq!(root.files(), before);
        for floor in 0..5 {
            let mut base = expected.base().clone();
            let mut minimum = expected.minimum_evaluation_revision();
            let mut selected_topology = topology.clone();
            match floor {
                0 => base.minimum.journal_revision += 1,
                1 => base.minimum.control_sequence += 1,
                2 => base.minimum.authority_epoch += 1,
                3 => minimum += 1,
                4 => selected_topology.available = !selected_topology.available,
                _ => unreachable!(),
            }
            let changed = FileAndonRecoveryRequirements::new(
                base,
                accounting(),
                accounting().windows().to_vec(),
                minimum,
            )
            .unwrap()
            .require_joint(joint(71))
            .unwrap();
            let expected_error = if floor == 4 {
                Error::Binding
            } else {
                Error::Stale
            };
            let mut run = begin(
                &root,
                &profile(),
                &config,
                &changed,
                &selected_topology,
                &anchor,
            )
            .unwrap();
            assert_eq!(drive(&mut run).err(), Some(expected_error.into()));
            assert_eq!(
                run.progress().status,
                FileLearnedRecoveryStatus::Failed(expected_error)
            );
            assert_eq!(run.stop_request(901).err(), Some(expected_error.into()));
            assert_eq!(run.finish().err(), Some(expected_error.into()));
            assert_eq!(root.files(), before);
        }
        assert!(super::begin(&root, &profile(), &config, &expected, &anchor).is_err());
        assert!(
            FileOversight::begin_open_mediated_andon_guarded_anchored_with_learned_generation(
                root.store(),
                profile(),
                &expected,
                &topology,
                &protocol(),
                &config,
                &anchor,
            )
            .is_err()
        );
        assert_eq!(root.files(), before);
        let mut run = begin(&root, &profile(), &config, &expected, &topology, &anchor).unwrap();
        drive(&mut run).unwrap();
        assert_eq!(run.finish().unwrap().0.revision(), anchor.revision() + 1);
    }
}

#[test]
fn complete_first_image_and_pending_forecast_keep_the_original_terminal_reserve() {
    for owned in [false, true] {
        let config = configured(owned);
        for events in [8, 9] {
            let root = Directory::new();
            let mut limited = profile();
            limited.delivery.limits.events = events;
            let result = FileOversight::create_predictive_mediated_andon_guarded_with_learned_generation_reserved(
                root.store(), limited, &guards(&config), None, graph(1), predictor(&config),
                protocol(), None, &accounting(), config.clone(), RecoveryReserve::terminal(),
            );
            if events == 8 {
                assert!(result.is_err());
                assert!(!root.store().exists());
            } else {
                let (host, roles) = result.unwrap();
                assert_eq!(host.revision(), 6);
                assert_eq!(
                    host.journal_capacity().unwrap().ordinary_remaining().events,
                    0
                );
                assert_eq!(host.journal_capacity().unwrap().remaining().events, 3);
                roles
                    .evaluator
                    .as_ref()
                    .unwrap()
                    .check_owner(&host)
                    .unwrap();
            }
        }
        let root = Directory::new();
        let mut limited = profile();
        limited.delivery.limits.events = 14;
        let (mut host, roles) = create(&root, limited.clone(), &config, None);
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        certify(&mut host, &roles.topology_observer);
        step(&mut host);
        predict(
            &mut host,
            roles.consistency_observer.as_ref().unwrap(),
            owned,
        );
        assert_eq!(host.revision(), 11);
        assert_eq!(
            host.journal_capacity().unwrap().ordinary_remaining().events,
            0
        );
        let (expected, mut topology) = retained(&host, &limited, &config, None);
        let anchor = host.history_anchor().unwrap();
        drop(host);
        let mut run = begin(&root, &limited, &config, &expected, &topology, &anchor)
            .unwrap()
            .require_recovery_reserve(RecoveryReserve::terminal())
            .unwrap();
        drive(&mut run).unwrap();
        let stop = run.stop_request(901).unwrap();
        let calls = Cell::new(0);
        let stopped = run
            .finish_stopped_with_anchor(stop, || {
                calls.set(calls.get() + 1);
                ElapsedTick(2)
            })
            .unwrap();
        assert_eq!(calls.get(), 1);
        assert_eq!(stopped.stopped().snapshot().revision, 14);
        assert_eq!(stopped.stopped().snapshot().executions, 0);
        assert!(stopped.stopped().progress().drained());
        let anchor = stopped.into_parts().1;
        topology.available = false;
        let before = root.files();
        let mut run = begin(&root, &limited, &config, &expected, &topology, &anchor)
            .unwrap()
            .require_recovery_reserve(RecoveryReserve::terminal())
            .unwrap();
        drive(&mut run).unwrap();
        let stop = run.stop_request(901).unwrap();
        let stopped = run
            .finish_stopped_with_anchor(stop, || {
                panic!("the exact drained retry must not acquire a clock");
            })
            .unwrap();
        assert_eq!(stopped.stopped().snapshot().revision, 14);
        assert_eq!(stopped.stopped().snapshot().control.ledger.charged, 0);
        assert_eq!(root.files(), before);
    }
}
