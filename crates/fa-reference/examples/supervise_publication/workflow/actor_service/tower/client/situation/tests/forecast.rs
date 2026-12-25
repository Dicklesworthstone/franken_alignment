//! Actual original forecast owners over the authenticated situation connection.
//! Modified copies test wire validation, not canonical history or calibration.
use super::*;
use fa_reference::action::consequence::activation::consistency::{
    BinaryForecast, ErrorBudget, ForecastRegistration, LIKELIHOOD_WORDS,
};
use fa_reference::action::consequence::activation::{CaptureProfile, FrameIdentity, SourceFrame};
use fa_reference::action::consequence::delivery::StopRequest;
use fa_reference::action::consequence::delivery::persistent::observed::consistency::{
    FileConsistencyConfig, FileConsistencyObserver, FileConsistencyParameters,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::FileInspectionPage;
use fa_reference::action::consequence::oversight::consistency::{
    ConsistencyStopCause, ConsistencyStopPolicy,
};

fn capture_profile() -> CaptureProfile {
    CaptureProfile {
        tenant: 1,
        model: 9,
        model_generation: 1,
        tap: 4,
        layout_generation: 1,
    }
}

fn fixture(attempts: u64, queries: usize) -> (Fixture, FileConsistencyObserver) {
    let storage = native::Directory::new();
    let mut profile = native::profile();
    profile.delivery.max_attempts = 64;
    let (mut host, _reviewer) = FileOversight::create(storage.store(), profile).unwrap();
    let neutral = BinaryForecast::new(32_768, 32_768).unwrap();
    let prediction = FileConsistencyConfig::new(FileConsistencyParameters {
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
        max_predictions: 32,
        max_prediction_age_ticks: 10,
    })
    .unwrap()
    .with_terminal_stop(ConsistencyStopPolicy::new(11, 12, 7000).unwrap())
    .unwrap();
    let observer = host
        .enable_action_consistency(host.revision(), prediction)
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let proposal = native::proposal(&native::oversight::spec(&host, b"published"));
    let (actor, mut supervisor) = host.into_actor_gateway();
    for index in 0..attempts {
        forecast(&mut supervisor, &observer, 1001 + index, index + 1);
        native::observe(&mut supervisor);
        actor.submit(1001 + index, &proposal).unwrap();
    }
    let mut tower =
        PublicationTower::new(mount(), actor.clone(), PublicationLimits::default()).unwrap();
    let (inspection, grant) = supervisor.inspection_port(queries).unwrap();
    tower.set_inspection(Some(inspection)).unwrap();
    (
        Fixture {
            supervisor: Some(supervisor),
            actor,
            proposal,
            tower,
            grant: Some(grant),
            _storage: storage,
        },
        observer,
    )
}

fn forecast(
    supervisor: &mut native::Supervisor,
    observer: &FileConsistencyObserver,
    request: u64,
    sequence: u64,
) {
    let mut host = supervisor.host_mut().unwrap();
    let frame = SourceFrame::capture(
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
        .forecast_request(&mut host, revision, request, actor, &frame)
        .unwrap()
        .unwrap();
}

fn selected_request(page: usize, cursor: Option<u64>, links: bool) -> TowerRequest {
    let mut selected = request(page, cursor);
    if links {
        selected.arguments = ReadArguments::SituationLinks { cursor };
    }
    selected
}

fn selected_args(profile: &Path, max_pages: usize, links: bool) -> Vec<String> {
    let mut selected = args(profile, max_pages);
    if links {
        selected.push("--request-links".into());
    }
    selected
}

fn capture(max_pages: usize, links: bool) -> Capture {
    let selected = Capture::new(native::profile().delivery.scope, max_pages);
    if links {
        selected.with_request_links(mount())
    } else {
        selected
    }
}

fn page(response: &PublicationResponse) -> &FileInspectionPage {
    match &response.result {
        PublicationResult::Situation(Ok(Knowledge::Known { value, .. })) => value,
        PublicationResult::SituationLinks(linked) => match linked.native() {
            Ok(Knowledge::Known { value, .. }) => value,
            other => panic!("original Known linked forecast page: {other:?}"),
        },
        other => panic!("original Known forecast page: {other:?}"),
    }
}

fn checked(fixture: &mut Fixture, selected: &TowerRequest) -> (PublicationResponse, Json) {
    let response = fixture.reply(encode_request(selected).unwrap().as_bytes());
    let parsed = parse_response(response.to_json().unwrap().as_bytes(), selected).unwrap();
    (response, parsed)
}

fn at<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter()
        .fold(value, |value, name| value.get(name).unwrap())
}

fn at_mut<'a>(value: &'a mut Json, path: &[&str]) -> &'a mut Json {
    let mut selected = value;
    for field in path {
        let Json::Object(object) = selected else {
            panic!("object at {field}")
        };
        selected = object.get_mut(*field).unwrap();
    }
    selected
}

fn forecast_mut(value: &mut Json) -> &mut Json {
    at_mut(
        value,
        &["result", "value", "knowledge", "value", "forecast"],
    )
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Configured,
    Pending,
    CoverageLost,
    EarlierStop,
}

fn phase(fixture: &mut Fixture, observer: &FileConsistencyObserver, selected: Phase) {
    let supervisor = fixture.supervisor.as_mut().unwrap();
    if matches!(selected, Phase::Pending) {
        forecast(supervisor, observer, 1001, 1);
    }
    if matches!(selected, Phase::CoverageLost | Phase::EarlierStop) {
        let mut host = supervisor.host_mut().unwrap();
        if matches!(selected, Phase::EarlierStop) {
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
}

#[test]
fn authenticated_plain_and_linked_forecast_pages_report_pending_and_coverage_before_any_attempt() {
    for links in [false, true] {
        for selected in [
            Phase::Configured,
            Phase::Pending,
            Phase::CoverageLost,
            Phase::EarlierStop,
        ] {
            let root = Directory::new();
            let profile = root.settings(credentials().pid(), 1);
            let listener = UnixListener::bind(root.socket()).unwrap();
            let server = std::thread::spawn(move || {
                let (mut fixture, observer) = fixture(0, 1);
                phase(&mut fixture, &observer, selected);
                let before = fixture
                    .supervisor
                    .as_ref()
                    .unwrap()
                    .host()
                    .unwrap()
                    .action_consistency_snapshot()
                    .unwrap();
                let mut socket = bounded_socket(&listener);
                let document = read_document(&mut socket);
                assert_eq!(
                    decode_request(&document).unwrap(),
                    selected_request(1, None, links)
                );
                let response = fixture.reply(&document);
                let page = page(&response);
                assert_eq!(page.summary().attempts, 0);
                assert!(page.enumeration_complete());
                let forecast = page.forecast().unwrap();
                assert_eq!(forecast.consistency, before);
                assert_eq!(forecast.max_predictions, 32);
                assert_eq!(forecast.consistency.evidence.samples(), 0);
                match selected {
                    Phase::Configured => {
                        assert_eq!(forecast.prediction_jobs, 0);
                        assert_eq!(forecast.pending_request, None);
                        assert!(forecast.terminal_stop_incident.is_none());
                    }
                    Phase::Pending => {
                        assert_eq!(forecast.prediction_jobs, 1);
                        assert_eq!(forecast.pending_request, Some(1001));
                        assert_eq!(forecast.consistency.pending_attempt, Some(1));
                        assert!(forecast.terminal_stop_incident.is_none());
                    }
                    Phase::CoverageLost | Phase::EarlierStop => {
                        assert_eq!(forecast.prediction_jobs, 0);
                        assert!(forecast.consistency.coverage_lost);
                        assert!(forecast.consistency.evidence.first_crossing().is_none());
                        let incident = forecast.terminal_stop_incident.as_ref().unwrap();
                        assert_eq!(incident.cause, ConsistencyStopCause::CoverageLost);
                        assert_eq!(incident.policy.operation(), 7000);
                        assert_eq!(
                            incident.receipt.as_ref().unwrap().request().operation,
                            if matches!(selected, Phase::EarlierStop) {
                                9000
                            } else {
                                7000
                            }
                        );
                    }
                }
                let original = response.to_json().unwrap();
                assert!(original.contains(if links {
                    "\"schema\":\"fa.publication-situation/4\""
                } else {
                    "\"schema\":\"fa.publication-situation/3\""
                }));
                send(&mut socket, &original);
                disconnected(&mut socket, &listener);
                assert_eq!(fixture.remaining(), 0);
                assert_eq!(
                    fixture
                        .supervisor
                        .as_ref()
                        .unwrap()
                        .host()
                        .unwrap()
                        .action_consistency_snapshot()
                        .unwrap(),
                    before
                );
                original
            });
            let mut output = Vec::new();
            crate::command_with_output(selected_args(&profile, 1, links), &mut output).unwrap();
            assert_eq!(
                output,
                (server.join().unwrap() + "\n").as_bytes(),
                "{links}: {selected:?}"
            );
            assert_eq!(emitted(&output).len(), 1);
        }
    }
}

#[test]
fn exact_forecast_schema_counters_basis_and_limb_representation_are_required_before_acceptance() {
    for links in [false, true] {
        let (mut fixture, _observer) = fixture(0, 1);
        let (_response, original) = checked(&mut fixture, &selected_request(1, None, links));
        assert!(matches!(
            capture(1, links).accept(&original),
            Ok(Progress::Complete)
        ));
        for (path, replacement) in [
            (vec!["journal_revision"], Json::String("0".into())),
            (vec!["prediction_jobs"], Json::String("33".into())),
            (vec!["max_predictions"], Json::String("513".into())),
            (vec!["max_predictions"], Json::String("0".into())),
            (vec!["pending_request"], Json::String("0".into())),
            (vec!["evidence", "samples"], Json::String("1".into())),
            (vec!["evidence", "first_crossing"], Json::String("1".into())),
            (
                vec!["evidence", "lifetime_alpha", "numerator"],
                Json::String("0".into()),
            ),
            (
                vec!["evidence", "lifetime_alpha", "denominator"],
                Json::String("1".into()),
            ),
            (
                vec!["evidence", "calibration"],
                Json::String("established".into()),
            ),
            (
                vec!["evidence", "likelihood_ratio", "encoding"],
                Json::String("floating_point".into()),
            ),
            (
                vec!["terminal_stop_policy", "operation"],
                Json::String("0".into()),
            ),
        ] {
            let mut damaged = original.clone();
            *at_mut(forecast_mut(&mut damaged), &path) = replacement;
            let mut reader = capture(1, links);
            assert!(reader.accept(&damaged).is_err(), "{links}: {path:?}");
            assert!(
                matches!(reader.accept(&original), Ok(Progress::Complete)),
                "refused forecast mutated reader state: {path:?}"
            );
        }
        for length in [LIKELIHOOD_WORDS - 1, LIKELIHOOD_WORDS + 1] {
            let mut damaged = original.clone();
            *at_mut(
                forecast_mut(&mut damaged),
                &["evidence", "likelihood_ratio", "numerator"],
            ) = Json::Array(vec![Json::String("1".into()); length]);
            assert!(capture(1, links).accept(&damaged).is_err(), "{length}");
        }
        for replacement in [
            parse("1"),
            Json::String("01".into()),
            Json::String("18446744073709551616".into()),
            Json::String("-1".into()),
        ] {
            let mut damaged = original.clone();
            let Json::Array(words) = at_mut(
                forecast_mut(&mut damaged),
                &["evidence", "likelihood_ratio", "numerator"],
            ) else {
                panic!("limbs")
            };
            words[0] = replacement;
            assert!(capture(1, links).accept(&damaged).is_err());
        }
        let mut zero = original.clone();
        *at_mut(
            forecast_mut(&mut zero),
            &["evidence", "likelihood_ratio", "denominator"],
        ) = Json::Array(vec![Json::String("0".into()); LIKELIHOOD_WORDS]);
        assert!(capture(1, links).accept(&zero).is_err());
        for path in [
            vec![],
            vec!["evidence"],
            vec!["event_domain"],
            vec!["terminal_stop_policy"],
        ] {
            let mut damaged = original.clone();
            let Json::Object(fields) = at_mut(forecast_mut(&mut damaged), &path) else {
                panic!("fields")
            };
            fields.insert("permit".into(), Json::Bool(true));
            assert!(
                capture(1, links).accept(&damaged).is_err(),
                "extra {path:?}"
            );
        }
        let mut downgrade = original;
        *at_mut(&mut downgrade, &["result", "value", "schema"]) = Json::String(
            if links {
                "fa.publication-situation/2"
            } else {
                "fa.publication-situation/1"
            }
            .into(),
        );
        assert!(capture(1, links).accept(&downgrade).is_err());
    }
}

#[test]
fn single_cut_forecasts_check_exact_likelihood_and_latched_crossing_before_output() {
    for links in [false, true] {
        for attempts in [0, 1] {
            let (mut fixture, _observer) = fixture(attempts, 1);
            let (_, original) = checked(&mut fixture, &selected_request(1, None, links));
            let mut reader = capture(1, links);
            for (limb, value) in [(0, if attempts == 0 { "2" } else { "65536" }), (1, "1")] {
                let mut damaged = original.clone();
                let Json::Array(words) = at_mut(
                    forecast_mut(&mut damaged),
                    &["evidence", "likelihood_ratio", "numerator"],
                ) else {
                    panic!("limbs")
                };
                words[limb] = Json::String(value.into());
                assert!(reader.accept(&damaged).is_err());
            }
            if attempts == 1 {
                // Original one-sample evidence is neutral. Changing the denominator
                // from 32768 to 8192 puts it exactly at the 1/alpha threshold.
                let mut hidden_crossing = original.clone();
                let Json::Array(words) = at_mut(
                    forecast_mut(&mut hidden_crossing),
                    &["evidence", "likelihood_ratio", "denominator"],
                ) else {
                    panic!("limbs")
                };
                words[0] = Json::String("8192".into());
                assert!(reader.accept(&hidden_crossing).is_err());
                let mut fabricated_crossing = original.clone();
                *at_mut(
                    forecast_mut(&mut fabricated_crossing),
                    &["evidence", "first_crossing"],
                ) = Json::String("1".into());
                assert!(reader.accept(&fabricated_crossing).is_err());
            }
            assert!(matches!(reader.accept(&original), Ok(Progress::Complete)));
        }
    }
}

#[test]
fn changed_forecast_cannot_join_an_unchanged_basis_summary_or_poison_the_original_cursor() {
    for links in [false, true] {
        let (mut fixture, _observer) = fixture(17, 2);
        let (first_response, first) = checked(&mut fixture, &selected_request(1, None, links));
        let cursor = page(&first_response).continuation().unwrap().id();
        let (_second_response, second) =
            checked(&mut fixture, &selected_request(2, Some(cursor), links));
        let mut reader = capture(2, links);
        assert!(matches!(reader.accept(&first), Ok(Progress::Continue(value)) if value == cursor));
        let mut damaged = second.clone();
        // Locally well-formed: 17 samples and 18 admitted jobs fit the cap32.
        // The exact immutable forecast still belongs to the FIRST capture.
        *at_mut(forecast_mut(&mut damaged), &["prediction_jobs"]) = Json::String("18".into());
        for path in [
            vec!["result", "value", "knowledge", "basis"],
            vec!["result", "value", "knowledge", "value", "summary"],
        ] {
            assert_eq!(at(&damaged, &path), at(&first, &path));
        }
        assert!(reader.accept(&damaged).is_err());
        assert!(matches!(reader.accept(&second), Ok(Progress::Complete)));
        assert_eq!(fixture.remaining(), 0);
    }
}

#[test]
fn changed_second_forecast_is_never_printed_or_followed_over_the_authenticated_connection() {
    for links in [false, true] {
        let root = Directory::new();
        let profile = root.settings(credentials().pid(), 4);
        let listener = UnixListener::bind(root.socket()).unwrap();
        let server = std::thread::spawn(move || {
            let (mut fixture, _observer) = fixture(17, 4);
            let mut socket = bounded_socket(&listener);
            let first_document = read_document(&mut socket);
            assert_eq!(
                decode_request(&first_document).unwrap(),
                selected_request(1, None, links)
            );
            let first = fixture.reply(&first_document);
            let cursor = page(&first).continuation().unwrap().id();
            let first = first.to_json().unwrap();
            send(&mut socket, &first);
            let second_document = read_document(&mut socket);
            assert_eq!(
                decode_request(&second_document).unwrap(),
                selected_request(2, Some(cursor), links)
            );
            let second = fixture.reply(&second_document).to_json().unwrap();
            let damaged = replace_once(
                &second,
                "\"prediction_jobs\":\"17\"",
                "\"prediction_jobs\":\"18\"",
            );
            send(&mut socket, &damaged);
            disconnected(&mut socket, &listener);
            assert_eq!(fixture.remaining(), 2);
            first
        });
        let mut output = Vec::new();
        assert!(
            command(&selected_args(&profile, 4, links), &mut output)
                .unwrap_err()
                .contains("invalid")
        );
        assert_eq!(output, (server.join().unwrap() + "\n").as_bytes());
        assert_eq!(emitted(&output).len(), 1);
    }
}

#[test]
fn coverage_incident_preserves_its_own_observed_jobs_and_loss_at_the_trigger() {
    for links in [false, true] {
        let (mut fixture, observer) = fixture(1, 1);
        phase(&mut fixture, &observer, Phase::CoverageLost);
        let (_, original) = checked(&mut fixture, &selected_request(1, None, links));
        let incident = at(
            &original,
            &[
                "result",
                "value",
                "knowledge",
                "value",
                "forecast",
                "terminal_stop_incident",
            ],
        );
        assert_eq!(
            at(incident, &["cause", "kind"]).as_str(),
            Some("coverage_lost")
        );
        assert_eq!(at(incident, &["observed_samples"]).as_str(), Some("1"));
        assert_eq!(at(incident, &["prediction_jobs"]).as_str(), Some("1"));
        for (path, replacement) in [
            (vec!["coverage_lost"], Json::Bool(false)),
            (
                vec!["terminal_stop_incident", "last_stop_error"],
                Json::String("stale".into()),
            ),
            (vec!["terminal_stop_incident", "receipt"], Json::Null),
        ] {
            let mut changed = original.clone();
            *at_mut(forecast_mut(&mut changed), &path) = replacement;
            let mut reader = capture(1, links);
            assert!(
                reader.accept(&changed).is_err(),
                "accepted changed {path:?}"
            );
            assert!(matches!(reader.accept(&original), Ok(Progress::Complete)));
        }
        for (field, replacement) in [
            ("coverage_lost", Json::Bool(false)),
            ("prediction_jobs", Json::String("0".into())),
        ] {
            let mut changed = original.clone();
            *at_mut(
                forecast_mut(&mut changed),
                &["terminal_stop_incident", field],
            ) = replacement;
            let mut reader = capture(1, links);
            assert!(reader.accept(&changed).is_err(), "accepted changed {field}");
            assert!(matches!(reader.accept(&original), Ok(Progress::Complete)));
        }
    }
}

#[test]
fn incident_receipt_must_fit_its_enclosing_cut_after_an_exact_stop_retry() {
    for links in [false, true] {
        let (mut fixture, observer) = fixture(0, 1);
        phase(&mut fixture, &observer, Phase::EarlierStop);
        {
            let mut host = fixture.supervisor.as_mut().unwrap().host_mut().unwrap();
            let receipt = host.inspect().stop.unwrap();
            let revision = host.revision();
            assert_eq!(
                host.request_stop(revision, receipt.request()).unwrap(),
                receipt
            );
        }
        let (_, original) = checked(&mut fixture, &selected_request(1, None, links));
        let mut reader = capture(1, links);
        let knowledge = &["result", "value", "knowledge"];
        for path in [
            vec!["basis", "control_sequence"],
            vec!["value", "summary", "dispatcher_epoch"],
            vec!["value", "summary", "policy_epoch"],
            vec!["value", "summary", "stop_recorded"],
        ] {
            let mut changed = original.clone();
            *at_mut(at_mut(&mut changed, knowledge), &path) =
                if path.last() == Some(&"stop_recorded") {
                    Json::Bool(false)
                } else {
                    Json::String("0".into())
                };
            assert!(reader.accept(&changed).is_err(), "accepted {path:?}");
        }
        for field in ["expected_control_sequence", "expected_authority_epoch"] {
            let mut changed = original.clone();
            *at_mut(
                forecast_mut(&mut changed),
                &["terminal_stop_incident", "receipt", field],
            ) = Json::String(u64::MAX.to_string());
            assert!(reader.accept(&changed).is_err(), "accepted {field}");
        }
        assert!(matches!(reader.accept(&original), Ok(Progress::Complete)));

        // A receipt is historical. Model a later cut for the wire check; the
        // original Stop and operation can persist when recovery raises epochs.
        let mut later = original.clone();
        for path in [
            vec!["basis", "control_sequence"],
            vec!["value", "summary", "dispatcher_epoch"],
            vec!["value", "summary", "policy_epoch"],
        ] {
            let counter = at_mut(at_mut(&mut later, knowledge), &path);
            *counter = Json::String((number(counter).unwrap() + 1).to_string());
        }
        assert!(matches!(
            capture(1, links).accept(&later),
            Ok(Progress::Complete)
        ));
    }
}
