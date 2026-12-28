//! Native inference starts only after the original controlled source operation
//! reaches separately verified completion. Real authenticated operator, actor,
//! reviewer and independent Stop clients exercise the resident service.
use super::super::super::recovery_tests::stopping_at;
use super::recovery::command_arguments;
use super::*;
use fa_reference::action::Scope;
use fa_reference::action::consequence::delivery::persistent::{
    observed::mediation::source::TOPOLOGY_REFRESH_READ_BYTES,
    requests::actor::{FileTopologyAction, FileTopologyBasis},
};
use std::sync::atomic::AtomicU64;

#[path = "control/recovered.rs"]
mod recovered;

const SOURCE_OPERATION: u64 = 1801;
const SUCCESSOR: u64 = 7;
const CONTROL_CHILD_ROOT: &str = "FA_NATIVE_TOPOLOGY_GOVERNOR_ROOT";
const CONTROL_CHILD_TEST: &str = "workflow::actor_service::native::sequence::tests::governor_tests::topology_tests::control::independent_governor_is_quiet_until_native_source_certification";

pub(super) fn selected_control(
    root: &Root,
    config: &Config,
    actor: &Profile,
) -> (
    mediated::Selection,
    live_governor::Settings,
    operator::Selection,
) {
    selected_control_for(
        root,
        config,
        actor,
        std::process::id().checked_add(10_000).unwrap(),
    )
}

fn selected_control_for(
    root: &Root,
    config: &Config,
    actor: &Profile,
    governor_pid: u32,
) -> (
    mediated::Selection,
    live_governor::Settings,
    operator::Selection,
) {
    let (governor, _) = selections(root, actor, governor_pid);
    let mut custody = mediation::selection(root, config, Mode::Create, true);
    fs::write(root.0.join("selected-topology-2.json"), mediation::graph(2)).unwrap();
    fs::copy(
        root.0.join("inventory-1.json"),
        root.0.join("selected-inventory-2.json"),
    )
    .unwrap();
    let path = root.0.join("operator.json");
    let initial = fs::read_to_string(&path).unwrap();
    let selected = initial.replacen("\"exchange_limit\":8", "\"exchange_limit\":256", 1)
        .replacen('{', &format!(
            r#"{{"topology_control":{{"queries":96,"operations":1,"pause_after_sampled_draws":0,"successors":[{{"id":{SUCCESSOR},"topology_path":{},"inventory_path":{}}}],"authority":"control_original_topology"}},"#,
            live_governor::protocol::quote(root.0.join("selected-topology-2.json").to_str().unwrap()),
            live_governor::protocol::quote(root.0.join("selected-inventory-2.json").to_str().unwrap())), 1);
    assert_ne!(initial, selected);
    fs::write(&path, selected).unwrap();
    let operator = operator::Selection::new_governed_topology(
        live_operator::Settings::read(&path).unwrap(),
        GENERATION,
    )
    .unwrap();
    custody
        .select_governance(
            config,
            mediated::GovernancePaths {
                governor: root.0.join("governor.json"),
                operator: path,
                generation: GENERATION,
                requirements: None,
            },
        )
        .unwrap();
    (custody, governor, operator)
}

fn next(scope: Scope, action: FileTopologyAction) -> TowerRequest {
    let mut request = TowerRequest::new(
        "native-original-topology-next",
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

fn at<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter().fold(value, |value, name| field(value, name))
}

fn await_window(
    socket: &mut UnixStream,
    scope: Scope,
    action: FileTopologyAction,
) -> (String, FileTopologyBasis) {
    for _ in 0..64 {
        let reply = operator_exchange(socket, &encode_request(&next(scope, action)).unwrap());
        let value = operator_known(&reply, "topology-next");
        if field(value, "block_reason").as_str() == Some("outside_opportunity") {
            pause(1);
            continue;
        }
        assert_eq!(field(value, "can_apply").as_bool(), Some(true), "{reply:?}");
        let basis = at(&reply, &["result", "value", "knowledge", "basis"]);
        let before = FileTopologyBasis {
            scope,
            journal_revision: number(basis, "journal_revision"),
            control_sequence: number(basis, "control_sequence"),
            actor_revision: number(basis, "actor_revision"),
            authority_epoch: number(basis, "authority_epoch"),
            recorded_at: match field(basis, "recorded_at") {
                Json::Null => None,
                value => Some(ElapsedTick(value.as_str().unwrap().parse().unwrap())),
            },
            graph_generation: number(basis, "graph_generation"),
            inventory_generation: number(basis, "inventory_generation"),
            source_checks: number(basis, "source_checks"),
            source_read_bytes: number(basis, "source_read_bytes"),
        };
        assert_eq!(
            (
                before.graph_generation,
                before.inventory_generation,
                before.authority_epoch
            ),
            (1, 1, 0)
        );
        assert!(
            before.source_checks > 0,
            "initial certification must precede the opportunity"
        );
        return (
            live_governor::protocol::json(field(value, "action")),
            before,
        );
    }
    panic!("the first native Message never opened its original source opportunity");
}

fn complete_control(
    socket: &mut UnixStream,
    action: &str,
    before: FileTopologyBasis,
    rebound: bool,
) -> Json {
    let first = operator_exchange(socket, action);
    assert_eq!(
        field(operator_known(&first, "topology-control"), "phase").as_str(),
        Some("pending")
    );
    for _ in 0..32 {
        let reply = operator_exchange(socket, action);
        let value = operator_known(&reply, "topology-control");
        if field(value, "phase").as_str() == Some("completed") {
            let after = field(value, "after");
            assert_eq!(number(after, "graph_generation"), 1 + u64::from(rebound));
            assert_eq!(
                number(after, "inventory_generation"),
                1 + u64::from(rebound)
            );
            assert_eq!(number(after, "actor_revision"), before.actor_revision);
            assert_eq!(
                number(after, "authority_epoch"),
                before.authority_epoch + u64::from(rebound)
            );
            assert_eq!(number(after, "source_checks"), before.source_checks + 1);
            assert_eq!(
                number(after, "source_read_bytes"),
                before.source_read_bytes + TOPOLOGY_REFRESH_READ_BYTES
            );
            assert_eq!(at(value, &["refresh", "check"]).as_str(), Some("verified"));
            assert_eq!(at(value, &["refresh", "refusal"]), &Json::Null);
            return reply;
        }
        assert_ne!(field(value, "phase").as_str(), Some("failed"), "{reply:?}");
    }
    panic!("original native source operation never reached independent certification");
}

fn wait_flag(flag: &AtomicBool) {
    let started = Instant::now();
    while !flag.load(Ordering::Acquire) {
        assert!(started.elapsed() < Duration::from_secs(25));
        pause(1);
    }
}

#[test]
fn independent_governor_is_quiet_until_native_source_certification() {
    let Some(root) = std::env::var_os(CONTROL_CHILD_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    wait(&root.join("window-open"));
    let settings = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let scope = live_governor::protocol::scope_json(settings.scope);
    let mut socket = crate::test_directory::connect(&settings.socket);
    settings.supervisor.verify(&socket).unwrap();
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
        b"original independently authenticated request",
    );
    wait(&root.join("check-deferred"));
    socket.set_nonblocking(true).unwrap();
    let mut byte = [0; 1];
    assert!(
        matches!(socket.read(&mut byte), Err(error) if error.kind() == io::ErrorKind::WouldBlock),
        "governor consumed the predecessor during the original source opportunity"
    );
    write_complete(
        &root.join("governor-deferred"),
        b"four operator turns stayed quiet",
    );
    socket.set_nonblocking(false).unwrap();
    let mut header = [0; 4];
    socket.read_exact(&mut header).unwrap();
    let length = usize::try_from(u32::from_be_bytes(header)).unwrap();
    assert!(length > 0 && length <= live_governor::protocol::MAX_RESPONSE_BYTES);
    let mut response = vec![0; length];
    socket.read_exact(&mut response).unwrap();
    let response = json(&response);
    let value = known(&response, "inspect");
    assert_eq!(field(value, "authority_epoch").as_str(), Some("1"));
    assert_eq!(field(value, "policy_generation").as_str(), Some("1"));
    assert_eq!(
        at(value, &["numerical_replay", "remaining_events"]).as_str(),
        Some("8192")
    );
    write_complete(
        &root.join("governor-resumed"),
        b"same finite governor resumed after verified source",
    );
}

#[test]
fn native_topology_refresh_and_frozen_rebind_publish_only_after_current_source_and_human_keys() {
    for (rebound, decision, withdraw_graph) in [
        (false, ReviewDecision::Approve, false),
        (true, ReviewDecision::Approve, false),
        (true, ReviewDecision::Reject, false),
        (true, ReviewDecision::Approve, true),
    ] {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let mut child =
            (rebound && decision == ReviewDecision::Approve && !withdraw_graph).then(|| {
                GovernorChild(
                    ProcessCommand::new(std::env::current_exe().unwrap())
                        .args(["--exact", CONTROL_CHILD_TEST, "--nocapture"])
                        .env(CONTROL_CHILD_ROOT, &root.0)
                        .spawn()
                        .unwrap(),
                )
            });
        let governor_pid = child.as_ref().map_or_else(
            || std::process::id().checked_add(10_000).unwrap(),
            |child| child.0.id(),
        );
        let _ = selected_control_for(&root, &config, &entries[0].actor, governor_pid);
        let reader = Reader::new(&config, &entries[0]);
        let args = command_arguments(&root, &config, &entries, Mode::Create, u64::from(rebound));
        let mut output = Output::new(&entries);
        let profiles = output.profiles.clone();
        let mut humans = Humans::new(
            &peers,
            &reader,
            [
                None,
                Some(ReviewDecision::Approve),
                Some(ReviewDecision::Approve),
            ],
        );
        let human_ready = Arc::new(AtomicBool::new(false));
        let release_human = Arc::clone(&human_ready);
        let checks = Arc::new(AtomicU64::new(0));
        let initial_checks = Arc::clone(&checks);
        let directory = root.0.clone();
        let store = config.store.clone();
        let host_profile = config.profile.clone();
        let scope = entries[0].actor.scope;
        let human_socket = peers.socket(REQUESTS[0]);
        let check_governor = child.is_some();
        let peer = thread::spawn(move || {
            let settings = live_operator::Settings::read(&directory.join("operator.json")).unwrap();
            let mut socket = operator_tests::connect(&settings);
            let requested = if rebound {
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                }
            } else {
                FileTopologyAction::Refresh
            };
            let (action, before) = await_window(&mut socket, scope, requested);
            initial_checks.store(before.source_checks, Ordering::Release);
            let loaded = recipe::load(
                &directory.join("recipe.json"),
                host_profile.delivery.scope.tenant,
                host_profile.delivery.limits.bytes,
            )
            .unwrap();
            assert!(matches!(
                FileOversight::read_decoder_text_progress(
                    &store,
                    &host_profile,
                    &loaded.decoder,
                    &loaded.tokenizer,
                    7
                ),
                Err(JournalError::Contract(Error::Missing))
            ));
            assert_eq!(
                FileOversight::read_publication(&store, &host_profile)
                    .unwrap()
                    .executions,
                0
            );
            if check_governor {
                write_complete(
                    &directory.join("window-open"),
                    b"original topology opportunity",
                );
                wait(&directory.join("governor-queued"));
                for _ in 0..4 {
                    let plan = operator_exchange(
                        &mut socket,
                        &encode_request(&next(scope, requested)).unwrap(),
                    );
                    assert_eq!(
                        field(operator_known(&plan, "topology-next"), "can_apply").as_bool(),
                        Some(true)
                    );
                }
                write_complete(
                    &directory.join("check-deferred"),
                    b"four acknowledged original turns",
                );
                wait(&directory.join("governor-deferred"));
            }
            if rebound {
                write_complete(&directory.join("graph-1.json"), mediation::graph(2));
            }
            // Both selections were frozen before the original owner started.
            // Live operation and final retention must survive their removal.
            fs::remove_file(directory.join("selected-topology-2.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-2.json")).unwrap();
            let completed = complete_control(&mut socket, &action, before, rebound);
            if check_governor {
                wait(&directory.join("governor-resumed"));
            }
            wait(&human_socket);
            let before_human = FileOversight::read_publication(&store, &host_profile).unwrap();
            assert_eq!(
                before_human.executions, 0,
                "source certification cannot supply a human effect key"
            );
            if withdraw_graph {
                fs::remove_file(directory.join("graph-1.json")).unwrap();
            }
            let canonical = fs::read(store.join("delivery.bin")).unwrap();
            assert_eq!(operator_exchange(&mut socket, &action), completed);
            assert_eq!(
                fs::read(store.join("delivery.bin")).unwrap(),
                canonical,
                "cached source receipt must not repeat work or restore availability"
            );
            release_human.store(true, Ordering::Release);
        });
        let outcome = profile::command_with_clock(
            &args,
            None,
            || {
                if human_ready.load(Ordering::Acquire) {
                    humans.decisions[0] = Some(decision);
                }
                humans.poll();
                ElapsedTick(1000)
            },
            &mut output,
        );
        peer.join().unwrap();
        if let Some(child) = &mut child {
            child.finish();
        }
        let packets = humans.join();
        let replies = output.join();
        let saved = mediation::checkpoint(&root, 1);
        let allowed = decision == ReviewDecision::Approve && !withdraw_graph;
        assert_eq!(outcome.is_ok(), allowed, "{outcome:?}");
        assert_eq!(
            saved.expected().graph().spec().generation,
            1 + u64::from(rebound)
        );
        assert_eq!(
            saved.topology_bytes(),
            mediation::graph(1 + u64::from(rebound)).as_bytes()
        );
        assert!(saved.work().checks >= checks.load(Ordering::Acquire) + 1);
        assert!(saved.work().checks <= 32);
        assert_eq!(
            saved.last_operation(),
            saved.work().checks + u64::from(rebound)
        );
        let state = reader.publication();
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            4096
        );
        assert_eq!(saved.history_anchor().revision(), state.revision);
        let first = packets[0]
            .as_ref()
            .expect("independent human review after completed source control");
        assert_eq!(first.action().spec().policy_epoch, u64::from(rebound));
        assert_eq!(first.policy_generation(), 1);
        if allowed {
            assert!(replies.iter().all(executed));
            assert_eq!(replies.len(), 3);
            assert_eq!(
                (state.executions, state.payload.as_slice()),
                (3, b"AA".as_slice())
            );
            assert_eq!(state.control.ledger.epoch, u64::from(rebound));
            assert!(saved.available());
            assert!(saved.work().checks >= checks.load(Ordering::Acquire) + 6);
            assert!(reader.stream().confirmed.finished());
            let mut sessions = BTreeSet::new();
            let charged = packets
                .iter()
                .map(|packet| {
                    let packet = packet.as_ref().unwrap();
                    assert!(sessions.insert(packet.binding().session));
                    assert_eq!(packet.action().spec().policy_epoch, u64::from(rebound));
                    packet.action().spec().units
                })
                .sum::<u64>();
            assert_eq!(state.control.ledger.charged, charged);
            assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
        } else {
            assert_eq!(replies.len(), 1);
            assert!(!executed(&replies[0]));
            assert_eq!((state.executions, state.control.ledger.charged), (0, 0));
            assert!(state.payload.is_empty());
            assert!(packets[1].is_none() && packets[2].is_none());
            assert_eq!(reader.progress(7).numerical.numerical.sampled_draws, 2);
            reader.no_generation(8);
            if withdraw_graph {
                assert!(!saved.available());
            }
        }
        reader.no_generation(9);
        assert!(!root.0.join("governor.sock").exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(&profiles, &peers);
    }
}

#[test]
fn native_topology_stop_or_missing_source_after_rebind_prevents_sampling_and_retains_spent_custody()
{
    for independent_stop in [true, false] {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let _ = selected_control(&root, &config, &entries[0].actor);
        let reader = Reader::new(&config, &entries[0]);
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let args = command_arguments(&root, &config, &entries, Mode::Create, 1);
        let queued = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let prior_epoch = Arc::new(AtomicU64::new(u64::MAX));
        let checks = Arc::new(AtomicU64::new(0));
        let (sent, done, epoch, initial_checks) = (
            Arc::clone(&queued),
            Arc::clone(&finished),
            Arc::clone(&prior_epoch),
            Arc::clone(&checks),
        );
        let directory = root.0.clone();
        let scope = entries[0].actor.scope;
        let peer = thread::spawn(move || {
            let settings = live_operator::Settings::read(&directory.join("operator.json")).unwrap();
            let mut socket = operator_tests::connect(&settings);
            let (action, before) = await_window(
                &mut socket,
                scope,
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                },
            );
            epoch.store(before.authority_epoch, Ordering::Release);
            initial_checks.store(before.source_checks, Ordering::Release);
            write_complete(&directory.join("graph-1.json"), mediation::graph(2));
            fs::remove_file(directory.join("selected-topology-2.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-2.json")).unwrap();
            sent.store(true, Ordering::Release);
            socket.write_all(action.as_bytes()).unwrap();
            socket.write_all(b"\n").unwrap();
            socket.flush().unwrap();
            // Keep the original authenticated connection alive while the
            // independent Stop or current-source failure ends its owner.
            wait_flag(&done);
        });
        let mut interrupted = false;
        let mut stop = None;
        let mut output = Vec::new();
        let outcome = profile::command_with_clock(
            &args,
            None,
            || {
                if !interrupted
                    && queued.load(Ordering::Acquire)
                    && reader.publication().control.ledger.epoch
                        > prior_epoch.load(Ordering::Acquire)
                {
                    reader.no_generation(7);
                    assert_eq!(reader.publication().executions, 0);
                    if independent_stop {
                        // Connect synchronously before returning to the separate
                        // fresh-certification turn's original Stop checkpoint.
                        stop = Some(stopping_at(&peers, REQUESTS[0]));
                    } else {
                        fs::remove_file(root.0.join("graph-1.json")).unwrap();
                    }
                    interrupted = true;
                }
                ElapsedTick(1000)
            },
            &mut output,
        );
        finished.store(true, Ordering::Release);
        peer.join().unwrap();
        assert!(
            interrupted,
            "rebind must yield before fresh source certification"
        );
        assert!(outcome.is_err(), "{outcome:?}");
        assert!(
            output.is_empty(),
            "uncertified original source reached native actor intake"
        );
        if independent_stop {
            let receipt = stop.expect("original Stop peer connected").join().unwrap();
            assert!(receipt.acknowledged() && receipt.drained());
            assert_eq!(receipt.binding.operation, REQUESTS[0]);
        }
        let state = reader.publication();
        assert!(state.stop.is_some());
        assert_eq!(
            (
                state.executions,
                state.control.ledger.charged,
                state.control.ledger.reserved
            ),
            (0, 0, 0)
        );
        assert!(state.payload.is_empty() && state.control.ledger.stages.is_empty());
        assert_eq!(state.control.ledger.available, 4096);
        assert!(state.control.ledger.epoch > prior_epoch.load(Ordering::Acquire));
        for generation in [7, 8, 9] {
            reader.no_generation(generation);
        }
        let saved = mediation::checkpoint(&root, 1);
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.expected().graph().spec().inventory_generation, 2);
        assert_eq!(saved.topology_bytes(), mediation::graph(2).as_bytes());
        // A Stop ends the work and leaves the source readable. Only the removed
        // graph makes it unavailable.
        assert_eq!(saved.available(), independent_stop);
        assert_eq!(
            saved.work().checks,
            checks.load(Ordering::Acquire) + u64::from(!independent_stop)
        );
        assert_eq!(saved.last_operation(), saved.work().checks + 1);
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert_eq!(saved.minimum().authority_epoch, state.control.ledger.epoch);
        assert!(!root.0.join("selected-topology-2.json").exists());
        assert!(!root.0.join("selected-inventory-2.json").exists());
        assert!(!root.0.join("governor.sock").exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(&profiles, &peers);
    }
}
