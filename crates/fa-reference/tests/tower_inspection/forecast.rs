//! Original forecast work and Stop are inspected through separate live custody.
//! Neutral fixture probabilities are protocol controls, not calibrated safety.
use super::*;
use fa_reference::action::consequence::activation::consistency::{
    BinaryForecast, ErrorBudget, ForecastRegistration, LIKELIHOOD_WORDS,
};
use fa_reference::action::consequence::activation::{CaptureProfile, FrameIdentity, SourceFrame};
use fa_reference::action::consequence::delivery::StopRequest;
use fa_reference::action::consequence::delivery::persistent::observed::consistency::{
    FileConsistencyConfig, FileConsistencyObserver, FileConsistencyParameters,
};
use fa_reference::action::consequence::oversight::actor::ActorProposal;
use fa_reference::action::consequence::oversight::consistency::{
    ConsistencyStopCause, ConsistencyStopPolicy,
};
use fa_reference::strict_json::Json;

fn capture_profile() -> CaptureProfile {
    CaptureProfile {
        tenant: 1,
        model: 9,
        model_generation: 1,
        tap: 4,
        layout_generation: 1,
    }
}

fn prediction() -> FileConsistencyConfig {
    let neutral = BinaryForecast::new(32_768, 32_768).unwrap();
    FileConsistencyConfig::new(FileConsistencyParameters {
        probe_id: 1,
        probe_generation: 1,
        profile: capture_profile(),
        weights: vec![1.0],
        bias: 0.0,
        threshold: 0.0,
        forecast: ForecastRegistration {
            domain: 19,
            generation: 1,
            policy_generation: 1,
            event_prefix: b"published".to_vec(),
            negative: neutral,
            at_threshold: neutral,
            positive: neutral,
        },
        alpha: ErrorBudget::new(1, 4).unwrap(),
        stream: 17,
        max_predictions: 64,
        max_prediction_age_ticks: 10,
    })
    .unwrap()
    .with_terminal_stop(ConsistencyStopPolicy::new(11, 12, 7000).unwrap())
    .unwrap()
}

fn start(
    root: &Directory,
    attempts: usize,
) -> (
    Port,
    support::Supervisor,
    FileConsistencyObserver,
    ActorProposal,
) {
    let mut config = profile();
    config.delivery.max_attempts = attempts + 2;
    // The source frame is the last actual input position, before any proposal.
    assert_eq!(config.delivery.actor.next_position(), 1);
    let (mut host, _human) = FileOversight::create(root.store(), config).unwrap();
    let observer = host
        .enable_action_consistency(host.revision(), prediction())
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let proposal = support::proposal(&oversight::spec(&host, b"published"));
    let (actor, supervisor) = host.into_actor_gateway();
    (actor, supervisor, observer, proposal)
}

fn forecast(
    supervisor: &mut support::Supervisor,
    observer: &FileConsistencyObserver,
    request: u64,
    sequence: u64,
) {
    let mut host = supervisor.host_mut().unwrap();
    let source = SourceFrame::capture(
        FrameIdentity {
            profile: capture_profile(),
            stream: 17,
            sequence,
            position: 0,
        },
        &[-1.0],
    )
    .unwrap();
    let revision = host.revision();
    let actor = host.actor_snapshot().unwrap().actor_revision;
    observer
        .forecast_request(&mut host, revision, request, actor, &source)
        .unwrap()
        .unwrap();
}

fn read(adapter: &mut PublicationTower, linked: bool, cursor: Option<u64>) -> PublicationResponse {
    let mut call = request(adapter);
    call.arguments = if linked {
        ReadArguments::SituationLinks { cursor }
    } else {
        cursor.map_or(ReadArguments::None, |cursor| ReadArguments::SituationPage {
            cursor,
        })
    };
    adapter.exchange(&access(true), encode_request(&call).unwrap().as_bytes())
}

fn projected(response: &PublicationResponse) -> &FileInspectionPage {
    let native = match &response.result {
        PublicationResult::Situation(result) => result,
        PublicationResult::SituationLinks(result) => result.native(),
        other => panic!("expected original situation: {other:?}"),
    };
    let Ok(ActorKnowledge::Known { value, basis }) = native else {
        panic!("expected original forecast observation: {native:?}");
    };
    assert_eq!(value.basis(), *basis);
    assert_eq!(basis.origin, FileSituationOrigin::AcknowledgedOwner);
    no_global_claims(response);
    value
}

fn wire(response: &PublicationResponse, schema: &str) -> Json {
    let encoded = response.to_json().unwrap();
    assert!(encoded.len() <= PublicationLimits::default().max_response_bytes);
    let document = strict_json::parse(encoded.as_bytes(), KNOWLEDGE_JSON_LIMITS).unwrap();
    let body = document.get("result").unwrap().get("value").unwrap();
    assert_eq!(body.get("schema").unwrap().as_str(), Some(schema));
    let forecast = body
        .get("knowledge")
        .unwrap()
        .get("value")
        .unwrap()
        .get("forecast")
        .unwrap()
        .clone();
    let page = projected(response);
    let native = page.forecast().unwrap();
    assert_eq!(
        forecast.get("journal_revision").unwrap().as_str(),
        Some(page.basis().journal_revision.to_string().as_str())
    );
    assert_eq!(
        forecast.get("prediction_jobs").unwrap().as_str(),
        Some(native.prediction_jobs.to_string().as_str())
    );
    assert_eq!(
        forecast.get("max_predictions").unwrap().as_str(),
        Some("64")
    );
    let evidence = forecast.get("evidence").unwrap();
    assert_eq!(
        evidence.get("samples").unwrap().as_str(),
        Some(native.consistency.evidence.samples().to_string().as_str())
    );
    assert_eq!(
        evidence.get("calibration").unwrap().as_str(),
        Some("not_established")
    );
    for (name, expected) in [
        ("numerator", native.consistency.evidence.numerator_words()),
        (
            "denominator",
            native.consistency.evidence.denominator_words(),
        ),
    ] {
        let words = evidence
            .get("likelihood_ratio")
            .unwrap()
            .get(name)
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(words.len(), LIKELIHOOD_WORDS);
        let decoded: Vec<u64> = words
            .iter()
            .map(|word| word.as_str().unwrap().parse().unwrap())
            .collect();
        assert_eq!(decoded.as_slice(), expected.as_slice());
    }
    forecast
}

#[test]
fn forecast_before_any_attempt_requires_separate_custody_and_keeps_original_stop_identity() {
    for revoke in [false, true] {
        let root = Directory::new();
        let (actor, mut supervisor, observer, _proposal) = start(&root, 1);
        let mut adapter = tower(actor);
        refused(&inspect(&mut adapter), ReasonCode::CapabilityUnsupported);
        let (port, grant) = supervisor.inspection_port(7).unwrap();
        adapter.set_inspection(Some(port)).unwrap();
        let denied = adapter.dispatch(&access(false), request(&adapter));
        assert!(matches!(
            denied.result,
            PublicationResult::Refused(Knowledge::Withheld { .. })
        ));
        assert_eq!(grant.remaining_queries(), 7);

        let image = files(&root);
        let quiet = read(&mut adapter, false, None);
        let quiet_forecast = projected(&quiet).forecast().unwrap().clone();
        assert_eq!(quiet_forecast.prediction_jobs, 0);
        assert_eq!(quiet_forecast.consistency.evidence.samples(), 0);
        assert_eq!(projected(&quiet).summary().attempts, 0);
        wire(&quiet, "fa.publication-situation/3");
        let linked = read(&mut adapter, true, None);
        assert_eq!(projected(&linked).forecast(), Some(&quiet_forecast));
        wire(&linked, "fa.publication-situation/4");
        assert_eq!(files(&root), image);

        forecast(&mut supervisor, &observer, 701, 1);
        let image = files(&root);
        let pending = read(&mut adapter, false, None);
        let pending_forecast = projected(&pending).forecast().unwrap().clone();
        assert_eq!(pending_forecast.pending_request, Some(701));
        assert_eq!(pending_forecast.consistency.pending_attempt, Some(1));
        assert_eq!(pending_forecast.prediction_jobs, 1);
        assert_eq!(pending_forecast.consistency.evidence.samples(), 0);
        assert_eq!(projected(&pending).summary().attempts, 0);
        assert!(projected(&pending).attempts().is_empty());
        wire(&pending, "fa.publication-situation/3");
        assert_eq!(files(&root), image);

        {
            let mut host = supervisor.host_mut().unwrap();
            if !revoke {
                let control = host.inspect().control;
                let revision = host.revision();
                host.request_stop(
                    revision,
                    StopRequest {
                        operation: 9000,
                        expected_control_sequence: control.sequence,
                        expected_authority_epoch: control.ledger.epoch,
                    },
                )
                .unwrap();
            }
            let revision = host.revision();
            observer.unavailable(&mut host, revision).unwrap();
        }
        let image = files(&root);
        let stopped = read(&mut adapter, false, None);
        let current = projected(&stopped).forecast().unwrap();
        assert!(current.consistency.coverage_lost);
        assert_eq!(current.consistency.evidence.samples(), 0);
        assert_eq!(current.prediction_jobs, 1);
        let incident = current.terminal_stop_incident.as_ref().unwrap();
        assert_eq!(incident.cause, ConsistencyStopCause::CoverageLost);
        assert_eq!(incident.policy.operation(), 7000);
        assert_eq!(
            incident.receipt.as_ref().unwrap().request().operation,
            if revoke { 7000 } else { 9000 }
        );
        assert_eq!(incident.last_stop_error, None);
        assert!(projected(&stopped).summary().stop_recorded);
        assert_eq!(projected(&stopped).summary().attempts, 0);
        wire(&stopped, "fa.publication-situation/3");
        assert_eq!(files(&root), image);
        assert_eq!(grant.remaining_queries(), 3);

        if revoke {
            grant.revoke();
            let image = files(&root);
            let withheld = inspect(&mut adapter);
            assert_eq!(
                native(&withheld),
                &Ok(ActorKnowledge::Withheld {
                    authority_required: "supervisor_inspection",
                })
            );
            assert_eq!(files(&root), image);
        } else {
            drop(supervisor);
            let image = files(&root);
            unknown(&inspect(&mut adapter));
            assert_eq!(grant.remaining_queries(), 3);
            assert_eq!(files(&root), image);
        }
        // Historical returned values remain data; they never let the closed
        // route disclose a newer owner or replace the first capture's evidence.
        assert_eq!(projected(&quiet).forecast(), Some(&quiet_forecast));
        assert_eq!(projected(&pending).forecast(), Some(&pending_forecast));
    }
}

#[test]
fn forecasted_attempt_pages_keep_one_original_lifetime_cut_after_a_real_terminal_stop() {
    let root = Directory::new();
    let count = MAX_INSPECTION_ATTEMPTS + 1;
    let (actor, mut supervisor, observer, proposal) = start(&root, count);
    for offset in 0..count {
        let request = 7001 + offset as u64;
        forecast(&mut supervisor, &observer, request, offset as u64 + 1);
        observe(&mut supervisor);
        let ticket = actor.submit(request, &proposal).unwrap();
        assert_eq!(actor.poll(&ticket), ActorKnowledge::Pending { request });
    }
    let (port, grant) = supervisor.inspection_port(4).unwrap();
    let mut adapter = tower(actor);
    adapter.set_inspection(Some(port)).unwrap();
    let image = files(&root);
    let first = read(&mut adapter, false, None);
    let initial = projected(&first);
    let basis = initial.basis();
    let summary = initial.summary();
    let original_forecast = initial.forecast().unwrap().clone();
    assert_eq!(original_forecast.prediction_jobs, count);
    assert_eq!(original_forecast.consistency.evidence.samples(), count);
    assert!(original_forecast.terminal_stop_incident.is_none());
    assert_eq!(summary.pending_attempts, count);
    assert_eq!(files(&root), image);
    let cursor = initial.continuation().unwrap().id();
    {
        let mut host = supervisor.host_mut().unwrap();
        let revision = host.revision();
        observer.unavailable(&mut host, revision).unwrap();
    }
    let image = files(&root);
    let last = read(&mut adapter, false, Some(cursor));
    let frozen = projected(&last);
    assert_eq!(frozen.basis(), basis);
    assert_eq!(frozen.summary(), summary);
    assert_eq!(frozen.forecast(), Some(&original_forecast));
    assert_eq!(frozen.offset(), MAX_INSPECTION_ATTEMPTS);
    assert_eq!(frozen.attempts().len(), 1);
    assert_eq!(frozen.attempts()[0].attempt, count as u64);
    assert_eq!(frozen.attempts()[0].stage, ActionState::Reviewing);
    assert!(frozen.enumeration_complete());
    assert_eq!(
        wire(&first, "fa.publication-situation/3"),
        wire(&last, "fa.publication-situation/3")
    );
    assert_eq!(files(&root), image);

    let fresh = read(&mut adapter, true, None);
    let current = projected(&fresh);
    assert!(current.basis().journal_revision > basis.journal_revision);
    assert_eq!(current.forecast().unwrap().prediction_jobs, count);
    assert_eq!(
        current.forecast().unwrap().consistency.evidence.samples(),
        count
    );
    assert!(current.forecast().unwrap().consistency.coverage_lost);
    assert!(current.summary().stop_recorded);
    assert_eq!(current.summary().pending_attempts, 0);
    assert_eq!(current.summary().terminal_attempts, count);
    let incident = current
        .forecast()
        .unwrap()
        .terminal_stop_incident
        .as_ref()
        .unwrap();
    assert_eq!(incident.receipt.as_ref().unwrap().cancelled().len(), count);
    let fresh_last = read(
        &mut adapter,
        true,
        Some(current.continuation().unwrap().id()),
    );
    assert_eq!(projected(&fresh_last).forecast(), current.forecast());
    assert_eq!(
        wire(&fresh, "fa.publication-situation/4"),
        wire(&fresh_last, "fa.publication-situation/4")
    );
    assert!(projected(&fresh_last).enumeration_complete());
    assert!(
        projected(&fresh)
            .attempts()
            .iter()
            .chain(projected(&fresh_last).attempts())
            .all(|attempt| attempt.stage == ActionState::Cancelled
                && attempt.external_request.is_some())
    );
    assert_eq!(grant.remaining_queries(), 0);
    assert_eq!(files(&root), image);
}
