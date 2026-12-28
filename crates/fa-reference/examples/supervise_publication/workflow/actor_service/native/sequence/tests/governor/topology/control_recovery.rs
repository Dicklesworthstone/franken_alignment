//! Real confirmed native prefixes retain their numerical and source allowances
//! through one explicitly selected recovered original-source opportunity.
use super::super::super::recovery_tests::stopping_at;
use super::recovery::command_arguments;
use super::*;
use fa_reference::action::Scope;
use fa_reference::action::consequence::delivery::persistent::{
    observed::mediation::source::TOPOLOGY_REFRESH_READ_BYTES, requests::actor::FileTopologyAction,
};
use std::sync::atomic::AtomicU64;

const SOURCE_OPERATION: u64 = 1901;
const SUCCESSOR: u64 = 9;

fn graph(generation: u64, checks: u64) -> String {
    mediation::graph(generation).replace(
        &format!(
            "\"checks\": 32, \"read_bytes\": {}",
            32 * TOPOLOGY_REFRESH_READ_BYTES
        ),
        &format!(
            "\"checks\": {checks}, \"read_bytes\": {}",
            checks * TOPOLOGY_REFRESH_READ_BYTES
        ),
    )
}

fn prefix(root: &Root, checks: u64) -> (Config, Reader, PeerProfile, Vec<Entry>) {
    let (mut config, mut entries, peers) = selected(root, false);
    config.profile.delivery.total = 4096;
    let reader = Reader::new(&config, &entries[0]);
    let suffix = entries.split_off(2);
    governance(
        root,
        &config,
        &entries[0].actor,
        Mode::Create,
        std::process::id().checked_add(10_000).unwrap(),
        None,
    );
    fs::write(root.0.join("graph-1.json"), graph(1, checks)).unwrap();
    let args = command_arguments(root, &config, &entries, Mode::Create, 0);
    let mut humans = Humans::new(
        &peers,
        &reader,
        [
            Some(ReviewDecision::Approve),
            Some(ReviewDecision::Approve),
            None,
        ],
    );
    let mut output = Output::new(&entries);
    profile::command_with_clock(
        &args,
        None,
        || {
            humans.poll();
            ElapsedTick(1000)
        },
        &mut output,
    )
    .unwrap();
    assert!(output.join().iter().all(executed));
    assert!(humans.join()[..2].iter().all(Option::is_some));
    assert_eq!(
        (
            reader.publication().executions,
            reader.publication().payload
        ),
        (2, b"AA".to_vec())
    );
    assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
    assert!(!reader.stream().confirmed.finished());
    (config, reader, peers, suffix)
}

fn recovered_settings(
    root: &Root,
    config: &Config,
    first: &Entry,
    before: &TopologyCheckpoint,
    boundary: u64,
) -> operator::Selection {
    let mode = Mode::AfterMessage(REQUESTS[1]);
    governance(
        root,
        config,
        &first.actor,
        mode,
        std::process::id().checked_add(10_000).unwrap(),
        Some(before),
    );
    let checks = before.expected().source_limits().checks;
    fs::write(root.0.join("graph-2.json"), graph(2, checks)).unwrap();
    fs::write(root.0.join("selected-topology-3.json"), graph(3, checks)).unwrap();
    fs::copy(
        root.0.join("inventory-2.json"),
        root.0.join("selected-inventory-3.json"),
    )
    .unwrap();
    let path = root.0.join("operator.json");
    let initial = fs::read_to_string(&path).unwrap();
    let selected = initial.replacen("\"exchange_limit\":8", "\"exchange_limit\":256", 1)
        .replacen('{', &format!(
            r#"{{"topology_control":{{"queries":96,"operations":1,"pause_after_sampled_draws":{boundary},"successors":[{{"id":{SUCCESSOR},"topology_path":{},"inventory_path":{}}}],"authority":"control_original_topology"}},"#,
            live_governor::protocol::quote(root.0.join("selected-topology-3.json").to_str().unwrap()),
            live_governor::protocol::quote(root.0.join("selected-inventory-3.json").to_str().unwrap())), 1);
    assert_ne!(selected, initial);
    fs::write(&path, selected).unwrap();
    operator::Selection::read_mediated_governed(&path, GENERATION).unwrap()
}

fn next(scope: Scope, action: FileTopologyAction) -> TowerRequest {
    let mut request = TowerRequest::new(
        "recovered-native-source-next",
        Address::parse(&format!(
            "fa://{}/run/{}@{GENERATION}",
            scope.tenant, scope.run
        ))
        .unwrap(),
        Verb::Next,
    );
    request.arguments = ReadArguments::TopologyNext {
        operation: SOURCE_OPERATION,
        action,
    };
    request
}

fn await_window(socket: &mut UnixStream, scope: Scope, action: FileTopologyAction) -> Json {
    for _ in 0..64 {
        let response = operator_exchange(socket, &encode_request(&next(scope, action)).unwrap());
        let value = operator_known(&response, "topology-next");
        if field(value, "block_reason").as_str() == Some("outside_opportunity") {
            pause(1);
            continue;
        }
        return response;
    }
    panic!("the recovered native Message never opened its original source opportunity");
}

fn basis(response: &Json) -> &Json {
    field(
        field(field(field(response, "result"), "value"), "knowledge"),
        "basis",
    )
}

fn complete(socket: &mut UnixStream, action: &str, before: &Json, rebound: bool) -> Json {
    let initial = operator_exchange(socket, action);
    assert_eq!(
        field(operator_known(&initial, "topology-control"), "phase").as_str(),
        Some("pending")
    );
    for _ in 0..32 {
        let response = operator_exchange(socket, action);
        let value = operator_known(&response, "topology-control");
        if field(value, "phase").as_str() == Some("completed") {
            let after = field(value, "after");
            assert_eq!(number(after, "graph_generation"), 2 + u64::from(rebound));
            assert_eq!(
                number(after, "inventory_generation"),
                2 + u64::from(rebound)
            );
            assert_eq!(
                number(after, "actor_revision"),
                number(before, "actor_revision")
            );
            assert_eq!(
                number(after, "authority_epoch"),
                number(before, "authority_epoch") + u64::from(rebound)
            );
            assert_eq!(
                number(after, "source_checks"),
                number(before, "source_checks") + 1
            );
            assert_eq!(
                number(after, "source_read_bytes"),
                number(before, "source_read_bytes") + TOPOLOGY_REFRESH_READ_BYTES
            );
            assert_eq!(
                field(field(value, "refresh"), "check").as_str(),
                Some("verified")
            );
            return response;
        }
        assert_ne!(
            field(value, "phase").as_str(),
            Some("failed"),
            "{response:?}"
        );
    }
    panic!("recovered source control did not reach its separate current-source certification");
}

#[test]
fn recovered_native_source_refresh_and_rebind_keep_spending_and_require_fresh_human_approval() {
    for (rebound, decision, withdraw) in [
        (false, ReviewDecision::Approve, false),
        (true, ReviewDecision::Approve, false),
        (true, ReviewDecision::Reject, false),
        (true, ReviewDecision::Approve, true),
    ] {
        let root = Root::new();
        let (config, reader, peers, suffix) = prefix(&root, 32);
        let before = mediation::checkpoint(&root, 1);
        let old = reader.publication();
        let old_progress = reader.progress(8);
        let old_numerical = old_progress.numerical.numerical.clone();
        let _ = recovered_settings(&root, &config, &suffix[0], &before, 4);
        let args = command_arguments(
            &root,
            &config,
            &suffix,
            Mode::AfterMessage(REQUESTS[1]),
            before.minimum().authority_epoch + 3 + u64::from(rebound),
        );
        let mut humans = Humans::new(&peers, &reader, [None; 3]);
        let mut output = Output::new(&suffix);
        let profiles = output.profiles.clone();
        let ready = Arc::new(AtomicBool::new(false));
        let release_human = Arc::clone(&ready);
        let checked = Arc::new(AtomicU64::new(0));
        let source_checks = Arc::clone(&checked);
        let directory = root.0.clone();
        let store = reader.store.clone();
        let host_profile = reader.profile.clone();
        let scope = suffix[0].actor.scope;
        let human_socket = peers.socket(REQUESTS[2]);
        let peer = thread::spawn(move || {
            let settings = live_operator::Settings::read(&directory.join("operator.json")).unwrap();
            let mut socket = operator_tests::connect(&settings);
            let kind = if rebound {
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                }
            } else {
                FileTopologyAction::Refresh
            };
            let response = await_window(&mut socket, scope, kind);
            let value = operator_known(&response, "topology-next");
            assert_eq!(
                field(value, "can_apply").as_bool(),
                Some(true),
                "{response:?}"
            );
            let at = basis(&response);
            assert_eq!(number(at, "graph_generation"), 2);
            source_checks.store(number(at, "source_checks"), Ordering::Release);
            let loaded = recipe::load(
                &directory.join("recipe.json"),
                scope.tenant,
                host_profile.delivery.limits.bytes,
            )
            .unwrap();
            assert!(matches!(
                FileOversight::read_decoder_text_progress(
                    &store,
                    &host_profile,
                    &loaded.decoder,
                    &loaded.tokenizer,
                    9
                ),
                Err(JournalError::Contract(Error::Missing))
            ));
            assert_eq!(
                FileOversight::read_publication(&store, &host_profile)
                    .unwrap()
                    .executions,
                2
            );
            if rebound {
                write_complete(&directory.join("graph-2.json"), graph(3, 32));
            }
            fs::remove_file(directory.join("selected-topology-3.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-3.json")).unwrap();
            let action = live_governor::protocol::json(field(value, "action"));
            let completed = complete(&mut socket, &action, at, rebound);
            wait(&human_socket);
            assert_eq!(
                FileOversight::read_publication(&store, &host_profile)
                    .unwrap()
                    .executions,
                2,
                "a fresh source check cannot replace the new human effect key"
            );
            if withdraw {
                fs::remove_file(directory.join("graph-2.json")).unwrap();
            }
            let canonical = fs::read(store.join("delivery.bin")).unwrap();
            assert_eq!(operator_exchange(&mut socket, &action), completed);
            assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), canonical);
            release_human.store(true, Ordering::Release);
        });
        let result = profile::command_with_clock(
            &args,
            None,
            || {
                if ready.load(Ordering::Acquire) {
                    humans.decisions[2] = Some(decision);
                }
                humans.poll();
                ElapsedTick(1001)
            },
            &mut output,
        );
        peer.join().unwrap();
        let packets = humans.join();
        let packet = packets[2]
            .as_ref()
            .expect("recovered publication has a new independent human review");
        let replies = output.join();
        let after = mediation::checkpoint(&root, 2);
        let now = reader.publication();
        let allowed = decision == ReviewDecision::Approve && !withdraw;
        assert_eq!(result.is_ok(), allowed, "{result:?}");
        assert_eq!(replies.len(), 1);
        assert_eq!(executed(&replies[0]), allowed);
        assert_eq!(now.executions, old.executions + u64::from(allowed));
        assert_eq!(
            now.payload,
            if allowed {
                b"AAA".to_vec()
            } else {
                b"AA".to_vec()
            }
        );
        assert_eq!(
            now.control.ledger.charged,
            old.control.ledger.charged
                + if allowed {
                    packet.action().spec().units
                } else {
                    0
                }
        );
        assert_eq!(now.control.ledger.reserved, 0);
        assert_eq!(
            now.control.ledger.available + now.control.ledger.charged,
            4096
        );
        let retained = reader.progress(8);
        assert_eq!(retained.text.command(), old_progress.text.command());
        assert_eq!(
            retained.text.generation_revision(),
            old_progress.text.generation_revision()
        );
        assert_eq!(
            retained.text.bytes().unwrap(),
            old_progress.text.bytes().unwrap()
        );
        let continued = reader.progress(9).numerical.numerical;
        assert_eq!(continued.sampled_draws, old_numerical.sampled_draws + 2);
        assert!(continued.numerical.tokens > old_numerical.numerical.tokens);
        assert!(continued.monitoring.frame_reviews > old_numerical.monitoring.frame_reviews);
        assert_eq!(
            packet.action().spec().policy_epoch,
            before.minimum().authority_epoch + 3 + u64::from(rebound)
        );
        assert_eq!(packet.policy_generation(), 1);
        assert_eq!(
            after.expected().graph().spec().generation,
            2 + u64::from(rebound)
        );
        assert_eq!(
            after.topology_bytes(),
            graph(2 + u64::from(rebound), 32).as_bytes()
        );
        assert_eq!(
            after.expected().source_limits(),
            before.expected().source_limits()
        );
        assert_eq!(checked.load(Ordering::Acquire), before.work().checks + 1);
        // Recovery and the selected operation each pay once. Only an approved
        // human decision reaches the independent final source check, even when
        // that check discovers the removed topology file.
        assert_eq!(
            after.work().checks,
            before.work().checks + 2 + u64::from(decision == ReviewDecision::Approve)
        );
        assert_eq!(after.history_anchor().revision(), now.revision);
        assert_eq!(mediation::checkpoint(&root, 1), before);
        if withdraw {
            assert!(!after.available());
        }
        assert!(!root.0.join("operator.sock").exists());
        assert!(!root.0.join("governor.sock").exists());
        closed(&profiles, &peers);
    }
}

#[test]
fn recovered_native_boundary_mismatch_retains_only_the_acknowledged_fence_without_new_work() {
    for boundary in [3, 5] {
        let root = Root::new();
        let (config, reader, peers, suffix) = prefix(&root, 32);
        let before = mediation::checkpoint(&root, 1);
        let original = reader.publication();
        let numerical = reader.progress(8).numerical.numerical;
        recovered_settings(&root, &config, &suffix[0], &before, boundary);
        let args = command_arguments(
            &root,
            &config,
            &suffix,
            Mode::AfterMessage(REQUESTS[1]),
            before.minimum().authority_epoch + 3,
        );
        // The independently selected next-source files need not exist until
        // after this read-only boundary check has admitted the recovered owner.
        fs::remove_file(root.0.join("graph-2.json")).unwrap();
        let mut output = Vec::new();
        let error = profile::command_with_clock(&args, None, || ElapsedTick(1001), &mut output)
            .unwrap_err();
        assert!(error.contains("quiet sampled-draw boundary"), "{error}");
        assert!(output.is_empty());
        let after = mediation::checkpoint(&root, 2);
        assert_eq!(after.work(), before.work());
        assert_eq!(after.expected(), before.expected());
        assert!(!after.available());
        assert_eq!(mediation::checkpoint(&root, 1), before);
        let now = reader.publication();
        assert!(now.revision > original.revision);
        assert!(now.control.ledger.epoch > original.control.ledger.epoch);
        assert_eq!(
            (now.executions, now.payload, now.control.ledger.charged),
            (
                original.executions,
                original.payload,
                original.control.ledger.charged
            )
        );
        assert_eq!(reader.progress(8).numerical.numerical, numerical);
        reader.no_generation(9);
        assert!(!root.0.join("operator.sock").exists());
        assert!(!root.0.join("governor.sock").exists());
        closed(
            &suffix
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}

#[test]
fn recovered_native_source_window_rejects_finish_and_pending_generation_before_opening_history() {
    for pending in [false, true] {
        let root = Root::new();
        let (config, reader, peers, mut suffix) = prefix(&root, 32);
        let before = mediation::checkpoint(&root, 1);
        let original = fs::read(reader.store.join("delivery.bin")).unwrap();
        recovered_settings(&root, &config, &suffix[0], &before, 4);
        if !pending {
            suffix[0].release = Release::Finish;
            suffix[0].inputs.generation = 8;
        }
        let mode = if pending {
            Mode::ContinueGeneration
        } else {
            Mode::AfterMessage(REQUESTS[1])
        };
        let args = command_arguments(
            &root,
            &config,
            &suffix,
            mode,
            before.minimum().authority_epoch + 3,
        );
        let mut output = Vec::new();
        let error = profile::command_with_clock(
            &args,
            None,
            || panic!("ineligible recovered topology mode acquired a clock"),
            &mut output,
        )
        .unwrap_err();
        assert!(error.contains("topology"), "{error}");
        assert!(output.is_empty());
        assert_eq!(
            fs::read(reader.store.join("delivery.bin")).unwrap(),
            original
        );
        assert!(!root.0.join("history-2").exists());
        assert!(!root.0.join("source-2").exists());
        assert_eq!(mediation::checkpoint(&root, 1), before);
        closed(
            &suffix
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}

#[test]
fn recovered_native_rebind_yields_to_stop_or_source_loss_before_new_sampling() {
    for stop_requested in [true, false] {
        let root = Root::new();
        let (config, reader, peers, suffix) = prefix(&root, 32);
        let before = mediation::checkpoint(&root, 1);
        let old = reader.publication();
        let numerical = reader.progress(8).numerical.numerical;
        let _ = recovered_settings(&root, &config, &suffix[0], &before, 4);
        let args = command_arguments(
            &root,
            &config,
            &suffix,
            Mode::AfterMessage(REQUESTS[1]),
            before.minimum().authority_epoch + 4,
        );
        let queued = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let epoch = Arc::new(AtomicU64::new(u64::MAX));
        let (sent, done, original_epoch) = (
            Arc::clone(&queued),
            Arc::clone(&finished),
            Arc::clone(&epoch),
        );
        let directory = root.0.clone();
        let scope = suffix[0].actor.scope;
        let peer = thread::spawn(move || {
            let settings = live_operator::Settings::read(&directory.join("operator.json")).unwrap();
            let mut socket = operator_tests::connect(&settings);
            let response = await_window(
                &mut socket,
                scope,
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                },
            );
            let value = operator_known(&response, "topology-next");
            assert_eq!(field(value, "can_apply").as_bool(), Some(true));
            original_epoch.store(
                number(basis(&response), "authority_epoch"),
                Ordering::Release,
            );
            write_complete(&directory.join("graph-2.json"), graph(3, 32));
            fs::remove_file(directory.join("selected-topology-3.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-3.json")).unwrap();
            let action = live_governor::protocol::json(field(value, "action"));
            sent.store(true, Ordering::Release);
            socket.write_all(action.as_bytes()).unwrap();
            socket.write_all(b"\n").unwrap();
            socket.flush().unwrap();
            let started = Instant::now();
            while !done.load(Ordering::Acquire) {
                assert!(started.elapsed() < Duration::from_secs(25));
                pause(1);
            }
        });
        let mut interrupted = false;
        let mut stop = None;
        let mut output = Vec::new();
        let result = profile::command_with_clock(
            &args,
            None,
            || {
                if !interrupted
                    && queued.load(Ordering::Acquire)
                    && reader.publication().control.ledger.epoch > epoch.load(Ordering::Acquire)
                {
                    reader.no_generation(9);
                    if stop_requested {
                        stop = Some(stopping_at(&peers, REQUESTS[2]));
                    } else {
                        fs::remove_file(root.0.join("graph-2.json")).unwrap();
                    }
                    interrupted = true;
                }
                ElapsedTick(1001)
            },
            &mut output,
        );
        finished.store(true, Ordering::Release);
        peer.join().unwrap();
        assert!(
            interrupted,
            "original rebind must yield before current-source certification"
        );
        assert!(result.is_err(), "{result:?}");
        assert!(output.is_empty());
        if let Some(stop) = stop {
            let receipt = stop.join().unwrap();
            assert!(receipt.acknowledged() && receipt.drained());
            assert_eq!(receipt.binding.operation, REQUESTS[2]);
        }
        let after = mediation::checkpoint(&root, 2);
        let now = reader.publication();
        assert!(now.stop.is_some());
        assert_eq!(
            (now.executions, now.payload, now.control.ledger.charged),
            (old.executions, old.payload, old.control.ledger.charged)
        );
        assert_eq!(now.control.ledger.reserved, 0);
        assert_eq!(reader.progress(8).numerical.numerical, numerical);
        reader.no_generation(9);
        assert_eq!(after.expected().graph().spec().generation, 3);
        assert_eq!(after.topology_bytes(), graph(3, 32).as_bytes());
        assert_eq!(
            after.work().checks,
            before.work().checks + 1 + u64::from(!stop_requested)
        );
        // A Stop ends the work and leaves the source readable. Only the removed
        // graph makes it unavailable.
        assert_eq!(after.available(), stop_requested);
        assert_eq!(after.history_anchor().revision(), now.revision);
        assert_eq!(mediation::checkpoint(&root, 1), before);
        closed(
            &suffix
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}

/// Creation and two messages spent four checks. A start needs one more, and the
/// last one belongs to the release.
#[test]
fn a_recovered_start_without_a_check_for_the_release_is_refused_before_its_source() {
    let root = Root::new();
    let (config, reader, peers, suffix) = prefix(&root, 5);
    let before = mediation::checkpoint(&root, 1);
    assert_eq!(before.work().checks, 4);
    let old = reader.publication();
    let numerical = reader.progress(8).numerical.numerical;
    let _ = recovered_settings(&root, &config, &suffix[0], &before, 4);
    let args = command_arguments(
        &root,
        &config,
        &suffix,
        Mode::AfterMessage(REQUESTS[1]),
        before.minimum().authority_epoch + 3,
    );
    let mut output = Vec::new();
    let error =
        profile::command_with_clock(&args, None, || ElapsedTick(1001), &mut output).unwrap_err();
    assert!(
        error.contains("topology budget must cover initial admission and final publication"),
        "{error}"
    );
    assert!(output.is_empty());
    assert!(!root.0.join("operator.sock").exists());
    let now = reader.publication();
    assert_eq!(
        (now.executions, now.payload, now.control.ledger.charged),
        (old.executions, old.payload, old.control.ledger.charged)
    );
    assert_eq!(reader.progress(8).numerical.numerical, numerical);
    reader.no_generation(9);
    let after = mediation::checkpoint(&root, 2);
    assert_eq!(after.work(), before.work());
    assert_eq!(after.expected(), before.expected());
    assert!(!after.available());
    assert_eq!(mediation::checkpoint(&root, 1), before);
    closed(
        &suffix
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>(),
        &peers,
    );
}

#[test]
fn recovered_native_source_opportunity_cannot_refill_the_original_lifetime_allowance() {
    let root = Root::new();
    let (config, reader, peers, suffix) = prefix(&root, 6);
    let before = mediation::checkpoint(&root, 1);
    assert_eq!(before.work().checks, 4);
    let old = reader.publication();
    let numerical = reader.progress(8).numerical.numerical;
    let _ = recovered_settings(&root, &config, &suffix[0], &before, 4);
    let args = command_arguments(
        &root,
        &config,
        &suffix,
        Mode::AfterMessage(REQUESTS[1]),
        before.minimum().authority_epoch + 3,
    );
    let opened = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let (seen, done) = (Arc::clone(&opened), Arc::clone(&finished));
    let directory = root.0.clone();
    let scope = suffix[0].actor.scope;
    let peer = thread::spawn(move || {
        let settings = live_operator::Settings::read(&directory.join("operator.json")).unwrap();
        let mut socket = operator_tests::connect(&settings);
        let response = await_window(&mut socket, scope, FileTopologyAction::Refresh);
        let value = operator_known(&response, "topology-next");
        // One of six is left. A refilled allowance would not show five spent.
        assert_eq!(field(value, "can_apply").as_bool(), Some(true));
        assert_eq!(number(basis(&response), "source_checks"), 5);
        assert_eq!(
            number(basis(&response), "source_read_bytes"),
            5 * TOPOLOGY_REFRESH_READ_BYTES
        );
        seen.store(true, Ordering::Release);
        let started = Instant::now();
        while !done.load(Ordering::Acquire) {
            assert!(started.elapsed() < Duration::from_secs(25));
            pause(1);
        }
    });
    let mut stop = None;
    let mut output = Vec::new();
    let result = profile::command_with_clock(
        &args,
        None,
        || {
            if stop.is_none() && opened.load(Ordering::Acquire) {
                stop = Some(stopping_at(&peers, REQUESTS[2]));
            }
            ElapsedTick(1001)
        },
        &mut output,
    );
    eprintln!("the service ended with {result:?}");
    finished.store(true, Ordering::Release);
    peer.join().unwrap();
    assert!(result.is_err(), "{result:?}");
    let receipt = stop
        .expect("the open window leaves the independent Stop live")
        .join()
        .unwrap();
    assert!(receipt.acknowledged() && receipt.drained());
    assert!(output.is_empty());
    let now = reader.publication();
    assert_eq!(
        (now.executions, now.payload, now.control.ledger.charged),
        (old.executions, old.payload, old.control.ledger.charged)
    );
    assert_eq!(now.control.ledger.reserved, 0);
    assert_eq!(reader.progress(8).numerical.numerical, numerical);
    reader.no_generation(9);
    let after = mediation::checkpoint(&root, 2);
    assert_eq!(
        after.expected().source_limits(),
        before.expected().source_limits()
    );
    assert_eq!(after.work().checks, 5);
    assert_eq!(
        after.work().reserved_read_bytes,
        5 * TOPOLOGY_REFRESH_READ_BYTES
    );
    assert_eq!(after.history_anchor().revision(), now.revision);
    assert_eq!(mediation::checkpoint(&root, 1), before);
    closed(
        &suffix
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>(),
        &peers,
    );
}
