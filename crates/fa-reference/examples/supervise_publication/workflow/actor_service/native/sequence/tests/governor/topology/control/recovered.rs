//! A live original prefix, exact anchored recovery and independent source
//! control precede new numerical work. Fixture models establish custody only.
use super::*;
use crate::workflow::actor_service::native::sequence::tests::andon_tests::EvaluatorProcess;
use crate::workflow::actor_service::{andon_settings, native::evaluation as native_evaluation};
use fa_reference::action::consequence::delivery::persistent::observed::guarded::{
    FileGuardSet, FileRecoveryRequirements, evaluation::andon::FileAndonRecoveryRequirements,
    mediated::FileTopologyRequirement,
};
use std::{os::unix::fs::MetadataExt, sync::mpsc};

#[path = "recovered/refusals.rs"]
mod refusals;

const RECOVERED_ROOT: &str = "FA_NATIVE_RECOVERED_TOPOLOGY_ROOT";
const RECOVERED_TEST: &str = "workflow::actor_service::native::sequence::tests::governor_tests::topology_tests::control::recovered::recovered_governor_keeps_its_original_connection_across_source_control_and_finish";
const FINISH_REQUEST: u64 = 94;

struct Prefix {
    reader: Reader,
    peers: PeerProfile,
    remaining: Vec<Entry>,
    packets: Vec<ReviewPacket>,
}

fn label(peer: &mut EvaluatorProcess, request: u64) {
    let (accepted, receipt) = peer.operation("label", request);
    assert!(accepted, "{}", String::from_utf8_lossy(&receipt));
    assert_eq!(field(&json(&receipt), "status").as_str(), Some("applied"));
}

fn evaluation(
    root: &Root,
    config: &Config,
    custody: &mut mediated::Selection,
    peer: &EvaluatorProcess,
    saved: Option<&TopologyCheckpoint>,
) {
    let settings = root.0.join("andon.json");
    fs::write(
        &settings,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/native_andon_operator.json"
        )),
    )
    .unwrap();
    let floors = saved.map(|saved| {
        let path = root.0.join("evaluation-recovery.json");
        let floor = saved.minimum();
        fs::write(&path, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            floor.journal_revision, floor.control_sequence, floor.authority_epoch)).unwrap();
        path
    });
    custody
        .select_evaluation(
            config,
            native_evaluation::Options::live(
                settings,
                peer.selected.socket_path().with_file_name("evaluator.json"),
                floors,
            ),
        )
        .unwrap();
}

fn prefix(root: &Root, evaluated: bool) -> Prefix {
    let (mut config, mut entries, peers) = selected(root, false);
    config.profile.delivery.total = 4096;
    let mut remaining = entries.split_off(2);
    let mut finish_actor = remaining[0].actor.clone();
    finish_actor.request = FINISH_REQUEST;
    finish_actor.socket = root.0.join("actor-94.sock");
    let mut finish_inputs = recipe::load(
        &root.0.join("recipe.json"),
        config.profile.delivery.scope.tenant,
        config.profile.delivery.limits.bytes,
    )
    .unwrap();
    finish_inputs.generation = 9;
    remaining.push(Entry {
        actor: finish_actor,
        inputs: finish_inputs,
        release: Release::Finish,
        precheck: None,
    });
    let reader = Reader::new(&config, &entries[0]);
    let mut custody = governance(
        root,
        &config,
        &entries[0].actor,
        Mode::Create,
        std::process::id().checked_add(10_000).unwrap(),
        None,
    );
    let evaluator_root = Root::new();
    let mut evaluator =
        evaluated.then(|| EvaluatorProcess::start(&evaluator_root, &entries[0].actor, 4));
    if let Some(peer) = &evaluator {
        evaluation(root, &config, &mut custody, peer, None);
    }
    let (offered, offers) = mpsc::channel();
    let (release, decisions) = mpsc::channel();
    let human =
        operator_tests::held_reviews(peers.clone(), REQUESTS[..2].to_vec(), offered, decisions);
    let independent = thread::spawn(move || {
        for request in REQUESTS[..2].iter().copied() {
            let (actual, _) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(actual, request);
            if let Some(peer) = &mut evaluator {
                label(peer, request);
            }
            release.send(Some(ReviewDecision::Approve)).unwrap();
        }
        if let Some(peer) = evaluator {
            peer.finish();
        }
    });
    let mut output = Output::new(&entries);
    mediated::run(
        config,
        entries,
        &peers,
        None,
        Mode::Create,
        &custody,
        crate::workflow::clock,
        &mut output,
    )
    .unwrap();
    independent.join().unwrap();
    let packets = human.join().unwrap();
    assert_eq!(packets.len(), 2);
    assert!(output.join().iter().all(executed));
    assert_eq!(
        (
            reader.publication().executions,
            reader.publication().payload
        ),
        (2, b"AA".to_vec())
    );
    let numerical = reader.progress(8).numerical.numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (8, 4));
    assert_ne!(numerical.numerical, Default::default());
    assert_ne!(numerical.monitoring, Default::default());
    assert!(!reader.stream().confirmed.finished());
    assert!(mediation::checkpoint(root, 1).work().checks > 0);
    Prefix {
        reader,
        peers,
        remaining,
        packets,
    }
}

fn recovery_control(
    root: &Root,
    config: &Config,
    entry: &Entry,
    saved: &TopologyCheckpoint,
    draws: u64,
    governor_pid: u32,
) -> (mediated::Selection, operator::Selection) {
    let mode = Mode::AfterMessage(REQUESTS[1]);
    // Write the complete independently selected original recovery inventory.
    drop(governance(
        root,
        config,
        &entry.actor,
        mode,
        governor_pid,
        Some(saved),
    ));
    fs::write(root.0.join("selected-topology-3.json"), mediation::graph(3)).unwrap();
    fs::copy(
        root.0.join("inventory-2.json"),
        root.0.join("selected-inventory-3.json"),
    )
    .unwrap();
    let path = root.0.join("operator.json");
    let initial = fs::read_to_string(&path).unwrap();
    let document = initial.replacen("\"exchange_limit\":8", "\"exchange_limit\":256", 1)
        .replacen('{', &format!(
            r#"{{"topology_control":{{"queries":96,"operations":1,"pause_after_sampled_draws":{draws},"successors":[{{"id":{SUCCESSOR},"topology_path":{},"inventory_path":{}}}],"authority":"control_original_topology"}},"#,
            live_governor::protocol::quote(root.0.join("selected-topology-3.json").to_str().unwrap()),
            live_governor::protocol::quote(root.0.join("selected-inventory-3.json").to_str().unwrap())), 1);
    assert_ne!(initial, document);
    fs::write(&path, document).unwrap();
    let operator = operator::Selection::new_governed_topology(
        live_operator::Settings::read(&path).unwrap(),
        GENERATION,
    )
    .unwrap();
    let mut custody = mediation::selection(root, config, mode, true);
    custody
        .select_governance(
            config,
            mediated::GovernancePaths {
                governor: root.0.join("governor.json"),
                operator: path,
                generation: GENERATION,
                requirements: Some(root.0.join("native-requirements.json")),
            },
        )
        .unwrap();
    (custody, operator)
}

fn await_recovered_window(
    socket: &mut UnixStream,
    scope: Scope,
    action: FileTopologyAction,
    source_epoch: u64,
    source_checks: u64,
    actor_revision: u64,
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
            (before.graph_generation, before.inventory_generation),
            (2, 2)
        );
        assert_eq!(before.authority_epoch, source_epoch + 3);
        assert_eq!(before.actor_revision, actor_revision);
        assert!(before.source_checks > source_checks);
        assert_eq!(
            before.source_read_bytes,
            before.source_checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        return (
            live_governor::protocol::json(field(value, "action")),
            before,
        );
    }
    panic!("the recovered original Message never opened its selected source opportunity");
}

fn complete_recovered_control(
    socket: &mut UnixStream,
    action: &str,
    before: FileTopologyBasis,
    rebound: bool,
) {
    let reply = operator_exchange(socket, action);
    assert_eq!(
        field(operator_known(&reply, "topology-control"), "phase").as_str(),
        Some("pending")
    );
    for _ in 0..32 {
        let reply = operator_exchange(socket, action);
        let value = operator_known(&reply, "topology-control");
        if field(value, "phase").as_str() == Some("completed") {
            let after = field(value, "after");
            assert_eq!(number(after, "graph_generation"), 2 + u64::from(rebound));
            assert_eq!(
                number(after, "inventory_generation"),
                2 + u64::from(rebound)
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
            return;
        }
        assert_ne!(field(value, "phase").as_str(), Some("failed"), "{reply:?}");
    }
    panic!("recovered source control never reached verified completion");
}

fn governor_request(socket: &mut UnixStream, settings: &live_governor::Settings, query: u64) {
    let scope = live_governor::protocol::scope_json(settings.scope);
    let request = format!(
        r#"{{"schema":"fa.policy-governor-request/1","scope":{scope},"verb":"get","query":"{query}"}}"#
    );
    socket
        .write_all(&u32::try_from(request.len()).unwrap().to_be_bytes())
        .unwrap();
    socket.write_all(request.as_bytes()).unwrap();
    socket.flush().unwrap();
}

fn governor_response(socket: &mut UnixStream, epoch: u64) {
    let mut header = [0; 4];
    socket.read_exact(&mut header).unwrap();
    let size = u32::from_be_bytes(header) as usize;
    assert!(size > 0 && size <= live_governor::protocol::MAX_RESPONSE_BYTES);
    let mut bytes = vec![0; size];
    socket.read_exact(&mut bytes).unwrap();
    let parsed = json(&bytes);
    let value = known(&parsed, "inspect");
    assert_eq!(number(value, "authority_epoch"), epoch);
    assert_eq!(number(value, "policy_generation"), 1);
    assert_eq!(
        number(at(value, &["numerical_replay"]), "remaining_events"),
        8192
    );
}

#[test]
fn recovered_governor_keeps_its_original_connection_across_source_control_and_finish() {
    let Some(root) = std::env::var_os(RECOVERED_ROOT).map(PathBuf::from) else {
        return;
    };
    wait(&root.join("recovered-window"));
    let settings = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let mut socket = crate::test_directory::connect(&settings.socket);
    settings.supervisor.verify(&socket).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    governor_request(&mut socket, &settings, 81);
    write_complete(
        &root.join("recovered-governor-queued"),
        b"authenticated original governor",
    );
    wait(&root.join("recovered-check-deferred"));
    socket.set_nonblocking(true).unwrap();
    let mut byte = [0; 1];
    assert!(
        matches!(socket.read(&mut byte), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
    );
    write_complete(
        &root.join("recovered-governor-deferred"),
        b"same exact quiet boundary",
    );
    socket.set_nonblocking(false).unwrap();
    governor_response(&mut socket, 4);
    write_complete(
        &root.join("recovered-governor-resumed"),
        b"original grant survived rebind",
    );
    wait(&root.join("recovered-finish-review"));
    governor_request(&mut socket, &settings, 82);
    governor_response(&mut socket, 4);
    write_complete(
        &root.join("recovered-governor-reused"),
        b"same connection and finite allowance",
    );
}

#[test]
fn recovered_native_source_control_keeps_spent_work_and_requires_new_human_keys() {
    for (rebound, evaluated, decision, lose_source) in [
        (false, false, ReviewDecision::Approve, false),
        (true, true, ReviewDecision::Approve, false),
        (true, false, ReviewDecision::Reject, false),
        (true, false, ReviewDecision::Approve, true),
    ] {
        let root = Root::new();
        let Prefix {
            reader,
            peers,
            remaining,
            packets: original_packets,
        } = prefix(&root, evaluated);
        let saved = mediation::checkpoint(&root, 1);
        let original = reader.progress(8);
        let before = reader.publication();
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        let expected_epoch = saved.minimum().authority_epoch + 3 + u64::from(rebound);
        config.programs = fixture::native_programs_at_epoch(&root, expected_epoch);
        let mut governor = evaluated.then(|| {
            GovernorChild(
                ProcessCommand::new(std::env::current_exe().unwrap())
                    .args(["--exact", RECOVERED_TEST, "--nocapture"])
                    .env(RECOVERED_ROOT, &root.0)
                    .spawn()
                    .unwrap(),
            )
        });
        let governor_pid = governor.as_ref().map_or_else(
            || std::process::id().checked_add(10_000).unwrap(),
            |child| child.0.id(),
        );
        let (mut custody, _) = recovery_control(
            &root,
            &config,
            &remaining[0],
            &saved,
            original.numerical.numerical.sampled_draws,
            governor_pid,
        );
        let evaluator_root = Root::new();
        let mut evaluator =
            evaluated.then(|| EvaluatorProcess::start(&evaluator_root, &remaining[0].actor, 4));
        if let Some(peer) = &evaluator {
            evaluation(&root, &config, &mut custody, peer, Some(&saved));
        }
        let mut args = command_arguments(
            &root,
            &config,
            &remaining,
            Mode::AfterMessage(REQUESTS[1]),
            expected_epoch,
        );
        if let Some(peer) = &evaluator {
            args.extend([
                "--andon".into(),
                root.0.join("andon.json").display().to_string(),
                "--evaluator-profile".into(),
                peer.selected
                    .socket_path()
                    .with_file_name("evaluator.json")
                    .display()
                    .to_string(),
                "--evaluation-recovery".into(),
                root.0
                    .join("evaluation-recovery.json")
                    .display()
                    .to_string(),
            ]);
        }
        let allowed = decision == ReviewDecision::Approve && !lose_source;
        let requests = if allowed {
            vec![REQUESTS[2], FINISH_REQUEST]
        } else {
            vec![REQUESTS[2]]
        };
        let (offered, offers) = mpsc::channel();
        let (release, decisions) = mpsc::channel();
        let human =
            operator_tests::held_reviews(peers.clone(), requests.clone(), offered, decisions);
        let directory = root.0.clone();
        let store = reader.store.clone();
        let host_profile = reader.profile.clone();
        let original_numerical = original.numerical.numerical.clone();
        let source_epoch = saved.minimum().authority_epoch;
        let source_checks = saved.work().checks;
        let retained = before.clone();
        let scope = remaining[0].actor.scope;
        let checks = Arc::new(AtomicU64::new(0));
        let initial_checks = Arc::clone(&checks);
        let peer = thread::spawn(move || {
            // Configuration owns Rc-backed graphs/model/tokenizer data. Load
            // it in this independent peer instead of moving owner state across
            // threads or adding a Send escape hatch to the numerical types.
            let operator = live_operator::Settings::read(&directory.join("operator.json")).unwrap();
            let loaded = recipe::load(
                &directory.join("recipe.json"),
                host_profile.delivery.scope.tenant,
                host_profile.delivery.limits.bytes,
            )
            .unwrap();
            let mut socket = operator_tests::connect(&operator);
            let action = if rebound {
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                }
            } else {
                FileTopologyAction::Refresh
            };
            let (command, boundary) = await_recovered_window(
                &mut socket,
                scope,
                action,
                source_epoch,
                source_checks,
                original_numerical.actor_revision,
            );
            initial_checks.store(boundary.source_checks, Ordering::Release);
            let current = FileOversight::read_decoder_text_progress(
                &store,
                &host_profile,
                &loaded.decoder,
                &loaded.tokenizer,
                8,
            )
            .unwrap();
            assert!(current.numerical.paused);
            assert_eq!(current.numerical.numerical, original_numerical);
            assert_eq!(
                (current.publication.executions, current.publication.payload),
                (retained.executions, retained.payload.clone())
            );
            assert_eq!(
                current.publication.control.ledger.charged,
                retained.control.ledger.charged
            );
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
            let governor_inode = fs::metadata(directory.join("governor.sock")).unwrap().ino();
            let evaluator_inode = evaluator
                .as_ref()
                .map(|peer| fs::metadata(peer.selected.socket_path()).unwrap().ino());
            if evaluated {
                write_complete(
                    &directory.join("recovered-window"),
                    b"same paused numerical owner",
                );
                wait(&directory.join("recovered-governor-queued"));
                for _ in 0..4 {
                    let reply = operator_exchange(
                        &mut socket,
                        &encode_request(&next(scope, action)).unwrap(),
                    );
                    assert_eq!(
                        field(operator_known(&reply, "topology-next"), "can_apply").as_bool(),
                        Some(true)
                    );
                }
                write_complete(
                    &directory.join("recovered-check-deferred"),
                    b"four original operator turns",
                );
                wait(&directory.join("recovered-governor-deferred"));
            }
            if rebound {
                write_complete(&directory.join("graph-2.json"), mediation::graph(3));
            }
            fs::remove_file(directory.join("selected-topology-3.json")).unwrap();
            fs::remove_file(directory.join("selected-inventory-3.json")).unwrap();
            complete_recovered_control(&mut socket, &command, boundary, rebound);
            if evaluated {
                wait(&directory.join("recovered-governor-resumed"));
            }
            for (index, request) in requests.into_iter().enumerate() {
                let (actual, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
                assert_eq!(actual, request);
                assert_eq!(packet.action().spec().policy_epoch, expected_epoch);
                assert_eq!(
                    fs::metadata(directory.join("governor.sock")).unwrap().ino(),
                    governor_inode
                );
                assert_eq!(
                    FileOversight::read_publication(&store, &host_profile)
                        .unwrap()
                        .executions,
                    2 + index as u64
                );
                if let Some(peer) = &mut evaluator {
                    assert_eq!(
                        Some(fs::metadata(peer.selected.socket_path()).unwrap().ino()),
                        evaluator_inode
                    );
                    label(peer, request);
                }
                if evaluated && index == 1 {
                    write_complete(
                        &directory.join("recovered-finish-review"),
                        b"fresh Finish human key withheld",
                    );
                    wait(&directory.join("recovered-governor-reused"));
                }
                if lose_source {
                    fs::remove_file(directory.join("graph-2.json")).unwrap();
                }
                release.send(Some(decision)).unwrap();
            }
            if let Some(peer) = evaluator {
                peer.finish();
            }
        });
        let mut output = Output::new(&remaining);
        let profiles = output.profiles.clone();
        let result = profile::command_with_clock(&args, None, crate::workflow::clock, &mut output);
        peer.join().unwrap();
        if let Some(governor) = &mut governor {
            governor.finish();
        }
        let packets = human.join().unwrap();
        let replies = output.join();
        assert_eq!(result.is_ok(), allowed, "{result:?}");
        let state = reader.publication();
        let final_source = mediation::checkpoint(&root, 2);
        assert_eq!(
            final_source.expected().graph().spec().generation,
            2 + u64::from(rebound)
        );
        assert_eq!(
            final_source.expected().source_limits(),
            saved.expected().source_limits()
        );
        assert_eq!(
            final_source.topology_bytes(),
            mediation::graph(2 + u64::from(rebound)).as_bytes()
        );
        assert!(final_source.work().checks > checks.load(Ordering::Acquire));
        assert_eq!(final_source.history_anchor().revision(), state.revision);
        assert!(state.control.ledger.charged >= before.control.ledger.charged);
        assert_eq!(
            state.control.ledger.available + state.control.ledger.charged,
            4096
        );
        assert_eq!(state.control.ledger.reserved, 0);
        let final_numerical = reader.progress(9).numerical.numerical;
        assert_eq!(
            (final_numerical.position, final_numerical.sampled_draws),
            (12, 6)
        );
        let prior_command = reader.progress(8).text.command().clone();
        assert!(&prior_command == original.text.command());
        let continuation = reader.progress(9);
        assert_eq!(
            continuation.text.command().position(),
            original.numerical.numerical.position
        );
        assert_eq!(
            continuation.text.command().actor_revision(),
            original.numerical.numerical.actor_revision
        );
        assert!(packets.iter().all(|packet| {
            original_packets
                .iter()
                .all(|old| old.binding().session != packet.binding().session)
        }));
        if evaluated {
            let accounting =
                andon_settings::Settings::decode(&fs::read(root.0.join("andon.json")).unwrap())
                    .unwrap();
            let governor = live_governor::Settings::read(&root.0.join("governor.json")).unwrap();
            let expected = FileAndonRecoveryRequirements::new(
                FileRecoveryRequirements {
                    guards: FileGuardSet {
                        stream: Some(reader.stream),
                        decoder: Some(reader.decoder.clone()),
                        decoder_stop: None,
                        source: Some(config.source_policy),
                        identity: None,
                        campaigns: Some(governor.campaign_requirement()),
                        credential: None,
                        judges: Default::default(),
                    },
                    effective_policy: reader.profile.delivery.policy.clone(),
                    credential_epoch: None,
                    minimum: final_source.minimum(),
                },
                accounting.config.clone(),
                accounting.windows.clone(),
                0,
            )
            .unwrap();
            let topology = FileTopologyRequirement {
                initial: saved.expected().graph().clone(),
                current: final_source.expected().graph().clone(),
                available: final_source.available(),
            };
            let retained = FileOversight::read_mediated_andon_guarded(
                &reader.store,
                &reader.profile,
                &expected,
                &topology,
                &accounting.protocol,
                final_source.history_anchor(),
            )
            .unwrap();
            assert_eq!(retained.credibility.report.retained_cases, 4);
            assert_eq!(retained.credibility.report.pending_cases, 0);
            assert_eq!(retained.credibility.report.benign_origins, 4);
            assert_eq!(retained.accounting.windows()[&1].false_stops, 0);
        }
        if allowed {
            assert_eq!(replies.len(), 2);
            assert!(replies.iter().all(executed));
            assert_eq!((state.executions, state.payload), (4, b"AAA".to_vec()));
            assert!(reader.stream().confirmed.finished());
            let charged = before.control.ledger.charged
                + packets
                    .iter()
                    .map(|packet| packet.action().spec().units)
                    .sum::<u64>();
            assert_eq!(state.control.ledger.charged, charged);
            assert!(final_source.available());
        } else {
            assert_eq!(replies.len(), 1);
            assert!(!executed(&replies[0]));
            assert_eq!((state.executions, state.payload), (2, b"AA".to_vec()));
            assert_eq!(state.control.ledger.charged, before.control.ledger.charged);
            assert!(!reader.stream().confirmed.finished());
            if lose_source {
                assert!(!final_source.available());
            }
        }
        assert!(!root.0.join("operator.sock").exists());
        assert!(!root.0.join("governor.sock").exists());
        closed(&profiles, &peers);
    }
}
