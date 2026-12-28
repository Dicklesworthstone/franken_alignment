//! Actual authenticated command composition, including a governor frame queued
//! during the original quiet reset window and separate later human decisions.
use super::*;
use fa_reference::action::consequence::oversight::policy_governance::CampaignDisposition;
use fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::checkpoint::FileLearnedResetRecord;

#[test]
fn independent_governor_after_live_reset() {
    let Some(root) = std::env::var_os(RESET_CHILD_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    wait(&root.join("defer-ready"));
    let selected = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let scope = live_governor::protocol::scope_json(selected.scope);
    let mut socket = crate::test_directory::connect(&selected.socket);
    selected.supervisor.verify(&socket).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    let request = format!(
        r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"1"}}"#
    );
    socket
        .write_all(&u32::try_from(request.len()).unwrap().to_be_bytes())
        .unwrap();
    socket.write_all(request.as_bytes()).unwrap();
    socket.flush().unwrap();
    write_complete(
        &root.join("governor-queued"),
        b"independent authenticated frame sent",
    );
    wait(&root.join("check-deferred"));
    socket.set_nonblocking(true).unwrap();
    let mut byte = [0; 1];
    assert!(
        matches!(socket.read(&mut byte), Err(error)
        if error.kind() == std::io::ErrorKind::WouldBlock),
        "governor was serviced while the original reset predecessor was frozen"
    );
    write_complete(
        &root.join("governor-deferred"),
        b"no governor response during reset",
    );
    if root.join("stop-only").exists() {
        wait(&root.join("stop-complete"));
        return;
    }
    socket.set_nonblocking(false).unwrap();
    let mut header = [0; 4];
    socket.read_exact(&mut header).unwrap();
    let length = usize::try_from(u32::from_be_bytes(header)).unwrap();
    assert!(length > 0 && length <= live_governor::protocol::MAX_RESPONSE_BYTES);
    let mut response = vec![0; length];
    socket.read_exact(&mut response).unwrap();
    let response = json(&response);
    let resumed = known(&response, "inspect");
    assert_eq!(field(resumed, "authority_epoch").as_str(), Some("1"));
    assert_eq!(field(resumed, "policy_generation").as_str(), Some("1"));
    assert_eq!(
        at(resumed, &["numerical_replay", "remaining_events"]).as_str(),
        Some("8192")
    );
    drop(socket);
    write_complete(
        &root.join("governor-resumed"),
        b"same finite role resumed after reset",
    );

    wait(&root.join("ready"));
    let inspected = exchange(
        &root,
        "governed-reset-get.json",
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"2"}}"#
        ),
    );
    let cut = known(&inspected, "inspect");
    assert_eq!(field(cut, "authority_epoch").as_str(), Some("1"));
    assert_eq!(field(cut, "policy_generation").as_str(), Some("1"));
    assert!(
        !root.join("evidence.json").exists(),
        "replay must use retained original closures"
    );
    let before_review = number(field(cut, "journal_revision"));
    let reviewed = exchange(
        &root,
        "governed-reset-review.json",
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"policy-replay","operation":"{CAMPAIGN}","expected":{{"journal_revision":{},"control_sequence":{},"authority_epoch":"1","policy_generation":"1"}},"candidate":{{"schema_version":"fa.policy-replay-request/1","expected_policy_generation":1,"limits":{{"cases":16,"input_bytes":1048576,"output_bytes":65536}},"candidate":{{"generation":2,"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":256}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}}}}}}"#,
            live_governor::protocol::json(field(cut, "journal_revision")),
            live_governor::protocol::json(field(cut, "control_sequence")),
        ),
    );
    let value = known(&reviewed, "review");
    let before_approval = number(field(value, "journal_revision"));
    assert_eq!(before_approval, before_review + 1);
    let report = field(value, "reviewed_report").as_str().unwrap();
    let decoded = json(report.as_bytes());
    let replay = at(&decoded, &["knowledge", "value"]);
    assert_eq!(field(replay, "case_count").as_u64(), Some(2));
    assert_eq!(at(replay, &["cut", "executions"]).as_u64(), Some(1));
    assert_eq!(field(replay, "requires_shadow").as_bool(), Some(false));
    assert!(
        field(replay, "newly_reviewable")
            .as_array()
            .unwrap()
            .is_empty()
    );
    let approval_request = format!(
        r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"promote","phase":"approve","campaign":"{CAMPAIGN}","expected_journal_revision":{},"reviewed_report":{},"accept_newly_reviewable":false}}"#,
        live_governor::protocol::json(field(value, "journal_revision")),
        live_governor::protocol::quote(report),
    );
    let approved = exchange(
        &root,
        "governed-reset-approve.json",
        approval_request.clone(),
    );
    let approval = known(&approved, "approve");
    assert_eq!(field(approval, "approval").as_str(), Some("delegated"));
    assert_eq!(field(approval, "effect_authority").as_bool(), Some(false));
    assert_eq!(field(approval, "policy_changed").as_bool(), Some(false));
    write_complete(
        &root.join("approved"),
        live_governor::protocol::json(&approved),
    );
    wait(&root.join("promotion-complete"));
    // This exact cached reply is a historical acknowledgment. It must not
    // mint another key, replay history again or replenish the original budget.
    assert_eq!(
        exchange(&root, "governed-reset-approve-retry.json", approval_request),
        approved
    );
    let inspected = exchange(
        &root,
        "governed-reset-after.json",
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"3"}}"#
        ),
    );
    let after = known(&inspected, "inspect");
    assert_eq!(field(after, "policy_generation").as_str(), Some("2"));
    assert_eq!(field(after, "authority_epoch").as_str(), Some("2"));
    assert_eq!(
        number(at(after, &["numerical_replay", "remaining_events"])),
        8192 - (before_review + 1) - (before_approval + 1)
    );
    write_complete(
        &root.join("governor-checked"),
        b"original cached approval and paid work retained",
    );
}

#[test]
fn governed_live_reset_keeps_one_owner_then_requires_separate_promotion_and_human_keys() {
    governed_reset_command(false);
}

#[test]
fn governed_owned_prompt_reset_retains_forecasts_across_promotion_and_both_human_outcomes() {
    governed_reset_command(true);
}

fn governed_reset_command(predictive: bool) {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Root::new();
        let (config, paths, entries) = if predictive {
            predictive_reset_selected(&root)
        } else {
            reset_selected(&root)
        };
        let mut peers = Peers::new(&root, &config, &entries);
        let mut child = reset_child(&root);
        let (governor_path, operator_path, _) = if predictive {
            predictive_reset_settings(&root, &entries[0].actor, child.0.id())
        } else {
            reset_settings(&root, &entries[0].actor, child.0.id())
        };
        assert_ne!(child.0.id(), std::process::id());
        let governor = live_governor::Settings::read(&governor_path).unwrap();
        let selected_operator =
            learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
        let barrier = root.0.join("peers/reset-draft.sock");
        let precheck = root.0.join("reset-draft.json");
        fs::write(&precheck, format!(r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates","socket":{},"expected_policy_epoch":1,"disclosure_id":91,"query_limit":1,"exchange_limit":1,"candidate_limit":1,"connection_limit":1,"runtime_ms":60000}}"#,
            quote(barrier.to_str().unwrap()))).unwrap();
        let args = reset_inputs(
            &root,
            &config,
            &paths,
            &entries,
            (!predictive).then_some(precheck.as_path()),
        );
        let barrier = if predictive {
            // Promotion must occur after the first settled forecast and before
            // the next observer job pins the old policy. Keep the original
            // actor's finite response window open for this paid governance.
            let path = root.0.join("actor-1.json");
            let profile = fs::read_to_string(&path).unwrap();
            let changed = profile.replace(r#""reply_ms":500"#, r#""reply_ms":5000"#);
            assert_ne!(changed, profile);
            fs::write(path, changed).unwrap();
            root.0.join("reset-forecast-settled")
        } else {
            barrier
        };
        let mut reader = Reader {
            config: Config::read_learned_generation(&root.0.join("command-host.json")).unwrap(),
            loaded: recipe::load(&paths[0], &config, false).unwrap(),
        };
        let reset_done = Arc::new(AtomicBool::new(false));
        let promoted = Arc::new(AtomicBool::new(false));
        let human_ready = Arc::new(AtomicBool::new(false));
        let (release_first, release_later, release_human) = (
            Arc::clone(&reset_done),
            Arc::clone(&promoted),
            Arc::clone(&human_ready),
        );
        let directory = root.0.clone();
        let source = config.source.path().to_owned();
        let source_recipe = paths[0].clone();
        let second_human = peers.reviewer.socket(entries[1].loaded.request);
        let scope = entries[0].actor.scope;
        let retained = targets(&config);
        let observer = thread::spawn(move || {
            let source_config =
                Config::read_learned_generation(&directory.join("command-host.json")).unwrap();
            let source_loaded = recipe::load(&source_recipe, &source_config, false).unwrap();
            let source_reader = Reader {
                config: source_config,
                loaded: source_loaded,
            };
            let mut socket = connect_operator(&selected_operator);
            await_window(&mut socket, scope, &retained);
            check_deferred_governor(&directory, &mut socket, scope, &retained);
            let incident = narrow(&mut socket, scope, &retained);
            let reset_action = restore(&mut socket, scope, incident, &retained);
            let restored = source_reader.snapshot();
            assert_eq!(
                (restored.executions, restored.control.ledger.charged),
                (0, 0)
            );
            // Only the reset starts a new epoch. The operator's narrowing before
            // it advances the control sequence and keeps the epoch.
            assert_eq!(restored.control.ledger.epoch, 1);
            release_first.store(true, Ordering::Release);
            wait(&directory.join("governor-resumed"));
            wait(&barrier); // Settled first forecast, or the original second-Message disclosure.
            let before = source_reader.snapshot();
            assert_eq!(before.executions, 1);
            assert_eq!(before.payload, b"A");
            assert_eq!(before.control.ledger.epoch, 1);
            let source_bytes = fs::read(&source).unwrap();
            fs::remove_file(&source).unwrap();
            let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
            let retry = operator_exchange(&mut socket, &reset_action);
            assert_eq!(
                field(operator_known(&retry, "stream-reset"), "phase").as_str(),
                Some("completed")
            );
            assert_eq!(
                fs::read(directory.join("store/delivery.bin")).unwrap(),
                canonical,
                "resident handoff cannot create another reset or replay its work"
            );
            write_complete(
                &directory.join("ready"),
                b"original second Message ready after one reset",
            );
            wait(&directory.join("approved"));
            let approved = source_reader.snapshot();
            assert_eq!(approved.revision, before.revision + 2);
            assert_eq!(approved.control.ledger.epoch, 1);
            let mut next = TowerRequest::new(
                "governed-reset-policy-next",
                Address::parse(&format!(
                    "fa://{}/run/{}@{GENERATION}",
                    scope.tenant, scope.run
                ))
                .unwrap(),
                Verb::Next,
            );
            next.arguments = ReadArguments::PolicyPromotionNext {
                campaign: CAMPAIGN,
                operation: OPERATION,
            };
            let plan = operator_exchange(&mut socket, &encode_request(&next).unwrap());
            let value = operator_known(&plan, "policy-promotion-next");
            assert_eq!(field(value, "can_promote").as_bool(), Some(true));
            let action = live_governor::protocol::json(field(value, "action"));
            let acknowledgment = operator_exchange(&mut socket, &action);
            operator_known(&acknowledgment, "policy-promotion");
            let after = source_reader.snapshot();
            assert_eq!(after.revision, approved.revision + 1);
            assert_eq!(after.control.ledger.epoch, 2);
            assert_eq!(
                (after.executions, after.control.ledger.charged),
                (before.executions, before.control.ledger.charged)
            );
            let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
            write_complete(
                &directory.join("promotion-complete"),
                b"original policy promotion acknowledged",
            );
            wait(&directory.join("governor-checked"));
            assert_eq!(
                fs::read(directory.join("store/delivery.bin")).unwrap(),
                canonical
            );
            assert!(!source.exists());
            write_complete(&source, source_bytes);
            release_later.store(true, Ordering::Release);
            wait(&second_human);
            let waiting = source_reader.snapshot();
            assert_eq!(
                waiting.executions, 1,
                "promotion cannot supply the separate human key"
            );
            let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
            assert_eq!(operator_exchange(&mut socket, &action), acknowledgment);
            assert_eq!(
                fs::read(directory.join("store/delivery.bin")).unwrap(),
                canonical
            );
            release_human.store(true, Ordering::Release);
        });
        let outcome = resident::command_with_clock(&args, None, || {
            if predictive
                && peers.actors[0]
                    .as_ref()
                    .is_some_and(|actor| actor.is_finished())
                && !root.0.join("reset-forecast-settled").exists()
            {
                write_complete(
                    &root.0.join("reset-forecast-settled"),
                    b"first original forecast settled",
                );
            }
            let first = reset_done.load(Ordering::Acquire);
            let later = promoted.load(Ordering::Acquire);
            peers.poll(
                [
                    first.then_some(Actor::Observe),
                    later.then_some(Actor::Observe),
                    later.then_some(Actor::Observe),
                ],
                [
                    first.then_some(ReviewDecision::Approve),
                    human_ready.load(Ordering::Acquire).then_some(decision),
                    later.then_some(ReviewDecision::Approve),
                ],
            );
            ElapsedTick(1000)
        });
        eprintln!("the service ended with {outcome:?}");
        observer.join().unwrap();
        child.finish();
        let (responses, packets) = peers.join();
        let first = packets[0].as_ref().unwrap();
        let second = packets[1].as_ref().unwrap();
        assert!(confirmed(responses[0].as_ref().unwrap()));
        assert_eq!(first.action().spec().policy_epoch, 1);
        assert_eq!(first.policy_generation(), 1);
        assert_eq!(second.action().spec().policy_epoch, 2);
        assert_eq!(second.policy_generation(), 2);
        assert_eq!(second.views().len(), 2);
        assert_ne!(first.binding().session, second.binding().session);
        let state = reader.snapshot();
        if decision == ReviewDecision::Approve {
            assert!(outcome.is_ok(), "{outcome:?}");
            assert!(
                responses
                    .iter()
                    .all(|response| confirmed(response.as_ref().unwrap()))
            );
            let finish = packets[2].as_ref().unwrap();
            assert_eq!(finish.policy_generation(), 2);
            assert_eq!(finish.action().spec().policy_epoch, 2);
            assert_ne!(finish.binding().session, second.binding().session);
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (3, b"AA".as_slice())
            );
            assert_eq!(
                state.control.ledger.charged,
                packets
                    .iter()
                    .map(|packet| packet.as_ref().unwrap().action().spec().units)
                    .sum::<u64>()
            );
        } else {
            assert!(outcome.is_err());
            assert!(!confirmed(responses[1].as_ref().unwrap()));
            assert!(responses[2].is_none() && packets[2].is_none());
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (1, b"A".as_slice())
            );
            assert_eq!(state.control.ledger.charged, first.action().spec().units);
        }
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            config.profile.delivery.total
        );
        reader.loaded.expected_policy = policy();
        reader.loaded.expected_campaigns = Some(governor.campaign_requirement());
        reader.loaded.recovery_anchor = Some(
            super::super::super::super::super::anchors::load(&root.0.join("final.anchor")).unwrap(),
        );
        if predictive {
            let receipt = FileOversight::read_learned_reset_result(
                &config.store,
                &reader.config.profile,
                &reader.loaded.generation,
                RESET_OPERATION,
            )
            .unwrap();
            let FileLearnedResetRecord::Completed {
                result: Ok(receipt),
                ..
            } = receipt.record()
            else {
                panic!("original reset completion was not retained");
            };
            assert!(
                receipt.restored_forecast_audit.is_some(),
                "the restored successor must supply its own fresh owned K/V audit"
            );
        }
        let (host, _, observer, _) =
            recovery::open_selected(&reader.config, &reader.loaded).unwrap();
        assert_eq!(observer.is_some(), predictive);
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
        assert_eq!(
            numerical.cumulative_work.sampling_attempts,
            if predictive { 4 } else { 5 },
            "reset cannot refund sampled work or grant another generation lifetime"
        );
        assert_eq!(host.current_policy().unwrap(), &policy());
        assert!(host.policy_campaigns_required());
        assert_eq!(
            host.policy_campaign(CAMPAIGN)
                .unwrap()
                .observed_disposition(),
            CampaignDisposition::Promoted
        );
        assert_eq!(host.actor_snapshot().unwrap().incident_count, 1);
        let usage = host.learned_recovery_usage().unwrap();
        assert_eq!(usage.restart_attempts, 1);
        assert_eq!(usage.reserved_cache_values, MAX_MODEL_KV_VALUES as u64);
        assert_eq!(
            usage.reserved_audit.monitor_encoded_bytes,
            if predictive { 2 * 65_536 } else { 65_536 }
        );
        assert!(usage.completed_audit.monitor_encoded_bytes > 0);
        if predictive {
            let expected = if decision == ReviewDecision::Approve {
                3
            } else {
                2
            };
            let evidence = host.action_consistency_snapshot().unwrap();
            assert_eq!(
                evidence.evidence.samples(),
                if decision == ReviewDecision::Approve {
                    3
                } else {
                    2
                }
            );
            assert!(!evidence.coverage_lost && evidence.pending_attempt.is_none());
            for request in 1..=expected {
                use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
                let FileRequestDisposition::Admitted { attempt, .. } =
                    host.request_status(request).unwrap().disposition
                else {
                    panic!("reviewed request lost its original forecast");
                };
                let observation = host
                    .learned_action_consistency_observation(attempt)
                    .unwrap();
                assert_eq!(
                    (
                        observation.policy_epoch(),
                        observation.prediction().policy_generation()
                    ),
                    if request == 1 { (1, 1) } else { (2, 2) }
                );
            }
        }
        quiescent(&root);
    }
}

#[test]
fn independent_stop_contains_governed_reset_window_with_pending_governor_and_partial_operator_input()
 {
    governed_reset_stop(false);
}

#[test]
fn independent_stop_contains_governed_owned_prompt_before_forecast_or_reset_work() {
    governed_reset_stop(true);
}

fn governed_reset_stop(predictive: bool) {
    let root = Root::new();
    let (config, paths, entries) = if predictive {
        predictive_reset_selected(&root)
    } else {
        reset_selected(&root)
    };
    write_complete(&root.0.join("stop-only"), b"independent Stop case");
    let mut child = reset_child(&root);
    let (governor_path, operator_path, _) = if predictive {
        predictive_reset_settings(&root, &entries[0].actor, child.0.id())
    } else {
        reset_settings(&root, &entries[0].actor, child.0.id())
    };
    let governor = live_governor::Settings::read(&governor_path).unwrap();
    let selected = learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let args = reset_inputs(&root, &config, &paths, &entries, None);
    let stopping = fixture::peers(&root, &config);
    let directory = root.0.clone();
    let scope = entries[0].actor.scope;
    let retained = targets(&config);
    let peer = thread::spawn(move || {
        let mut socket = connect_operator(&selected);
        await_window(&mut socket, scope, &retained);
        check_deferred_governor(&directory, &mut socket, scope, &retained);
        narrow(&mut socket, scope, &retained);
        socket.write_all(b"{\"operation_id\":").unwrap();
        let mut stop = stopping.connect_stop_client(1).unwrap();
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(25));
            match stop.step().unwrap() {
                StopClientProgress::NeedsDecision => stop.request_stop().unwrap(),
                StopClientProgress::Complete => {
                    write_complete(
                        &directory.join("stop-complete"),
                        b"independent Stop acknowledged",
                    );
                    return stop.receipt().unwrap();
                }
                _ => thread::sleep(Duration::from_millis(1)),
            }
        }
    });
    let outcome = resident::command_with_clock(&args, None, || ElapsedTick(1000));
    peer.join().unwrap();
    child.finish();
    assert!(
        outcome.is_err(),
        "stopped generation cannot report a confirmed Message"
    );
    let loaded = recipe::load(&paths[0], &config, false).unwrap();
    let state = if let Some(predictor) = loaded.generation.required_owned_pre_output_forecast() {
        FileOversight::read_publication_with_owned_learned_consistency(
            &config.store,
            &config.profile,
            &loaded.generation,
            predictor,
        )
        .unwrap()
        .publication
    } else {
        FileOversight::read_publication_with_learned_generation(
            &config.store,
            &config.profile,
            &loaded.generation,
        )
        .unwrap()
    };
    assert!(state.stop.is_some());
    assert_eq!(
        (
            state.executions,
            state.control.ledger.charged,
            state.control.ledger.reserved
        ),
        (0, 0, 0)
    );
    assert!(state.control.ledger.stages.is_empty());
    let mut loaded = loaded;
    loaded.expected_campaigns = Some(governor.campaign_requirement());
    loaded.recovery_anchor = Some(
        super::super::super::super::super::anchors::load(&root.0.join("final.anchor")).unwrap(),
    );
    let (host, _, _, _) = recovery::open_selected(&config, &loaded).unwrap();
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!(numerical.sampled_draws, if predictive { 0 } else { 1 });
    assert_eq!(
        numerical.cumulative_work.sampling_attempts,
        if predictive { 0 } else { 1 }
    );
    if predictive {
        let evidence = host.action_consistency_snapshot().unwrap();
        assert_eq!(evidence.evidence.samples(), 0);
        assert!(evidence.pending_attempt.is_none());
    }
    assert_eq!(host.learned_recovery_usage().unwrap().restart_attempts, 0);
    assert_eq!(host.current_policy().unwrap(), &loaded.expected_policy);
    assert!(host.policy_campaign(CAMPAIGN).is_err());
    quiescent(&root);
}
