//! Explicit terminal forecast policy reaches the original live learned owner.
//! Synthetic probabilities exercise containment and accounting, not calibration.
use super::super::super::{continuation, prediction};
use super::super::{continuation as native, functional_creation, peer_intake};
use super::*;
use fa_reference::action::consequence::activation::monitor::{
    MonitorOutcome, learned::LearnedMonitorWork,
};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::ReviewDecision;
use fa_reference::action::consequence::oversight::consistency::{
    ConsistencyEventDomain, ConsistencyStopCause, ConsistencyStopPolicy,
};

fn policy() -> ConsistencyStopPolicy {
    ConsistencyStopPolicy::new(91, 1, 9001).unwrap()
}

fn install_terminal(root: &Root, recipe: &Path, owned: bool, stopping: bool) -> PathBuf {
    let path = install(root, recipe, owned, 60_000);
    let selected = if stopping {
        r#"{"id":91,"generation":1,"operation":9001}"#
    } else {
        "null"
    };
    let text = fs::read_to_string(&path).unwrap().replacen(
        r#""schema":"fa.learned-forecast/1""#,
        &format!(
            r#""schema":"fa.learned-forecast/3","reset":"disabled","terminal_stop":{selected}"#
        ),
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
    let session = prediction::Session::new(loaded.request, observer.unwrap());
    let (actor, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    (
        human,
        session,
        FileSupervisedDriver::new(supervisor),
        ActorWire::new(actor),
    )
}

#[test]
fn terminal_selection_keeps_actual_safe_cli_publication_and_independent_human_rejection() {
    for owned in [false, true] {
        for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
            let root = Root::new();
            let config_path = functional_creation::config_file(&root, "audit_only");
            let config = Config::read_learned_generation(&config_path).unwrap();
            let recipe_path = fixture::write(&root, b"allow");
            install_terminal(&root, &recipe_path, owned, true);
            evidence(&root, &config, 1, true, false);
            let (peer_path, peers) = functional_creation::peers_file(&root, &config);
            let anchor_path = root.0.join("terminal-safe.anchor");
            let args = vec![
                "create-learned-generated".into(),
                config_path.display().to_string(),
                recipe_path.display().to_string(),
                peer_path.display().to_string(),
                "--retain-history-anchor".into(),
                anchor_path.display().to_string(),
            ];
            let mut human = None;
            let result = super::super::super::command_with_clock(&args, None, || {
                if human.is_none() && peers.socket(1).exists() {
                    human = Some(peer_intake::human(peers.clone(), 1, decision));
                }
                ElapsedTick(1000)
            });
            human
                .expect("a safe forecast still needs the separate human key")
                .join()
                .unwrap();
            assert_eq!(
                result.is_ok(),
                decision == ReviewDecision::Approve,
                "{result:?}"
            );
            let mut loaded = recipe::load(&recipe_path, &config, false).unwrap();
            let publication = FileOversight::read_publication_with_learned_generation(
                &config.store,
                &config.profile,
                &loaded.generation,
            )
            .unwrap();
            assert_eq!(
                publication.executions,
                u64::from(decision == ReviewDecision::Approve)
            );
            let expected: &[u8] = if decision == ReviewDecision::Approve {
                b"A"
            } else {
                b""
            };
            assert_eq!(publication.payload.as_slice(), expected);
            loaded.recovery_anchor =
                Some(super::super::super::anchors::load(&anchor_path).unwrap());
            let (host, _, _, _) = recovery::open_selected(&config, &loaded).unwrap();
            assert_eq!(host.consistency_stop_policy().unwrap(), Some(policy()));
            assert!(host.consistency_stop_incident().unwrap().is_none());
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                1
            );
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(numerical.sampled_draws, 2);
            assert_eq!(numerical.cumulative_work.sampling_attempts, 2);
        }
    }
}

#[test]
fn selected_threshold_stop_preserves_a_confirmed_prefix_and_original_paid_work_after_recovery() {
    for owned in [false, true] {
        let root = Root::new();
        let mut config = configured(&root);
        let recipe_path = native::write(&root);
        let forecast_path = install_terminal(&root, &recipe_path, owned, true);
        // Every source class selects the same predeclared factor. One A yields
        // four; the second yields sixteen, crossing the lifetime threshold ten.
        let forecast = fs::read_to_string(&forecast_path)
            .unwrap()
            .replace(r#""null":32768"#, r#""null":8192"#)
            .replace(r#""denominator":100"#, r#""denominator":10"#);
        fs::write(&forecast_path, &forecast).unwrap();
        evidence(&root, &config, 1, true, false);
        let first = recipe::load(&recipe_path, &config, true).unwrap();
        let (human, mut prediction, mut driver, mut wire) = start(&config, &first);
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
            &first,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
        assert!(
            !driver
                .supervisor()
                .host()
                .unwrap()
                .action_consistency_snapshot()
                .unwrap()
                .evidence
                .crossed()
        );
        let (mut driver, history) =
            native::review_current(&mut config, &first, &human, driver, &deadline);
        let approval = native::approve(&mut driver, &mut config, &human, 1);
        native::publish(&mut driver, &mut config, &approval);
        assert!(executed(&mut wire, 1));
        let charged = driver
            .supervisor()
            .host()
            .unwrap()
            .inspect()
            .control
            .ledger
            .charged;
        assert!(charged > 0);
        drop(history);
        assert!(driver.retire_completed_request(1).unwrap());

        let (second_path, second) = native::next(&root, &config, 2);
        assert_eq!(first.generation, second.generation);
        let next = {
            let host = driver.supervisor().host().unwrap();
            prediction.select_request(&host, 2).unwrap();
            host.prepare_learned_text_stream_continuation(1, 2).unwrap()
        };
        let mut control = Control::new(&config, 2, None).unwrap();
        assert!(
            continuation::prepare(
                &mut driver,
                &human,
                &mut config,
                next,
                &mut control,
                &deadline,
                &mut || ElapsedTick(1000)
            )
            .unwrap()
        );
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
        let numerical = driver
            .supervisor()
            .host()
            .unwrap()
            .learned_generation_inspection()
            .unwrap()
            .numerical;
        assert_eq!(numerical.sampled_draws, 4);
        submit(
            &mut driver,
            &mut wire,
            &mut config,
            &second,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
        let (incident, stop) = {
            let host = driver.supervisor().host().unwrap();
            let incident = host.consistency_stop_incident().unwrap().unwrap().clone();
            let stop = host.inspect().stop.unwrap();
            assert_eq!(incident.policy, policy());
            assert_eq!(
                incident.cause,
                ConsistencyStopCause::ThresholdCrossed { first_sample: 2 }
            );
            assert_eq!(
                incident.event_domain,
                ConsistencyEventDomain::StreamMessagePrefix(second.stream)
            );
            assert_eq!(incident.observed_samples, 2);
            assert_eq!(incident.receipt, Some(stop.clone()));
            assert_eq!(stop.request().operation, 9001);
            assert!(incident.last_stop_error.is_none());
            assert!(matches!(
                host.request_status(2).unwrap().disposition,
                FileRequestDisposition::NotAdmitted(_)
            ));
            assert!(host.learned_sidecar_outcome(second.rounds[0]).is_err());
            assert!(host.learned_generation_inspection().unwrap().paused);
            assert_eq!(
                host.learned_generation_inspection().unwrap().numerical,
                numerical
            );
            assert_eq!(host.inspect().executions, 1);
            assert_eq!(host.inspect().control.ledger.charged, charged);
            (incident, stop)
        };
        assert!(
            driver
                .request_learned_human_approval_from_policy_file(
                    &mut config.source,
                    702,
                    ElapsedTick(50_000),
                    || ElapsedTick(1000),
                )
                .result
                .is_err()
        );
        assert!(
            control
                .native_stop(&mut driver, &mut || ElapsedTick(1000))
                .unwrap()
        );
        let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
        assert!(
            control
                .native_stop(&mut driver, &mut || panic!(
                    "original Stop cleanup is not a new operation"
                ))
                .unwrap()
        );
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(
            driver.supervisor().host().unwrap().inspect().stop,
            Some(stop.clone())
        );
        assert_eq!(
            driver
                .supervisor()
                .host()
                .unwrap()
                .inspect()
                .control
                .ledger
                .charged,
            charged
        );
        assert_eq!(cleanup(driver, 1000, 1), 0);

        let pending = config.store.join("delivery.pending");
        fs::write(&pending, b"preserve mismatched recovery evidence").unwrap();
        let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
        for changed in [
            forecast.replace(r#""id":91"#, r#""id":92"#),
            forecast.replace(
                r#""generation":1,"operation":9001"#,
                r#""generation":2,"operation":9001"#,
            ),
            forecast.replace(r#""operation":9001"#, r#""operation":9002"#),
            forecast.replace(
                r#""terminal_stop":{"id":91,"generation":1,"operation":9001}"#,
                r#""terminal_stop":null"#,
            ),
        ] {
            assert_ne!(changed, forecast);
            fs::write(&forecast_path, changed).unwrap();
            let wrong = recipe::load(&second_path, &config, false).unwrap();
            assert!(recovery::open_selected(&config, &wrong).is_err());
            assert_eq!(
                fs::read(config.store.join("delivery.bin")).unwrap(),
                canonical
            );
            assert_eq!(
                fs::read(&pending).unwrap(),
                b"preserve mismatched recovery evidence"
            );
        }
        fs::write(&forecast_path, &forecast).unwrap();
        let loaded = recipe::load(&second_path, &config, false).unwrap();
        let (mut host, _, observer, _) = recovery::open_selected(&config, &loaded).unwrap();
        assert!(observer.is_some());
        assert_eq!(host.consistency_stop_incident().unwrap(), Some(&incident));
        assert_eq!(host.inspect().stop, Some(stop));
        assert_eq!(host.inspect().executions, 1);
        assert_eq!(host.inspect().control.ledger.charged, charged);
        assert_eq!(
            host.stream_snapshot()
                .unwrap()
                .confirmed
                .messages()
                .collect::<Vec<_>>(),
            ["A"]
        );
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        host.observe_time(host.revision(), ElapsedTick(1001))
            .unwrap();
        let revision = host.revision();
        assert!(
            host.resume_learned_generation(revision, numerical.actor_revision, numerical.position)
                .is_err()
        );
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
    }
}

#[test]
fn selected_owned_coverage_stop_retains_the_inconclusive_report_before_any_output_draw() {
    for stopping in [false, true] {
        let root = Root::new();
        let mut config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        let forecast_path = install_terminal(&root, &recipe_path, true, stopping);
        let text = fs::read_to_string(&forecast_path).unwrap();
        assert!(text.contains(r#""encoded_bytes":1048576"#));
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
        let failure = generate_selected(
            &mut driver,
            &human,
            &mut config,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
            Some(&mut prediction),
        )
        .unwrap_err();
        assert!(failure.starts_with("original owned learned forecast is inconclusive:"));
        let (numerical, charged, incident, stop) = {
            let host = driver.supervisor().host().unwrap();
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(numerical.position, 2);
            assert_eq!(numerical.sampled_draws, 0);
            assert_eq!(numerical.cumulative_work.sampling_attempts, 0);
            let charged = host.learned_action_consistency_snapshot().unwrap();
            assert!(charged.retained_source_bytes > 0);
            assert_eq!(charged.work, LearnedMonitorWork::default());
            assert!(!charged.has_unreported_work);
            assert!(charged.consistency.coverage_lost);
            assert_eq!(charged.consistency.evidence.samples(), 0);
            let report = host.learned_action_consistency_report(1).unwrap();
            assert_eq!(report.monitor().outcome(), MonitorOutcome::BudgetExhausted);
            assert_eq!(report.prediction().unwrap_err(), Error::Limit);
            assert_eq!(host.inspect().executions, 0);
            assert!(host.inspect().payload.is_empty());
            assert!(matches!(
                host.request_status(1),
                Err(JournalError::Contract(Error::Missing))
            ));
            let incident = host.consistency_stop_incident().unwrap().cloned();
            let stop = host.inspect().stop;
            assert_eq!(incident.is_some(), stopping);
            assert_eq!(stop.is_some(), stopping);
            if let Some(incident) = &incident {
                assert_eq!(incident.policy, policy());
                assert_eq!(incident.cause, ConsistencyStopCause::CoverageLost);
                assert_eq!(incident.observed_samples, 0);
                assert_eq!(incident.receipt, stop);
                assert_eq!(stop.as_ref().unwrap().request().operation, 9001);
            }
            (numerical, charged, incident, stop)
        };
        assert_eq!(
            control
                .native_stop(&mut driver, &mut || ElapsedTick(1000))
                .unwrap(),
            stopping
        );
        assert_eq!(cleanup(driver, 1000, 1), 0);
        let (host, _, _, _) = recovery::open_selected(&config, &loaded).unwrap();
        assert_eq!(host.consistency_stop_incident().unwrap(), incident.as_ref());
        assert_eq!(host.inspect().stop, stop);
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical
        );
        let recovered = host.learned_action_consistency_snapshot().unwrap();
        assert_eq!(recovered.work, charged.work);
        assert_eq!(
            recovered.retained_source_bytes,
            charged.retained_source_bytes
        );
        assert!(recovered.consistency.coverage_lost);
        assert_eq!(
            host.learned_action_consistency_report(1)
                .unwrap()
                .prediction()
                .unwrap_err(),
            Error::Limit
        );
        assert_eq!(host.inspect().executions, 0);
    }
}
