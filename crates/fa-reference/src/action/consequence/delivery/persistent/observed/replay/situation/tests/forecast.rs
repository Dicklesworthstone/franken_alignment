//! Native forecast histories, not caller-asserted scores or synthetic incidents.
use super::*;
use crate::action::consequence::activation::consistency::{
    BinaryForecast, ErrorBudget, ForecastRegistration,
};
use crate::action::consequence::activation::{CaptureProfile, FrameIdentity, SourceFrame};
use crate::action::consequence::delivery::StopRequest;
use crate::action::consequence::delivery::persistent::observed::consistency::{
    FileConsistencyConfig, FileConsistencyObserver, FileConsistencyParameters,
};
use crate::action::consequence::oversight::consistency::{
    ConsistencyEventDomain, ConsistencyStopCause, ConsistencyStopPolicy,
};

fn forecast_profile() -> FileOversightProfile {
    let mut result = profile();
    result.delivery.actor = ActorState::new(
        RestartProfile {
            id: 1,
            generation: 1,
            host_generation: 1,
            model_generation: 1,
            tokenizer_generation: 1,
            state_schema_generation: 1,
            grade: RestartGrade::AuditOnly,
        },
        vec![1],
        vec![1],
        vec![2],
        1,
    )
    .unwrap();
    result
}

fn prediction(terminal: bool) -> FileConsistencyConfig {
    let config = FileConsistencyConfig::new(FileConsistencyParameters {
        probe_id: 1,
        probe_generation: 1,
        profile: CaptureProfile {
            tenant: 1,
            model: 9,
            model_generation: 1,
            tap: 4,
            layout_generation: 1,
        },
        weights: vec![1.0],
        bias: 0.0,
        threshold: 0.0,
        forecast: ForecastRegistration {
            domain: 19,
            generation: 1,
            policy_generation: 1,
            event_prefix: b"secret-".to_vec(),
            negative: BinaryForecast::new(16_384, 49_152).unwrap(),
            at_threshold: BinaryForecast::new(32_768, 32_768).unwrap(),
            positive: BinaryForecast::new(49_152, 16_384).unwrap(),
        },
        alpha: ErrorBudget::new(1, 4).unwrap(),
        stream: 17,
        max_predictions: 16,
        max_prediction_age_ticks: 10,
    })
    .unwrap();
    if terminal {
        config
            .with_terminal_stop(ConsistencyStopPolicy::new(11, 12, 7000).unwrap())
            .unwrap()
    } else {
        config
    }
}

fn start(
    root: &Root,
    terminal: bool,
) -> (FileOversight, FileHumanReviewer, FileConsistencyObserver) {
    let (mut host, reviewer) = FileOversight::create(root.store(), forecast_profile()).unwrap();
    let observer = host
        .enable_action_consistency(host.revision(), prediction(terminal))
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    (host, reviewer, observer)
}

fn frame(sequence: u64) -> SourceFrame {
    SourceFrame::capture(
        FrameIdentity {
            profile: CaptureProfile {
                tenant: 1,
                model: 9,
                model_generation: 1,
                tap: 4,
                layout_generation: 1,
            },
            stream: 17,
            sequence,
            position: 0,
        },
        &[-1.0],
    )
    .unwrap()
}

fn forecast(host: &mut FileOversight, observer: &FileConsistencyObserver, attempt: u64) {
    let revision = host.revision();
    let actor = host.actor_snapshot().unwrap().actor_revision;
    observer
        .forecast_action(host, revision, attempt, actor, &frame(attempt))
        .unwrap()
        .unwrap();
}

fn crossing(host: &mut FileOversight, terminal: bool) {
    let spec = ActionSpec {
        version: VERSION,
        scope: forecast_profile().delivery.scope,
        target: Some(host.inspect().target),
        payload: b"secret-payload".to_vec(),
        required_witnesses: vec![],
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(100),
        units: 16,
    };
    let result = host
        .propose_consistent(host.revision(), 2, spec, snapshot())
        .unwrap();
    let stages = host.inspect().control.ledger.stages;
    if terminal {
        assert_eq!(result, Err(Error::WrongState));
        assert!(!stages.contains_key(&2));
    } else {
        // Without a terminal stop a crossing holds effects, not admission. The
        // proposal only awaits review; review and dispatch both refuse it.
        assert!(result.is_ok());
        assert_eq!(stages[&2], ActionState::Reviewing);
    }
}

fn read(root: &Root, anchor: Option<&FileHistoryAnchor>) -> FileSituation {
    FileOversight::read_situation(root.store(), &forecast_profile(), anchor).unwrap()
}

#[test]
fn unconfigured_and_configured_without_samples_are_distinct_complete_observations() {
    let plain = Root::new();
    let (plain_host, _) = create(&plain);
    assert!(
        page(&plain_host.situation().unwrap(), None, 1)
            .0
            .forecast
            .is_none()
    );
    assert!(
        page(
            &FileOversight::read_situation(plain.store(), &profile(), None).unwrap(),
            None,
            1
        )
        .0
        .forecast
        .is_none()
    );

    for terminal in [false, true] {
        let root = Root::new();
        let (host, _, _) = start(&root, terminal);
        let original = host.inspect();
        let files = root.files();
        let anchor = host.history_anchor().unwrap();
        let (acknowledged, live_basis) = page(&host.situation().unwrap(), None, 1);
        let evidence = acknowledged.forecast.as_ref().unwrap();
        assert_eq!(
            evidence.consistency,
            host.action_consistency_snapshot().unwrap()
        );
        assert_eq!(evidence.event_domain, ConsistencyEventDomain::PayloadPrefix);
        assert_eq!(evidence.consistency.evidence.samples(), 0);
        assert_eq!(evidence.consistency.evidence.first_crossing(), None);
        assert_eq!(
            (evidence.prediction_jobs, evidence.max_predictions),
            (0, 16)
        );
        assert_eq!(evidence.consistency.pending_attempt, None);
        assert_eq!(evidence.pending_request, None);
        assert!(!evidence.consistency.coverage_lost);
        assert_eq!(
            evidence.terminal_stop_policy,
            prediction(terminal).terminal_stop_policy()
        );
        assert_eq!(evidence.terminal_stop_incident, None);
        assert_eq!(acknowledged.summary.attempts, 0);
        let (historical, basis) = page(&read(&root, Some(&anchor)), None, 1);
        assert_eq!(historical.forecast, acknowledged.forecast);
        assert_eq!(
            basis.journal_revision,
            evidence.consistency.journal_revision
        );
        assert_eq!(basis.anchored_through, Some(anchor.revision()));
        assert_eq!(live_basis.origin, FileSituationOrigin::AcknowledgedOwner);
        assert_eq!(basis.origin, FileSituationOrigin::CanonicalImage);
        assert_eq!(root.files(), files);
        assert_eq!(host.inspect(), original);
    }
}

#[test]
fn pending_external_forecast_is_visible_before_any_attempt_and_old_captures_never_advance() {
    let root = Root::new();
    let (mut host, _, observer) = start(&root, true);
    let revision = host.revision();
    let actor = host.actor_snapshot().unwrap().actor_revision;
    observer
        .forecast_request(&mut host, revision, 71, actor, &frame(1))
        .unwrap()
        .unwrap();
    let anchor = host.history_anchor().unwrap();
    let acknowledged = host.situation().unwrap();
    let cursor =
        FileOversight::begin_read_situation(root.store(), &forecast_profile(), Some(&anchor))
            .unwrap();
    let (before, basis) = page(&acknowledged, None, 1);
    let pending = before.forecast.as_ref().unwrap();
    assert_eq!(pending.consistency.pending_attempt, Some(1));
    assert_eq!(pending.pending_request, Some(71));
    assert_eq!(pending.consistency.evidence.samples(), 0);
    assert_eq!((pending.prediction_jobs, pending.max_predictions), (1, 16));
    assert_eq!(before.summary.attempts, 0);
    assert!(before.attempts.is_empty() && before.next.is_none());

    let revision = host.revision();
    observer.unavailable(&mut host, revision).unwrap();
    let (stopped, stopped_basis) = page(&host.situation().unwrap(), None, 1);
    let stopped_forecast = stopped.forecast.as_ref().unwrap();
    assert!(stopped_forecast.consistency.coverage_lost);
    assert_eq!(stopped_forecast.consistency.pending_attempt, Some(1));
    assert_eq!(stopped_forecast.pending_request, Some(71));
    let incident = stopped_forecast.terminal_stop_incident.as_ref().unwrap();
    assert_eq!(incident.cause, ConsistencyStopCause::CoverageLost);
    assert_eq!(
        (incident.observed_samples, incident.prediction_jobs),
        (0, 1)
    );
    assert_eq!(incident.pending_attempt, Some(1));
    assert_eq!(incident.receipt.as_ref(), host.inspect().stop.as_ref());
    assert_eq!(incident.last_stop_error, None);
    assert!(stopped.summary.stop_recorded && stopped.attempts.is_empty());
    assert!(stopped_basis.journal_revision > basis.journal_revision);

    let files = root.files();
    assert_eq!(page(&acknowledged, None, 1).0.forecast, before.forecast);
    let (frozen, frozen_basis) = page(&cursor.complete().unwrap(), None, 1);
    assert_eq!(frozen.forecast, before.forecast);
    assert_eq!(frozen_basis.journal_revision, basis.journal_revision);
    let (fresh, fresh_basis) = page(&read(&root, Some(&anchor)), None, 1);
    assert_eq!(fresh.forecast, stopped.forecast);
    assert_eq!(fresh_basis.anchored_through, Some(anchor.revision()));
    assert!(fresh_basis.journal_revision > anchor.revision());
    assert_eq!(root.files(), files);
}

#[test]
fn threshold_and_coverage_remain_distinct_and_local_stop_does_not_settle_dispatched_effects() {
    for terminal in [false, true] {
        let root = Root::new();
        let (mut host, reviewer, observer) = start(&root, terminal);
        forecast(&mut host, &observer, 1);
        dispatch(&mut host, &reviewer, 1);
        assert_eq!(host.inspect().control.ledger.charged, 16);
        forecast(&mut host, &observer, 2);
        crossing(&mut host, terminal);
        let (result, _) = page(&read(&root, None), None, 1);
        let observed = result.forecast.as_ref().unwrap();
        assert_eq!(
            observed.consistency,
            host.action_consistency_snapshot().unwrap()
        );
        assert_eq!(observed.consistency.evidence.samples(), 2);
        assert_eq!(
            (observed.prediction_jobs, observed.max_predictions),
            (2, 16)
        );
        assert_eq!(observed.consistency.evidence.first_crossing(), Some(2));
        assert!(!observed.consistency.coverage_lost);
        assert_eq!(observed.consistency.pending_attempt, None);
        assert_eq!(result.summary.charged_units, 16);
        assert_eq!(result.summary.unresolved_attempts, 1);
        assert_eq!(result.summary.executions, 0);
        assert_eq!(result.summary.stop_recorded, terminal);
        assert_eq!(
            result.attempts[0].stage,
            if terminal {
                ActionState::Unknown
            } else {
                ActionState::Dispatching
            }
        );
        if terminal {
            let incident = observed.terminal_stop_incident.as_ref().unwrap().clone();
            assert_eq!(
                incident.cause,
                ConsistencyStopCause::ThresholdCrossed { first_sample: 2 }
            );
            assert_eq!(
                (incident.observed_samples, incident.prediction_jobs),
                (2, 2)
            );
            assert_eq!(incident.last_stop_error, None);
            let receipt = incident.receipt.as_ref().unwrap();
            assert_eq!(receipt.request().operation, 7000);
            assert_eq!(receipt.refunded_units(), 0);
            assert!(receipt.cancelled().is_empty());
            // A later observation must not rewrite the first incident to match
            // the final snapshot. The original threshold trigger stays frozen.
            let revision = host.revision();
            observer.unavailable(&mut host, revision).unwrap();
            let (later, _) = page(&read(&root, None), None, 1);
            let later = later.forecast.unwrap();
            assert!(later.consistency.coverage_lost);
            assert_eq!(later.terminal_stop_incident, Some(incident));
        } else {
            assert_eq!(observed.terminal_stop_incident, None);
        }
    }
}

#[test]
fn coverage_before_a_first_forecast_and_an_existing_stop_keep_their_original_meanings() {
    for prior_stop in [false, true] {
        let root = Root::new();
        let (mut host, _, observer) = start(&root, true);
        let prior = if prior_stop {
            let control = host.inspect().control;
            Some(
                host.request_stop(
                    host.revision(),
                    StopRequest {
                        operation: 9000,
                        expected_control_sequence: control.sequence,
                        expected_authority_epoch: control.ledger.epoch,
                    },
                )
                .unwrap(),
            )
        } else {
            None
        };
        let revision = host.revision();
        observer.unavailable(&mut host, revision).unwrap();
        let original = host.consistency_stop_incident().unwrap().unwrap().clone();
        let revision = host.revision();
        observer.unavailable(&mut host, revision).unwrap();
        let (result, _) = page(&read(&root, None), None, 1);
        assert!(result.attempts.is_empty());
        assert!(result.summary.stop_recorded);
        assert_eq!(result.summary.available_units, 100);
        let observed = result.forecast.unwrap();
        assert_eq!(observed.consistency.evidence.samples(), 0);
        assert!(!observed.consistency.evidence.crossed());
        assert_eq!(observed.terminal_stop_incident, Some(original.clone()));
        assert_eq!(original.cause, ConsistencyStopCause::CoverageLost);
        assert_eq!(original.prediction_jobs, 0);
        assert_eq!(original.last_stop_error, None);
        if let Some(prior) = prior {
            assert_eq!(original.policy.operation(), 7000);
            assert_eq!(original.receipt, Some(prior));
            assert_eq!(original.receipt.as_ref().unwrap().request().operation, 9000);
        }
    }
}

#[test]
fn lost_storage_acknowledgment_never_becomes_a_fabricated_live_forecast_observation() {
    for barrier in [JournalIo::Write, JournalIo::DirectorySync] {
        let root = Root::new();
        let (mut host, _, observer) = start(&root, true);
        let acknowledged = host.situation().unwrap();
        let before = host.inspect();
        let (old, old_basis) = page(&acknowledged, None, 1);
        host.store.fail_once(barrier);
        let revision = host.revision();
        assert!(observer.unavailable(&mut host, revision).is_err());
        assert_eq!(host.inspect(), before);
        assert!(matches!(host.situation(), Err(JournalError::Unavailable)));
        let files = root.files();
        let (disk, basis) = page(&read(&root, None), None, 1);
        let visible = barrier == JournalIo::DirectorySync;
        let observed = disk.forecast.unwrap();
        assert_eq!(basis.origin, FileSituationOrigin::CanonicalImage);
        assert_eq!(
            basis.journal_revision,
            old_basis.journal_revision + u64::from(visible)
        );
        assert_eq!(observed.consistency.coverage_lost, visible);
        assert_eq!(observed.terminal_stop_incident.is_some(), visible);
        assert_eq!(disk.summary.stop_recorded, visible);
        assert_eq!(page(&acknowledged, None, 1).0.forecast, old.forecast);
        assert_eq!(root.files(), files);
    }
}

#[test]
fn terminal_forecast_incident_cannot_escape_an_invalid_suffix_or_an_older_history_cut() {
    let root = Root::new();
    let (mut host, _, observer) = start(&root, true);
    let before = fs::read(root.store().join(storage::CANONICAL)).unwrap();
    let revision = host.revision();
    observer.unavailable(&mut host, revision).unwrap();
    let anchor = host.history_anchor().unwrap();
    let (complete, _) = page(&read(&root, Some(&anchor)), None, 1);
    assert!(complete.forecast.unwrap().terminal_stop_incident.is_some());
    let mut corrupt = host.events.clone();
    corrupt.push(Event::Core(BaseEvent::Publish(999)));
    fs::write(
        root.store().join(storage::CANONICAL),
        journal::encode(&forecast_profile(), host.store.identity(), &corrupt).unwrap(),
    )
    .unwrap();
    let files = root.files();
    let mut cursor =
        FileOversight::begin_read_situation(root.store(), &forecast_profile(), Some(&anchor))
            .unwrap();
    for _ in 0..host.events.len() {
        cursor.advance(1).unwrap();
    }
    assert!(cursor.advance(1).is_err());
    assert!(matches!(cursor.finish(), Err(JournalError::Unavailable)));
    assert_eq!(root.files(), files);
    fs::write(root.store().join(storage::CANONICAL), before).unwrap();
    assert!(
        FileOversight::begin_read_situation(root.store(), &forecast_profile(), Some(&anchor))
            .is_err()
    );
    assert!(
        !page(&read(&root, None), None, 1)
            .0
            .forecast
            .unwrap()
            .consistency
            .coverage_lost
    );
}
