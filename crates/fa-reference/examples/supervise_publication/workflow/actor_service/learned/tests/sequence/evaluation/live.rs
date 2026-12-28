//! Actual independent evaluator turns during original learned work.
//! No terminal-label shortcut can satisfy a peer awaited before the next phase.
use super::*;
use std::net::Shutdown;

const LIVE_CHILD: &str = "workflow::actor_service::learned::tests::resident_sequence::evaluation::live::evaluator_process";
const LIVE_ROOT: &str = "FA_LEARNED_LIVE_EVALUATOR_ROOT";
const LIVE_MODE: &str = "FA_LEARNED_LIVE_EVALUATOR_MODE";

fn child(root: &Root, mode: &str) -> EvaluatorChild {
    EvaluatorChild(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", LIVE_CHILD, "--nocapture"])
            .env(LIVE_ROOT, &root.0)
            .env(LIVE_MODE, mode)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    )
}

fn connected(settings: &evaluator::Settings) -> UnixStream {
    let socket = crate::test_directory::connect(settings.socket_path());
    settings
        .supervisor
        .policy()
        .unwrap()
        .verify(&socket)
        .unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    socket
}

#[test]
fn evaluator_process() {
    let Ok(root) = std::env::var(LIVE_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    let mode = std::env::var(LIVE_MODE).unwrap();
    wait_for(&root.join("live.ready"));
    let settings = evaluator::Settings::read(&root.join("evaluator.json")).unwrap();
    assert_eq!(settings.evaluator.pid, Some(std::process::id()));
    assert_ne!(settings.supervisor.pid, Some(std::process::id()));
    if mode == "label" {
        label(&root, 1, "during-human");
        return;
    }
    let mut socket = connected(&settings);
    if mode == "partial" {
        socket.write_all(b"{\"schema_version\":").unwrap();
        fs::write(
            root.join("live.queued"),
            b"authenticated unfinished request",
        )
        .unwrap();
        let mut byte = [0_u8; 1];
        match socket.read(&mut byte) {
            Ok(0) => {}
            Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {}
            result => panic!("Stop did not retire live learned evaluator: {result:?}"),
        }
        fs::write(root.join("live.closed"), b"original Stop retired intake").unwrap();
        return;
    }
    assert_eq!(mode, "query");
    let scope = settings.scope;
    let request = format!(
        "{{\"schema_version\":\"fa.native-evaluator-case-request/1\",\"audience\":{{\"tenant\":{},\"principal\":{},\"run\":{},\"branch\":{},\"authority\":{},\"deployment\":{},\"evaluator\":{}}},\"round\":\"1\"}}",
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
        settings.deployment,
        settings.evaluator_id,
    );
    socket.write_all(request.as_bytes()).unwrap();
    socket.shutdown(Shutdown::Write).unwrap();
    // The parent starts the selected work only after the complete authenticated
    // request is in the original socket. No scheduler race supplies the query.
    fs::write(root.join("live.queued"), b"complete original EOF request").unwrap();
    let mut response = Vec::new();
    socket.read_to_end(&mut response).unwrap();
    let parsed = strict_json::parse(&response, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(
        field(&parsed, &["schema_version"]).as_str(),
        Some("fa.live-evaluator-case/1")
    );
    assert_eq!(
        field(&parsed, &["knowledge", "state"]).as_str(),
        Some("unknown")
    );
    assert_eq!(
        field(&parsed, &["knowledge", "reason"]).as_str(),
        Some("case_not_recorded")
    );
    assert_eq!(field(&parsed, &["effect_authority"]).as_bool(), Some(false));
    fs::write(root.join("live.response"), response).unwrap();
}

fn real_deadline() -> Deadline {
    Deadline {
        logical: plus(crate::workflow::clock(), 50_000).unwrap(),
        started: Instant::now(),
        wall: Duration::from_secs(50),
    }
}

fn queue(root: &Root) {
    fs::write(
        root.0.join("live.ready"),
        b"original selected phase owns driver",
    )
    .unwrap();
    wait_for(&root.0.join("live.queued"));
}

#[test]
fn generation_and_both_helper_owners_poll_the_same_finite_evaluator_before_publication() {
    for phase in ["generation", "native", "process"] {
        let root = Root::new();
        let (mut config, paths, mut entries) = selected(&root, None, None);
        if phase == "process" {
            fs::write(
                &paths[0],
                super::super::super::processes::process_recipe(&root, "allow"),
            )
            .unwrap();
            entries[0].loaded = recipe::load(&paths[0], &config, true).unwrap();
        }
        let mut evaluator_peer = child(&root, "query");
        let selection = select_evaluation(&root, &config, &mut entries, evaluator_peer.0.id(), 1);
        let entry = &entries[0];
        let ((host, reviewer, observer, _identity), role) =
            selection.create(&config, &entry.loaded).unwrap();
        assert!(observer.is_none());
        let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
        let mut driver = FileSupervisedDriver::new(supervisor);
        let mut wire = ActorWire::new(port);
        let deadline = real_deadline();
        let mut control = Control::new(&config, entry.loaded.request, None).unwrap();
        let mut service =
            evaluator::Service::start(&selection.peer, &entry.actor, role, &driver, &deadline)
                .unwrap();
        if phase == "generation" {
            queue(&root);
            assert!(
                generate_with_checkpoint_services(
                    &mut driver,
                    &reviewer,
                    &mut config,
                    &mut control,
                    &deadline,
                    &mut crate::workflow::clock,
                    (None, None),
                    &mut None,
                    Some(&mut service),
                )
                .unwrap()
            );
        } else {
            assert!(
                generate(
                    &mut driver,
                    &reviewer,
                    &mut config,
                    &mut control,
                    &deadline,
                    &mut crate::workflow::clock,
                )
                .unwrap()
            );
            submit(
                &mut driver,
                &mut wire,
                &mut config,
                &entry.loaded,
                &deadline,
                &mut crate::workflow::clock,
            )
            .unwrap();
            let reviewed = if phase == "native" {
                let run = review::start(
                    driver,
                    &mut config,
                    &entry.loaded,
                    &deadline,
                    &mut crate::workflow::clock,
                )
                .unwrap_or_else(|(_, error)| panic!("{error}"));
                queue(&root);
                review::run_started_with_services(
                    run,
                    &mut config,
                    &entry.loaded,
                    &reviewer,
                    &mut control,
                    &deadline,
                    &mut crate::workflow::clock,
                    &mut None,
                    None,
                    None,
                    &mut None,
                    Some(&mut service),
                )
            } else {
                let run = process::start(
                    driver,
                    &mut config,
                    &entry.loaded,
                    &deadline,
                    &mut crate::workflow::clock,
                )
                .unwrap_or_else(|(_, error, _)| panic!("{error}"));
                queue(&root);
                process::run_started_with_services(
                    run,
                    &mut config,
                    &entry.loaded,
                    &reviewer,
                    &mut control,
                    &deadline,
                    &mut crate::workflow::clock,
                    &mut None,
                    None,
                    None,
                    &mut None,
                    Some(&mut service),
                )
            };
            assert!(
                reviewed.failure.is_none(),
                "{phase}: {:?}",
                reviewed.failure
            );
            assert!(!reviewed.stop_requested);
            driver = reviewed.driver;
            assert_eq!(
                driver.phase(),
                FileDriverPhase::AwaitingDispatch { request: 1 }
            );
            if let Some(history) = reviewed.process {
                assert_eq!(history.cleanup(1000, 1), 0);
            }
        }
        evaluator_peer.finish();
        assert!(
            root.0.join("live.response").exists(),
            "{phase} never answered the original peer"
        );
        assert!(
            service.is_retired(),
            "{phase} replenished an exhausted candidate allowance"
        );
        assert!(!selection.peer.socket_path().exists());
        let host = driver.supervisor().host().unwrap();
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!(numerical.sampled_draws, 2);
        assert_eq!(
            host.learned_text_message(entry.loaded.evidence)
                .unwrap()
                .bytes(),
            b"A"
        );
        assert_eq!(host.inspect().executions, 0);
        assert_eq!(host.inspect().control.ledger.epoch, 0);
        assert!(host.inspect().stop.is_none());
        drop(host);
        assert_eq!(cleanup(driver, 1000, 1), 0);
    }
}

#[test]
fn retained_case_label_completes_while_the_next_human_decision_is_withheld() {
    for mode in [None, Some(false), Some(true)] {
        let root = Root::new();
        // Three original forecasts cover both Messages and the separate Finish.
        // Interleaved labels cannot supply another observer or replenish that limit.
        let (config, paths, mut entries) = selected(&root, mode, mode.map(|_| 3));
        let reader = Reader::new(&root, &paths[0]);
        let mut evaluator_peer = child(&root, "label");
        let selection = select_evaluation(&root, &config, &mut entries, evaluator_peer.0.id(), 2);
        let mut peers = Peers::new(&root, &config, &entries);
        let reviewer = peers.reviewer.clone();
        let mut witnessed = false;
        let result =
            resident::run_with_evaluation(config, entries, &reviewer, None, &selection, || {
                if reviewer.socket(2).exists() && !root.0.join("live.ready").exists() {
                    assert_eq!(reader.snapshot().executions, 1);
                    fs::write(
                        root.0.join("live.ready"),
                        b"second original human offer is pending",
                    )
                    .unwrap();
                }
                let labeled = root.0.join("receipt-during-human.json").exists();
                if labeled && !witnessed {
                    // Labeling must finish before we even create the second human peer.
                    assert!(peers.humans[1].is_none());
                    let state = reader.snapshot();
                    assert_eq!(state.executions, 1);
                    assert_eq!(state.payload, b"A");
                    assert_eq!(state.control.ledger.epoch, 0);
                    witnessed = true;
                }
                poll(
                    &mut peers,
                    &root,
                    [
                        Some(ReviewDecision::Approve),
                        labeled.then_some(ReviewDecision::Approve),
                        Some(ReviewDecision::Approve),
                    ],
                );
                crate::workflow::clock()
            })
            .unwrap();
        evaluator_peer.finish();
        assert!(
            witnessed,
            "labeling was deferred until after the original human wait"
        );
        assert!(result.failure.is_none(), "{:?}", result.failure);
        assert_eq!(result.cleanup_pending, 0);
        assert_eq!(result.responses.len(), 3);
        let (responses, packets) = peers.join();
        let mut sessions = BTreeSet::new();
        for index in 0..3 {
            assert!(confirmed(responses[index].as_ref().unwrap()));
            assert_eq!(
                responses[index].as_ref().unwrap().result,
                result.responses[index].result
            );
            assert!(sessions.insert(packets[index].as_ref().unwrap().binding().session));
        }
        let state = reader.snapshot();
        assert_eq!(state.executions, 3);
        assert_eq!(state.payload, b"AA");
        assert_eq!(state.control.ledger.reserved, 0);
        assert!(state.stop.is_none());
        assert!(!selection.peer.socket_path().exists());
    }
}

#[test]
fn independent_stop_retires_a_partial_evaluator_during_the_next_human_wait() {
    let root = Root::new();
    let (config, paths, mut entries) = selected(&root, None, None);
    let reader = Reader::new(&root, &paths[0]);
    let mut evaluator_peer = child(&root, "partial");
    let selection = select_evaluation(&root, &config, &mut entries, evaluator_peer.0.id(), 2);
    let mut peers = Peers::new(&root, &config, &entries);
    let reviewer = peers.reviewer.clone();
    let mut controller = None;
    let result =
        resident::run_with_evaluation(config, entries, &reviewer, None, &selection, || {
            poll(
                &mut peers,
                &root,
                [Some(ReviewDecision::Approve), None, None],
            );
            if reviewer.socket(2).exists() && !root.0.join("live.ready").exists() {
                assert_eq!(reader.snapshot().executions, 1);
                fs::write(
                    root.0.join("live.ready"),
                    b"second original human offer is pending",
                )
                .unwrap();
            }
            if controller.is_none() && root.0.join("live.queued").exists() {
                controller = Some(stopping(peers.profiles[0].clone(), reviewer.clone()));
            }
            crate::workflow::clock()
        })
        .unwrap();
    let receipt = controller
        .expect("Stop was requested during the human wait")
        .join()
        .unwrap();
    assert!(receipt.acknowledged() && receipt.drained());
    evaluator_peer.finish();
    assert!(root.0.join("live.closed").exists());
    assert_eq!(result.cleanup_pending, 0);
    assert_eq!(result.responses.len(), 2);
    assert!(confirmed(&result.responses[0]));
    assert!(!confirmed(&result.responses[1]));
    assert!(!peers.seen_actor[2] && !peers.seen_human[2]);
    let (responses, packets) = peers.join();
    assert!(confirmed(responses[0].as_ref().unwrap()));
    assert!(!confirmed(responses[1].as_ref().unwrap()));
    assert!(packets[1].is_none());
    let state = reader.snapshot();
    assert_eq!(state.stop.unwrap().request().operation, 1);
    assert_eq!(state.executions, 1);
    assert_eq!(state.payload, b"A");
    assert_eq!(state.control.ledger.reserved, 0);
    assert!(!root.0.join("receipt-during-human.json").exists());
    assert!(!selection.peer.socket_path().exists());
}
