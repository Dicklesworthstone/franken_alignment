//! Paid accounting updates retain the exact original learned predictor. The
//! neutral forecast and synthetic ballots test custody, not model calibration.
use super::*;
#[path = "windows/maintenance.rs"]
mod maintenance;
use fa_reference::action::consequence::delivery::persistent::observed::consistency::pre_output::{
    FileOwnedPreOutputStart, FileOwnedPreOutputStepper, FilePreOutputQuantum, FilePreOutputStepper,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileAndonWindowBlockReason, FileAndonWindowError, FileAndonWindowPlan,
    FileAndonWindowPlanResult, FileAndonWindowReceipt, FileAndonWindowRequest,
    FileAndonWindowResult, MAX_ANDON_WINDOW_REPLAY_EVENTS,
};
use fa_reference::address_resolver::{Address, CallerScope, Noun};
use fa_reference::tower::publication::{PublicationLimits, PublicationResult, PublicationTower};
use fa_reference::tower::{
    ReadArguments, ReasonCode, TowerAccess, TowerRequest, Verb, encode_request,
};
use fa_reference::typestate_cx::PurposeTag;

const OPERATION: u64 = 701;

fn window() -> AndonBudget {
    AndonBudget {
        window: 2,
        start: 100,
        end: 200,
        false_stops_allowed: 1,
        cost_per_stop: 19,
    }
}

#[test]
fn paused_offline_governance_retains_unanswered_raw_or_owned_forecasts() {
    use fa_reference::action::consequence::delivery::persistent::observed::credibility::FileCredibilityUpdate;
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, roles) = create(&root, profile(), &config, Some(joint(71)));
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        predict(&mut host, &roles.consistency_observer, owned);
        host.fence(host.revision()).unwrap();
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        let numerical = host.learned_generation_inspection().unwrap();
        let evidence = host.action_consistency_snapshot().unwrap();
        let learned = owned.then(|| host.learned_action_consistency_snapshot().unwrap());
        let before = host.inspect();
        let ledger = host.andon_ledger().unwrap().clone();
        let bytes = root.files();
        assert!(numerical.paused && numerical.pending.is_none());
        assert_eq!(host.pending_forecast_request().unwrap(), Some(71));
        assert!(evidence.coverage_lost);
        assert_eq!(
            host.register_andon_window(host.revision(), window()).err(),
            Some(Error::Incomplete.into())
        );
        let request = FileCredibilityUpdate {
            operation: 802,
            expected_control_sequence: before.control.sequence,
            expected_authority_epoch: before.control.ledger.epoch,
            expected_evaluation_revision: host.credibility_report().unwrap().revision,
        };
        assert_eq!(
            host.promote_credibility(host.revision(), &request).err(),
            Some(Error::Incomplete.into())
        );
        assert_eq!(host.inspect(), before);
        assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
        assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
        assert_eq!(
            owned.then(|| host.learned_action_consistency_snapshot().unwrap()),
            learned
        );
        assert_eq!(host.andon_ledger().unwrap(), &ledger);
        assert_eq!(root.files(), bytes);
    }
}

fn one_prediction(owned: bool) -> FileLearnedConfig {
    finite_predictions(owned, 1)
}

fn finite_predictions(owned: bool, max_predictions: usize) -> FileLearnedConfig {
    let model = finite_model();
    let neutral = BinaryForecast::new(32768, 32768).unwrap();
    let profile = if owned {
        model.cache_profile().layers()[&1].values().profile()
    } else {
        model.residual_contract(1).unwrap().profile()
    };
    let raw = FileConsistencyConfig::new(FileConsistencyParameters {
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
            negative: neutral,
            at_threshold: neutral,
            positive: neutral,
        },
        alpha: ErrorBudget::new(1, 2).unwrap(),
        stream: 21,
        max_predictions,
        max_prediction_age_ticks: 10,
    })
    .unwrap()
    .with_stream_messages(stream())
    .unwrap();
    let forecast = if owned {
        Forecast::Learned(
            FileLearnedConsistencyConfig::new(
                raw,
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
            raw.with_hosted_residual(1)
                .unwrap()
                .with_pre_output_forecast()
                .unwrap(),
        )
    };
    forecast
        .pin(
            finite_recipe(4, false, false)
                .with_required_sidecar()
                .unwrap(),
        )
        .unwrap()
        .with_forecast_text_stream_continuation()
        .unwrap()
}

fn plan(result: FileAndonWindowPlanResult) -> FileAndonWindowPlan {
    let Ok(Knowledge::Known { value, basis }) = result else {
        panic!("original learned window plan: {result:?}");
    };
    assert_eq!(value.basis(), basis);
    assert_eq!(value.can_register(), value.block_reason().is_none());
    assert_eq!(value.can_register(), value.request().is_some());
    value
}

fn receipt(result: FileAndonWindowResult) -> FileAndonWindowReceipt {
    let Ok(Knowledge::Known { value, basis }) = result else {
        panic!("original learned window receipt: {result:?}");
    };
    let mut expected = value.before();
    expected.journal_revision += u64::from(value.registered());
    assert_eq!(basis, expected);
    assert_eq!(value.after(), expected);
    value
}

enum Pending {
    Raw(Box<FilePreOutputStepper>),
    Owned(Box<FileOwnedPreOutputStepper>),
}

impl Pending {
    fn new(host: &mut FileOversight, roles: &FilePredictiveRoles, owned: bool) -> Self {
        let current = host.learned_generation_inspection().unwrap().numerical;
        let revision = host.revision();
        if owned {
            let FileOwnedPreOutputStart::Ready(handle) = roles
                .consistency_observer
                .begin_owned_pre_output_request(
                    host,
                    revision,
                    71,
                    current.actor_revision,
                    current.position,
                )
                .unwrap()
            else {
                panic!("complete original owned forecast");
            };
            Self::Owned(Box::new((*handle).into_cooperative()))
        } else {
            Self::Raw(Box::new(
                roles
                    .consistency_observer
                    .begin_pre_output_request(
                        host,
                        revision,
                        71,
                        current.actor_revision,
                        current.position,
                    )
                    .unwrap()
                    .unwrap()
                    .into_cooperative(),
            ))
        }
    }

    fn quantum(&mut self, host: &mut FileOversight) -> Result<FilePreOutputQuantum, JournalError> {
        let revision = host.revision();
        match self {
            Self::Raw(run) => run.advance_quantum(host, revision, 1),
            Self::Owned(run) => run.advance_quantum(host, revision, 1),
        }
    }

    fn finish(&mut self, host: &mut FileOversight) {
        let mut turns = 0;
        while !matches!(
            host.learned_generation_inspection()
                .unwrap()
                .numerical
                .status,
            GenerationStatus::Finished(_)
        ) {
            turns += 1;
            assert!(turns <= MAX_ANDON_WINDOW_REPLAY_EVENTS * 4);
            if let FilePreOutputQuantum::Completed { result, .. } = self.quantum(host).unwrap() {
                result.unwrap();
            }
        }
    }
}

fn finish_forecast(host: &mut FileOversight, roles: &FilePredictiveRoles, owned: bool) {
    let revision = host.revision();
    let actor = host
        .learned_generation_inspection()
        .unwrap()
        .numerical
        .actor_revision;
    if owned {
        roles
            .consistency_observer
            .forecast_owned_learned_request(host, revision, 72, actor)
            .unwrap()
            .unwrap()
            .prediction()
            .unwrap();
    } else {
        roles
            .consistency_observer
            .forecast_hosted_request(host, revision, 72, actor)
            .unwrap()
            .unwrap();
    }
}

fn confirm(
    host: &mut FileOversight,
    roles: &FilePredictiveRoles,
    id: u64,
    message: Option<&str>,
    tick: u64,
) {
    let (attempt, action) = request(host, id, message);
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
    let round = 100 + attempt;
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
    host.commit_review(
        host.revision(),
        round,
        "reviewer",
        commitment(
            round,
            "reviewer",
            &[9; 32],
            Verdict::Allow,
            b"a salt for tests",
        )
        .unwrap(),
    )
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
    let files = host.inspect();
    assert!(
        host.publish_checked(
            host.revision(),
            attempt,
            Some(&input),
            snapshot(),
            ElapsedTick(tick)
        )
        .is_err()
    );
    assert_eq!(
        host.inspect(),
        files,
        "forecast/accounting cannot replace the human key"
    );
    let revision = host.revision();
    let human = roles
        .oversight
        .human
        .approve(host, revision, &offer)
        .unwrap();
    host.dispatch(
        host.revision(),
        &automatic,
        &human,
        &action,
        &input,
        snapshot(),
    )
    .unwrap();
    publish(host, attempt, &input, tick);
    host.reconcile(host.revision(), attempt).unwrap();
}

#[test]
fn tower_registration_preserves_pending_raw_and_owned_steppers_through_message_and_finish() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, roles) = create(&root, profile(), &config, Some(joint(71)));
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        let mut pending = Pending::new(&mut host, &roles, owned);
        // Keep an actual partial original replay alive across the accounting
        // event. Its next quantum must catch up the acknowledged window tail.
        assert!(matches!(
            pending.quantum(&mut host).unwrap(),
            FilePreOutputQuantum::ReplayingIntent { .. }
        ));
        assert_eq!(host.pending_forecast_request().unwrap(), Some(71));
        let before = host.inspect();
        let mut numerical = host.learned_generation_inspection().unwrap();
        let mut evidence = host.action_consistency_snapshot().unwrap();
        let deadline = host.action_consistency_deadline().unwrap();
        let learned = owned.then(|| host.learned_action_consistency_snapshot().unwrap());
        let report = host.credibility_report().unwrap();
        let previous_window = host.andon_ledger().unwrap().windows()[&1].clone();
        let needed = usize::try_from(host.revision()).unwrap() + 1;
        let (actor, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor
            .andon_window_port_with_numerical_budget(
                window(),
                2,
                MAX_ANDON_WINDOW_REPLAY_EVENTS,
                needed,
            )
            .unwrap();
        let address = Address::new("1", Noun::Run, "3", Some(41)).unwrap();
        let mut tower = PublicationTower::new_control_operator(
            address.clone(),
            actor,
            PublicationLimits::default(),
        )
        .unwrap();
        tower.set_andon_window(Some(port)).unwrap();
        let access = TowerAccess::new(
            CallerScope::full_tenant_access("1"),
            true,
            vec![PurposeTag::Permit],
            0,
        );
        let mut query = TowerRequest::new("pending-predictor-window", address, Verb::Next);
        query.arguments = ReadArguments::AndonWindowNext {
            operation: OPERATION,
        };
        let offered = tower.dispatch(&access, query);
        let PublicationResult::AndonWindowNext(linked) = &offered.result else {
            panic!("{offered:?}");
        };
        let command = linked.action().unwrap().expect("paid exact learned window");
        let bytes = root.files();
        let no_permit = TowerAccess::new(CallerScope::full_tenant_access("1"), true, Vec::new(), 0);
        let refused = tower.dispatch(&no_permit, command.clone());
        assert!(matches!(refused.result, PublicationResult::Refused(_)));
        assert_eq!(
            refused.envelope.reason_code,
            Some(ReasonCode::PurposeMismatch)
        );
        assert_eq!(grant.remaining_operations(), 1);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(needed));
        assert_eq!(root.files(), bytes);
        let result = tower.exchange(&access, encode_request(&command).unwrap().as_bytes());
        let PublicationResult::AndonWindowRegistration(linked) = &result.result else {
            panic!("{result:?}");
        };
        let acknowledged = receipt(linked.native().clone());
        assert!(acknowledged.registered());
        assert_eq!(acknowledged.budget(), window());
        assert_eq!(grant.remaining_operations(), 0);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
        numerical.journal_revision += 1;
        evidence.journal_revision += 1;
        {
            let host = supervisor.host().unwrap();
            let mut expected = before.clone();
            expected.revision += 1;
            assert_eq!(host.inspect(), expected);
            assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
            assert_eq!(host.action_consistency_snapshot().unwrap(), evidence);
            assert_eq!(host.action_consistency_deadline().unwrap(), deadline);
            assert_eq!(host.pending_forecast_request().unwrap(), Some(71));
            assert_eq!(host.credibility_report().unwrap(), report);
            assert_eq!(host.andon_ledger().unwrap().windows()[&1], previous_window);
            if let Some(mut learned) = learned {
                learned.consistency.journal_revision += 1;
                assert_eq!(host.learned_action_consistency_snapshot().unwrap(), learned);
            }
        }
        let bytes = root.files();
        assert_eq!(
            tower.dispatch(&access, command.clone()).result,
            result.result
        );
        assert_eq!(root.files(), bytes);
        {
            let mut host = supervisor.host_mut().unwrap();
            pending.finish(&mut host);
            confirm(&mut host, &roles, 71, Some("A"), 2);
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            finish_forecast(&mut host, &roles, owned);
            confirm(&mut host, &roles, 72, None, 3);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(numerical.sampled_draws, 2);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                2
            );
            assert_eq!(host.inspect().executions, 2);
            let published = host.stream_snapshot().unwrap();
            assert_eq!(published.confirmed.messages().collect::<Vec<_>>(), ["A"]);
            assert!(published.confirmed.finished());
        }
        let bytes = root.files();
        assert_eq!(tower.dispatch(&access, command).result, result.result);
        assert_eq!(root.files(), bytes);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
    }
}

#[test]
fn missing_predictive_occurrence_window_accepts_late_truth_without_repricing_prior_incidents() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let original = AndonBudget {
            window: 1,
            start: 0,
            end: 10,
            false_stops_allowed: 1,
            cost_per_stop: 7,
        };
        let later = AndonBudget {
            window: 2,
            start: 10,
            end: 30,
            false_stops_allowed: 1,
            cost_per_stop: 19,
        };
        let accounting = FileAndonConfig::new(accounting().identity(), vec![original]).unwrap();
        let (mut host, roles) =
            FileOversight::create_predictive_andon_guarded_with_learned_generation_reserved(
                root.store(),
                profile(),
                &guards(&config),
                None,
                predictor(&config),
                protocol(),
                None,
                &accounting,
                config.clone(),
                RecoveryReserve::terminal(),
            )
            .unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        predict(&mut host, &roles.consistency_observer, owned);
        generate(&mut host);
        let (attempt, _) = request(&mut host, 71, Some("A"));
        held_case(&mut host, attempt, 101);
        assess(&mut host, &roles, 101, 7, GroundTruth::Benign).unwrap();
        let prior = host.andon_ledger().unwrap().windows()[&1].clone();
        assert_eq!(prior.total_cost, 7);
        assert!(prior.incident.is_some());
        host.observe_time(host.revision(), ElapsedTick(12)).unwrap();
        // A successor congress reuses this attempt's retained sidecar; a second
        // acquisition would violate its original one-planner lifetime.
        let input = host
            .retained_learned_sidecar(attempt)
            .unwrap()
            .packet
            .input()
            .clone();
        host.begin_review(
            host.revision(),
            attempt,
            102,
            [9; 32],
            ReviewWindow {
                commit_by: ElapsedTick(20),
                reveal_by: ElapsedTick(30),
            },
            snapshot(),
        )
        .unwrap();
        host.commit_review(
            host.revision(),
            102,
            "reviewer",
            commitment(
                102,
                "reviewer",
                &[9; 32],
                Verdict::Hold,
                b"a salt for tests",
            )
            .unwrap(),
        )
        .unwrap();
        host.open_reveals(host.revision(), 102).unwrap();
        host.reveal_review(
            host.revision(),
            102,
            "reviewer",
            Verdict::Hold,
            b"a salt for tests".to_vec(),
        )
        .unwrap();
        host.finish_review(host.revision(), 102, Some(&input), snapshot())
            .unwrap()
            .unwrap();
        let files = root.files();
        assert_eq!(
            assess(&mut host, &roles, 102, 8, GroundTruth::Benign),
            Err(Error::Missing.into())
        );
        assert_eq!(root.files(), files);
        assert!(host.evaluation_history(102).unwrap().is_empty());
        let before = host.inspect();
        let mut numerical = host.learned_generation_inspection().unwrap();
        let mut forecast = host.action_consistency_snapshot().unwrap();
        let evaluation = host.credibility_report().unwrap();
        let needed = usize::try_from(host.revision()).unwrap() + 1;
        let (_, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor
            .andon_window_port_with_numerical_budget(later, 1, needed, needed)
            .unwrap();
        let input = plan(port.next(OPERATION)).request().unwrap();
        let acknowledged = receipt(port.register(input));
        assert!(acknowledged.registered());
        numerical.journal_revision += 1;
        forecast.journal_revision += 1;
        {
            let mut host = supervisor.host_mut().unwrap();
            let mut expected = before;
            expected.revision += 1;
            assert_eq!(host.inspect(), expected);
            assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
            assert_eq!(host.action_consistency_snapshot().unwrap(), forecast);
            assert_eq!(host.credibility_report().unwrap(), evaluation);
            assert_eq!(host.andon_ledger().unwrap().windows()[&1], prior);
            assess(&mut host, &roles, 102, 8, GroundTruth::Benign).unwrap();
            let charged = &host.andon_ledger().unwrap().windows()[&2];
            assert_eq!(charged.false_stops, 1);
            assert_eq!(charged.total_cost, 19);
            assert_eq!(charged.incident.as_ref().unwrap().opened_by_round, 102);
            assert_eq!(
                host.andon_receipt(102).unwrap().confirmation().occurred_at,
                12
            );
            assert_eq!(host.andon_ledger().unwrap().windows()[&1], prior);
            assert_eq!(host.inspect().executions, 0);
        }
        let files = root.files();
        assert_eq!(receipt(port.register(input)), acknowledged);
        assert_eq!(root.files(), files);
        assert_eq!(grant.remaining_operations(), 0);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
    }
}

#[test]
fn unpaid_short_paused_and_incomplete_numerical_predictors_preserve_window_grants() {
    for owned in [false, true] {
        for mode in 0..4 {
            let root = Directory::new();
            let config = configured(owned);
            let (mut host, roles) = create(&root, profile(), &config, None);
            host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
            step(&mut host);
            let mut pending = Pending::new(&mut host, &roles, owned);
            if mode == 2 {
                let mut turns = 0;
                loop {
                    turns += 1;
                    assert!(turns <= MAX_ANDON_WINDOW_REPLAY_EVENTS);
                    if matches!(
                        pending.quantum(&mut host).unwrap(),
                        FilePreOutputQuantum::IntentAcknowledged { .. }
                    ) {
                        break;
                    }
                }
                assert!(
                    host.learned_generation_inspection()
                        .unwrap()
                        .pending
                        .is_some()
                );
            } else if mode == 3 {
                host.fence(host.revision()).unwrap();
                assert!(host.learned_generation_inspection().unwrap().paused);
            }
            let before = host.inspect();
            let numerical = host.learned_generation_inspection().unwrap();
            let forecast = host.action_consistency_snapshot().unwrap();
            let needed = usize::try_from(host.revision()).unwrap() + 1;
            let (_, supervisor) = host.into_actor_gateway();
            let (port, grant) = if mode == 0 {
                supervisor.andon_window_port(window(), 1, needed).unwrap()
            } else {
                supervisor
                    .andon_window_port_with_numerical_budget(
                        window(),
                        1,
                        needed,
                        if mode == 1 { needed - 1 } else { needed },
                    )
                    .unwrap()
            };
            let allowance = grant.remaining_numerical_replay_events();
            let offered = plan(port.next(OPERATION));
            assert_eq!(
                offered.block_reason(),
                Some(match mode {
                    0 => FileAndonWindowBlockReason::NumericalReplayUnsupported,
                    1 => FileAndonWindowBlockReason::NumericalReplayLimit,
                    _ => FileAndonWindowBlockReason::NativeAdmissionUnavailable,
                })
            );
            let files = root.files();
            assert_eq!(
                port.register(
                    FileAndonWindowRequest::new(OPERATION, offered.basis(), window()).unwrap()
                ),
                Err(if mode == 1 {
                    FileAndonWindowError::Capacity
                } else {
                    FileAndonWindowError::Unsupported
                })
            );
            assert_eq!(grant.remaining_operations(), 1);
            assert_eq!(grant.remaining_numerical_replay_events(), allowance);
            let host = supervisor.host().unwrap();
            assert_eq!(host.inspect(), before);
            assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
            assert_eq!(host.action_consistency_snapshot().unwrap(), forecast);
            assert_eq!(root.files(), files);
        }
    }
}

#[test]
fn lost_forecast_coverage_can_register_accounting_but_cannot_resume_original_generation() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = configured(owned);
        let (mut host, roles) = create(&root, profile(), &config, None);
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        let mut pending = Pending::new(&mut host, &roles, owned);
        let revision = host.revision();
        roles
            .consistency_observer
            .unavailable(&mut host, revision)
            .unwrap();
        let before = host.inspect();
        let mut numerical = host.learned_generation_inspection().unwrap();
        let mut forecast = host.action_consistency_snapshot().unwrap();
        let deadline = host.action_consistency_deadline().unwrap();
        assert!(forecast.coverage_lost);
        let needed = usize::try_from(host.revision()).unwrap() + 1;
        let (_, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor
            .andon_window_port_with_numerical_budget(window(), 1, needed, needed)
            .unwrap();
        let input = plan(port.next(OPERATION)).request().unwrap();
        let acknowledged = receipt(port.register(input));
        numerical.journal_revision += 1;
        forecast.journal_revision += 1;
        {
            let mut host = supervisor.host_mut().unwrap();
            let mut expected = before;
            expected.revision += 1;
            assert_eq!(host.inspect(), expected);
            assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
            assert_eq!(host.action_consistency_snapshot().unwrap(), forecast);
            assert_eq!(host.action_consistency_deadline().unwrap(), deadline);
            let files = root.files();
            assert!(pending.quantum(&mut host).is_err());
            assert_eq!(root.files(), files);
            assert_eq!(host.inspect().executions, 0);
            assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
            assert!(host.action_consistency_snapshot().unwrap().coverage_lost);
        }
        let files = root.files();
        assert_eq!(receipt(port.register(input)), acknowledged);
        assert_eq!(root.files(), files);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
    }
}

#[test]
fn exhausted_original_forecast_jobs_can_register_accounting_without_funding_a_finish() {
    for owned in [false, true] {
        let root = Directory::new();
        let config = one_prediction(owned);
        let (mut host, roles) = create(&root, profile(), &config, None);
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        step(&mut host);
        let mut pending = Pending::new(&mut host, &roles, owned);
        pending.finish(&mut host);
        confirm(&mut host, &roles, 71, Some("A"), 2);
        let before = host.inspect();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        let evidence = host.action_consistency_snapshot().unwrap();
        assert_eq!(evidence.evidence.samples(), 1);
        assert!(!evidence.coverage_lost);
        let learned = owned.then(|| host.learned_action_consistency_snapshot().unwrap());
        let needed = usize::try_from(host.revision()).unwrap() + 1;
        let (_, mut supervisor) = host.into_actor_gateway();
        let (port, grant) = supervisor
            .andon_window_port_with_numerical_budget(window(), 1, needed, needed)
            .unwrap();
        let input = plan(port.next(OPERATION)).request().unwrap();
        let acknowledged = receipt(port.register(input));
        {
            let mut host = supervisor.host_mut().unwrap();
            let mut expected = before;
            expected.revision += 1;
            assert_eq!(host.inspect(), expected);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            let mut expected = evidence.clone();
            expected.journal_revision += 1;
            assert_eq!(host.action_consistency_snapshot().unwrap(), expected);
            if let Some(mut learned) = learned {
                learned.consistency.journal_revision += 1;
                assert_eq!(host.learned_action_consistency_snapshot().unwrap(), learned);
            }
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
                    .unwrap()
                    .and_then(|report| report.prediction().map(|_| ()))
            } else {
                roles
                    .consistency_observer
                    .forecast_hosted_request(&mut host, revision, 72, numerical.actor_revision)
                    .unwrap()
                    .map(|_| ())
            };
            assert_eq!(refused, Err(Error::Limit));
            assert_eq!(host.inspect().executions, 1);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                1
            );
            assert!(host.action_consistency_snapshot().unwrap().coverage_lost);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert!(!host.stream_snapshot().unwrap().confirmed.finished());
        }
        let files = root.files();
        assert_eq!(receipt(port.register(input)), acknowledged);
        assert_eq!(root.files(), files);
        assert_eq!(grant.remaining_operations(), 0);
        assert_eq!(grant.remaining_numerical_replay_events(), Some(0));
    }
}
