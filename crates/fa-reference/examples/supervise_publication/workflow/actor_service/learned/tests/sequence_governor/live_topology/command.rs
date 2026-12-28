//! Actual authenticated command composition, including a governor frame queued
//! during the original quiet topology window and separate later human decisions.
use super::*;

#[test]
fn independent_governor_after_live_topology() {
    let Some(root) = std::env::var_os(TOPOLOGY_CHILD_ROOT) else {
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
        "governor was serviced while the original topology predecessor was frozen"
    );
    write_complete(
        &root.join("governor-deferred"),
        b"no governor response during topology",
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
        b"same finite role resumed after topology",
    );

    wait(&root.join("ready"));
    let inspected = exchange(
        &root,
        "governed-topology-get.json",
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
        "governed-topology-review.json",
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
        "governed-topology-approve.json",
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
        exchange(
            &root,
            "governed-topology-approve-retry.json",
            approval_request
        ),
        approved
    );
    let inspected = exchange(
        &root,
        "governed-topology-after.json",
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
fn governed_live_topology_retains_the_governor_and_requires_fresh_policy_and_human_keys() {
    for (predictor, decision) in [
        (None, ReviewDecision::Approve),
        (None, ReviewDecision::Reject),
        (Some(false), ReviewDecision::Approve),
        (Some(true), ReviewDecision::Approve),
    ] {
        let root = Root::new();
        let (config, paths, entries, successor) = topology_selected_for(&root, predictor);
        let mut peers = Peers::new(&root, &config, &entries);
        let mut child = topology_child(&root);
        let (_, operator_path, _) = topology_settings(&root, &entries[0].actor, child.0.id());
        assert_ne!(child.0.id(), std::process::id());
        let selected =
            learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
        let barrier = root.0.join("peers/topology-draft.sock");
        let precheck = root.0.join("topology-draft.json");
        fs::write(&precheck, format!(r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates","socket":{},"expected_policy_epoch":1,"disclosure_id":91,"query_limit":1,"exchange_limit":1,"candidate_limit":1,"connection_limit":1,"runtime_ms":60000}}"#,
            quote(barrier.to_str().unwrap()))).unwrap();
        let args = topology_inputs(
            &root,
            &config,
            &paths,
            &entries,
            predictor.is_none().then_some(precheck.as_path()),
        );
        let barrier = if predictor.is_some() {
            // Acquire the promotion while the first actor's finite response service
            // is still open and its forecast has settled. Starting the second
            // forecast first would pin the former policy and block promotion.
            let path = root.0.join("actor-1.json");
            let profile = fs::read_to_string(&path).unwrap();
            let changed = profile.replace(r#""reply_ms":500"#, r#""reply_ms":5000"#);
            assert_ne!(changed, profile);
            fs::write(path, changed).unwrap();
            root.0.join("forecast-settled")
        } else {
            barrier
        };
        let reader = Reader {
            config: Config::read_learned_generation(&root.0.join("command-host.json")).unwrap(),
            loaded: recipe::load(&paths[0], &config, false).unwrap(),
        };
        let rebound = Arc::new(AtomicBool::new(false));
        let promoted = Arc::new(AtomicBool::new(false));
        let human_ready = Arc::new(AtomicBool::new(false));
        let source_checks = Arc::new(AtomicU64::new(0));
        let (release_first, release_later, release_human, checks) = (
            Arc::clone(&rebound),
            Arc::clone(&promoted),
            Arc::clone(&human_ready),
            Arc::clone(&source_checks),
        );
        let directory = root.0.clone();
        let source = config.source.path().to_owned();
        let source_recipe = paths[0].clone();
        let second_human = peers.reviewer.socket(entries[1].loaded.request);
        let scope = entries[0].actor.scope;
        let replacement = successor.clone();
        let observer = thread::spawn(move || {
            let source_config =
                Config::read_learned_generation(&directory.join("command-host.json")).unwrap();
            let source_loaded = recipe::load(&source_recipe, &source_config, false).unwrap();
            let source_reader = Reader {
                config: source_config,
                loaded: source_loaded,
            };
            let mut socket = connect_operator(&selected);
            let (action, before) = await_window(&mut socket, scope);
            assert_eq!(before.authority_epoch, 0);
            checks.store(before.source_checks, Ordering::Release);
            check_deferred_governor(&directory, &mut socket, scope);
            // The declaration has already been frozen. Only the original
            // watched file changes; no control request supplies source bytes.
            write_complete(&directory.join("live-1.json"), replacement);
            fs::remove_file(directory.join("selected-topology-2.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-2.json")).unwrap();
            let completed = rebind(&mut socket, &action, before);
            assert_eq!(source_reader.snapshot().executions, 0);
            release_first.store(true, Ordering::Release);
            wait(&directory.join("governor-resumed"));
            wait(&barrier);
            let before = source_reader.snapshot();
            assert_eq!(before.executions, 1);
            assert_eq!(before.payload, b"A");
            assert_eq!(before.control.ledger.epoch, 1);
            let evidence = fs::read(&source).unwrap();
            let inventory = directory.join("inventory-1.json");
            let inventory_bytes = fs::read(&inventory).unwrap();
            fs::remove_file(&source).unwrap();
            fs::remove_file(&inventory).unwrap();
            let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
            assert_eq!(operator_exchange(&mut socket, &action), completed);
            assert_eq!(
                fs::read(directory.join("store/delivery.bin")).unwrap(),
                canonical,
                "resident handoff cannot repeat the source operation or its work"
            );
            write_complete(
                &directory.join("ready"),
                b"second Message ready after original rebind",
            );
            wait(&directory.join("approved"));
            let approved = source_reader.snapshot();
            assert_eq!(approved.revision, before.revision + 2);
            assert_eq!(approved.control.ledger.epoch, 1);
            let mut next = TowerRequest::new(
                "governed-topology-policy-next",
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
            let promotion = live_governor::protocol::json(field(value, "action"));
            let acknowledgment = operator_exchange(&mut socket, &promotion);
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
            assert!(
                !source.exists() && !inventory.exists(),
                "governance cannot manufacture fresh source certification"
            );
            write_complete(&source, evidence);
            write_complete(&inventory, inventory_bytes);
            release_later.store(true, Ordering::Release);
            wait(&second_human);
            assert_eq!(
                source_reader.snapshot().executions,
                1,
                "a verified topology and governor approval still need a human key"
            );
            let canonical = fs::read(directory.join("store/delivery.bin")).unwrap();
            assert_eq!(operator_exchange(&mut socket, &promotion), acknowledgment);
            assert_eq!(
                fs::read(directory.join("store/delivery.bin")).unwrap(),
                canonical
            );
            release_human.store(true, Ordering::Release);
        });
        let outcome = resident::command_with_clock(&args, None, || {
            if predictor.is_some()
                && peers.actors[0]
                    .as_ref()
                    .is_some_and(|actor| actor.is_finished())
                && !root.0.join("forecast-settled").exists()
            {
                write_complete(&root.0.join("forecast-settled"), b"first Message confirmed");
            }
            let first = rebound.load(Ordering::Acquire);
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
        assert_eq!(state.control.ledger.epoch, 2);
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            config.profile.delivery.total
        );
        let saved = mediated_fixture::checkpoint(&root, 1);
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.expected().graph().spec().inventory_generation, 2);
        assert_eq!(saved.topology_bytes(), successor.as_bytes());
        assert!(saved.available());
        assert!(saved.work().checks >= source_checks.load(Ordering::Acquire) + 2);
        assert!(saved.work().checks <= 32);
        assert_eq!(
            saved.work().reserved_read_bytes,
            saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert_eq!(
            saved.history_anchor(),
            &anchors::load(&root.0.join("final.anchor")).unwrap()
        );
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert_eq!(saved.minimum().authority_epoch, state.control.ledger.epoch);
        assert!(!root.0.join("selected-topology-2.json").exists());
        assert!(!root.0.join("selected-inventory-2.json").exists());
        if let Some(owned) = predictor {
            let (host, _) = recovered::inspect_retained(&root, &paths[0], policy(), 1);
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
            assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
            let coverage = host.action_consistency_snapshot().unwrap();
            assert_eq!(coverage.evidence.samples(), 3);
            assert!(!coverage.coverage_lost && coverage.pending_attempt.is_none());
            for request in 1..=3 {
                use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
                let FileRequestDisposition::Admitted { attempt, .. } =
                    host.request_status(request).unwrap().disposition
                else {
                    panic!("confirmed request lost its original forecast")
                };
                let (epoch, generation) = if owned {
                    let observed = host
                        .learned_action_consistency_observation(attempt)
                        .unwrap();
                    (
                        observed.policy_epoch(),
                        observed.prediction().policy_generation(),
                    )
                } else {
                    let observed = host.action_consistency_observation(attempt).unwrap();
                    (
                        observed.policy_epoch(),
                        observed.prediction().policy_generation(),
                    )
                };
                assert_eq!(
                    (epoch, generation),
                    if request == 1 { (1, 1) } else { (2, 2) }
                );
            }
            assert_eq!(host.current_policy().unwrap(), &policy());
        }
        quiescent(&root);
    }
}
