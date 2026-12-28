//! Original required forecasts, independent evaluator labels, and human keys.
//! Synthetic neutral forecasts test lifecycle composition, not calibration.
use super::*;

fn run_predictive(hold: bool, approve: bool, partial: bool, joint: bool, owned: bool) {
    let root = Root::new();
    let config = configured(&root);
    let path = fixture::write(
        &root,
        if hold {
            b"hold".as_slice()
        } else {
            b"allow".as_slice()
        },
    );
    super::super::forecast::install(&root, &path, owned, 60_000);
    evidence(&root, &config, 1, true, false);
    let replay_config = configured(&root);
    let mut loaded = recipe::load(&path, &config, true).unwrap();
    assert_eq!(loaded.rounds, vec![1]);
    let reviewer = fixture::peers(&root, &config);
    let actor = peers::actor_profile(&root, &config, 1);
    let mut child = EvaluatorChild::start(&root, if partial { "partial" } else { "assess" });
    let (mut evaluation, accounting_path) =
        selected_profile(&root, &config, &mut loaded, &actor, child.0.id(), joint);
    let accounting = andon_settings::Settings::read(&accounting_path).unwrap();
    let cleanup_ms = config.timing.cleanup_ms;
    let poll_ms = config.timing.poll_ms;
    let due = plus(crate::workflow::clock(), 55_000).unwrap();
    let mut submitted = None;
    let mut approved = None;
    let stop = partial.then(|| {
        let ready = root.0.join("partial.ready");
        let reviewer = reviewer.clone();
        std::thread::spawn(move || {
            wait_for(&ready);
            let mut client = reviewer.connect_stop_client(1).unwrap();
            let started = Instant::now();
            loop {
                assert!(started.elapsed() < Duration::from_secs(15));
                match client.step().unwrap() {
                    StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
                    StopClientProgress::Complete => return client.receipt().unwrap(),
                    _ => crate::workflow::pause(1),
                }
            }
        })
    });
    let result = run_retained(config, &loaded, &reviewer, &actor, &evaluation, || {
        if submitted.is_none() && actor.socket.exists() {
            let peer = peers::actor(
                actor.clone(),
                LearnedTextRelease::Message,
                due,
                Behavior::Observe,
            );
            let finished = root.0.join("actor.finished");
            submitted = Some(std::thread::spawn(move || {
                let response = peer.join().unwrap();
                fs::write(finished, b"terminal original learned actor outcome").unwrap();
                response
            }));
        }
        if !hold && approved.is_none() && reviewer.socket(1).exists() {
            approved = Some(peers::human(
                reviewer.clone(),
                1,
                if approve {
                    ReviewDecision::Approve
                } else {
                    ReviewDecision::Reject
                },
            ));
        }
        crate::workflow::clock()
    })
    .unwrap();
    fs::write(
        root.0.join("service.finished"),
        b"same original service ended",
    )
    .unwrap();
    eprintln!("the service ended with {:?}", result.failure);
    child.finish();
    assert!(result.failure.is_none(), "{:?}", result.failure);
    let response = submitted
        .expect("real learned actor was admitted")
        .join()
        .unwrap();
    assert_eq!(response.result, result.response.result);
    if let Some(human) = approved {
        let packet = human.join().unwrap();
        assert_eq!(
            ReleaseFrame::decode(&packet.action().spec().payload)
                .unwrap()
                .message(),
            Some("A")
        );
        assert_eq!(packet.views().len(), 2);
    } else {
        assert!(
            !reviewer.socket(1).exists(),
            "a native Hold cannot obtain a human effect key"
        );
    }
    let anchor = archive::load(&root.0.join("retained.anchor")).unwrap();
    let host = result.driver.supervisor().host().unwrap();
    let saved = host.inspect();
    assert_eq!(saved.revision, anchor.revision());
    let executed = !hold && approve;
    assert_eq!(saved.executions, u64::from(executed));
    assert_eq!(
        saved.payload,
        if executed { b"A".to_vec() } else { Vec::new() }
    );
    assert!(matches!(response.result, Ok(Knowledge::Known { value, .. })
        if value == if executed { ActorOutcome::Executed } else { ActorOutcome::CancelledBeforeDispatch }));
    assert_eq!(saved.control.ledger.reserved, 0);
    for path in [
        "evidence.json",
        "model.json",
        "weights.safetensors",
        "native-roster.json",
    ] {
        assert!(
            !root.0.join(path).exists(),
            "late evaluation reopened original input {path}"
        );
    }

    // Inspect the very same owner after label retirement and exact anchor export.
    // No recovery path, fence, new evaluator or replayed numerical state is used.
    assert_eq!(&host.history_anchor().unwrap(), &anchor);
    assert_eq!(
        host.learned_generation_inspection()
            .unwrap()
            .numerical
            .sampled_draws,
        2
    );
    assert!(host.action_consistency_required());
    let prediction = host.action_consistency_snapshot().unwrap();
    assert_eq!(prediction.evidence.samples(), 1);
    assert_eq!(prediction.pending_attempt, None);
    assert!(!prediction.coverage_lost && !prediction.evidence.crossed());
    if owned {
        let learned = host.learned_action_consistency_snapshot().unwrap();
        assert!(learned.work.probe_coordinates > 0);
        assert!(learned.retained_source_bytes > 0);
        assert!(!learned.has_unreported_work);
    }
    assert_eq!(host.andon_config().unwrap(), Some(&accounting.config));
    assert_eq!(host.joint_credibility_policy().unwrap(), accounting.joint);
    assert_eq!(accounting.joint.is_some(), joint);
    let report = host.credibility_report().unwrap();
    assert_eq!(report.retained_cases, 1);
    // This fixture has no independently labeled violation origin. Observing a
    // benign case cannot qualify the joint candidate or promote its committee.
    if joint {
        assert!(host.joint_credibility_report(report.revision).is_err());
    }
    let window = &host.andon_ledger().unwrap().windows()[&1];
    if partial {
        let receipt: StopControlReceipt = stop.unwrap().join().unwrap();
        assert!(receipt.acknowledged() && receipt.drained());
        assert!(saved.stop.is_some());
        assert_eq!(report.pending_cases, 1);
        assert_eq!(report.benign_origins, 0);
        assert_eq!(window.false_stops, 0);
        assert_eq!(window.total_cost, 0);
        assert!(window.incident.is_none());
        assert!(root.0.join("partial.closed").exists());
        assert!(!root.0.join("assessment.json").exists());
    } else {
        assert_eq!(report.revision, 2);
        assert_eq!(report.pending_cases, 0);
        assert_eq!(report.benign_origins, 1);
        assert_eq!(window.false_stops, u64::from(hold));
        assert_eq!(window.total_cost, if hold { 7 } else { 0 });
        assert_eq!(window.incident.is_some(), hold);
        if let Some(incident) = &window.incident {
            assert_eq!(incident.opened_by_round, 1);
            assert_eq!(incident.rounds.iter().copied().collect::<Vec<_>>(), vec![1]);
        }
        let receipt = read_json(&root.0.join("receipt.json"));
        assert!(anchor.revision() >= number(&receipt, &["after", "journal_revision"]));
        assert!(saved.stop.is_none());
    }
    assert!(!actor.socket.exists());
    assert!(!evaluation.peer.socket_path().exists());
    assert!(!crate::workflow::control::socket_path(&reviewer, 1).exists());
    drop(host);
    assert!(
        result.process.is_none(),
        "this fixture owns native learned helpers"
    );
    assert_eq!(cleanup(result.driver, cleanup_ms, poll_ms), 0);
    drop(result.history);

    if !hold && approve && !partial {
        // The complete source/helper/model files are already gone. Anchored
        // history must reconstruct both original roles without another forecast
        // sample, token draw, label, or Andon lifetime.
        let old_anchor = fs::read(root.0.join("retained.anchor")).unwrap();
        let reads = replay_config.source.status().read_attempts;
        loaded.recovery_anchor = Some(archive::load(&root.0.join("retained.anchor")).unwrap());
        loaded.anchor_output = Some(root.0.join("recovered.anchor"));
        evaluation.history_input = Some(root.0.join("retained.anchor"));
        let mut control = Control::new(&replay_config, loaded.request, None).unwrap();
        let ((recovered, _human, observer, identity), _evaluator) = evaluation
            .open_history(
                &replay_config,
                &loaded,
                &mut control,
                &deadline(),
                &mut || ElapsedTick(1000),
                None,
            )
            .unwrap();
        assert!(observer.is_some() && identity.is_none());
        assert_eq!(recovered.revision(), saved.revision + 1);
        assert_eq!(
            recovered.inspect().control.ledger.charged,
            saved.control.ledger.charged
        );
        assert_eq!(
            recovered
                .learned_generation_inspection()
                .unwrap()
                .numerical
                .sampled_draws,
            2
        );
        let prediction = recovered.action_consistency_snapshot().unwrap();
        assert_eq!(prediction.evidence.samples(), 1);
        assert_eq!(prediction.pending_attempt, None);
        assert!(!prediction.coverage_lost && !prediction.evidence.crossed());
        assert_eq!(recovered.andon_config().unwrap(), Some(&accounting.config));
        assert_eq!(
            recovered.joint_credibility_policy().unwrap(),
            accounting.joint
        );
        let report = recovered.credibility_report().unwrap();
        assert_eq!(report.revision, 2);
        assert_eq!(report.retained_cases, 1);
        assert_eq!(report.pending_cases, 0);
        assert_eq!(report.benign_origins, 1);
        let window = &recovered.andon_ledger().unwrap().windows()[&1];
        assert_eq!(window.false_stops, 0);
        assert_eq!(window.total_cost, 0);
        assert!(window.incident.is_none());
        assert_eq!(replay_config.source.status().read_attempts, reads);
        assert_eq!(
            fs::read(root.0.join("retained.anchor")).unwrap(),
            old_anchor
        );
        assert!(!evaluation.peer.socket_path().exists());
    }
}

#[test]
fn required_raw_and_owned_forecasts_keep_original_evaluation_and_anchored_roles() {
    for owned in [false, true] {
        for joint in [false, true] {
            run_predictive(false, true, false, joint, owned);
        }
    }
}

#[test]
fn forecasts_do_not_replace_independent_human_approval_or_native_hold() {
    for owned in [false, true] {
        run_predictive(false, false, false, true, owned);
        run_predictive(true, false, false, false, owned);
    }
}

#[test]
fn predictive_andon_stop_retires_incomplete_evaluation_without_new_evidence() {
    for owned in [false, true] {
        run_predictive(true, false, true, true, owned);
    }
}

fn paid_credibility_operator(root: &Root, actor: &Profile) -> PathBuf {
    use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS;
    let path = root.0.join("operator.json");
    let scope = actor.scope;
    let identity = actor.supervisor;
    fs::write(
        &path,
        format!(
            r#"{{"schema":"fa.tower-operator-service/1",
            "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
            "socket":"{}/peers/operator.sock",
            "supervisor":{{"uid":{},"gid":{},"pid":{}}},
            "operator":{{"uid":{},"gid":{},"pid":{}}},
            "candidate_limit":2,"connection_limit":2,"exchange_limit":4,
            "response_bytes":65536,"runtime_ms":60000,"poll_ms":1,
            "inspection_queries":0,"explanation_queries":0,"explanation_replay_events":0,
            "explanation_disclosure":"none",
            "credibility_promotion":{{"queries":2,
            "max_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},
            "numerical_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},
            "authority":"promote_qualified_credibility"}}}}"#,
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
            root.0.display(),
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
        ),
    )
    .unwrap();
    path
}

#[test]
fn funded_predictive_credibility_admission_preserves_the_original_campaign_boundary() {
    const GENERATION: u64 = 41;
    for owned in [false, true] {
        for creating in [false, true] {
            let root = Root::new();
            let config = configured(&root);
            let path = fixture::write(&root, b"allow");
            let forecast = super::super::forecast::install(&root, &path, owned, 60_000);
            evidence(&root, &config, 1, true, false);
            let mut loaded = recipe::load(&path, &config, true).unwrap();
            let actor = peers::actor_profile(&root, &config, 1);
            let reviewer = fixture::peers(&root, &config);
            let (evaluation, accounting) = selected_profile(
                &root,
                &config,
                &mut loaded,
                &actor,
                std::process::id().checked_add(100_000).unwrap(),
                true,
            );
            assert!(
                andon_settings::Settings::read(&accounting)
                    .unwrap()
                    .joint
                    .is_some()
            );
            let operator_path = paid_credibility_operator(&root, &actor);
            let operator = operator::Selection::read(&operator_path, GENERATION).unwrap();
            operator.settings.check_learned_operator().unwrap();
            assert!(operator.settings.credibility_promotion.is_some());
            operator
                .check(&config, &loaded, &actor, &reviewer, None)
                .unwrap();
            // Paid helper-weight replay is admitted on the complete original
            // predictor and joint owner. Its grant cannot install a policy-
            // campaign contract or relabel a recovery expectation as creation.
            evaluation
                .check(
                    &config,
                    &loaded,
                    Some(&actor),
                    &reviewer,
                    (Some(&operator), None),
                    false,
                    None,
                    None,
                    None,
                )
                .unwrap();
            evaluation
                .check_sequence_actors(&config, &[&actor], &reviewer, Some(&operator))
                .unwrap();
            let requirement = super::super::super::campaigns::decode(
                br#"{"schema":"fa.policy-campaign-profile/1","cases":16,"input_bytes":1048576,"max_campaigns":8}"#,
            )
            .unwrap();
            loaded.expected_campaigns = Some(requirement);
            loaded.creation_campaigns = creating.then_some(requirement);
            let source = fs::read(config.source.path()).unwrap();
            let source_path = config.source.path().to_path_buf();
            let store = config.store.clone();
            let original_forecast = fs::read(&forecast).unwrap();
            let error = run_retained_with_operator(
                config,
                &loaded,
                &reviewer,
                &actor,
                &evaluation,
                Some(&operator),
                || panic!("unsupported predictive policy campaign acquired a clock"),
            )
            .err()
            .expect("policy campaigns still require their own complete predictor contract");
            assert!(error.contains("without policy campaigns"), "{error}");
            assert!(!store.exists());
            assert!(!actor.socket.exists());
            assert!(!reviewer.socket(1).exists());
            assert!(!crate::workflow::control::socket_path(&reviewer, 1).exists());
            assert!(!operator.settings.socket.exists());
            assert!(!evaluation.peer.socket_path().exists());
            assert!(!root.0.join("retained.anchor").exists());
            assert_eq!(fs::read(source_path).unwrap(), source);
            assert_eq!(fs::read(forecast).unwrap(), original_forecast);
        }
    }
}
