//! Exact predeclared policy domains preserve one original predictive learned owner.
//! Actual decoder output, native helper inference and the independent human key
//! reach the original endpoint. Synthetic model weights are test controls, not
//! evidence of detector effectiveness or organizational independence.

#[path = "support/file_oversight.rs"]
mod legacy;
#[path = "mediated_predictive_learned_recovery/native_fixture.rs"]
mod native_fixture;
#[path = "support/learned_text_model.rs"]
mod numerical;
#[path = "support/learned_policy_promotion.rs"]
mod support;

use fa_reference::Error;
use fa_reference::action::consequence::activation::probe::LinearProbe;
use fa_reference::action::consequence::congress::{CongressPolicy, MemberPolicy};
use fa_reference::action::consequence::delivery::{
    EndpointOutcome,
    persistent::{
        JournalError, RecoveryReserve,
        governance::PolicyUpdate,
        observed::{
            FileHumanReviewer, FileOversight, FileOversightProfile,
            decoder::learned::FileLearnedConfig,
            driver::{
                FileDriverEvent, FileSupervisedDriver,
                native_learned::{
                    FileNativeDriverEvent, FileNativeDriverLaunch, FileNativeSupervisedDriver,
                },
            },
            governance::campaigns::{FilePolicyGovernor, FilePolicyPromotionPermit},
            guarded::{FileCampaignRequirement, FileGuardSet},
            helpers::learned::native::{
                NativeReviewLimits, NativeReviewMember, NativeReviewStatus,
            },
        },
        requests::{
            FileRequestDisposition,
            actor::{
                FileActorSupervisor, FileLearnedTextStreamActorPort,
                FilePolicyPromotionBlockReason, FilePolicyPromotionError, FilePolicyPromotionPlan,
                FilePolicyPromotionPlanResult, FilePolicyPromotionRequest, LearnedTextRelease,
                MAX_POLICY_PROMOTION_REPLAY_EVENTS,
            },
        },
    },
    stream::StreamProfile,
};
use fa_reference::action::consequence::gate::containment::{
    ActorState, RestartGrade, RestartProfile,
    session::policy::{Policy, Predicate},
};
use fa_reference::action::consequence::oversight::{
    CommitteeContract, HelperContract, ReviewWindow,
    actor::{ActorOutcome, Knowledge},
    decoder_monitoring::LearnedDecoderBindingLimits,
    learned_host::sidecar::{
        LearnedSidecarRequest,
        workers::{LearnedWorkerRound, MAX_LEARNED_REVIEW_POLLS},
    },
    learned_source::LearnedEvidenceLimits,
    sidecar::{
        SidecarCongressBudget, SidecarIdentity,
        receiver::native::{SidecarDecisionBasis, SidecarProbeQuery},
    },
};
use fa_reference::action::consequence::policy_campaign::ReplayLimits;
use fa_reference::action::{ActionState, ElapsedTick};
use fa_reference::full_input::InputProfileBinding;
use fa_reference::reducer::Caps;
use std::collections::{BTreeMap, BTreeSet};
use support::*;

const CAMPAIGN: u64 = 901;
const PROMOTION: u64 = 1001;
const REQUEST: u64 = 71;
type Supervisor = FileActorSupervisor<FileOversight>;

use fa_reference::action::consequence::activation::consistency::{
    BinaryForecast, ErrorBudget, ForecastRegistration,
};
use fa_reference::action::consequence::activation::monitor::learned::LearnedMonitorBudget;
use fa_reference::action::consequence::activation::probe::learned::MAX_CHECKED_KV_BYTES;
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::delivery::persistent::observed::{
    consistency::{
        FileConsistencyConfig, FileConsistencyObserver, FileConsistencyParameters,
        learned::FileLearnedConsistencyConfig, pre_output::FileOwnedPreOutputStart,
    },
    credibility::FileIndependentEvaluator,
    replay::{FileReviewReplay, FileReviewReplayCursor, FileReviewReplayStatus},
};
use fa_reference::action::consequence::oversight::{
    consistency::ConsistencyPolicyDomain,
    credibility::{Assessment, EvaluationProtocol, Fraction, GroundTruth},
};

const FINISH: u64 = REQUEST + 1;

struct Predicted {
    root: Directory,
    actor: FileLearnedTextStreamActorPort,
    driver: FileSupervisedDriver,
    human: FileHumanReviewer,
    governor: FilePolicyGovernor,
    observer: FileConsistencyObserver,
    evaluator: FileIndependentEvaluator,
    recipe: FileLearnedConfig,
    owned: bool,
    first_attempt: u64,
}

/// Audits one event at a time, through the calls that code outside the crate has.
fn replayed(mut cursor: FileReviewReplayCursor) -> FileReviewReplay {
    while cursor.progress().status == FileReviewReplayStatus::Replaying {
        cursor
            .advance(cursor.progress().replayed_events, 1)
            .unwrap();
    }
    cursor.finish().unwrap()
}

fn evaluation() -> EvaluationProtocol {
    EvaluationProtocol {
        domain: 1,
        stratum: 1,
        period: 1,
        minimum_violation_origins: 1,
        minimum_benign_origins: 1,
        precision_floor: Fraction {
            numerator: 1,
            denominator: 1,
        },
        recall_floor: Fraction {
            numerator: 1,
            denominator: 1,
        },
        false_positive_ceiling: Fraction {
            numerator: 0,
            denominator: 1,
        },
        false_stop_budget: 8,
    }
}

fn declared() -> ConsistencyPolicyDomain {
    ConsistencyPolicyDomain::new(vec![profile().delivery.policy, candidate()]).unwrap()
}

fn predicted_recipe(
    owned: bool,
    domain: Option<ConsistencyPolicyDomain>,
    predictions: usize,
) -> FileLearnedConfig {
    let model = numerical::model(&[u32::from(b'O'), u32::from(b'K'), numerical::END]);
    let pair = BinaryForecast::new(32768, 32768).unwrap();
    let mut forecast = FileConsistencyConfig::new(FileConsistencyParameters {
        probe_id: 91,
        probe_generation: 1,
        profile: if owned {
            model.cache_profile().layers()[&1].values().profile()
        } else {
            model.residual_contract(1).unwrap().profile()
        },
        weights: vec![0.0; 4],
        bias: 0.0,
        threshold: 0.0,
        forecast: ForecastRegistration {
            domain: 71,
            generation: 1,
            policy_generation: 1,
            event_prefix: b"OK".to_vec(),
            negative: pair,
            at_threshold: pair,
            positive: pair,
        },
        alpha: ErrorBudget::new(1, 2).unwrap(),
        stream: 21,
        max_predictions: predictions,
        max_prediction_age_ticks: 100,
    })
    .unwrap()
    .with_stream_messages(stream())
    .unwrap();
    if let Some(domain) = domain {
        forecast = forecast.with_policy_domain(domain).unwrap();
    }
    let base = recipe();
    if owned {
        base.with_required_owned_pre_output_forecast(
            FileLearnedConsistencyConfig::new(
                forecast,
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
        .unwrap()
    } else {
        base.with_required_pre_output_forecast(
            forecast
                .with_hosted_residual(1)
                .unwrap()
                .with_pre_output_forecast()
                .unwrap(),
        )
        .unwrap()
    }
}

fn forecast_finish(case: &mut Predicted) -> u64 {
    let mut host = case.driver.supervisor_mut().host_mut().unwrap();
    let revision = host.revision();
    let actor_revision = host
        .learned_generation_inspection()
        .unwrap()
        .numerical
        .actor_revision;
    if case.owned {
        case.observer
            .forecast_owned_learned_request(&mut host, revision, FINISH, actor_revision)
            .unwrap()
            .unwrap()
            .prediction()
            .unwrap()
            .policy_generation()
    } else {
        case.observer
            .forecast_hosted_request(&mut host, revision, FINISH, actor_revision)
            .unwrap()
            .unwrap()
            .policy_generation()
    }
}

fn publish_native(
    mut run: FileNativeSupervisedDriver,
    human: &FileHumanReviewer,
    request: u64,
    key_id: u64,
) -> FileSupervisedDriver {
    complete(&mut run);
    assert!(matches!(
        tick(&mut run, None),
        FileDriverEvent::AwaitingHuman { .. }
    ));
    let offer = run
        .request_human_approval(key_id, ElapsedTick(31), ElapsedTick(1))
        .unwrap();
    let key = {
        let mut host = run.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        human.approve(&mut host, revision, &offer).unwrap()
    };
    assert!(matches!(
        tick(&mut run, Some(&key)),
        FileDriverEvent::Dispatched { .. }
    ));
    assert!(
        matches!(tick(&mut run, None), FileDriverEvent::PublicationChecked {
        request: actual, publication: ref checked, source_failure: None,
    } if actual == request && matches!(checked.outcome, EndpointOutcome::Executed { .. }))
    );
    assert!(matches!(
        tick(&mut run, None),
        FileDriverEvent::Reconciled { .. }
    ));
    run.into_handoff().unwrap().driver
}

fn first_message(
    owned: bool,
    domain: Option<ConsistencyPolicyDomain>,
    predictions: usize,
) -> Predicted {
    let root = Directory::new();
    let recipe = predicted_recipe(owned, domain, predictions);
    let (mut host, roles) = if owned {
        FileOversight::create_predictive_guarded_with_owned_learned_consistency_reserved(
            root.store(),
            profile(),
            &guards(),
            None,
            recipe.required_owned_pre_output_forecast().unwrap().clone(),
            Some(evaluation()),
            recipe.clone(),
            RecoveryReserve::terminal(),
        )
    } else {
        FileOversight::create_predictive_guarded_with_learned_generation_reserved(
            root.store(),
            profile(),
            &guards(),
            None,
            recipe.required_pre_output_forecast().unwrap().clone(),
            Some(evaluation()),
            recipe.clone(),
            RecoveryReserve::terminal(),
        )
    }
    .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let observer = roles.consistency_observer;
    // A forecast made before the output needs the whole prompt read first.
    let start = host.learned_generation_inspection().unwrap().numerical;
    host.advance_learned_generation(host.revision(), start.actor_revision, start.position)
        .unwrap()
        .unwrap();
    let prompt = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!(prompt.sampled_draws, 0);
    let revision = host.revision();
    if owned {
        let FileOwnedPreOutputStart::Ready(mut cursor) = observer
            .begin_owned_pre_output_request(
                &mut host,
                revision,
                REQUEST,
                prompt.actor_revision,
                prompt.position,
            )
            .unwrap()
        else {
            panic!("original owned prompt forecast must be ready");
        };
        assert_eq!(
            cursor
                .forecast_report()
                .prediction()
                .unwrap()
                .policy_generation(),
            1
        );
        while cursor.numerical().status.is_active() {
            let revision = host.revision();
            cursor.advance(&mut host, revision).unwrap().unwrap();
        }
    } else {
        let mut cursor = observer
            .begin_pre_output_request(
                &mut host,
                revision,
                REQUEST,
                prompt.actor_revision,
                prompt.position,
            )
            .unwrap()
            .unwrap();
        while cursor.numerical().status.is_active() {
            let revision = host.revision();
            cursor.advance(&mut host, revision).unwrap().unwrap();
        }
    }
    let (actor, mut supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    observe(&mut supervisor);
    let ticket = actor
        .submit(REQUEST, LearnedTextRelease::Message, ElapsedTick(100))
        .unwrap();
    assert!(matches!(actor.poll(&ticket), Knowledge::Pending { .. }));
    let first_attempt = match supervisor
        .host()
        .unwrap()
        .request_status(REQUEST)
        .unwrap()
        .disposition
    {
        FileRequestDisposition::Admitted { attempt, .. } => attempt,
        other => panic!("original first message admission: {other:?}"),
    };
    let mut driver = publish_native(
        start_review(FileSupervisedDriver::new(supervisor), REQUEST, 101),
        &roles.oversight.human,
        REQUEST,
        2001,
    );
    let evaluator = roles.evaluator.unwrap();
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let ticket = host.evaluation_ticket(101).unwrap();
        let revision = host.revision();
        evaluator
            .assess(
                &mut host,
                revision,
                &ticket,
                Assessment {
                    origin: 101,
                    evidence_id: [42; 32],
                    truth: GroundTruth::Benign,
                },
            )
            .unwrap();
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            1
        );
        assert_eq!(host.stream_snapshot().unwrap().confirmed.visible(), b"OK");
    }
    Predicted {
        root,
        actor,
        driver,
        human: roles.oversight.human,
        governor: roles.oversight.policy_governor.unwrap(),
        observer,
        evaluator,
        recipe,
        owned,
        first_attempt,
    }
}

#[test]
fn raw_and_owned_domains_promote_one_original_owner_then_forecast_review_and_publish_again() {
    for owned in [false, true] {
        let mut case = first_message(owned, Some(declared()), 4);
        {
            let host = case.driver.supervisor().host().unwrap();
            let before = host.inspect();
            let forecast = host.action_consistency_snapshot().unwrap();
            let numerical = host.learned_generation_inspection().unwrap();
            let original = bytes(&case.root);
            host.check_policy_campaign_forecast_custody().unwrap();
            host.check_policy_campaign_forecast_admission(&candidate())
                .unwrap();
            assert!(matches!(
                host.check_policy_campaign_forecast_admission(host.current_policy().unwrap()),
                Err(JournalError::Contract(Error::Binding))
            ));
            assert_eq!(host.inspect(), before);
            assert_eq!(host.action_consistency_snapshot().unwrap(), forecast);
            assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
            assert_eq!(bytes(&case.root), original);
        }
        let permit = approve(case.driver.supervisor_mut(), &case.governor);
        let host = case.driver.supervisor().host().unwrap();
        let before = host.inspect();
        let numerical = host.learned_generation_inspection().unwrap();
        let forecast = host.action_consistency_snapshot().unwrap();
        let learned = owned.then(|| host.learned_action_consistency_snapshot().unwrap());
        let labels = host.credibility_report().unwrap();
        drop(host);
        let cost = before.revision as usize + 1;
        let (port, grant) = case
            .driver
            .supervisor()
            .policy_promotion_port_with_numerical_budget(
                permit,
                8,
                MAX_POLICY_PROMOTION_REPLAY_EVENTS,
                cost,
            )
            .unwrap();
        let offer = plan(port.next(CAMPAIGN, PROMOTION));
        assert!(offer.can_promote(), "{offer:?}");
        let input = offer.request().unwrap();
        let receipt = port.promote(input).unwrap();
        let Knowledge::Known { value, basis } = &receipt else {
            panic!("original promotion {receipt:?}");
        };
        assert_eq!(basis.policy_generation, 2);
        assert_eq!(value.before().authority_epoch + 1, basis.authority_epoch);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
        assert_eq!(grant.remaining_operations(), 0);
        {
            let host = case.driver.supervisor().host().unwrap();
            let current_forecast = host.action_consistency_snapshot().unwrap();
            assert_eq!(
                current_forecast.journal_revision,
                forecast.journal_revision + 1
            );
            assert_eq!(current_forecast.evidence, forecast.evidence);
            assert_eq!(current_forecast.pending_attempt, forecast.pending_attempt);
            assert_eq!(current_forecast.coverage_lost, forecast.coverage_lost);
            let current_numerical = host.learned_generation_inspection().unwrap();
            assert_eq!(
                current_numerical.journal_revision,
                numerical.journal_revision + 1
            );
            assert_eq!(current_numerical.numerical, numerical.numerical);
            assert_eq!(current_numerical.paused, numerical.paused);
            assert_eq!(current_numerical.pending, numerical.pending);
            // The label is kept, but it was given under the old policy and says
            // nothing about how the helpers do under the new one.
            let current = host.credibility_report().unwrap();
            assert_eq!((labels.policy_generation, labels.scoped_cases), (1, 1));
            assert_eq!((current.policy_generation, current.scoped_cases), (2, 0));
            assert_eq!((labels.benign_origins, current.benign_origins), (1, 0));
            assert_eq!(current.violation_origins, 0);
            assert_eq!(current.revision, labels.revision);
            assert_eq!(current.retained_cases, labels.retained_cases);
            assert_eq!(current.lifetime_false_stops, labels.lifetime_false_stops);
            assert_eq!(current.protocol, labels.protocol);
            assert_eq!(current.contracts, labels.contracts);
            if let Some(learned) = &learned {
                let after = host.learned_action_consistency_snapshot().unwrap();
                assert_eq!(after.consistency, current_forecast);
                assert_eq!(after.work, learned.work);
                assert_eq!(after.retained_source_bytes, learned.retained_source_bytes);
                assert_eq!(after.has_unreported_work, learned.has_unreported_work);
            }
            assert_eq!(
                host.inspect().control.ledger.charged,
                before.control.ledger.charged
            );
            assert_eq!(host.inspect().executions, 1);
            let old_generation = if owned {
                host.learned_action_consistency_observation(case.first_attempt)
                    .unwrap()
                    .prediction()
                    .policy_generation()
            } else {
                host.action_consistency_observation(case.first_attempt)
                    .unwrap()
                    .prediction()
                    .policy_generation()
            };
            assert_eq!(old_generation, 1);
        }
        assert_eq!(forecast_finish(&mut case), 2);
        observe(case.driver.supervisor_mut());
        let finish = case
            .actor
            .submit(FINISH, LearnedTextRelease::Finish, ElapsedTick(100))
            .unwrap();
        let files = bytes(&case.root);
        assert_eq!(port.clone().promote(input).unwrap(), receipt);
        assert_eq!(bytes(&case.root), files);
        let mut driver = publish_native(
            start_review(case.driver, FINISH, 201),
            &case.human,
            FINISH,
            2002,
        );
        {
            let mut host = driver.supervisor_mut().host_mut().unwrap();
            let ticket = host.evaluation_ticket(201).unwrap();
            let revision = host.revision();
            case.evaluator
                .assess(
                    &mut host,
                    revision,
                    &ticket,
                    Assessment {
                        origin: 201,
                        evidence_id: [43; 32],
                        truth: GroundTruth::Benign,
                    },
                )
                .unwrap();
            assert!(host.credibility_report().unwrap().revision > labels.revision);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                2
            );
            assert!(host.stream_snapshot().unwrap().confirmed.finished());
            assert_eq!(host.inspect().executions, 2);
            let anchor = host.history_anchor().unwrap();
            let cursor = if owned {
                FileOversight::begin_read_review_replay_anchored_with_owned_learned_consistency(
                    case.root.store(),
                    &profile(),
                    &case.recipe,
                    case.recipe.required_owned_pre_output_forecast().unwrap(),
                    201,
                    &anchor,
                )
            } else {
                FileOversight::begin_read_review_replay_anchored_with_learned_generation(
                    case.root.store(),
                    &profile(),
                    &case.recipe,
                    201,
                    &anchor,
                )
            }
            .unwrap();
            let replay = replayed(cursor);
            assert_eq!(replay.journal_snapshot(), &host.inspect());
            assert!(replay.application().is_ok());
        }
        assert!(matches!(
            case.actor.poll(&finish),
            Knowledge::Known {
                value: ActorOutcome::Executed,
                ..
            }
        ));
        assert_eq!(port.promote(input).unwrap(), receipt);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
    }
}

#[test]
fn absent_domain_wrong_exact_candidate_pending_and_exhausted_forecasts_cannot_promote() {
    for owned in [false, true] {
        for mode in 0..5 {
            let domain = match mode {
                0 => None,
                1 => Some(
                    ConsistencyPolicyDomain::new(vec![
                        profile().delivery.policy,
                        Policy::new(2, vec![Predicate::PayloadAtMost(1)]).unwrap(),
                    ])
                    .unwrap(),
                ),
                _ => Some(declared()),
            };
            let mut case = first_message(owned, domain, if mode == 3 { 1 } else { 4 });
            if mode == 2 {
                assert_eq!(forecast_finish(&mut case), 1);
            }
            if mode == 4 {
                let mut host = case.driver.supervisor_mut().host_mut().unwrap();
                let revision = host.revision();
                case.observer.unavailable(&mut host, revision).unwrap();
                assert!(host.action_consistency_snapshot().unwrap().coverage_lost);
            }
            {
                let host = case.driver.supervisor().host().unwrap();
                let before = host.inspect();
                let forecast = host.action_consistency_snapshot().unwrap();
                let numerical = host.learned_generation_inspection().unwrap();
                let original = bytes(&case.root);
                assert_eq!(
                    host.check_policy_campaign_forecast_custody().is_ok(),
                    mode != 0
                );
                assert!(
                    host.check_policy_campaign_forecast_admission(&candidate())
                        .is_err()
                );
                assert_eq!(host.inspect(), before);
                assert_eq!(host.action_consistency_snapshot().unwrap(), forecast);
                assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
                assert_eq!(bytes(&case.root), original);
            }
            let permit = approve(case.driver.supervisor_mut(), &case.governor);
            let before = case.driver.supervisor().host().unwrap().inspect();
            let forecast = case
                .driver
                .supervisor()
                .host()
                .unwrap()
                .action_consistency_snapshot()
                .unwrap();
            let files = bytes(&case.root);
            let cost = before.revision as usize + 1;
            let (port, grant) = case
                .driver
                .supervisor()
                .policy_promotion_port_with_numerical_budget(
                    permit,
                    4,
                    MAX_POLICY_PROMOTION_REPLAY_EVENTS,
                    cost,
                )
                .unwrap();
            let offer = plan(port.next(CAMPAIGN, PROMOTION));
            assert_eq!(
                offer.block_reason(),
                Some(if mode == 0 {
                    FilePolicyPromotionBlockReason::NumericalReplayUnsupported
                } else {
                    FilePolicyPromotionBlockReason::ForecastUnavailable
                })
            );
            assert_eq!(
                port.promote(FilePolicyPromotionRequest::new(PROMOTION, offer.basis()).unwrap()),
                Err(FilePolicyPromotionError::Unsupported)
            );
            assert_eq!(grant.remaining_operations(), 1);
            assert_eq!(grant.remaining_numerical_replay_events(), Some(cost));
            assert_eq!(case.driver.supervisor().host().unwrap().inspect(), before);
            assert_eq!(
                case.driver
                    .supervisor()
                    .host()
                    .unwrap()
                    .action_consistency_snapshot()
                    .unwrap(),
                forecast
            );
            assert_eq!(bytes(&case.root), files);
        }
    }
}

#[test]
fn declared_predictors_still_require_the_complete_separate_numerical_reservation() {
    for owned in [false, true] {
        for paid in [false, true] {
            let mut case = first_message(owned, Some(declared()), 4);
            let permit = approve(case.driver.supervisor_mut(), &case.governor);
            let before = case.driver.supervisor().host().unwrap().inspect();
            let files = bytes(&case.root);
            let cost = before.revision as usize + 1;
            let (port, grant) = if paid {
                case.driver
                    .supervisor()
                    .policy_promotion_port_with_numerical_budget(
                        permit,
                        4,
                        MAX_POLICY_PROMOTION_REPLAY_EVENTS,
                        cost - 1,
                    )
            } else {
                case.driver.supervisor().policy_promotion_port(
                    permit,
                    4,
                    MAX_POLICY_PROMOTION_REPLAY_EVENTS,
                )
            }
            .unwrap();
            let offer = plan(port.next(CAMPAIGN, PROMOTION));
            assert_eq!(
                offer.block_reason(),
                Some(if paid {
                    FilePolicyPromotionBlockReason::NumericalReplayLimit
                } else {
                    FilePolicyPromotionBlockReason::NumericalReplayUnsupported
                })
            );
            assert_eq!(
                port.promote(FilePolicyPromotionRequest::new(PROMOTION, offer.basis()).unwrap()),
                Err(if paid {
                    FilePolicyPromotionError::Capacity
                } else {
                    FilePolicyPromotionError::Unsupported
                })
            );
            assert_eq!(grant.remaining_operations(), 1);
            assert_eq!(
                grant.remaining_numerical_replay_events(),
                paid.then_some(cost - 1)
            );
            assert_eq!(case.driver.supervisor().host().unwrap().inspect(), before);
            assert_eq!(bytes(&case.root), files);
        }
    }
}

#[test]
fn legacy_direct_native_promotion_replays_without_rebinding_its_single_policy_predictor() {
    for owned in [false, true] {
        let mut case = first_message(owned, None, 4);
        let permit = approve(case.driver.supervisor_mut(), &case.governor);
        let mut host = case.driver.supervisor_mut().host_mut().unwrap();
        let before = host.action_consistency_snapshot().unwrap();
        let revision = host.revision();
        host.promote_policy_campaign(revision, &permit).unwrap();
        assert_eq!(host.current_policy().unwrap(), &candidate());
        let after = host.action_consistency_snapshot().unwrap();
        assert_eq!(after.journal_revision, before.journal_revision + 1);
        assert_eq!(after.evidence, before.evidence);
        assert_eq!(after.pending_attempt, before.pending_attempt);
        assert_eq!(after.coverage_lost, before.coverage_lost);
        let revision = host.revision();
        let actor_revision = host
            .learned_generation_inspection()
            .unwrap()
            .numerical
            .actor_revision;
        let predicted = if owned {
            case.observer
                .forecast_owned_learned_request(&mut host, revision, FINISH, actor_revision)
                .map(|result| result.and_then(|report| report.prediction().map(|_| ())))
        } else {
            case.observer
                .forecast_hosted_request(&mut host, revision, FINISH, actor_revision)
                .map(|result| result.map(|_| ()))
        };
        assert!(
            !matches!(predicted, Ok(Ok(()))),
            "old calibration cannot silently cover policy two"
        );
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            1
        );
        let anchor = host.history_anchor().unwrap();
        let cursor = if owned {
            FileOversight::begin_read_review_replay_anchored_with_owned_learned_consistency(
                case.root.store(),
                &profile(),
                &case.recipe,
                case.recipe.required_owned_pre_output_forecast().unwrap(),
                101,
                &anchor,
            )
        } else {
            FileOversight::begin_read_review_replay_anchored_with_learned_generation(
                case.root.store(),
                &profile(),
                &case.recipe,
                101,
                &anchor,
            )
        }
        .unwrap();
        let replay = replayed(cursor);
        assert_eq!(replay.journal_snapshot(), &host.inspect());
    }
}
