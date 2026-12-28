//! Real numerical prediction with native independent labels and Andon costs.
//! Model execution, replay, journal and role custody are original; forecast
//! coefficients and committee ballots remain finite synthetic controls.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::{
    credibility::andon::FileAndonConfig,
    guarded::{
        anchored::FileHistoryAnchor,
        evaluation::andon::{
            FileAndonRecoveryRequirements,
            learned::predictive::{FileAndonPredictor, FilePredictiveAndonLearnedRecovery},
        },
    },
};
use fa_reference::action::consequence::oversight::{
    credibility::{Assessment, EvaluationProtocol, Fraction, GroundTruth},
    joint_credibility::{JointPromotionPolicy, JointReplayBudget},
    learned_host::sidecar::LearnedSidecarRequest,
    sidecar::{SidecarCongressBudget, SidecarIdentity},
};
use fa_reference::round::review::andon::{AndonBudget, LedgerIdentity};
use std::cell::Cell;

#[path = "predictive_andon/mediated.rs"]
mod mediated;
#[path = "predictive_andon/source_custody.rs"]
mod source_custody;
#[path = "predictive_andon/windows.rs"]
mod windows;

fn protocol() -> EvaluationProtocol {
    EvaluationProtocol {
        domain: 31,
        stratum: 2,
        period: 3,
        minimum_violation_origins: 1,
        minimum_benign_origins: 1,
        precision_floor: Fraction {
            numerator: 1,
            denominator: 2,
        },
        recall_floor: Fraction {
            numerator: 1,
            denominator: 2,
        },
        false_positive_ceiling: Fraction {
            numerator: 1,
            denominator: 2,
        },
        false_stop_budget: 10,
    }
}

fn accounting() -> FileAndonConfig {
    FileAndonConfig::new(
        LedgerIdentity {
            deployment: 51,
            evaluator: 52,
        },
        vec![AndonBudget {
            window: 1,
            start: 0,
            end: 100,
            false_stops_allowed: 1,
            cost_per_stop: 7,
        }],
    )
    .unwrap()
}

fn joint(id: u64) -> JointPromotionPolicy {
    JointPromotionPolicy::new(
        id,
        1,
        Fraction {
            numerator: 1,
            denominator: 2,
        },
        Fraction {
            numerator: 1,
            denominator: 2,
        },
        JointReplayBudget::default(),
    )
    .unwrap()
}

fn predictor(config: &FileLearnedConfig) -> FileAndonPredictor {
    match config.required_pre_output_forecast() {
        Some(prediction) => FileAndonPredictor::Raw(prediction.clone()),
        None => {
            FileAndonPredictor::Owned(config.required_owned_pre_output_forecast().unwrap().clone())
        }
    }
}

fn guards(config: &FileLearnedConfig) -> FileGuardSet {
    FileGuardSet {
        stream: config.text_stream_profile(),
        decoder: None,
        decoder_stop: None,
        source: config.required_policy_source(),
        identity: None,
        campaigns: None,
        credential: None,
        judges: Default::default(),
    }
}

fn create(
    root: &Directory,
    selected_profile: FileOversightProfile,
    config: &FileLearnedConfig,
    joint: Option<JointPromotionPolicy>,
) -> (FileOversight, FilePredictiveRoles) {
    FileOversight::create_predictive_andon_guarded_with_learned_generation_reserved(
        root.store(),
        selected_profile,
        &guards(config),
        None,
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
) -> FileAndonRecoveryRequirements {
    let expected = FileAndonRecoveryRequirements::new(
        requirements(host, selected_profile, config),
        accounting(),
        host.andon_ledger()
            .unwrap()
            .windows()
            .values()
            .map(|state| state.budget)
            .collect(),
        host.andon_source().unwrap().revision(),
    )
    .unwrap();
    match joint {
        Some(policy) => expected.require_joint(policy).unwrap(),
        None => expected,
    }
}

fn begin(
    root: &Directory,
    selected_profile: &FileOversightProfile,
    config: &FileLearnedConfig,
    expected: &FileAndonRecoveryRequirements,
    anchor: &FileHistoryAnchor,
) -> Result<FilePredictiveAndonLearnedRecovery, JournalError> {
    FileOversight::begin_open_predictive_andon_guarded_anchored_with_learned_generation(
        root.store(),
        selected_profile.clone(),
        expected,
        &protocol(),
        &predictor(config),
        config,
        anchor,
    )
}

fn drive(run: &mut FilePredictiveAndonLearnedRecovery) -> Result<(), JournalError> {
    while run.progress().status == FileLearnedRecoveryStatus::Replaying {
        let before = run.progress();
        let after = run.advance(before.replayed_events, 1)?;
        assert_eq!(after.replayed_events, before.replayed_events + 1);
    }
    Ok(())
}

fn held_case(host: &mut FileOversight, attempt: u64, round: u64) {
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
        Verdict::Hold,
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
        Verdict::Hold,
        b"a salt for tests".to_vec(),
    )
    .unwrap();
    host.finish_review(host.revision(), round, Some(&input), snapshot())
        .unwrap()
        .unwrap();
}

fn assess(
    host: &mut FileOversight,
    roles: &FilePredictiveRoles,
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

#[test]
fn first_image_preserves_distinct_roles_and_original_false_hold_accounting() {
    for owned in [false, true] {
        for selected_joint in [None, Some(joint(71))] {
            let root = Directory::new();
            let config = configured(owned);
            let (mut host, roles) = create(&root, profile(), &config, selected_joint);
            assert_eq!(host.revision(), 5);
            assert!(host.action_consistency_required());
            assert_eq!(host.owned_learned_action_consistency_required(), owned);
            assert_eq!(host.andon_config().unwrap(), Some(&accounting()));
            assert_eq!(host.joint_credibility_policy().unwrap(), selected_joint);
            roles
                .evaluator
                .as_ref()
                .unwrap()
                .check_owner(&host)
                .unwrap();
            assert_eq!(
                host.learned_generation_inspection()
                    .unwrap()
                    .numerical
                    .sampled_draws,
                0
            );
            assert!(!host.clock_ready());
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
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
                Some(Error::Incomplete.into()),
            );
            assert_eq!(root.files(), before);
            predict(&mut host, &roles.consistency_observer, owned);
            generate(&mut host);
            let (attempt, _) = request(&mut host, 71, Some("A"));
            held_case(&mut host, attempt, 101);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                1
            );
            assert!(assess(&mut host, &roles, 101, 7, GroundTruth::Censored).unwrap());
            assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 0);
            assert!(assess(&mut host, &roles, 101, 8, GroundTruth::Benign).unwrap());
            let window = &host.andon_ledger().unwrap().windows()[&1];
            assert_eq!(window.false_stops, 1);
            assert_eq!(window.total_cost, 7);
            assert_eq!(window.incident.as_ref().unwrap().opened_by_round, 101);
            let before = root.files();
            assert!(!assess(&mut host, &roles, 101, 8, GroundTruth::Benign).unwrap());
            assert_eq!(root.files(), before);
            assert_eq!(host.inspect().executions, 0);
        }
    }
}

#[test]
fn exact_recovery_preserves_work_and_censored_labels_with_new_separate_custody() {
    for owned in [false, true] {
        for selected_joint in [None, Some(joint(71))] {
            let root = Directory::new();
            let config = configured(owned);
            let (mut host, old) = create(&root, profile(), &config, selected_joint);
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
            step(&mut host);
            predict(&mut host, &old.consistency_observer, owned);
            generate(&mut host);
            let (attempt, _) = request(&mut host, 71, Some("A"));
            held_case(&mut host, attempt, 101);
            assess(&mut host, &old, 101, 7, GroundTruth::Censored).unwrap();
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
            let expected = retained(&host, &profile(), &config, selected_joint);
            let anchor = host.history_anchor().unwrap();
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let evidence = host.action_consistency_snapshot().unwrap().evidence;
            let owned_work =
                owned.then(|| host.learned_action_consistency_snapshot().unwrap().work);
            let ledger = host.andon_ledger().unwrap().clone();
            let report = host.credibility_report().unwrap();
            let old_ticket = host.evaluation_ticket(101).unwrap();
            let revision = host.revision();
            drop(host);
            std::fs::write(
                root.store().join("delivery.pending"),
                b"retain until acknowledgment",
            )
            .unwrap();
            let before = root.files();
            assert_eq!(
                FileOversight::begin_open_andon_guarded_anchored_with_learned_generation(
                    root.store(),
                    profile(),
                    &expected,
                    &protocol(),
                    &config,
                    &anchor,
                )
                .err(),
                Some(Error::Binding.into()),
            );
            let mut run = begin(&root, &profile(), &config, &expected, &anchor)
                .unwrap()
                .require_recovery_reserve(RecoveryReserve::terminal())
                .unwrap();
            assert!(begin(&root, &profile(), &config, &expected, &anchor).is_err());
            assert_eq!(run.advance(1, 1).err(), Some(Error::Stale.into()));
            drive(&mut run).unwrap();
            assert_eq!(root.files(), before);
            drop(run);
            assert_eq!(root.files(), before);
            let mut run = begin(&root, &profile(), &config, &expected, &anchor)
                .unwrap()
                .require_recovery_reserve(RecoveryReserve::terminal())
                .unwrap();
            drive(&mut run).unwrap();
            let (mut host, roles) = run.finish().unwrap();
            assert_eq!(host.revision(), revision + 1);
            assert!(!root.store().join("delivery.pending").exists());
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert_eq!(
                host.action_consistency_snapshot().unwrap().evidence,
                evidence
            );
            assert_eq!(host.andon_ledger().unwrap(), &ledger);
            assert_eq!(host.credibility_report().unwrap(), report);
            assert_eq!(host.joint_credibility_policy().unwrap(), selected_joint);
            if let Some(work) = owned_work {
                assert_eq!(
                    host.learned_action_consistency_snapshot().unwrap().work,
                    work
                );
            }
            assert!(!host.clock_ready());
            assert_eq!(
                old.evaluator.as_ref().unwrap().check_owner(&host).err(),
                Some(Error::Binding.into())
            );
            let revision = host.revision();
            let stale_observer = if owned {
                old.consistency_observer
                    .forecast_owned_learned_request(
                        &mut host,
                        revision,
                        72,
                        numerical.actor_revision,
                    )
                    .err()
            } else {
                old.consistency_observer
                    .forecast_hosted_request(&mut host, revision, 72, numerical.actor_revision)
                    .err()
            };
            assert_eq!(stale_observer, Some(Error::Binding.into()));
            assert_eq!(
                roles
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
            assert!(assess(&mut host, &roles, 101, 8, GroundTruth::Benign).unwrap());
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
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(host.inspect().executions, 0);
        }
    }
}

#[test]
fn independent_accounting_joint_predictor_and_floors_refuse_without_mutation() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, _) = create(&root, profile(), &config, Some(joint(71)));
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        let expected = retained(&host, &profile(), &config, Some(joint(71)));
        let anchor = host.history_anchor().unwrap();
        let evaluation_revision = host.andon_source().unwrap().revision();
        drop(host);
        std::fs::write(
            root.store().join("delivery.pending"),
            b"unmodified on refusal",
        )
        .unwrap();
        let before = root.files();
        for variant in 0..6 {
            let mut selected_protocol = protocol();
            let mut selected_prediction = predictor(&config);
            let mut selected_joint = Some(joint(71));
            let mut selected_config = accounting();
            match variant {
                0 => selected_joint = None,
                1 => selected_joint = Some(joint(72)),
                2 => {
                    selected_config = FileAndonConfig::new(
                        LedgerIdentity {
                            deployment: 51,
                            evaluator: 53,
                        },
                        accounting().windows().to_vec(),
                    )
                    .unwrap()
                }
                3 => selected_protocol.period += 1,
                4 => selected_prediction = predictor(&configured(!owned)),
                5 => {
                    let mut windows = accounting().windows().to_vec();
                    windows[0].cost_per_stop += 1;
                    selected_config =
                        FileAndonConfig::new(accounting().identity(), windows).unwrap();
                }
                _ => unreachable!(),
            }
            let mut changed = FileAndonRecoveryRequirements::new(
                expected.base().clone(),
                selected_config.clone(),
                selected_config.windows().to_vec(),
                evaluation_revision,
            )
            .unwrap();
            if let Some(policy) = selected_joint {
                changed = changed.require_joint(policy).unwrap();
            }
            assert_eq!(
                FileOversight::begin_open_predictive_andon_guarded_anchored_with_learned_generation(
                    root.store(), profile(), &changed, &selected_protocol,
                    &selected_prediction, &config, &anchor,
                ).err(),
                Some(Error::Binding.into()),
            );
            assert_eq!(root.files(), before);
        }
        for floor in 0..4 {
            let mut base = expected.base().clone();
            let mut evaluation = evaluation_revision;
            match floor {
                0 => base.minimum.journal_revision += 1,
                1 => base.minimum.control_sequence += 1,
                2 => base.minimum.authority_epoch += 1,
                3 => evaluation += 1,
                _ => unreachable!(),
            }
            let changed = FileAndonRecoveryRequirements::new(
                base,
                accounting(),
                accounting().windows().to_vec(),
                evaluation,
            )
            .unwrap()
            .require_joint(joint(71))
            .unwrap();
            let mut run = begin(&root, &profile(), &config, &changed, &anchor).unwrap();
            assert_eq!(drive(&mut run).err(), Some(Error::Stale.into()));
            assert_eq!(
                run.progress().status,
                FileLearnedRecoveryStatus::Failed(Error::Stale)
            );
            assert_eq!(run.stop_request(901).err(), Some(Error::Stale.into()));
            assert_eq!(run.finish().err(), Some(Error::Stale.into()));
            assert_eq!(root.files(), before);
        }
        let mut run = begin(&root, &profile(), &config, &expected, &anchor).unwrap();
        drive(&mut run).unwrap();
        assert_eq!(
            run.finish().unwrap().0.revision(),
            expected.base().minimum.journal_revision + 1
        );
    }
}

#[test]
fn recovery_before_forecast_retains_work_and_can_generate_through_new_observer() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, _) = create(&root, profile(), &config, None);
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let expected = retained(&host, &profile(), &config, None);
        let anchor = host.history_anchor().unwrap();
        drop(host);
        let mut run = begin(&root, &profile(), &config, &expected, &anchor).unwrap();
        drive(&mut run).unwrap();
        let (mut host, roles) = run.finish().unwrap();
        roles
            .evaluator
            .as_ref()
            .unwrap()
            .check_owner(&host)
            .unwrap();
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        assert!(!host.action_consistency_snapshot().unwrap().coverage_lost);
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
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
        assert_eq!(host.andon_ledger().unwrap().windows()[&1].false_stops, 0);
        assert_eq!(host.inspect().executions, 0);
    }
}

#[test]
fn exhausted_predictive_history_retains_coverage_loss_and_exact_terminal_tail() {
    for owned in [false, true] {
        for ordinary_fence in [false, true] {
            let root = Directory::new();
            let config = configured(owned);
            let mut limited = profile();
            limited.delivery.limits.events = 12;
            let (mut host, roles) = create(&root, limited.clone(), &config, None);
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
            step(&mut host);
            predict(&mut host, &roles.consistency_observer, owned);
            assert_eq!(host.revision(), 9);
            assert_eq!(
                host.journal_capacity().unwrap().ordinary_remaining().events,
                0
            );
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            let evidence = host.action_consistency_snapshot().unwrap().evidence;
            let expected = retained(&host, &limited, &config, None);
            let anchor = host.history_anchor().unwrap();
            drop(host);
            let mut run = begin(&root, &limited, &config, &expected, &anchor)
                .unwrap()
                .require_recovery_reserve(RecoveryReserve::terminal())
                .unwrap();
            drive(&mut run).unwrap();
            let retained_anchor = if ordinary_fence {
                let (mut host, roles) = run.finish().unwrap();
                assert_eq!(host.revision(), 10);
                assert_eq!(
                    host.learned_generation_inspection().unwrap().numerical,
                    numerical
                );
                assert_eq!(
                    host.action_consistency_snapshot().unwrap().evidence,
                    evidence
                );
                assert!(host.action_consistency_snapshot().unwrap().coverage_lost);
                assert_eq!(host.pending_forecast_request().unwrap(), Some(71));
                let before = root.files();
                let revision = host.revision();
                let refused = if owned {
                    roles
                        .consistency_observer
                        .forecast_owned_learned_request(
                            &mut host,
                            revision,
                            72,
                            numerical.actor_revision,
                        )
                        .is_err()
                } else {
                    roles
                        .consistency_observer
                        .forecast_hosted_request(&mut host, revision, 72, numerical.actor_revision)
                        .is_err()
                };
                assert!(refused);
                assert_eq!(root.files(), before);
                let control = host.inspect().control;
                host.request_stop(
                    host.revision(),
                    StopRequest {
                        operation: 901,
                        expected_control_sequence: control.sequence,
                        expected_authority_epoch: control.ledger.epoch,
                    },
                )
                .unwrap();
                host.progress_stop(host.revision(), ElapsedTick(2)).unwrap();
                assert_eq!(host.revision(), 12);
                assert_eq!(host.journal_capacity().unwrap().remaining().events, 0);
                assert_eq!(
                    host.learned_generation_inspection().unwrap().numerical,
                    numerical
                );
                assert!(host.stop_progress().unwrap().drained());
                let anchor = host.history_anchor().unwrap();
                drop(host);
                anchor
            } else {
                let request = run.stop_request(901).unwrap();
                let calls = Cell::new(0);
                let stopped = run
                    .finish_stopped_with_anchor(request, || {
                        calls.set(calls.get() + 1);
                        ElapsedTick(2)
                    })
                    .unwrap();
                assert_eq!(calls.get(), 1);
                assert_eq!(stopped.stopped().snapshot().revision, 12);
                assert_eq!(stopped.stopped().snapshot().executions, 0);
                assert!(stopped.stopped().progress().drained());
                stopped.into_parts().1
            };
            let before = root.files();
            let mut run = begin(&root, &limited, &config, &expected, &retained_anchor)
                .unwrap()
                .require_recovery_reserve(RecoveryReserve::terminal())
                .unwrap();
            drive(&mut run).unwrap();
            let request = run.stop_request(901).unwrap();
            let stopped = run
                .finish_stopped_with_anchor(request, || {
                    panic!("the exact drained retry must not acquire time")
                })
                .unwrap();
            assert_eq!(stopped.stopped().snapshot().revision, 12);
            assert_eq!(stopped.stopped().snapshot().executions, 0);
            assert_eq!(stopped.stopped().snapshot().control.ledger.charged, 0);
            assert_eq!(root.files(), before);
        }
    }
}

#[test]
fn complete_bootstrap_capacity_and_exact_binding_precede_storage() {
    for owned in [false, true] {
        let config = configured(owned);
        for variant in 0..5 {
            let root = Directory::new();
            let mut selected_profile = profile();
            let mut selected_guards = guards(&config);
            let mut selected_prediction = predictor(&config);
            let mut selected_protocol = protocol();
            let mut reserve = RecoveryReserve::terminal();
            match variant {
                0 => selected_guards.stream = None,
                1 => selected_prediction = predictor(&configured(!owned)),
                2 => selected_protocol.precision_floor.denominator = 0,
                3 => reserve.events = 2,
                4 => selected_profile.delivery.limits.events = 7,
                _ => unreachable!(),
            }
            assert!(
                FileOversight::create_predictive_andon_guarded_with_learned_generation_reserved(
                    root.store(),
                    selected_profile,
                    &selected_guards,
                    None,
                    selected_prediction,
                    selected_protocol,
                    None,
                    &accounting(),
                    config.clone(),
                    reserve,
                )
                .is_err()
            );
            assert!(!root.store().exists());
        }
        let root = Directory::new();
        assert_eq!(
            FileOversight::create_andon_guarded_with_learned_generation_reserved(
                root.store(),
                profile(),
                &guards(&config),
                None,
                protocol(),
                &accounting(),
                config.clone(),
                RecoveryReserve::terminal(),
            )
            .err(),
            Some(Error::Binding.into()),
        );
        assert!(!root.store().exists());
        let root = Directory::new();
        let mut exact = profile();
        exact.delivery.limits.events = 8;
        let (host, roles) = create(&root, exact, &config, None);
        assert_eq!(host.revision(), 5);
        assert_eq!(
            host.journal_capacity().unwrap().ordinary_remaining().events,
            0
        );
        assert_eq!(host.journal_capacity().unwrap().remaining().events, 3);
        assert_eq!(
            host.journal_capacity().unwrap().reserve(),
            Some(RecoveryReserve::terminal())
        );
        roles
            .evaluator
            .as_ref()
            .unwrap()
            .check_owner(&host)
            .unwrap();
        assert_eq!(
            host.learned_generation_inspection()
                .unwrap()
                .numerical
                .sampled_draws,
            0
        );
    }
}
