//! A real held native frame receives a separately paid successor congress under
//! the original topology owner. Synthetic helpers establish custody, not quality.
use super::super::super::mediated_tests as source;
use super::*;
use crate::workflow::actor_service::native::{self, anchors as native_history, topology};
use fa_reference::action::consequence::delivery::persistent::observed::mediation::source::TOPOLOGY_REFRESH_READ_BYTES;

const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

fn single_source(
    root: &Root,
    config: &Config,
    checks: u64,
) -> (native_history::Selection, topology::Selection) {
    let graph = source::graph(1)
        .replace("\"checks\": 32", &format!("\"checks\": {checks}"))
        .replace(
            &format!("\"read_bytes\": {}", 32 * TOPOLOGY_REFRESH_READ_BYTES),
            &format!("\"read_bytes\": {}", checks * TOPOLOGY_REFRESH_READ_BYTES),
        );
    fs::write(root.0.join("graph-1.json"), graph).unwrap();
    fs::write(root.0.join("inventory-1.json"), INVENTORY).unwrap();
    let path = root.0.join("topology-1.json");
    fs::write(&path, format!(r#"{{"schema_version":"fa.mediated-create/2","topology_path":"{}","inventory_path":"{}","retain_checkpoint":"{}"}}"#,
        root.0.join("graph-1.json").display(), root.0.join("inventory-1.json").display(),
        root.0.join("source-1").display())).unwrap();
    let history = native_history::Options::from_paths(
        None,
        Some(root.0.join("history-1").display().to_string()),
    )
    .unwrap()
    .admit(config, false)
    .unwrap()
    .unwrap();
    let selected = topology::Selection::read(config, &path, false, Some(&history), None).unwrap();
    (history, selected)
}

fn peer_reader(root: &Path, store: PathBuf, profile: FileOversightProfile) -> Reader {
    // Numerical assets contain Rc custody; reconstruct only the independent
    // read-only verifier inside its thread, never move the live owner.
    let inputs = recipe::load(
        &root.join("recipe.json"),
        profile.delivery.scope.tenant,
        profile.delivery.limits.bytes,
    )
    .unwrap();
    Reader {
        store,
        profile,
        decoder: inputs.decoder,
        tokenizer: inputs.tokenizer,
        stream: inputs.stream,
    }
}

fn same_output(before: &FileTextProgressSnapshot, after: &FileTextProgressSnapshot) {
    assert_eq!(
        after.numerical.numerical, before.numerical.numerical,
        "a successor congress cannot repeat inference or sampling"
    );
    assert_eq!(after.text.command(), before.text.command());
    assert_eq!(
        after.text.generation_revision(),
        before.text.generation_revision()
    );
    assert_eq!(after.text.finish(), before.text.finish());
    assert_eq!(after.text.bytes(), before.text.bytes());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Decision {
    Approve,
    Reject,
    ChangeFinalTopology,
    ExhaustChecks,
}

#[test]
fn native_topology_held_successor_keeps_frozen_generation_and_both_publication_keys() {
    for decision in [
        Decision::Approve,
        Decision::Reject,
        Decision::ChangeFinalTopology,
        Decision::ExhaustChecks,
    ] {
        // The start and the second review spend two checks. A budget of two is
        // legal, and leaves none for the release that both keys approved.
        let checks = if decision == Decision::ExhaustChecks {
            2
        } else {
            3
        };
        let refused = matches!(
            decision,
            Decision::ChangeFinalTopology | Decision::ExhaustChecks
        );
        let root = Root::new();
        let (mut config, mut entries, reviewer) = selected(&root, true);
        config.profile.delivery.total = 4096;
        hold_helpers(&mut config, &root);
        let mut entry = entries.remove(0);
        entry.actor.reply_ms = 1000;
        let reader = Reader::new(&config, &entry);
        let (history, topology) = single_source(&root, &config, checks);
        let mut selected = chosen(&root, &entry.actor, 1);
        // The explicit convening grant alone chooses the generated control
        // mount. Observation or Fence must not accidentally enable the path.
        selected.settings.fence = None;
        selected.settings.inspection_queries = 0;
        let settings = selected.settings.clone();
        let peer_root = root.0.clone();
        let store = reader.store.clone();
        let profile = reader.profile.clone();
        let human_profile = reviewer.clone();
        let (offered, offers) = mpsc::channel();
        let (release, decisions) = mpsc::channel();
        let human = held_reviews(reviewer.clone(), vec![91], offered, decisions);
        let observer = thread::spawn(move || {
            let read = peer_reader(&peer_root, store, profile);
            let mut socket = connect(&settings);
            let plan = held_plan(&mut socket, &settings, 91, 92);
            let command = convene(settings.scope, &plan);
            let before = read.progress(7);
            assert_eq!(before.publication.executions, 0);
            assert_eq!(
                (
                    before.publication.control.ledger.reserved,
                    before.publication.control.ledger.charged
                ),
                (0, 0)
            );
            assert!(!human_profile.socket(91).exists());
            assert_eq!(
                runs(&peer_root.join("native-held-runs")),
                BTreeMap::from([(91, 2)])
            );
            fs::write(peer_root.join("allow-native-92"), b"available").unwrap();
            let cut = fs::read(read.store.join("delivery.bin")).unwrap();
            for _ in 0..3 {
                let still_held = exchange(
                    &mut socket,
                    &plan_request(settings.scope, 91, 92),
                    settings.response_bytes,
                );
                assert_eq!(convene(settings.scope, &still_held), command);
                assert_eq!(
                    runs(&peer_root.join("native-held-runs")),
                    BTreeMap::from([(91, 2)])
                );
            }
            assert_eq!(
                fs::read(read.store.join("delivery.bin")).unwrap(),
                cut,
                "restored helpers and polling cannot request another congress"
            );
            outcome(
                &exchange(&mut socket, &command, settings.response_bytes),
                "pending",
            );
            let (request, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(request, 91);
            assert_eq!(
                ReleaseFrame::decode(&packet.action().spec().payload)
                    .unwrap()
                    .message(),
                Some("A")
            );
            let after = read.progress(7);
            same_output(&before, &after);
            assert_eq!(
                after.publication.executions, 0,
                "new helper agreement cannot supply the human key"
            );
            assert_eq!(after.publication.control.ledger.charged, 0);
            assert_eq!(
                runs(&peer_root.join("native-held-runs")),
                BTreeMap::from([(91, 2), (92, 2)])
            );
            let opened = exchange(&mut socket, &command, settings.response_bytes);
            outcome(&opened, "opened");
            let cut = fs::read(read.store.join("delivery.bin")).unwrap();
            drop(socket);
            socket = connect(&settings);
            assert_eq!(
                exchange(&mut socket, &command, settings.response_bytes),
                opened
            );
            assert_eq!(
                fs::read(read.store.join("delivery.bin")).unwrap(),
                cut,
                "an exact retry cannot add a source check, round or debit"
            );
            release
                .send(Some(if decision == Decision::Reject {
                    ReviewDecision::Reject
                } else {
                    ReviewDecision::Approve
                }))
                .unwrap();
        });
        let mut changed = false;
        let mut output = Output::new(std::slice::from_ref(&entry));
        let result = native::serve_lifecycle_with_topology(
            config,
            (&entry.actor, &reviewer),
            entry.inputs,
            (false, None, None, finish::Intent::Existing),
            native::Services {
                operator: Some(&selected),
                precheck: None,
                history: Some(&history),
                evaluation: None,
            },
            Some(&topology),
            || {
                // Observe actual dispatch authorization, after both keys; the
                // original final refresh must still reject changed source bytes.
                if decision == Decision::ChangeFinalTopology
                    && !changed
                    && FileOversight::read_publication(&reader.store, &reader.profile).is_ok_and(
                        |state| state.control.ledger.charged != 0 && state.executions == 0,
                    )
                {
                    fs::write(root.0.join("graph-1.json"), source::graph(2)).unwrap();
                    changed = true;
                }
                ElapsedTick(1000)
            },
            &mut output,
        );
        observer.join().unwrap();
        let packets = human.join().unwrap();
        let replies = output.join();
        assert_eq!(replies.len(), 1);
        assert_eq!(changed, decision == Decision::ChangeFinalTopology);
        let published = decision == Decision::Approve;
        if !refused {
            assert!(result.is_ok(), "{decision:?}: {result:?}");
        }
        assert_eq!(executed(&replies[0]), published);
        let after = reader.progress(7);
        assert_eq!(
            (
                after.numerical.numerical.position,
                after.numerical.numerical.sampled_draws
            ),
            (4, 2)
        );
        assert_eq!(after.text.bytes().unwrap(), b"A");
        assert_eq!(after.publication.executions, u64::from(published));
        assert_eq!(after.publication.control.ledger.reserved, 0);
        assert_eq!(
            after.publication.control.ledger.charged,
            if published {
                packets[0].action().spec().units
            } else {
                0
            }
        );
        if refused {
            assert!(
                after
                    .publication
                    .control
                    .ledger
                    .stages
                    .values()
                    .any(|stage| *stage == fa_reference::action::ActionState::ConfirmedNotExecuted)
            );
        }
        let saved = source::checkpoint(&root, 1);
        assert_eq!(
            saved.work().checks,
            if decision == Decision::Reject {
                2
            } else {
                checks
            }
        );
        // A changed graph and a check that is not left withdraw it alike.
        assert_eq!(saved.available(), !refused);
        assert_eq!(saved.expected().graph().spec().generation, 1);
        assert_eq!(
            saved.history_anchor().revision(),
            after.publication.revision
        );
        assert!(!selected.settings.socket.exists());
        assert!(!reviewer.socket(91).exists() && !entry.actor.socket.exists());
    }
}

#[test]
fn native_topology_successor_never_begins_after_an_original_source_refusal() {
    for fault in ["changed", "missing", "policy-source"] {
        let root = Root::new();
        let (mut config, mut entries, reviewer) = selected(&root, true);
        config.profile.delivery.total = 4096;
        hold_helpers(&mut config, &root);
        let mut entry = entries.remove(0);
        entry.actor.reply_ms = 1000;
        let reader = Reader::new(&config, &entry);
        let (history, topology) = single_source(&root, &config, 3);
        let selected = chosen(&root, &entry.actor, 1);
        let settings = selected.settings.clone();
        let peer_root = root.0.clone();
        let store = reader.store.clone();
        let profile = reader.profile.clone();
        let human_profile = reviewer.clone();
        let observer = thread::spawn(move || {
            let read = peer_reader(&peer_root, store, profile);
            let mut socket = connect(&settings);
            let plan = held_plan(&mut socket, &settings, 91, 92);
            let command = convene(settings.scope, &plan);
            let before = read.progress(7);
            fs::write(peer_root.join("allow-native-92"), b"available").unwrap();
            match fault {
                "changed" => fs::write(peer_root.join("graph-1.json"), source::graph(2)).unwrap(),
                "missing" => fs::remove_file(peer_root.join("inventory-1.json")).unwrap(),
                "policy-source" => fs::remove_file(peer_root.join("evidence.json")).unwrap(),
                _ => unreachable!(),
            }
            outcome(
                &exchange(&mut socket, &command, settings.response_bytes),
                "pending",
            );
            let started = Instant::now();
            loop {
                assert!(started.elapsed() < Duration::from_secs(10));
                let response = exchange(&mut socket, &command, settings.response_bytes);
                if field(value(&response, "convene").unwrap(), &["outcome"]).as_str()
                    == Some("failed")
                {
                    outcome(&response, "failed");
                    assert_eq!(
                        exchange(&mut socket, &command, settings.response_bytes),
                        response
                    );
                    break;
                }
                pause(1);
            }
            same_output(&before, &read.progress(7));
            assert_eq!(
                runs(&peer_root.join("native-held-runs")),
                BTreeMap::from([(91, 2)])
            );
            assert!(!human_profile.socket(91).exists());
        });
        let mut output = Output::new(std::slice::from_ref(&entry));
        let result = native::serve_lifecycle_with_topology(
            config,
            (&entry.actor, &reviewer),
            entry.inputs,
            (false, None, None, finish::Intent::Existing),
            native::Services {
                operator: Some(&selected),
                precheck: None,
                history: Some(&history),
                evaluation: None,
            },
            Some(&topology),
            || ElapsedTick(1000),
            &mut output,
        );
        observer.join().unwrap();
        assert!(result.is_err(), "{fault}: {result:?}");
        let replies = output.join();
        assert_eq!(replies.len(), 1);
        assert!(!executed(&replies[0]));
        let after = reader.progress(7);
        assert_eq!(
            (
                after.numerical.numerical.position,
                after.numerical.numerical.sampled_draws
            ),
            (4, 2)
        );
        assert_eq!(
            (
                after.publication.executions,
                after.publication.control.ledger.charged,
                after.publication.control.ledger.reserved
            ),
            (0, 0, 0)
        );
        assert!(after.publication.stop.is_some());
        let saved = source::checkpoint(&root, 1);
        assert_eq!(saved.work().checks, 2);
        assert_eq!(
            saved.history_anchor().revision(),
            after.publication.revision
        );
        assert_eq!(saved.expected().graph().spec().generation, 1);
        assert!(!entry.actor.socket.exists() && !selected.settings.socket.exists());
    }
}

fn resident_operator(root: &Root, actor: &Profile, operations: usize) -> PathBuf {
    let scope = actor.scope;
    let identity = actor.supervisor;
    let path = root.0.join("operator.json");
    fs::write(&path, format!(r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},"operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":8,"connection_limit":8,"exchange_limit":1024,
        "runtime_ms":15000,"poll_ms":1,"inspection_queries":8,
        "explanation_queries":0,"explanation_replay_events":0,"explanation_disclosure":"none",
        "convening":{{"queries":1024,"operations":{operations},"authority":"convene_held_review"}},
        "fence":{{"max_replay_events":{MAX_FENCE_REPLAY_EVENTS},"numerical_replay_events":{MAX_FENCE_REPLAY_EVENTS},"authority":"stop_original_admission"}}}}"#,
        scope.tenant, scope.principal, scope.run, scope.branch, scope.authority,
        root.0.display(), identity.uid(), identity.gid(), identity.pid().unwrap(),
        identity.uid(), identity.gid(), identity.pid().unwrap())).unwrap();
    path
}

#[test]
fn resident_topology_message_and_finish_convening_share_one_finite_original_grant() {
    for operations in [1, 3] {
        let root = Root::new();
        let (mut config, mut entries, reviewer) = selected(&root, true);
        config.profile.delivery.total = 4096;
        hold_helpers(&mut config, &root);
        for entry in &mut entries {
            entry.actor.reply_ms = 1000;
        }
        let reader = Reader::new(&config, &entries[0]);
        let path = resident_operator(&root, &entries[0].actor, operations);
        let selected = operator::Selection::read(&path, 41).unwrap();
        let settings = selected.settings.clone();
        let mut custody = source::selection(&root, &config, Mode::Create, true);
        custody.select_operator(&config, &path, 41).unwrap();
        let peer_root = root.0.clone();
        let actor_profile = entries[0].actor.clone();
        let human_profile = reviewer.clone();
        let store = reader.store.clone();
        let profile = reader.profile.clone();
        let (offered, offers) = mpsc::channel();
        let (release, decisions) = mpsc::channel();
        let human = held_reviews(
            reviewer.clone(),
            REQUESTS[..operations].to_vec(),
            offered,
            decisions,
        );
        let observer = thread::spawn(move || {
            let read = peer_reader(&peer_root, store, profile);
            let mut socket = connect(&settings);
            let inode = fs::metadata(&settings.socket).unwrap().ino();
            let mut first = None;
            for (index, request_id) in REQUESTS.into_iter().take(operations).enumerate() {
                let round = 92 + 2 * index as u64;
                let plan = held_plan(&mut socket, &settings, request_id, round);
                let command = convene(settings.scope, &plan);
                let generation = if index == 0 { 7 } else { 8 };
                let before = read.progress(generation);
                assert_eq!(before.publication.executions, index as u64);
                assert!(!human_profile.socket(request_id).exists());
                fs::write(
                    peer_root.join(format!("allow-native-{round}")),
                    b"available",
                )
                .unwrap();
                outcome(
                    &exchange(&mut socket, &command, settings.response_bytes),
                    "pending",
                );
                let (offered, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
                assert_eq!(offered, request_id);
                let after = read.progress(generation);
                same_output(&before, &after);
                assert_eq!(after.publication.executions, index as u64);
                let frame = ReleaseFrame::decode(&packet.action().spec().payload).unwrap();
                assert_eq!(frame.is_finish(), index == 2);
                assert_eq!(frame.prior_messages(), vec!["A"; index.min(2)].as_slice());
                let opened = exchange(&mut socket, &command, settings.response_bytes);
                outcome(&opened, "opened");
                if let Some((old, receipt)) = &first {
                    assert_eq!(
                        exchange(&mut socket, old, settings.response_bytes),
                        *receipt
                    );
                } else {
                    first = Some((command, opened));
                }
                assert_eq!(fs::metadata(&settings.socket).unwrap().ino(), inode);
                drop(socket);
                socket = connect(&settings);
                release.send(Some(ReviewDecision::Approve)).unwrap();
            }
            if operations == 1 {
                let started = Instant::now();
                loop {
                    assert!(started.elapsed() < Duration::from_secs(10));
                    let reply = exchange(
                        &mut socket,
                        &plan_request(settings.scope, 92, 94),
                        settings.response_bytes,
                    );
                    if value(&reply, "convene-next").is_some_and(|plan| {
                        field(plan, &["block_reason"]).as_str() == Some("operation_limit")
                    }) {
                        break;
                    }
                    pause(10);
                }
                assert_eq!(
                    runs(&peer_root.join("native-held-runs")),
                    BTreeMap::from([(91, 2), (92, 2), (93, 2)])
                );
                assert!(!human_profile.socket(92).exists() && !human_profile.socket(93).exists());
                let (command, opened) = first.unwrap();
                assert_eq!(
                    exchange(&mut socket, &command, settings.response_bytes),
                    opened
                );
                let situation = exchange(
                    &mut socket,
                    &request(&actor_profile, "mediated-held-budget", Verb::Situation),
                    settings.response_bytes,
                );
                known(&situation);
                assert_eq!(summary(&situation, "executions"), 1);
                let acknowledged = exchange(
                    &mut socket,
                    &fence(&actor_profile, &situation),
                    settings.response_bytes,
                );
                assert_eq!(
                    field(&acknowledged, &["result", "kind"]).as_str(),
                    Some("fence")
                );
            }
        });
        let mut output = Output::new(&entries);
        let profiles = output.profiles.clone();
        let result = mediated::run(
            config,
            entries,
            &reviewer,
            None,
            Mode::Create,
            &custody,
            || ElapsedTick(1000),
            &mut output,
        );
        observer.join().unwrap();
        let packets = human.join().unwrap();
        let replies = output.join();
        let after = reader.progress(8);
        let saved = source::checkpoint(&root, 1);
        assert_eq!(
            saved.history_anchor().revision(),
            after.publication.revision
        );
        assert_eq!(
            (
                after.numerical.numerical.position,
                after.numerical.numerical.sampled_draws
            ),
            (8, 4)
        );
        assert_eq!(after.publication.control.ledger.reserved, 0);
        assert_eq!(
            after.publication.control.ledger.charged,
            packets
                .iter()
                .map(|packet| packet.action().spec().units)
                .sum::<u64>()
        );
        if operations == 1 {
            assert!(
                result
                    .unwrap_err()
                    .contains("1 of 3 confirmed Executed releases")
            );
            assert_eq!(replies.len(), 2);
            assert!(executed(&replies[0]) && !executed(&replies[1]));
            assert_eq!(after.publication.executions, 1);
            assert_eq!(after.publication.payload, b"A");
            assert!(after.publication.stop.is_some());
            assert_eq!(saved.work().checks, 4);
            assert!(!reader.stream().confirmed.finished());
        } else {
            result.unwrap();
            complete(
                &reader,
                &replies,
                &std::array::from_fn(|index| Some(packets[index].clone())),
            );
            assert_eq!(saved.work().checks, 9);
            assert_eq!(
                runs(&root.0.join("native-held-runs")),
                BTreeMap::from([(91, 2), (92, 2), (93, 2), (94, 2), (95, 2), (96, 2)])
            );
        }
        assert_eq!(saved.expected().graph().spec().generation, 1);
        closed(&profiles, &reviewer);
        assert!(!selected.settings.socket.exists());
    }
}
