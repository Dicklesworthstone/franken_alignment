//! One original narrowing grant and exact target ceiling span native Message,
//! Message and Finish handoffs. Synthetic weights/helpers test the workflow,
//! not model quality or a qualified deployment.
use super::super::operator_tests as tower;
use super::*;
use fa_reference::action::ResolvedTarget;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::{
    ReviewClientPhase, ReviewerClient,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileNarrowBasis, MAX_NARROW_REPLAY_EVENTS,
};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::strict_json::Json;
use fa_reference::tower::{ReadArguments, TowerRequest, Verb};
use std::os::unix::fs::MetadataExt;

const OPERATION: u64 = 1521;

fn operator_profile(root: &Root, actor: &Profile) -> PathBuf {
    let scope = actor.scope;
    let identity = actor.supervisor;
    let path = root.0.join("operator.json");
    fs::write(&path, format!(
        r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":8,"connection_limit":8,"exchange_limit":32,
        "runtime_ms":15000,"poll_ms":1,"inspection_queries":0,
        "explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "narrowing":{{"queries":2,"operations":1,"max_replay_events":{MAX_NARROW_REPLAY_EVENTS},
        "numerical_replay_events":{MAX_NARROW_REPLAY_EVENTS},"authority":"narrow_original_targets"}}}}"#,
        scope.tenant, scope.principal, scope.run, scope.branch, scope.authority,
        root.0.display(), identity.uid(), identity.gid(), identity.pid().unwrap(),
        identity.uid(), identity.gid(), identity.pid().unwrap(),
    )).unwrap();
    path
}

fn offer(profile: &PeerProfile, request: u64) -> ReviewerClient<UnixStream> {
    let mut client = profile
        .connect_client_waiting(request, Duration::from_secs(20))
        .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(20));
        match client.step().unwrap() {
            ReviewClientProgress::NeedsDecision => return client,
            ReviewClientProgress::Complete => panic!("human offer completed without a decision"),
            _ => pause(1),
        }
    }
}

fn withdrawn(mut client: ReviewerClient<UnixStream>) {
    client.respond(ReviewDecision::Approve).unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(20));
        match client.step() {
            Err(_) => {
                assert_eq!(client.phase(), ReviewClientPhase::Failed);
                assert!(client.receipt().is_none());
                return;
            }
            Ok(ReviewClientProgress::Complete | ReviewClientProgress::NeedsDecision) => {
                panic!("narrowing retained an obsolete human key");
            }
            _ => pause(1),
        }
    }
}

fn approve(mut client: ReviewerClient<UnixStream>) {
    client.respond(ReviewDecision::Approve).unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(20));
        match client.step().unwrap() {
            ReviewClientProgress::Complete => {
                assert_eq!(client.receipt().unwrap().decision, ReviewDecision::Approve);
                return;
            }
            ReviewClientProgress::NeedsDecision => panic!("independent approval was lost"),
            _ => pause(1),
        }
    }
}

fn next(actor: &Profile, operation: u64, retained_targets: Vec<ResolvedTarget>) -> TowerRequest {
    let mut request = tower::request(
        actor,
        &format!("resident-topology-narrow-plan-{operation}"),
        Verb::Next,
    );
    request.arguments = ReadArguments::NarrowingNext {
        operation,
        retained_targets,
    };
    request
}

fn narrow_request(
    actor: &Profile,
    operation: u64,
    state: &FileDeliverySnapshot,
    retained_targets: Vec<ResolvedTarget>,
) -> TowerRequest {
    let mut request = tower::request(
        actor,
        &format!("narrow-authority-{operation}"),
        Verb::Narrow,
    );
    request.idempotency_key = Some(operation.to_string());
    request.arguments = ReadArguments::Narrow {
        operation,
        expected: FileNarrowBasis {
            scope: actor.scope,
            journal_revision: state.revision,
            control_sequence: state.control.sequence,
            authority_epoch: state.control.ledger.epoch,
            recorded_at: state.control.ledger.elapsed,
        },
        retained_targets,
    };
    request
}

fn run_sequence(retain_successors: bool) {
    let root = Root::new();
    let (mut config, mut entries, peers) = selected(&root, true);
    config.profile.delivery.total = 4096;
    for entry in &mut entries {
        entry.actor.reply_ms = 1000;
    }
    let target = config.profile.delivery.target;
    // Target ceilings bind the exact version, including versions of later
    // Message and Finish releases. Retaining v1 does not silently retain v2.
    let targets: Vec<_> = (0..3)
        .map(|offset| ResolvedTarget {
            expected_version: target.expected_version + offset,
            ..target
        })
        .collect();
    let retained = if retain_successors {
        targets.clone()
    } else {
        vec![target]
    };
    let reader = Reader::new(&config, &entries[0]);
    let peer_store = reader.store.clone();
    let peer_profile = reader.profile.clone();
    let peer_stream = reader.stream;
    let peer_recipe = root.0.join("recipe.json");
    let actor = entries[0].actor.clone();
    let peer_reviewer = peers.clone();
    let path = operator_profile(&root, &actor);
    let operator = operator::Selection::read(&path, 41).unwrap();
    let settings = operator.settings.clone();
    let mut custody = selection(&root, &config, Mode::Create, true);
    custody.select_operator(&config, &path, 41).unwrap();
    let peer_targets = targets.clone();
    let peer_retained = retained.clone();
    let peer = thread::spawn(move || {
        // Keep Rc-backed native recipes inside their owning thread. This is
        // independent read-only replay, never a replacement live supervisor.
        let replay = recipe::load(
            &peer_recipe,
            actor.scope.tenant,
            peer_profile.delivery.limits.bytes,
        )
        .unwrap();
        let peer_reader = Reader {
            store: peer_store,
            profile: peer_profile,
            decoder: replay.decoder,
            tokenizer: replay.tokenizer,
            stream: peer_stream,
        };
        let mut original_inode = None;
        let mut recorded: Option<(TowerRequest, Json)> = None;
        let mut packets = Vec::new();
        let count = if retain_successors { 3 } else { 1 };
        for (index, request) in REQUESTS[..count].iter().copied().enumerate() {
            let client = offer(&peer_reviewer, request);
            let original = client.packet().unwrap().clone();
            let before = peer_reader.publication();
            assert_eq!(before.executions, index as u64);
            assert_eq!(before.control.ledger.epoch, 0);
            assert_eq!(original.action().spec().target, Some(peer_targets[index]));
            let mut socket = tower::connect(&settings);
            let inode = fs::metadata(&settings.socket).unwrap().ino();
            if let Some(original) = original_inode {
                assert_eq!(
                    inode, original,
                    "native handoff replaced the original listener"
                );
            } else {
                original_inode = Some(inode);
            }
            let client = if index == 0 {
                let numerical = peer_reader.progress(7).numerical.numerical;
                let plan = tower::exchange(
                    &mut socket,
                    &next(&actor, OPERATION, peer_retained.clone()),
                    settings.response_bytes,
                );
                assert_eq!(
                    tower::field(
                        &plan,
                        &["result", "value", "knowledge", "value", "can_narrow"]
                    )
                    .as_bool(),
                    Some(true)
                );
                let command = narrow_request(&actor, OPERATION, &before, peer_retained.clone());
                let response = tower::exchange(&mut socket, &command, settings.response_bytes);
                assert_eq!(
                    tower::field(&response, &["result", "value", "knowledge", "state"]).as_str(),
                    Some("known")
                );
                assert_eq!(
                    tower::field(
                        &response,
                        &["result", "value", "knowledge", "value", "refunded_units"]
                    )
                    .as_str(),
                    Some("0")
                );
                assert!(
                    tower::field(
                        &response,
                        &["result", "value", "knowledge", "value", "cancelled"]
                    )
                    .as_array()
                    .unwrap()
                    .is_empty()
                );
                let mut narrowed = before.clone();
                narrowed.revision += 1;
                narrowed.control.sequence += 1;
                narrowed.control.ceiling = Some(TargetCeiling::new(&peer_retained).unwrap());
                // The answer names the one event it recorded. The service may
                // ask the person again before this thread reads the file, so
                // the whole record is compared after that second question.
                for (name, value) in [
                    ("journal_revision", narrowed.revision),
                    ("control_sequence", narrowed.control.sequence),
                    ("authority_epoch", narrowed.control.ledger.epoch),
                ] {
                    assert_eq!(
                        tower::field(&response, &["result", "value", "knowledge", "basis", name])
                            .as_str(),
                        Some(value.to_string().as_str()),
                        "{name}"
                    );
                }
                drop(socket);
                withdrawn(client);
                let fresh_client = offer(&peer_reviewer, request);
                let fresh = fresh_client.packet().unwrap();
                assert_ne!(fresh.binding().request, original.binding().request);
                assert_ne!(fresh.binding().session, original.binding().session);
                assert_eq!(fresh.binding().attempt, original.binding().attempt);
                assert_eq!(fresh.control_sequence(), original.control_sequence() + 1);
                assert_eq!(fresh.input_revision(), original.input_revision());
                assert_eq!(fresh.policy_generation(), original.policy_generation());
                assert_eq!(fresh.action(), original.action());
                assert_eq!(fresh.views(), original.views());
                // Two events: the evidence source is read again, then the fresh
                // original question to the person is recorded.
                narrowed.revision += 2;
                assert_eq!(peer_reader.publication(), narrowed);
                assert_eq!(peer_reader.progress(7).numerical.numerical, numerical);
                recorded = Some((command, response));
                fresh_client
            } else {
                let journal = fs::read(peer_reader.store.join("delivery.bin")).unwrap();
                let numerical = peer_reader.progress(8).numerical.numerical;
                let (command, receipt) = recorded.as_ref().unwrap();
                assert_eq!(
                    &tower::exchange(&mut socket, command, settings.response_bytes),
                    receipt,
                    "handoff must retain the exact original acknowledgment"
                );
                let blocked = tower::exchange(
                    &mut socket,
                    &next(&actor, OPERATION + index as u64, peer_retained.clone()),
                    settings.response_bytes,
                );
                if index == 1 {
                    assert_eq!(
                        tower::field(
                            &blocked,
                            &["result", "value", "knowledge", "value", "block_reason"]
                        )
                        .as_str(),
                        Some("operation_limit")
                    );
                    // Current basis and a new idempotency key cannot replenish
                    // the single spent mutation allowance at a new release.
                    let command =
                        narrow_request(&actor, OPERATION + 1, &before, peer_retained.clone());
                    let refused = tower::exchange(&mut socket, &command, settings.response_bytes);
                    assert_eq!(
                        tower::field(&refused, &["envelope", "reason_code"]).as_str(),
                        Some("BudgetExhausted")
                    );
                    assert_eq!(
                        tower::field(&refused, &["result", "value", "error", "code"]).as_str(),
                        Some("capacity")
                    );
                } else {
                    assert_eq!(
                        tower::field(&blocked, &["envelope", "reason_code"]).as_str(),
                        Some("BudgetExhausted"),
                        "Finish must retain the same two spent query allowances"
                    );
                }
                assert_eq!(
                    fs::read(peer_reader.store.join("delivery.bin")).unwrap(),
                    journal
                );
                assert_eq!(peer_reader.publication(), before);
                assert_eq!(peer_reader.progress(8).numerical.numerical, numerical);
                drop(socket);
                client
            };
            let packet = client.packet().unwrap().clone();
            approve(client);
            packets.push(packet);
        }
        packets
    });
    let mut output = Output::new(&entries);
    let profiles = output.profiles.clone();
    let result = mediated::run(
        config,
        entries,
        &peers,
        None,
        Mode::Create,
        &custody,
        || ElapsedTick(1000),
        &mut output,
    );
    eprintln!("the service ended with {result:?}");
    let packets = peer.join().unwrap();
    let documents = output.documents.clone();
    let replies = output.join();
    let state = reader.stream();
    assert_eq!(
        state
            .publication
            .control
            .ceiling
            .as_ref()
            .unwrap()
            .targets(),
        retained
    );
    assert_eq!(state.publication.control.ledger.epoch, 0);
    let saved = checkpoint(&root, 1);
    assert_eq!(
        saved.history_anchor().revision(),
        state.publication.revision
    );
    assert!(saved.available());
    if retain_successors {
        assert!(result.is_ok(), "{result:?}");
        let packets = std::array::from_fn(|index| Some(packets[index].clone()));
        complete(&reader, &replies, &packets);
        assert_eq!(saved.work().checks, 6);
    } else {
        assert!(
            result.is_err(),
            "an excluded successor version cannot continue the resident sequence"
        );
        assert_eq!(packets.len(), 1);
        assert_eq!(replies.len(), 2);
        assert!(executed(&replies[0]));
        assert!(
            matches!(
                &replies[1].result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::NotAdmitted,
                    ..
                })
            ),
            "the excluded target must receive a terminal refusal, not await another human"
        );
        assert_eq!(documents.len(), 2);
        let Command::Submit { proposal, .. } = decode_command(&documents[1]).unwrap() else {
            panic!("second generated reference changed command kind");
        };
        assert_eq!(proposal.target, targets[1]);
        assert_eq!(state.publication.executions, 1);
        assert_eq!(state.publication.payload, b"A");
        assert_eq!(
            state.publication.control.ledger.charged,
            packets[0].action().spec().units
        );
        assert_eq!(state.publication.control.ledger.reserved, 0);
        assert_eq!(state.confirmed, state.published);
        assert!(!state.confirmed.finished());
        assert_eq!(state.confirmed_target, targets[1]);
        reader.no_generation(9);
    }
    assert!(!operator.settings.socket.exists());
    closed(&profiles, &peers);
}

#[test]
fn resident_topology_narrowing_keeps_one_spent_grant_through_message_and_finish_handoffs() {
    run_sequence(true);
}

#[test]
fn resident_topology_narrowing_does_not_implicitly_retain_the_next_target_version() {
    run_sequence(false);
}

#[test]
fn the_sequences_screen_says_that_the_next_target_version_was_refused() {
    let count = |test| {
        let screen = crate::tests::screen_of(module_path!(), test);
        (screen.matches("was not admitted").count(), screen)
    };
    let (told, screen) =
        count("resident_topology_narrowing_does_not_implicitly_retain_the_next_target_version");
    assert_eq!(told, 1, "{screen}");
    let reason = format!("Request {} was not admitted: Binding", REQUESTS[1]);
    assert!(screen.contains(&reason), "{screen}");
    let (told, screen) = count(
        "resident_topology_narrowing_keeps_one_spent_grant_through_message_and_finish_handoffs",
    );
    assert_eq!(told, 0, "{screen}");
}
