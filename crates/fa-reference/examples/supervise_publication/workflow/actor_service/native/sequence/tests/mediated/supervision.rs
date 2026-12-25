//! Original resident topology with separately paid observations, admission Stop
//! and per-release exact prechecks. Real numerical work, helper processes and
//! authenticated clients establish composition, not deployment/model quality.
use super::super::{operator_tests as tower, precheck_tests as exact};
use super::*;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileFenceBasis, MAX_ANDON_WINDOW_REPLAY_EVENTS, MAX_FENCE_REPLAY_EVENTS,
};
use fa_reference::strict_json::Json;
use fa_reference::tower::{ReadArguments, TowerRequest, Verb};
use std::{
    os::unix::fs::MetadataExt,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
};

fn operator_profile(root: &Root, actor: &Profile, queries: usize, fence: bool) -> PathBuf {
    let scope = actor.scope;
    let identity = actor.supervisor;
    let fence = if fence {
        format!(
            r#", "fence":{{"max_replay_events":{MAX_FENCE_REPLAY_EVENTS},"numerical_replay_events":{MAX_FENCE_REPLAY_EVENTS},"authority":"stop_original_admission"}}"#
        )
    } else {
        String::new()
    };
    let path = root.0.join("operator.json");
    fs::write(
        &path,
        format!(
            r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":8,"connection_limit":8,"exchange_limit":32,
        "runtime_ms":15000,"poll_ms":1,"inspection_queries":{queries},
        "explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none"{fence}}}"#,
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

fn fence(actor: &Profile, situation: &Json) -> TowerRequest {
    let number = |path: &[&str]| {
        tower::field(situation, path)
            .as_str()
            .unwrap()
            .parse()
            .unwrap()
    };
    let mut request = tower::request(actor, "mediated-resident-stop", Verb::Fence);
    request.idempotency_key = Some("1201".into());
    request.arguments = ReadArguments::Fence {
        operation: 1201,
        expected: FileFenceBasis {
            scope: actor.scope,
            journal_revision: number(&[
                "result",
                "value",
                "knowledge",
                "basis",
                "journal_revision",
            ]),
            control_sequence: number(&[
                "result",
                "value",
                "knowledge",
                "basis",
                "control_sequence",
            ]),
            authority_epoch: tower::summary(situation, "policy_epoch"),
        },
    };
    request
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behavior {
    Approve,
    Reject,
    Fence,
    ChangeTopology,
    Deadline,
}

struct DeadlineOutput {
    profiles: Vec<Profile>,
    clock: Arc<AtomicU64>,
    pending: Vec<u8>,
    clients: Vec<JoinHandle<WireResponse>>,
}

impl Write for DeadlineOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let index = self.clients.len();
        let profile = self.profiles[index].clone();
        let document = std::mem::take(&mut self.pending);
        let clock = Arc::clone(&self.clock);
        self.clients.push(thread::spawn(move || {
            let response = actor(profile, document).join().unwrap();
            assert!(executed(&response));
            if index == 1 {
                // Expire only after the second original terminal reply. The
                // deadline boundary must not fabricate a final actor response.
                clock.store(16_000, Ordering::Release);
            }
            response
        }));
        Ok(())
    }
}

fn run_supervised(behavior: Behavior) {
    let root = Root::new();
    let (mut config, mut entries, peers) = selected(&root, true);
    config.profile.delivery.total = 4096;
    for entry in &mut entries {
        entry.actor.reply_ms = 1000;
    }
    let mut sockets = exact::select(&root, &mut entries, 0);
    if behavior == Behavior::Deadline {
        // This boundary control advances logical time between entries. The
        // other cases exercise every independently selected exact disclosure.
        for (entry, socket) in entries.iter_mut().zip(&mut sockets) {
            entry.precheck = None;
            *socket = None;
        }
    }
    let reader = Reader::new(&config, &entries[0]);
    let path = operator_profile(
        &root,
        &entries[0].actor,
        if behavior == Behavior::Fence { 2 } else { 1 },
        behavior == Behavior::Fence,
    );
    let original_operator = operator::Selection::read(&path, 41).unwrap();
    let settings = original_operator.settings.clone();
    let mut custody = selection(&root, &config, Mode::Create, true);
    custody.select_operator(&config, &path, 41).unwrap();
    let profiles = entries
        .iter()
        .map(|entry| entry.actor.clone())
        .collect::<Vec<_>>();
    let actor = profiles[0].clone();
    let store = reader.store.clone();
    let profile = reader.profile.clone();
    let live_graph = root.0.join("graph-1.json");
    let observed_sockets = sockets.clone();
    let count = if behavior == Behavior::Approve { 3 } else { 2 };
    let (offered, offers) = mpsc::channel();
    let (release, decisions) = mpsc::channel();
    let human = tower::held_reviews(
        peers.clone(),
        REQUESTS[..count].to_vec(),
        offered,
        decisions,
    );
    let clock = Arc::new(AtomicU64::new(1000));
    let change_clock = Arc::clone(&clock);
    let observer = thread::spawn(move || {
        let mut original_inode = None;
        for (index, expected_request) in REQUESTS[..count].iter().copied().enumerate() {
            let (request_id, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(request_id, expected_request);
            assert_eq!(packet.action().spec().policy_epoch, 0);
            assert!(packet.action().spec().deadline <= ElapsedTick(16_000));
            assert!(
                observed_sockets.iter().flatten().all(|path| !path.exists()),
                "actor disclosure must retire before the independent human key"
            );
            assert_eq!(
                FileOversight::read_publication(&store, &profile)
                    .unwrap()
                    .executions,
                index as u64,
                "neither original disclosure can substitute for human approval"
            );
            let mut socket = tower::connect(&settings);
            let inode = fs::metadata(&settings.socket).unwrap().ino();
            if let Some(original) = original_inode {
                assert_eq!(
                    inode, original,
                    "handoff replaced the original operator listener"
                );
            } else {
                original_inode = Some(inode);
            }
            let canonical = fs::read(store.join("delivery.bin")).unwrap();
            let situation = tower::exchange(
                &mut socket,
                &tower::request(
                    &actor,
                    &format!("resident-topology-{index}"),
                    Verb::Situation,
                ),
                settings.response_bytes,
            );
            if index == 0 || behavior == Behavior::Fence {
                tower::known(&situation);
                assert_eq!(tower::summary(&situation, "executions"), index as u64);
                assert_eq!(tower::summary(&situation, "pending_attempts"), 1);
            } else {
                assert_eq!(
                    tower::field(&situation, &["envelope", "reason_code"]).as_str(),
                    Some("BudgetExhausted"),
                    "handoff/reconnect renewed the original finite grant"
                );
            }
            assert_eq!(
                fs::read(store.join("delivery.bin")).unwrap(),
                canonical,
                "observation cannot mutate source, numerical work or authority"
            );
            if index == 1 {
                match behavior {
                    Behavior::Fence => {
                        let request = fence(&actor, &situation);
                        let acknowledged =
                            tower::exchange(&mut socket, &request, settings.response_bytes);
                        assert_eq!(
                            tower::field(&acknowledged, &["result", "kind"]).as_str(),
                            Some("fence")
                        );
                        assert_eq!(
                            tower::field(&acknowledged, &["result", "value", "knowledge", "state"])
                                .as_str(),
                            Some("known")
                        );
                        // The next round trip crosses the original Stop/drain
                        // checkpoint; the first receipt alone is not that proof.
                        assert_eq!(
                            tower::exchange(&mut socket, &request, settings.response_bytes),
                            acknowledged
                        );
                        let settled = FileOversight::read_publication(&store, &profile).unwrap();
                        drop(socket);
                        let mut socket = tower::connect(&settings);
                        assert_eq!(
                            tower::exchange(&mut socket, &request, settings.response_bytes),
                            acknowledged
                        );
                        assert_eq!(
                            FileOversight::read_publication(&store, &profile).unwrap(),
                            settled
                        );
                        release.send(None).unwrap();
                        return;
                    }
                    Behavior::ChangeTopology => {
                        fs::write(&live_graph, b"changed original topology").unwrap()
                    }
                    _ => {}
                }
            }
            drop(socket);
            if behavior == Behavior::Deadline {
                change_clock.store(2000, Ordering::Release);
            }
            release
                .send(Some(if index == 1 && behavior == Behavior::Reject {
                    ReviewDecision::Reject
                } else {
                    ReviewDecision::Approve
                }))
                .unwrap();
        }
    });
    let (result, replies) = if behavior == Behavior::Deadline {
        let mut output = DeadlineOutput {
            profiles: profiles.clone(),
            clock: Arc::clone(&clock),
            pending: Vec::new(),
            clients: Vec::new(),
        };
        let second_actor = profiles[1].socket.clone();
        let mut second_was_live = false;
        let result = mediated::run(
            config,
            entries,
            &peers,
            None,
            Mode::Create,
            &custody,
            || {
                if second_actor.exists() {
                    second_was_live = true;
                } else if second_was_live {
                    // run_retained drops the preceding actor ingress before
                    // retire checks the next boundary's clock. Hold that
                    // boundary until the client confirms the original reply;
                    // scheduling cannot allow a third generation first.
                    let waiting = Instant::now();
                    while clock.load(Ordering::Acquire) != 16_000 {
                        assert!(
                            waiting.elapsed() < Duration::from_secs(20),
                            "second original actor reply was not received before retirement"
                        );
                        pause(1);
                    }
                }
                ElapsedTick(clock.load(Ordering::Acquire))
            },
            &mut output,
        );
        assert!(second_was_live);
        assert!(output.pending.is_empty());
        let replies = output
            .clients
            .into_iter()
            .map(|client| client.join().unwrap())
            .collect::<Vec<_>>();
        (result, replies)
    } else {
        let mut output = exact::CheckedOutput::new(&entries, &reader, &peers, 0);
        let result = mediated::run(
            config,
            entries,
            &peers,
            None,
            Mode::Create,
            &custody,
            || ElapsedTick(clock.load(Ordering::Acquire)),
            &mut output,
        );
        (result, output.join())
    };
    observer.join().unwrap();
    let packets = human.join().unwrap();
    let checkpoint = checkpoint(&root, 1);
    if behavior == Behavior::Approve {
        result.unwrap();
        let packets = std::array::from_fn(|index| Some(packets[index].clone()));
        complete(&reader, &replies, &packets);
        assert_eq!(checkpoint.work().checks, 6);
    } else {
        assert!(
            result.is_err(),
            "no third release survives refusal or the original deadline"
        );
        assert_eq!(packets.len(), 2);
        assert_eq!(replies.len(), 2);
        assert!(executed(&replies[0]));
        assert_eq!(executed(&replies[1]), behavior == Behavior::Deadline);
        let state = reader.stream();
        let confirmed = if behavior == Behavior::Deadline { 2 } else { 1 };
        assert_eq!(state.publication.executions, confirmed as u64);
        assert_eq!(state.publication.payload, b"A".repeat(confirmed));
        assert_eq!(
            state.publication.control.ledger.charged,
            packets[..confirmed]
                .iter()
                .map(|packet| packet.action().spec().units)
                .sum::<u64>()
        );
        assert_eq!(state.publication.control.ledger.reserved, 0);
        assert!(!state.confirmed.finished());
        assert_eq!(reader.progress(8).numerical.numerical.position, 8);
        assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
        reader.no_generation(9);
        assert_eq!(
            checkpoint.work().checks,
            if matches!(behavior, Behavior::ChangeTopology | Behavior::Deadline) {
                4
            } else {
                3
            }
        );
        if matches!(behavior, Behavior::Fence | Behavior::Deadline) {
            assert!(state.publication.stop.is_some());
        }
        assert!(!peers.socket(REQUESTS[2]).exists());
    }
    assert_eq!(checkpoint.available(), behavior != Behavior::ChangeTopology);
    assert!(sockets.iter().flatten().all(|path| !path.exists()));
    assert!(!original_operator.settings.socket.exists());
    closed(&profiles, &peers);
}

#[test]
fn resident_topology_retains_per_release_prechecks_and_one_standalone_operator_grant() {
    run_supervised(Behavior::Approve);
}

#[test]
fn resident_topology_supervision_preserves_human_source_stop_and_original_deadline() {
    for behavior in [
        Behavior::Reject,
        Behavior::Fence,
        Behavior::ChangeTopology,
        Behavior::Deadline,
    ] {
        run_supervised(behavior);
    }
}

#[test]
fn recovered_topology_disclosure_binds_the_post_certification_epoch_before_remaining_generation() {
    for stale in [false, true] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, false);
        config.profile.delivery.total = 4096;
        let reader = Reader::new(&config, &entries[0]);
        let mut suffix = entries.split_off(2);
        let mut finish_actor = suffix[0].actor.clone();
        finish_actor.request = 94;
        finish_actor.socket = root.0.join("actor-94.sock");
        let mut finish_inputs = recipe::load(
            &root.0.join("recipe.json"),
            config.profile.delivery.scope.tenant,
            config.profile.delivery.limits.bytes,
        )
        .unwrap();
        finish_inputs.generation = 9;
        suffix.push(Entry {
            actor: finish_actor,
            inputs: finish_inputs,
            release: Release::Finish,
            precheck: None,
        });
        let first = selection(&root, &config, Mode::Create, true);
        let mut humans = Humans::new(&peers, &reader, [Some(ReviewDecision::Approve); 3]);
        let mut output = Output::new(&entries);
        mediated::run(
            config,
            entries,
            &peers,
            None,
            Mode::Create,
            &first,
            || {
                humans.poll();
                ElapsedTick(1000)
            },
            &mut output,
        )
        .unwrap();
        assert!(output.join().iter().all(executed));
        humans.join();
        let before = reader.progress(8);
        let previous = checkpoint(&root, 1);
        let epoch = previous.minimum().authority_epoch + 3;
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        config.programs = fixture::native_programs_at_epoch(&root, epoch);
        let selected_epoch = epoch - u64::from(stale);
        let sockets = exact::select(&root, &mut suffix, selected_epoch);
        let profiles = suffix
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let path = operator_profile(&root, &suffix[0].actor, 1, false);
        let selected_operator = operator::Selection::read(&path, 41).unwrap();
        let mut custody = selection(&root, &config, Mode::AfterMessage(REQUESTS[1]), true);
        custody.select_operator(&config, &path, 41).unwrap();
        let mut output = exact::CheckedOutput::new(&suffix, &reader, &peers, selected_epoch);
        let (offered, offers) = mpsc::channel();
        let (release, decisions) = mpsc::channel();
        let human =
            (!stale).then(|| tower::held_reviews(peers.clone(), vec![93, 94], offered, decisions));
        let observer = (!stale).then(|| {
            let actor = profiles[0].clone();
            let settings = selected_operator.settings.clone();
            let store = reader.store.clone();
            let profile = reader.profile.clone();
            thread::spawn(move || {
                let mut original_inode = None;
                for (index, request) in [93, 94].into_iter().enumerate() {
                    let (actual, packet) = offers.recv_timeout(Duration::from_secs(20)).unwrap();
                    assert_eq!(actual, request);
                    assert_eq!(packet.action().spec().policy_epoch, epoch);
                    let mut socket = tower::connect(&settings);
                    let inode = fs::metadata(&settings.socket).unwrap().ino();
                    if let Some(original) = original_inode {
                        assert_eq!(inode, original);
                    } else {
                        original_inode = Some(inode);
                    }
                    let canonical = fs::read(store.join("delivery.bin")).unwrap();
                    let observed = tower::exchange(
                        &mut socket,
                        &tower::request(&actor, &format!("recovered-{index}"), Verb::Situation),
                        settings.response_bytes,
                    );
                    if index == 0 {
                        tower::known(&observed);
                        assert_eq!(tower::summary(&observed, "policy_epoch"), epoch);
                        assert_eq!(tower::summary(&observed, "executions"), 2);
                    } else {
                        assert_eq!(
                            tower::field(&observed, &["envelope", "reason_code"]).as_str(),
                            Some("BudgetExhausted")
                        );
                    }
                    assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), canonical);
                    assert_eq!(
                        FileOversight::read_publication(&store, &profile)
                            .unwrap()
                            .executions,
                        2 + index as u64
                    );
                    release.send(Some(ReviewDecision::Approve)).unwrap();
                }
            })
        });
        let result = mediated::run(
            config,
            suffix,
            &peers,
            None,
            Mode::AfterMessage(REQUESTS[1]),
            &custody,
            || ElapsedTick(1000),
            &mut output,
        );
        let after = checkpoint(&root, 2);
        assert!(after.available());
        assert!(after.history_anchor().revision() > previous.history_anchor().revision());
        if stale {
            let error = result.unwrap_err();
            assert!(
                error.contains("precheck expected policy epoch does not match the original owner"),
                "{error}"
            );
            assert!(output.documents.is_empty());
            reader.no_generation(9);
            let preserved = reader.progress(8);
            assert_eq!(preserved.numerical.numerical, before.numerical.numerical);
            assert_eq!(
                preserved.text.generation_revision(),
                before.text.generation_revision()
            );
            assert_eq!(
                preserved.text.bytes().unwrap(),
                before.text.bytes().unwrap()
            );
            assert_eq!(preserved.text.finish(), before.text.finish());
            assert_eq!(
                preserved.publication.executions,
                before.publication.executions
            );
            assert_eq!(preserved.publication.payload, before.publication.payload);
            assert_eq!(
                preserved.publication.control.ledger.charged,
                before.publication.control.ledger.charged
            );
            assert_eq!(preserved.publication.control.ledger.reserved, 0);
            assert!(preserved.publication.stop.is_some());
            assert_eq!(preserved.publication.control.ledger.epoch, epoch + 1);
            assert_eq!(after.work().checks, previous.work().checks + 1);
        } else {
            result.unwrap();
            observer.unwrap().join().unwrap();
            let packets = human.unwrap().join().unwrap();
            let replies = output.join();
            assert_eq!(replies.len(), 2);
            assert!(replies.iter().all(executed));
            assert_eq!(after.work().checks, previous.work().checks + 4);
            let generated = reader.progress(9);
            assert_eq!(generated.numerical.numerical.position, 12);
            assert_eq!(generated.numerical.numerical.sampled_draws, 6);
            assert_eq!(generated.text.generation_revision(), 4);
            let stream = reader.stream();
            assert_eq!(stream.publication.executions, 4);
            assert_eq!(stream.publication.payload, b"AAA");
            assert_eq!(stream.publication.control.ledger.epoch, epoch);
            assert_eq!(stream.publication.control.ledger.reserved, 0);
            assert_eq!(
                stream.publication.control.ledger.charged,
                before.publication.control.ledger.charged
                    + packets
                        .iter()
                        .map(|packet| packet.action().spec().units)
                        .sum::<u64>()
            );
            assert!(stream.confirmed.finished());
            assert_ne!(packets[0].binding().session, packets[1].binding().session);
        }
        assert!(sockets.iter().flatten().all(|path| !path.exists()));
        assert!(!selected_operator.settings.socket.exists());
        closed(&profiles, &peers);
    }
}

fn precheck_document(socket: &Path, index: usize) -> String {
    format!(
        r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates",
        "socket":"{}","expected_policy_epoch":0,"disclosure_id":{},"query_limit":1,
        "exchange_limit":8,"candidate_limit":8,"connection_limit":8,"runtime_ms":15000}}"#,
        socket.display(),
        81 + index
    )
}

fn selected_precheck(socket: &Path, index: usize) -> exact_precheck::Selection {
    exact_precheck::Selection::new(
        crate::workflow::actor_service::precheck::Settings::decode(
            precheck_document(socket, index).as_bytes(),
        )
        .unwrap(),
    )
    .unwrap()
}

fn sequence_document(
    root: &Root,
    config: &Config,
    entries: &[Entry],
    missing_model: bool,
) -> PathBuf {
    let (actor, _) = fixture::profile_documents(root, config);
    let recipe = fs::read_to_string(root.0.join("recipe.json")).unwrap();
    let rows = entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let actor_path = root.0.join(format!("actor-profile-{index}.json"));
            fs::write(
                &actor_path,
                actor
                    .replace(
                        "\"request\":91",
                        &format!("\"request\":{}", entry.actor.request),
                    )
                    .replace(
                        &root.0.join("actor.sock").display().to_string(),
                        &entry.actor.socket.display().to_string(),
                    ),
            )
            .unwrap();
            let recipe_path = root.0.join(format!("recipe-{index}.json"));
            if !missing_model {
                fs::write(
                    &recipe_path,
                    recipe.replace(
                        "\"generation\":7",
                        &format!("\"generation\":{}", entry.inputs.generation),
                    ),
                )
                .unwrap();
            }
            let precheck_path = root.0.join(format!("precheck-profile-{index}.json"));
            let selected = entry.precheck.as_ref().unwrap();
            fs::write(
                &precheck_path,
                precheck_document(selected.settings.socket_path(), index),
            )
            .unwrap();
            format!(
                r#"{{"recipe":"{}","actor_profile":"{}","release":"{}","precheck_profile":"{}"}}"#,
                recipe_path.display(),
                actor_path.display(),
                if entry.release == Release::Finish {
                    "finish"
                } else {
                    "message"
                },
                precheck_path.display()
            )
        })
        .collect::<Vec<_>>();
    let path = root.0.join("sequence.json");
    fs::write(
        &path,
        format!(
            r#"{{"schema":"fa.native-publication-sequence/2","entries":[{}]}}"#,
            rows.join(",")
        ),
    )
    .unwrap();
    path
}

#[test]
fn future_disclosure_custody_is_admitted_before_models_clock_or_owner() {
    for alias in [
        None,
        Some("graph-1.json"),
        Some("linked-topology.json"),
        Some("source-1"),
        Some("history-1"),
        Some("operator.json"),
        Some("actor-91.sock"),
        Some("check-0.sock"),
    ] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        exact::select(&root, &mut entries, 0);
        let operator_path = operator_profile(&root, &entries[0].actor, 1, false);
        let selected_operator = operator::Selection::read(&operator_path, 41).unwrap();
        let mut custody = selection(&root, &config, Mode::Create, true);
        custody
            .select_operator(&config, &operator_path, 41)
            .unwrap();
        if alias == Some("linked-topology.json") {
            fs::hard_link(
                root.0.join("graph-1.json"),
                root.0.join("linked-topology.json"),
            )
            .unwrap();
        }
        if let Some(alias) = alias {
            entries[2].precheck = Some(selected_precheck(&root.0.join(alias), 2));
        }
        let sequence = sequence_document(&root, &config, &entries, alias.is_some());
        let source = fs::read(root.0.join("graph-1.json")).unwrap();
        let evidence = fs::read(config.source.path()).unwrap();
        let operator_document = fs::read(&operator_path).unwrap();
        if alias == Some("operator.json") {
            // The original parsed contract still owns this name after its
            // input disappears; a future listener cannot take its place.
            fs::remove_file(&operator_path).unwrap();
        }
        let loaded = profile::load_selected_services(
            &sequence,
            &config,
            &peers,
            Mode::Create,
            Some(&selected_operator),
            None,
            None,
            None,
            None,
            None,
            &[],
            Some(&custody),
        );
        if alias.is_none() {
            let (loaded, _) = loaded.unwrap();
            assert_eq!(loaded.len(), 3);
            assert!(loaded.iter().all(|entry| entry.precheck.is_some()));
        } else {
            let error = match loaded {
                Err(error) => error,
                Ok(_) => panic!("future aliased disclosure reached absent model inputs"),
            };
            assert!(
                error.contains("topology")
                    || error.contains("custody")
                    || error.contains("endpoint"),
                "{alias:?}: {error}"
            );
            if alias == Some("linked-topology.json") {
                assert!(
                    error.contains("aliases original topology source or checkpoint custody"),
                    "{error}"
                );
            }
            let mut output = Vec::new();
            assert!(
                mediated::run(
                    config,
                    entries,
                    &peers,
                    None,
                    Mode::Create,
                    &custody,
                    || panic!("aliased future disclosure sampled a clock"),
                    &mut output
                )
                .is_err()
            );
            assert!(output.is_empty());
        }
        assert!(!root.0.join("store").exists());
        assert!(!root.0.join("source-1").exists());
        assert!(!root.0.join("history-1").exists());
        assert!(!selected_operator.settings.socket.exists());
        assert_eq!(fs::read(root.0.join("graph-1.json")).unwrap(), source);
        assert_eq!(fs::read(root.0.join("evidence.json")).unwrap(), evidence);
        if alias == Some("operator.json") {
            assert!(!operator_path.exists());
        } else {
            assert_eq!(fs::read(&operator_path).unwrap(), operator_document);
        }
        if alias == Some("linked-topology.json") {
            assert_eq!(
                fs::read(root.0.join("linked-topology.json")).unwrap(),
                source
            );
        }
    }
}

#[test]
fn selected_publication_input_cannot_become_a_future_precheck_before_model_loading() {
    let root = Root::new();
    let (mut config, mut entries, peers) = selected(&root, true);
    config.profile.delivery.total = 4096;
    exact::select(&root, &mut entries, 0);
    let reader = Reader::new(&config, &entries[0]);
    let (publication, _) = super::super::checked::publication(&root, &reader);
    let producer = root.0.join("producer/delivery.bin");
    let retained = fs::read(&producer).unwrap();
    entries[2].precheck = Some(selected_precheck(&producer, 2));
    let sequence = sequence_document(&root, &config, &entries, true);
    let operator = operator_profile(&root, &entries[0].actor, 1, false);
    selection_with_publication(&root, &config, Mode::Create, true, Some(&publication));
    let publication_path = root.0.join("publication.json");
    fs::write(
        &publication_path,
        super::super::checked::witness_document(&producer, &reader, false, 5000),
    )
    .unwrap();
    let archived_producer = root.0.join("retained-producer.bin");
    fs::hard_link(&producer, &archived_producer).unwrap();
    // No generic existing-socket refusal can prove this custody law: the
    // explicitly selected publication input name is now absent.
    fs::remove_file(&producer).unwrap();
    let config_path = root.0.join("config.json");
    fs::write(
        &config_path,
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/supervised_publication.json"
        ))
        .replace(
            "/operator/publication-store",
            config.store.to_str().unwrap(),
        )
        .replace(
            "/operator/evidence.json",
            config.source.path().to_str().unwrap(),
        )
        .replace("696e697469616c", ""),
    )
    .unwrap();
    let reviewer_path = root.0.join("reviewer.json");
    fs::write(&reviewer_path, fixture::profile_documents(&root, &config).1).unwrap();
    let args = vec![
        "serve-native-generated".into(),
        config_path.display().to_string(),
        sequence.display().to_string(),
        reviewer_path.display().to_string(),
        "--topology-profile".into(),
        root.0.join("topology-1.json").display().to_string(),
        "--retain-history-anchor".into(),
        root.0.join("history-1").display().to_string(),
        "--operator-profile".into(),
        operator.display().to_string(),
        "--tower-generation".into(),
        "41".into(),
        "--publication-profile".into(),
        publication_path.display().to_string(),
    ];
    let mut output = Vec::new();
    let error = profile::command_with_clock(
        &args,
        None,
        || panic!("publication input alias sampled a clock"),
        &mut output,
    )
    .unwrap_err();
    assert!(
        error.contains("custody") || error.contains("endpoint"),
        "{error}"
    );
    assert!(output.is_empty());
    assert!(!config.store.exists());
    assert!(!root.0.join("source-1").exists());
    assert!(!root.0.join("history-1").exists());
    assert!(!producer.exists());
    assert_eq!(fs::read(&archived_producer).unwrap(), retained);
    assert!(!peers.socket(REQUESTS[0]).exists());
}

#[test]
fn resident_window_grant_requires_the_independently_selected_accounting_deployment() {
    let root = Root::new();
    let (config, mut entries, peers) = selected(&root, true);
    exact::select(&root, &mut entries, 0);
    let operator_path = operator_profile(&root, &entries[0].actor, 1, false);
    let mut document = fs::read_to_string(&operator_path).unwrap();
    let closing = document.rfind('}').unwrap();
    document.insert_str(closing, &format!(
        r#", "andon_window":{{"budget":{{"window":2,"start":2000000000000,"end":2000000060000,"false_stops_allowed":1,"cost_per_stop":19}},
        "queries":2,"max_replay_events":{MAX_ANDON_WINDOW_REPLAY_EVENTS},
        "numerical_replay_events":{MAX_ANDON_WINDOW_REPLAY_EVENTS},"authority":"register_original_andon_window"}}"#));
    fs::write(&operator_path, document).unwrap();
    let selected_operator = operator::Selection::read(&operator_path, 41).unwrap();
    let mut custody = selection(&root, &config, Mode::Create, true);
    let error = custody
        .select_operator(&config, &operator_path, 41)
        .unwrap_err();
    assert!(
        error.contains("independently selected accounting"),
        "{error}"
    );
    let settings = root.0.join("andon.json");
    fs::write(
        &settings,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/native_andon_operator.json"
        )),
    )
    .unwrap();
    let peer = root.0.join("evaluator.json");
    let scope = entries[0].actor.scope;
    let identity = entries[0].actor.supervisor;
    let evaluator_pid = std::process::id().checked_add(100_000).unwrap();
    fs::write(
        &peer,
        format!(
            r#"{{"schema_version":"fa.native-evaluator-peer/1","socket":"{}/evaluator.sock",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "deployment":101,"evaluator":202,
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "peer":{{"uid":{},"gid":{},"pid":{evaluator_pid}}},
        "candidate_limit":2,"runtime_ms":15000,"poll_ms":1}}"#,
            root.0.display(),
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
            identity.uid(),
            identity.gid(),
        ),
    )
    .unwrap();
    custody
        .select_evaluation(
            &config,
            crate::workflow::actor_service::native::evaluation::Options::live(settings, peer, None),
        )
        .unwrap();
    custody
        .select_operator(&config, &operator_path, 41)
        .unwrap();
    let sequence = sequence_document(&root, &config, &entries, false);
    let (loaded, _) = profile::load_selected_services(
        &sequence,
        &config,
        &peers,
        Mode::Create,
        Some(&selected_operator),
        None,
        None,
        None,
        None,
        None,
        &[],
        Some(&custody),
    )
    .unwrap();
    assert_eq!(loaded.len(), 3);
    assert!(loaded.iter().all(|entry| entry.precheck.is_some()));
    assert!(!config.store.exists());
    assert!(!root.0.join("source-1").exists());
    assert!(!root.0.join("history-1").exists());
    assert!(!root.0.join("evaluator.sock").exists());
    assert!(!selected_operator.settings.socket.exists());
}
