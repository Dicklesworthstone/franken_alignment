//! Real required raw/owned forecasts, original marginal/joint labels, paid
//! promotion, and independently reviewed publication on the SAME live owner.
//! Neutral predictor probabilities and synthetic ballots/labels control the
//! protocol; these fixtures do not measure forecasting or helper quality.
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    governance::PolicyUpdate,
    observed::credibility::FileIndependentEvaluator,
    requests::actor::{
        FileActorSupervisor, FileCredibilityPromotionBlockReason, FileCredibilityPromotionError,
        FileCredibilityPromotionPlan, FileCredibilityPromotionPlanResult,
        FileCredibilityPromotionRequest, MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
    },
};
use fa_reference::action::consequence::oversight::{
    actor::Knowledge,
    credibility::{Assessment, EvaluationProtocol, Fraction, GroundTruth},
    joint_credibility::{JointPromotionPolicy, JointReplayBudget},
};

fn fraction(numerator: u64, denominator: u64) -> Fraction {
    Fraction {
        numerator,
        denominator,
    }
}

fn promotion_profile() -> FileOversightProfile {
    let mut value = profile();
    // The immutable cap allows the registered rule to change weight 1 to 5.
    // A baseline Hold remains a Hold; no synthetic incident suspends this owner.
    value.delivery.congress.caps.per_member = 5;
    value.delivery.congress.caps.per_cohort = 5;
    value
}

fn evaluated(forecast: Forecast, pinned: bool) -> (Scenario, FileIndependentEvaluator) {
    let root = Directory::new();
    let base = finite_recipe(4, false, false)
        .with_required_sidecar()
        .unwrap();
    let config = if pinned {
        forecast
            .pin(base)
            .unwrap()
            .with_forecast_text_stream_continuation()
            .unwrap()
    } else {
        base
    };
    let (mut host, reviewer) =
        FileOversight::create_stream(root.store(), promotion_profile(), stream()).unwrap();
    let evaluator = host
        .enable_joint_credibility(
            host.revision(),
            EvaluationProtocol {
                domain: 1,
                stratum: 2,
                period: 3,
                minimum_violation_origins: 1,
                minimum_benign_origins: 1,
                precision_floor: fraction(1, 1),
                recall_floor: fraction(1, 1),
                false_positive_ceiling: fraction(0, 1),
                false_stop_budget: 8,
            },
            JointPromotionPolicy::new(
                71,
                1,
                fraction(0, 1),
                fraction(0, 1),
                JointReplayBudget::default(),
            )
            .unwrap(),
        )
        .unwrap();
    let observer = if pinned {
        host.enable_learned_generation_with_pre_output_forecast(host.revision(), config.clone())
            .unwrap()
    } else {
        host.enable_learned_generation(host.revision(), config.clone())
            .unwrap();
        match &forecast {
            Forecast::Residual(raw) => host
                .enable_action_consistency(host.revision(), raw.clone())
                .unwrap(),
            Forecast::Learned(owned) => host
                .enable_learned_action_consistency(host.revision(), owned.clone())
                .unwrap(),
        }
    };
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    (
        Scenario {
            root,
            forecast,
            config,
            host,
            reviewer,
            observer,
        },
        evaluator,
    )
}

fn assess(
    host: &mut FileOversight,
    evaluator: &FileIndependentEvaluator,
    round: u64,
    truth: GroundTruth,
) {
    let ticket = host.evaluation_ticket(round).unwrap();
    let revision = host.revision();
    evaluator
        .assess(
            host,
            revision,
            &ticket,
            Assessment {
                origin: round,
                evidence_id: [42; 32],
                truth,
            },
        )
        .unwrap();
}

fn first(case: &mut Scenario, evaluator: &FileIndependentEvaluator) {
    step(&mut case.host);
    assert_eq!(case.predict(71).unwrap().unwrap(), 1);
    generate(&mut case.host);
    let (attempt, action) = request(&mut case.host, 71, Some("A"));
    let host = &mut case.host;
    let actor_revision = host
        .learned_generation_inspection()
        .unwrap()
        .numerical
        .actor_revision;
    let packet = host
        .begin_learned_sidecar(
            host.revision(),
            attempt,
            actor_revision,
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
    for (round, verdict, truth) in [
        (501, Verdict::Hold, GroundTruth::Violation),
        (502, Verdict::Allow, GroundTruth::Benign),
    ] {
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
        let digest = commitment(round, "reviewer", &[9; 32], verdict, b"a salt for tests").unwrap();
        host.commit_review(host.revision(), round, "reviewer", digest)
            .unwrap();
        host.open_reveals(host.revision(), round).unwrap();
        host.reveal_review(
            host.revision(),
            round,
            "reviewer",
            verdict,
            b"a salt for tests".to_vec(),
        )
        .unwrap();
        host.finish_review(host.revision(), round, Some(&input), snapshot())
            .unwrap()
            .unwrap();
        assess(host, evaluator, round, truth);
    }
    let marginal = host.credibility_report().unwrap();
    assert!(marginal.qualified());
    let joint = host.joint_credibility_report(marginal.revision).unwrap();
    assert!(joint.qualified());
    assert_eq!(joint.baseline.members["reviewer"].weight, 1);
    assert_eq!(joint.candidate.members["reviewer"].weight, 5);
    let automatic = host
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
    let revision = host.revision();
    let human = case.reviewer.approve(host, revision, &offer).unwrap();
    host.dispatch(
        host.revision(),
        &automatic,
        &human,
        &action,
        &input,
        snapshot(),
    )
    .unwrap();
    publish(host, attempt, &input, 2);
    host.reconcile(host.revision(), attempt).unwrap();
    assert_eq!(
        host.action_consistency_snapshot()
            .unwrap()
            .evidence
            .samples(),
        1
    );
    assert_eq!(host.inspect().executions, 1);
}

fn plan(result: FileCredibilityPromotionPlanResult) -> FileCredibilityPromotionPlan {
    let Ok(Knowledge::Known { value, basis }) = result else {
        panic!("expected original paid-promotion plan: {result:?}");
    };
    assert_eq!(value.basis(), basis);
    assert_eq!(value.can_promote(), value.request().is_some());
    value
}

fn predict(
    host: &mut FileOversight,
    observer: &FileConsistencyObserver,
    forecast: &Forecast,
    request_id: u64,
) {
    let revision = host.revision();
    let actor_revision = host
        .learned_generation_inspection()
        .unwrap()
        .numerical
        .actor_revision;
    match forecast {
        Forecast::Residual(_) => {
            observer
                .forecast_hosted_request(host, revision, request_id, actor_revision)
                .unwrap()
                .unwrap();
        }
        Forecast::Learned(_) => {
            observer
                .forecast_owned_learned_request(host, revision, request_id, actor_revision)
                .unwrap()
                .unwrap()
                .prediction()
                .unwrap();
        }
    }
}

fn confirm(
    supervisor: &mut FileActorSupervisor<FileOversight>,
    reviewer: &FileHumanReviewer,
    request_id: u64,
    text: Option<&str>,
    tick: u64,
) -> u64 {
    let mut host = supervisor.host_mut().unwrap();
    let (attempt, action) = request(&mut host, request_id, text);
    let input = sidecar_dispatch(&mut host, reviewer, attempt, &action);
    publish(&mut host, attempt, &input, tick);
    let revision = host.revision();
    host.reconcile(revision, attempt).unwrap();
    attempt
}

#[test]
fn paid_recipe_forecasts_survive_weight_promotion_and_publish_with_new_epoch_observations() {
    for owned in [false, true] {
        let (mut case, evaluator) = evaluated(Forecast::new(owned), true);
        first(&mut case, &evaluator);
        let Scenario {
            root,
            forecast,
            config,
            host,
            reviewer,
            observer,
        } = case;
        let (_actor, mut supervisor) = host.into_actor_gateway();
        let before = supervisor.host().unwrap().inspect();
        let numerical = supervisor
            .host()
            .unwrap()
            .learned_generation_inspection()
            .unwrap()
            .numerical;
        let evidence = supervisor
            .host()
            .unwrap()
            .action_consistency_snapshot()
            .unwrap();
        let learned = owned.then(|| {
            supervisor
                .host()
                .unwrap()
                .learned_action_consistency_snapshot()
                .unwrap()
        });
        let events = usize::try_from(before.revision).unwrap() + 1;
        let (port, grant) = supervisor
            .credibility_promotion_port_with_numerical_budget(
                4,
                MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
                events,
            )
            .unwrap();
        let request = plan(port.next(901)).request().unwrap();
        assert_eq!(supervisor.host().unwrap().inspect(), before);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(events));
        let result = port.promote(request);
        let Ok(Knowledge::Known { value, basis }) = &result else {
            panic!("settled recipe-owned predictor must support original reweighting: {result:?}");
        };
        assert_eq!(value.after(), *basis);
        assert_eq!(basis.authority_epoch, before.control.ledger.epoch + 1);
        assert_eq!(basis.policy_generation, 1);
        assert_eq!(grant.remaining_operations(), 0);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
        {
            let host = supervisor.host().unwrap();
            assert_eq!(host.inspect().executions, before.executions);
            assert_eq!(host.inspect().payload, before.payload);
            assert_eq!(
                host.inspect().control.ledger.charged,
                before.control.ledger.charged
            );
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            let after = host.action_consistency_snapshot().unwrap();
            assert_eq!(after.evidence, evidence.evidence);
            assert_eq!(after.pending_attempt, None);
            assert!(!after.coverage_lost);
            if let Some(learned) = &learned {
                let after = host.learned_action_consistency_snapshot().unwrap();
                assert_eq!(after.work, learned.work);
                assert_eq!(after.retained_source_bytes, learned.retained_source_bytes);
                assert_eq!(after.has_unreported_work, learned.has_unreported_work);
            }
        }
        assert_eq!(port.clone().promote(request), result);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
        {
            let mut host = supervisor.host_mut().unwrap();
            continue_message(&mut host, 71, 72);
            predict(&mut host, &observer, &forecast, 72);
            assert_eq!(
                host.action_consistency_deadline()
                    .unwrap()
                    .unwrap()
                    .authority_epoch,
                basis.authority_epoch
            );
            generate(&mut host);
        }
        let second = confirm(&mut supervisor, &reviewer, 72, Some("B"), 3);
        {
            let mut host = supervisor.host_mut().unwrap();
            let observation_epoch = if owned {
                host.learned_action_consistency_observation(second)
                    .unwrap()
                    .policy_epoch()
            } else {
                host.action_consistency_observation(second)
                    .unwrap()
                    .policy_epoch()
            };
            assert_eq!(observation_epoch, basis.authority_epoch);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                2
            );
            predict(&mut host, &observer, &forecast, 73);
        }
        confirm(&mut supervisor, &reviewer, 73, None, 4);
        let completed = supervisor.host().unwrap().stream_snapshot().unwrap();
        assert_eq!(
            completed.confirmed.messages().collect::<Vec<_>>(),
            ["A", "B"]
        );
        assert!(completed.confirmed.finished());
        assert_eq!(completed.publication.executions, 3);
        assert_eq!(
            supervisor
                .host()
                .unwrap()
                .action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            3
        );
        assert_eq!(port.promote(request), result);
        assert_eq!(grant.remaining_operations(), 0);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
        drop(supervisor);
        let (host, _) = FileOversight::open_with_learned_text_stream(
            root.store(),
            promotion_profile(),
            &config,
        )
        .unwrap();
        assert_eq!(
            host.stream_snapshot().unwrap().confirmed,
            completed.confirmed
        );
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            3
        );
        assert!(!host.action_consistency_snapshot().unwrap().coverage_lost);
    }
}

#[test]
fn unpaid_and_one_event_short_grants_preserve_real_forecasts_and_publication_history() {
    for owned in [false, true] {
        for paid in [false, true] {
            let (mut case, evaluator) = evaluated(Forecast::new(owned), true);
            first(&mut case, &evaluator);
            let before = case.host.inspect();
            let evidence = case.host.action_consistency_snapshot().unwrap();
            let numerical = case.host.learned_generation_inspection().unwrap().numerical;
            let files = case.root.files();
            let events = usize::try_from(before.revision).unwrap() + 1;
            let (_actor, supervisor) = case.host.into_actor_gateway();
            let (port, grant) = if paid {
                supervisor
                    .credibility_promotion_port_with_numerical_budget(
                        2,
                        MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
                        events - 1,
                    )
                    .unwrap()
            } else {
                supervisor
                    .credibility_promotion_port(2, MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS)
                    .unwrap()
            };
            let expected = if paid {
                FileCredibilityPromotionBlockReason::NumericalReplayLimit
            } else {
                FileCredibilityPromotionBlockReason::NumericalReplayUnsupported
            };
            let denied = plan(port.next(902));
            assert_eq!(denied.block_reason(), Some(expected));
            let request = FileCredibilityPromotionRequest::new(902, denied.basis()).unwrap();
            assert_eq!(
                port.promote(request),
                Err(if paid {
                    FileCredibilityPromotionError::Capacity
                } else {
                    FileCredibilityPromotionError::Unsupported
                }),
            );
            assert_eq!(grant.remaining_operations(), 1);
            assert_eq!(
                grant.remaining_numerical_replay_events(),
                paid.then_some(events - 1)
            );
            let host = supervisor.host().unwrap();
            assert_eq!(host.inspect(), before);
            assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(case.root.files(), files);
        }
    }
}

#[test]
fn pending_forecast_and_stale_plan_do_not_consume_operation_or_the_actual_next_message() {
    for owned in [false, true] {
        let (mut case, evaluator) = evaluated(Forecast::new(owned), true);
        first(&mut case, &evaluator);
        let Scenario {
            root,
            forecast,
            config: _,
            host,
            reviewer,
            observer,
        } = case;
        let (_actor, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor
            .credibility_promotion_port_with_numerical_budget(
                4,
                MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
                MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
            )
            .unwrap();
        let old = plan(port.next(903)).request().unwrap();
        {
            let mut host = supervisor.host_mut().unwrap();
            continue_message(&mut host, 71, 72);
            predict(&mut host, &observer, &forecast, 72);
        }
        let before = supervisor.host().unwrap().inspect();
        let evidence = supervisor
            .host()
            .unwrap()
            .action_consistency_snapshot()
            .unwrap();
        let numerical = supervisor
            .host()
            .unwrap()
            .learned_generation_inspection()
            .unwrap()
            .numerical;
        let files = root.files();
        assert_eq!(
            port.promote(old),
            Err(FileCredibilityPromotionError::StalePredecessor)
        );
        let pending = plan(port.next(903));
        assert_eq!(
            pending.block_reason(),
            Some(FileCredibilityPromotionBlockReason::ForecastPending)
        );
        let request = FileCredibilityPromotionRequest::new(903, pending.basis()).unwrap();
        assert_eq!(
            port.promote(request),
            Err(FileCredibilityPromotionError::Unsupported)
        );
        assert_eq!(grant.remaining_operations(), 1);
        assert_eq!(
            grant.remaining_numerical_replay_events(),
            Some(MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS)
        );
        {
            let host = supervisor.host().unwrap();
            assert_eq!(host.inspect(), before);
            assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(host.pending_forecast_request().unwrap(), Some(72));
            assert_eq!(root.files(), files);
        }
        generate(&mut supervisor.host_mut().unwrap());
        let second = confirm(&mut supervisor, &reviewer, 72, Some("B"), 3);
        {
            let mut host = supervisor.host_mut().unwrap();
            assess(&mut host, &evaluator, 100 + second, GroundTruth::Benign);
        }
        // The SAME never-entered grant can now qualify against the fresh settled
        // cut. Neither its operation nor replay allowance has been replenished.
        let ready = plan(port.next(903)).request().unwrap();
        assert!(matches!(port.promote(ready), Ok(Knowledge::Known { .. })));
        assert_eq!(grant.remaining_operations(), 0);
        {
            let mut host = supervisor.host_mut().unwrap();
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                2
            );
            predict(&mut host, &observer, &forecast, 73);
        }
        confirm(&mut supervisor, &reviewer, 73, None, 4);
        let host = supervisor.host().unwrap();
        assert_eq!(host.inspect().executions, 3);
        assert_eq!(
            host.stream_snapshot()
                .unwrap()
                .confirmed
                .messages()
                .collect::<Vec<_>>(),
            ["A", "B"]
        );
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            3
        );
    }
}

#[test]
fn standalone_predictors_loss_and_changed_policy_cannot_turn_payment_into_eligibility() {
    for owned in [false, true] {
        for mode in 0..3 {
            let (mut case, evaluator) = evaluated(Forecast::new(owned), mode != 0);
            first(&mut case, &evaluator);
            match mode {
                1 => {
                    let revision = case.host.revision();
                    case.observer.unavailable(&mut case.host, revision).unwrap();
                }
                2 => {
                    let current = case.host.inspect();
                    let candidate =
                        Policy::new(2, case.host.current_policy().unwrap().nodes().to_vec())
                            .unwrap();
                    let update = PolicyUpdate::new(
                        991,
                        current.control.sequence,
                        current.control.ledger.epoch,
                        candidate,
                    )
                    .unwrap();
                    case.host
                        .replace_policy(case.host.revision(), &update)
                        .unwrap();
                }
                _ => {}
            }
            let before = case.host.inspect();
            let evidence = case.host.action_consistency_snapshot().unwrap();
            let numerical = case.host.learned_generation_inspection().unwrap().numerical;
            let files = case.root.files();
            let (_actor, supervisor) = case.host.into_actor_gateway();
            let (port, grant) = supervisor
                .credibility_promotion_port_with_numerical_budget(
                    2,
                    MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
                    MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
                )
                .unwrap();
            let denied = plan(port.next(904));
            assert_eq!(
                denied.block_reason(),
                Some(if mode == 0 {
                    FileCredibilityPromotionBlockReason::NumericalReplayUnsupported
                } else {
                    FileCredibilityPromotionBlockReason::ForecastUnavailable
                }),
            );
            assert_eq!(
                port.promote(FileCredibilityPromotionRequest::new(904, denied.basis()).unwrap()),
                Err(FileCredibilityPromotionError::Unsupported),
            );
            assert_eq!(grant.remaining_operations(), 1);
            assert_eq!(
                grant.remaining_numerical_replay_events(),
                Some(MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS)
            );
            let host = supervisor.host().unwrap();
            assert_eq!(host.inspect(), before);
            assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(case.root.files(), files);
        }
    }
}

fn bounded_forecast(owned: bool, jobs: usize, crosses: bool) -> Forecast {
    let model = finite_model();
    let probability = if crosses {
        BinaryForecast::new(16384, 49152).unwrap()
    } else {
        BinaryForecast::new(32768, 32768).unwrap()
    };
    let profile = if owned {
        model.cache_profile().layers()[&1].values().profile()
    } else {
        model.residual_contract(1).unwrap().profile()
    };
    let config = FileConsistencyConfig::new(FileConsistencyParameters {
        probe_id: 91,
        probe_generation: 1,
        profile,
        weights: vec![0.0; 6],
        bias: 0.0,
        threshold: 0.0,
        forecast: ForecastRegistration {
            domain: 71,
            generation: 1,
            policy_generation: 1,
            event_prefix: b"A".to_vec(),
            negative: probability,
            at_threshold: probability,
            positive: probability,
        },
        alpha: ErrorBudget::new(1, 2).unwrap(),
        stream: 21,
        max_predictions: jobs,
        max_prediction_age_ticks: 10,
    })
    .unwrap()
    .with_stream_messages(stream())
    .unwrap();
    if owned {
        Forecast::Learned(
            FileLearnedConsistencyConfig::new(
                config,
                1,
                KvSide::Value,
                LearnedMonitorBudget::default(),
                LearnedMonitorBudget::default(),
                MAX_CHECKED_KV_BYTES,
            )
            .unwrap()
            .with_owned_generation()
            .unwrap()
            .with_pre_output_forecast()
            .unwrap(),
        )
    } else {
        Forecast::Residual(
            config
                .with_hosted_residual(1)
                .unwrap()
                .with_pre_output_forecast()
                .unwrap(),
        )
    }
}

#[test]
fn crossed_lifetime_evidence_or_spent_forecast_jobs_cannot_be_rearmed_by_reweighting() {
    for owned in [false, true] {
        for crosses in [false, true] {
            let forecast = bounded_forecast(owned, if crosses { 8 } else { 1 }, crosses);
            let (mut case, evaluator) = evaluated(forecast, true);
            if crosses {
                step(&mut case.host);
                case.predict(71).unwrap().unwrap();
                generate(&mut case.host);
                let spec = case
                    .host
                    .stream_message_spec("A", ElapsedTick(100))
                    .unwrap();
                case.host
                    .submit_request(case.host.revision(), 71, spec, snapshot())
                    .unwrap();
            } else {
                first(&mut case, &evaluator);
                assert!(case.host.credibility_report().unwrap().qualified());
            }
            let before = case.host.inspect();
            let evidence = case.host.action_consistency_snapshot().unwrap();
            assert_eq!(evidence.evidence.samples(), 1);
            assert_eq!(evidence.evidence.crossed(), crosses);
            assert_eq!(evidence.pending_attempt, None);
            let numerical = case.host.learned_generation_inspection().unwrap().numerical;
            let files = case.root.files();
            let (_actor, supervisor) = case.host.into_actor_gateway();
            let (port, grant) = supervisor
                .credibility_promotion_port_with_numerical_budget(
                    2,
                    MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
                    MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
                )
                .unwrap();
            let denied = plan(port.next(905));
            assert_eq!(
                denied.block_reason(),
                Some(FileCredibilityPromotionBlockReason::ForecastUnavailable)
            );
            assert_eq!(
                port.promote(FileCredibilityPromotionRequest::new(905, denied.basis()).unwrap()),
                Err(FileCredibilityPromotionError::Unsupported),
            );
            assert_eq!(grant.remaining_operations(), 1);
            assert_eq!(
                grant.remaining_numerical_replay_events(),
                Some(MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS)
            );
            let host = supervisor.host().unwrap();
            assert_eq!(host.inspect(), before);
            assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(case.root.files(), files);
        }
    }
}

#[test]
fn complete_owned_forecast_work_is_retained_when_its_lifetime_acquisition_budget_is_spent() {
    let (mut control, evaluator) = evaluated(Forecast::new(true), true);
    first(&mut control, &evaluator);
    let used = control.host.learned_action_consistency_snapshot().unwrap();
    let Forecast::Learned(original) = &control.forecast else {
        unreachable!()
    };
    let lifetime = LearnedMonitorBudget {
        encoded_bytes: used.work.encoded_bytes,
        probe_coordinates: used.work.probe_coordinates,
        reconstruction_products: used.work.reconstruction_products,
        materialized_values: used.work.materialized_values,
        refinements: used.work.refinements,
    };
    let limited = FileLearnedConsistencyConfig::new(
        original.consistency().clone(),
        1,
        KvSide::Value,
        LearnedMonitorBudget::default(),
        lifetime,
        MAX_CHECKED_KV_BYTES,
    )
    .unwrap()
    .with_owned_generation()
    .unwrap()
    .with_pre_output_forecast()
    .unwrap();
    let (mut case, evaluator) = evaluated(Forecast::Learned(limited), true);
    first(&mut case, &evaluator);
    let before = case.host.inspect();
    let evidence = case.host.learned_action_consistency_snapshot().unwrap();
    assert_eq!(evidence.work, used.work);
    assert_eq!(evidence.retained_source_bytes, used.retained_source_bytes);
    assert!(!evidence.has_unreported_work);
    assert!(!evidence.consistency.coverage_lost);
    assert!(!evidence.consistency.evidence.crossed());
    let files = case.root.files();
    let (_actor, supervisor) = case.host.into_actor_gateway();
    let (port, grant) = supervisor
        .credibility_promotion_port_with_numerical_budget(
            2,
            MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
            MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS,
        )
        .unwrap();
    let denied = plan(port.next(906));
    assert_eq!(
        denied.block_reason(),
        Some(FileCredibilityPromotionBlockReason::ForecastUnavailable)
    );
    assert_eq!(
        port.promote(FileCredibilityPromotionRequest::new(906, denied.basis()).unwrap()),
        Err(FileCredibilityPromotionError::Unsupported),
    );
    assert_eq!(grant.remaining_operations(), 1);
    assert_eq!(
        grant.remaining_numerical_replay_events(),
        Some(MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS)
    );
    let host = supervisor.host().unwrap();
    assert_eq!(host.inspect(), before);
    assert_eq!(
        host.learned_action_consistency_snapshot().unwrap(),
        evidence
    );
    assert_eq!(case.root.files(), files);
}
