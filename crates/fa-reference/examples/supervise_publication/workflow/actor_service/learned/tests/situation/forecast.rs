//! Real pre-review forecast histories through the existing read-only command.
//! Fixture probabilities test evidence/containment, never statistical calibration.
use super::super::super::prediction;
use super::*;
use fa_reference::action::consequence::activation::consistency::LIKELIHOOD_WORDS;
use fa_reference::action::consequence::oversight::consistency::ConsistencyStopCause;

fn selected(report: &Json) -> &Json {
    field(report, &["knowledge", "value", "forecast"])
}

fn optional(value: &Json, expected: Option<impl ToString>) {
    match expected {
        Some(expected) => assert_eq!(value.as_str().unwrap(), expected.to_string()),
        None => assert!(matches!(value, Json::Null)),
    }
}

pub(super) fn assert_evidence(report: &Json, host: &FileOversight) {
    let forecast = selected(report);
    let snapshot = host.action_consistency_snapshot().unwrap();
    let evidence = field(forecast, &["evidence"]);
    assert_eq!(
        field(forecast, &["journal_revision"]).as_str().unwrap(),
        snapshot.journal_revision.to_string()
    );
    assert_eq!(
        field(evidence, &["samples"]).as_str().unwrap(),
        snapshot.evidence.samples().to_string()
    );
    assert_eq!(
        field(evidence, &["lifetime_alpha", "numerator"])
            .as_str()
            .unwrap(),
        snapshot.evidence.alpha().numerator().to_string()
    );
    assert_eq!(
        field(evidence, &["lifetime_alpha", "denominator"])
            .as_str()
            .unwrap(),
        snapshot.evidence.alpha().denominator().to_string()
    );
    assert_eq!(
        field(evidence, &["calibration"]).as_str(),
        Some("not_established")
    );
    optional(
        field(evidence, &["first_crossing"]),
        snapshot.evidence.first_crossing(),
    );
    optional(
        field(forecast, &["pending_attempt"]),
        snapshot.pending_attempt,
    );
    optional(
        field(forecast, &["pending_request"]),
        host.pending_forecast_request().unwrap(),
    );
    assert_eq!(
        field(forecast, &["coverage_lost"]).as_bool(),
        Some(snapshot.coverage_lost)
    );
    let ratio = field(evidence, &["likelihood_ratio"]);
    assert_eq!(
        field(ratio, &["encoding"]).as_str(),
        Some("little_endian_u64_words")
    );
    for (name, expected) in [
        ("numerator", snapshot.evidence.numerator_words()),
        ("denominator", snapshot.evidence.denominator_words()),
    ] {
        let actual = field(ratio, &[name]).as_array().unwrap();
        assert_eq!(actual.len(), LIKELIHOOD_WORDS);
        let words: Vec<_> = actual
            .iter()
            .map(|word| word.as_str().unwrap().parse::<u64>().unwrap())
            .collect();
        assert_eq!(words.as_slice(), expected.as_slice());
    }
}

fn install(root: &Root, recipe: &Path, owned: bool, stopping: bool) -> PathBuf {
    let path = super::super::forecast::install(root, recipe, owned, 60_000);
    let policy = if stopping {
        r#"{"id":91,"generation":1,"operation":9001}"#
    } else {
        "null"
    };
    let text = fs::read_to_string(&path).unwrap().replacen(
        r#""schema":"fa.learned-forecast/1""#,
        &format!(r#""schema":"fa.learned-forecast/3","reset":"disabled","terminal_stop":{policy}"#),
        1,
    );
    fs::write(&path, text).unwrap();
    path
}

fn start(
    config: &Config,
    loaded: &Loaded,
) -> (
    FileHumanReviewer,
    prediction::Session,
    FileSupervisedDriver,
    Wire,
) {
    let (host, human, observer, _identity) = recovery::create_selected(config, loaded).unwrap();
    let prediction = prediction::Session::new(loaded.request, observer.unwrap());
    let (actor, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    (
        human,
        prediction,
        FileSupervisedDriver::new(supervisor),
        ActorWire::new(actor),
    )
}

fn read(root: &Root, config: &Config, recipe: &Path, host: &FileOversight) -> Json {
    let config_path = config_file(root, config);
    let anchor = host.history_anchor().unwrap();
    let anchor_path = save_anchor(root, &anchor);
    let state = host.inspect();
    let numerical = host.learned_generation_inspection().unwrap();
    let consistency = host.action_consistency_snapshot().unwrap();
    let incident = host.consistency_stop_incident().unwrap().cloned();
    let original = files(config);
    let reads = config.source.status().read_attempts;
    let mut out = Vec::new();
    crate::situation::command(&args(&config_path, recipe, Some(&anchor_path)), &mut out).unwrap();
    report_matches(&out, host, Some(anchor.revision()));
    assert_eq!(host.inspect(), state);
    assert_eq!(host.learned_generation_inspection().unwrap(), numerical);
    assert_eq!(host.action_consistency_snapshot().unwrap(), consistency);
    assert_eq!(host.consistency_stop_incident().unwrap(), incident.as_ref());
    assert_eq!(config.source.status().read_attempts, reads);
    assert_eq!(files(config), original);
    parsed(&out)
}

#[test]
fn original_raw_and_owned_pending_forecasts_are_visible_without_a_review_round_or_new_job() {
    for owned in [false, true] {
        let root = Root::new();
        let mut config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        install(&root, &recipe_path, owned, true);
        evidence(&root, &config, 1, true, false);
        let loaded = recipe::load(&recipe_path, &config, true).unwrap();
        let (human, mut prediction, mut driver, mut wire) = start(&config, &loaded);
        {
            let host = driver.supervisor().host().unwrap();
            let report = read(&root, &config, &recipe_path, &host);
            let forecast = selected(&report);
            assert_eq!(field(forecast, &["prediction_jobs"]).as_str(), Some("0"));
            assert_eq!(field(forecast, &["max_predictions"]).as_str(), Some("8"));
            assert_eq!(
                field(forecast, &["evidence", "samples"]).as_str(),
                Some("0")
            );
            assert!(matches!(field(forecast, &["pending_request"]), Json::Null));
            assert!(matches!(
                field(forecast, &["terminal_stop_incident"]),
                Json::Null
            ));
            assert_eq!(
                field(forecast, &["terminal_stop_policy", "operation"]).as_str(),
                Some("9001")
            );
        }
        let initial = driver
            .supervisor()
            .host()
            .unwrap()
            .history_anchor()
            .unwrap();
        let deadline = deadline();
        let mut control = Control::new(&config, 1, None).unwrap();
        assert!(
            generate_selected(
                &mut driver,
                &human,
                &mut config,
                &mut control,
                &deadline,
                &mut || ElapsedTick(1000),
                Some(&mut prediction)
            )
            .unwrap()
        );
        {
            let host = driver.supervisor().host().unwrap();
            let report = read(&root, &config, &recipe_path, &host);
            let forecast = selected(&report);
            assert_eq!(field(forecast, &["prediction_jobs"]).as_str(), Some("1"));
            assert_eq!(field(forecast, &["pending_request"]).as_str(), Some("1"));
            assert_eq!(field(forecast, &["pending_attempt"]).as_str(), Some("1"));
            assert_eq!(
                field(forecast, &["evidence", "samples"]).as_str(),
                Some("0")
            );
            assert_eq!(
                field(forecast, &["event_domain", "kind"]).as_str(),
                Some("stream_message_prefix")
            );
            assert_eq!(
                field(forecast, &["event_domain", "stream", "id"])
                    .as_str()
                    .unwrap(),
                loaded.stream.id().to_string()
            );
            assert_eq!(
                field(&report, &["knowledge", "value", "summary", "attempts"]).as_str(),
                Some("0")
            );
            let mut command = args(
                &config_file(&root, &config),
                &recipe_path,
                Some(&save_anchor(&root, &initial)),
            );
            *command
                .iter_mut()
                .find(|arg| arg.as_str() == "--history-anchor")
                .unwrap() = "--changes-since".into();
            let original = files(&config);
            let mut output = Vec::new();
            crate::situation::command(&command, &mut output).unwrap();
            let delta = parsed(&output);
            assert_eq!(
                field(&delta, &["schema"]).as_str(),
                Some("fa.publication-situation-changes/2")
            );
            let value = field(&delta, &["knowledge", "value"]);
            assert_eq!(field(value, &["changed_attempts"]).as_str(), Some("0"));
            assert_eq!(
                field(value, &["forecasts", "before", "prediction_jobs"]).as_str(),
                Some("0")
            );
            assert_eq!(field(value, &["forecasts", "after"]), forecast);
            let fleet_path = root.0.join("forecast-changes-fleet.json");
            fs::write(&fleet_path, format!(r#"{{"schema":"fa.publication-situation-fleet/2","mode":"changes_since_anchors","runtime_ms":60000,"input_bytes":268435456,"journal_bytes":268435456,"output_bytes":4194304,"replay_events":65536,"page_size":1,"members":[{{"id":1,"config":"{}","learned_recipe":"{}","history_anchor":"{}"}}]}}"#,
                config_file(&root, &config).display(), recipe_path.display(),
                save_anchor(&root, &initial).display())).unwrap();
            let fleet_command = vec![
                "situation".into(),
                "--fleet".into(),
                fleet_path.to_str().unwrap().into(),
            ];
            output.clear();
            crate::situation::command(&fleet_command, &mut output).unwrap();
            let fleet = parsed(&output);
            assert_eq!(
                field(&fleet, &["schema"]).as_str(),
                Some("fa.publication-situation-fleet-changes-page/1")
            );
            assert_eq!(field(&fleet, &["all_members_known"]).as_bool(), Some(true));
            assert_eq!(
                field(&fleet, &["enumeration_complete"]).as_bool(),
                Some(true)
            );
            assert_eq!(field(&fleet, &["changes"]), &delta);
            assert_eq!(files(&config), original);
            assert!(host.learned_sidecar_outcome(loaded.rounds[0]).is_err());
        }
        submit(
            &mut driver,
            &mut wire,
            &mut config,
            &loaded,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
        let host = driver.supervisor().host().unwrap();
        let report = read(&root, &config, &recipe_path, &host);
        let forecast = selected(&report);
        assert_eq!(field(forecast, &["prediction_jobs"]).as_str(), Some("1"));
        assert_eq!(
            field(forecast, &["evidence", "samples"]).as_str(),
            Some("1")
        );
        assert!(matches!(field(forecast, &["pending_request"]), Json::Null));
        assert!(matches!(
            field(forecast, &["terminal_stop_incident"]),
            Json::Null
        ));
        assert_eq!(
            field(&report, &["knowledge", "value", "summary", "executions"]).as_str(),
            Some("0")
        );
        assert!(host.learned_sidecar_outcome(loaded.rounds[0]).is_err());
    }
}

#[test]
fn original_first_sample_stop_is_reported_before_a_congress_and_wrong_policy_prints_nothing() {
    for owned in [false, true] {
        let root = Root::new();
        let mut config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        let forecast_path = install(&root, &recipe_path, owned, true);
        // Every registered class uses the predeclared factor 32768/256 = 128,
        // crossing alpha=1/100 on the first original A. This is not calibration.
        let forecast_text = fs::read_to_string(&forecast_path)
            .unwrap()
            .replace(r#""null":32768"#, r#""null":256"#);
        fs::write(&forecast_path, &forecast_text).unwrap();
        evidence(&root, &config, 1, true, false);
        let loaded = recipe::load(&recipe_path, &config, true).unwrap();
        let (human, mut prediction, mut driver, mut wire) = start(&config, &loaded);
        let deadline = deadline();
        let mut control = Control::new(&config, 1, None).unwrap();
        assert!(
            generate_selected(
                &mut driver,
                &human,
                &mut config,
                &mut control,
                &deadline,
                &mut || ElapsedTick(1000),
                Some(&mut prediction)
            )
            .unwrap()
        );
        submit(
            &mut driver,
            &mut wire,
            &mut config,
            &loaded,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
        let host = driver.supervisor().host().unwrap();
        assert_eq!(
            host.consistency_stop_incident().unwrap().unwrap().cause,
            ConsistencyStopCause::ThresholdCrossed { first_sample: 1 }
        );
        assert!(host.learned_sidecar_outcome(loaded.rounds[0]).is_err());
        for name in [
            "evidence.json",
            "native-roster.json",
            "helper-model.json",
            "helper-weights.safetensors",
        ] {
            fs::remove_file(root.0.join(name)).unwrap();
        }
        let report = read(&root, &config, &recipe_path, &host);
        let forecast = selected(&report);
        assert_eq!(
            field(forecast, &["evidence", "first_crossing"]).as_str(),
            Some("1")
        );
        assert_eq!(field(forecast, &["coverage_lost"]).as_bool(), Some(false));
        let incident = field(forecast, &["terminal_stop_incident"]);
        assert_eq!(
            field(incident, &["cause", "kind"]).as_str(),
            Some("threshold_crossed")
        );
        assert_eq!(
            field(incident, &["cause", "first_sample"]).as_str(),
            Some("1")
        );
        assert_eq!(field(incident, &["observed_samples"]).as_str(), Some("1"));
        assert_eq!(field(incident, &["prediction_jobs"]).as_str(), Some("1"));
        assert!(matches!(field(incident, &["last_stop_error"]), Json::Null));
        let receipt = field(incident, &["receipt"]);
        let native = host.inspect().stop.unwrap();
        assert_eq!(field(receipt, &["operation"]).as_str(), Some("9001"));
        assert_eq!(
            field(receipt, &["control_sequence"]).as_str().unwrap(),
            native.control_sequence().to_string()
        );
        assert_eq!(
            field(receipt, &["cancelled_attempts"]).as_str().unwrap(),
            native.cancelled().len().to_string()
        );
        assert_eq!(
            field(receipt, &["refunded_units"]).as_str().unwrap(),
            native.refunded_units().to_string()
        );
        assert_eq!(
            field(&report, &["knowledge", "value", "summary", "stop_recorded"]).as_bool(),
            Some(true)
        );
        assert_eq!(
            field(&report, &["knowledge", "value", "summary", "attempts"]).as_str(),
            Some("0")
        );
        let original = files(&config);
        let config_path = config_file(&root, &config);
        let anchor = save_anchor(&root, &host.history_anchor().unwrap());
        fs::write(
            &forecast_path,
            forecast_text.replace(r#""operation":9001"#, r#""operation":9002"#),
        )
        .unwrap();
        let mut refused = Vec::new();
        assert!(
            crate::situation::command(
                &args(&config_path, &recipe_path, Some(&anchor)),
                &mut refused
            )
            .is_err()
        );
        assert!(refused.is_empty());
        assert_eq!(files(&config), original);
        fs::write(&forecast_path, forecast_text).unwrap();
        assert_eq!(read(&root, &config, &recipe_path, &host), report);
    }
}

#[test]
fn owned_coverage_failure_is_reported_without_a_draw_sample_attempt_or_invented_stop() {
    for stopping in [false, true] {
        let root = Root::new();
        let mut config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        let forecast_path = install(&root, &recipe_path, true, stopping);
        let text = fs::read_to_string(&forecast_path).unwrap();
        fs::write(
            &forecast_path,
            text.replacen(r#""encoded_bytes":1048576"#, r#""encoded_bytes":0"#, 1),
        )
        .unwrap();
        evidence(&root, &config, 1, true, false);
        let loaded = recipe::load(&recipe_path, &config, true).unwrap();
        let (human, mut prediction, mut driver, _) = start(&config, &loaded);
        let deadline = deadline();
        let mut control = Control::new(&config, 1, None).unwrap();
        assert!(
            generate_selected(
                &mut driver,
                &human,
                &mut config,
                &mut control,
                &deadline,
                &mut || ElapsedTick(1000),
                Some(&mut prediction)
            )
            .unwrap_err()
            .starts_with("original owned learned forecast is inconclusive:")
        );
        let host = driver.supervisor().host().unwrap();
        assert_eq!(
            host.learned_generation_inspection()
                .unwrap()
                .numerical
                .sampled_draws,
            0
        );
        assert!(host.learned_sidecar_outcome(loaded.rounds[0]).is_err());
        let report = read(&root, &config, &recipe_path, &host);
        let forecast = selected(&report);
        assert_eq!(
            field(forecast, &["evidence", "samples"]).as_str(),
            Some("0")
        );
        assert_eq!(field(forecast, &["coverage_lost"]).as_bool(), Some(true));
        assert_eq!(field(forecast, &["prediction_jobs"]).as_str(), Some("1"));
        assert_eq!(field(forecast, &["max_predictions"]).as_str(), Some("8"));
        assert!(matches!(
            field(forecast, &["evidence", "first_crossing"]),
            Json::Null
        ));
        assert!(matches!(field(forecast, &["pending_request"]), Json::Null));
        assert_eq!(
            field(&report, &["knowledge", "value", "summary", "attempts"]).as_str(),
            Some("0")
        );
        assert_eq!(
            field(&report, &["knowledge", "value", "summary", "executions"]).as_str(),
            Some("0")
        );
        assert_eq!(
            field(&report, &["knowledge", "value", "summary", "stop_recorded"]).as_bool(),
            Some(stopping)
        );
        if stopping {
            let incident = field(forecast, &["terminal_stop_incident"]);
            assert_eq!(
                field(incident, &["cause", "kind"]).as_str(),
                Some("coverage_lost")
            );
            assert_eq!(field(incident, &["observed_samples"]).as_str(), Some("0"));
            assert_eq!(
                field(incident, &["receipt", "operation"]).as_str(),
                Some("9001")
            );
        } else {
            assert!(matches!(
                field(forecast, &["terminal_stop_policy"]),
                Json::Null
            ));
            assert!(matches!(
                field(forecast, &["terminal_stop_incident"]),
                Json::Null
            ));
        }
    }
}
