//! Native target restrictions keep the completed review and original numerical
//! owner, but withdraw the old human key. Synthetic model/helper fixtures test
//! this live socket workflow, not deployment or detector quality.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::{
    ReviewClientPhase, ReviewerClient,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileNarrowBasis, MAX_NARROW_REPLAY_EVENTS,
};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::action::{ActionState, ResolvedTarget};

const OPERATION: u64 = 1511;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Boundary {
    Approve,
    Reject,
    LoseTopology,
    ShortReplay,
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
                panic!("withdrawn human packet supplied current authority");
            }
            _ => pause(1),
        }
    }
}

fn decide(mut client: ReviewerClient<UnixStream>, decision: ReviewDecision) {
    client.respond(decision).unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(20));
        match client.step().unwrap() {
            ReviewClientProgress::Complete => {
                assert_eq!(client.receipt().unwrap().decision, decision);
                return;
            }
            ReviewClientProgress::NeedsDecision => panic!("independent decision was lost"),
            _ => pause(1),
        }
    }
}

fn next(actor: &Profile, operation: u64, target: ResolvedTarget) -> TowerRequest {
    let mut request = request(
        actor,
        &format!("native-topology-narrow-plan-{operation}"),
        Verb::Next,
    );
    request.arguments = ReadArguments::NarrowingNext {
        operation,
        retained_targets: vec![target],
    };
    request
}

fn narrow_request(
    actor: &Profile,
    expected: FileNarrowBasis,
    target: ResolvedTarget,
) -> TowerRequest {
    let mut request = request(
        actor,
        &format!("narrow-authority-{OPERATION}"),
        Verb::Narrow,
    );
    request.idempotency_key = Some(OPERATION.to_string());
    request.arguments = ReadArguments::Narrow {
        operation: OPERATION,
        expected,
        retained_targets: vec![target],
    };
    request
}

fn run_boundary(boundary: Boundary) {
    let root = Root::new();
    let config = topology_fixture::configured_at(&root, 0);
    let native = inputs(&root, &config);
    let (mut actor, reviewer) = profiles(&root, &config);
    actor.reply_ms = 1000;
    let numerical = if boundary == Boundary::ShortReplay {
        1
    } else {
        MAX_NARROW_REPLAY_EVENTS
    };
    // Narrowing alone selects the original control mount. Neither an observer
    // grant nor a governor is needed to obtain this independently paid role.
    let operator = native_operator::Selection::new(
        settings_with(&root, &actor, 0, &format!(
            r#", "narrowing":{{"queries":2,"operations":1,"max_replay_events":{MAX_NARROW_REPLAY_EVENTS},"numerical_replay_events":{numerical},"authority":"narrow_original_targets"}}"#,
        )),
        REGISTRATION,
    ).unwrap();
    let history = retained(&config, &root, false);
    let topology = mediated::Selection::read(
        &config,
        &topology_fixture::creation(&root),
        false,
        Some(&history),
        None,
    )
    .unwrap();
    let store = config.store.clone();
    let bootstrap = config.profile.clone();
    let decoder = native.decoder.clone();
    let tokenizer = native.tokenizer.clone();
    let peer_store = store.clone();
    let peer_bootstrap = bootstrap.clone();
    let peer_recipe = root.0.join("recipe.json");
    let peer_actor = actor.clone();
    let peer_reviewer = reviewer.clone();
    let settings = operator.settings.clone();
    let (sender, receiver) = mpsc::channel();
    let client = actor_thread(actor.clone(), receiver);
    let peer = std::thread::spawn(move || {
        // Native configurations contain thread-local Rc storage. Reconstruct
        // only the independent read-only replay recipe inside this peer; the
        // original live writer, generation, cache and sampler stay in service.
        let replay = recipe::load(
            &peer_recipe,
            peer_actor.scope.tenant,
            peer_bootstrap.delivery.limits.bytes,
        )
        .unwrap();
        let peer_decoder = replay.decoder;
        let peer_tokenizer = replay.tokenizer;
        let original_client = offer(&peer_reviewer, peer_actor.request);
        let original = original_client.packet().unwrap().clone();
        let before = FileOversight::read_decoder_text_progress(
            &peer_store,
            &peer_bootstrap,
            &peer_decoder,
            &peer_tokenizer,
            7,
        )
        .unwrap();
        assert_eq!(before.numerical.numerical.position, 4);
        assert_eq!(before.numerical.numerical.sampled_draws, 2);
        assert_eq!(before.text.bytes().unwrap(), b"A");
        assert_eq!(before.publication.executions, 0);
        assert_eq!(before.publication.control.ledger.charged, 0);
        assert!(before.publication.control.ceiling.is_none());
        assert_eq!(
            ReleaseFrame::decode(&original.action().spec().payload)
                .unwrap()
                .message(),
            Some("A")
        );
        let target = before.publication.target;
        assert_eq!(original.action().spec().target, Some(target));
        let expected = FileNarrowBasis {
            scope: peer_actor.scope,
            journal_revision: before.publication.revision,
            control_sequence: before.publication.control.sequence,
            authority_epoch: before.publication.control.ledger.epoch,
            recorded_at: before.publication.control.ledger.elapsed,
        };
        let journal = fs::read(peer_store.join("delivery.bin")).unwrap();
        let mut socket = connect(&settings);
        let plan = exchange(
            &mut socket,
            &next(&peer_actor, OPERATION, target),
            settings.response_bytes,
        );
        assert_eq!(
            field(&plan, &["result", "kind"]).as_str(),
            Some("narrowing-next")
        );
        assert_eq!(
            field(&plan, &["result", "value", "knowledge", "state"]).as_str(),
            Some("known")
        );
        let plan_value = field(&plan, &["result", "value", "knowledge", "value"]);
        let paid = boundary != Boundary::ShortReplay;
        assert_eq!(plan_value.get("can_narrow").unwrap().as_bool(), Some(paid));
        assert_eq!(fs::read(peer_store.join("delivery.bin")).unwrap(), journal);
        let command = narrow_request(&peer_actor, expected, target);
        if paid {
            assert_eq!(
                plan_value.get("action").unwrap(),
                &strict_json::parse(
                    encode_request(&command).unwrap().as_bytes(),
                    KNOWLEDGE_JSON_LIMITS
                )
                .unwrap()
            );
            // A stale predecessor fails before retaining its operation key or
            // spending replay. The exact current request must still succeed.
            let stale = narrow_request(
                &peer_actor,
                FileNarrowBasis {
                    journal_revision: expected.journal_revision - 1,
                    ..expected
                },
                target,
            );
            let refused = exchange(&mut socket, &stale, settings.response_bytes);
            assert_eq!(
                field(&refused, &["result", "value", "error", "code"]).as_str(),
                Some("stale_predecessor")
            );
            assert_eq!(fs::read(peer_store.join("delivery.bin")).unwrap(), journal);
        } else {
            assert_eq!(
                plan_value.get("block_reason").unwrap().as_str(),
                Some("numerical_replay_limit")
            );
            assert!(plan_value.get("action").unwrap().is_null());
        }
        let response = exchange(&mut socket, &command, settings.response_bytes);
        drop(socket);
        let mut socket = connect(&settings);
        assert_eq!(
            exchange(&mut socket, &command, settings.response_bytes),
            response,
            "reconnect must retain the original finite grant and exact result"
        );
        let after = FileOversight::read_decoder_text_progress(
            &peer_store,
            &peer_bootstrap,
            &peer_decoder,
            &peer_tokenizer,
            7,
        )
        .unwrap();
        assert_eq!(after.numerical.numerical, before.numerical.numerical);
        assert_eq!(
            after.text.generation_revision(),
            before.text.generation_revision()
        );
        assert_eq!(after.text.bytes().unwrap(), before.text.bytes().unwrap());
        let blocked = exchange(
            &mut socket,
            &next(&peer_actor, OPERATION + 1, target),
            settings.response_bytes,
        );
        assert_eq!(
            field(
                &blocked,
                &["result", "value", "knowledge", "value", "block_reason"]
            )
            .as_str(),
            Some(if paid {
                "operation_limit"
            } else {
                "numerical_replay_limit"
            })
        );
        drop(socket);
        if !paid {
            assert_eq!(
                field(&response, &["envelope", "reason_code"]).as_str(),
                Some("BudgetExhausted")
            );
            assert_eq!(after.publication, before.publication);
            assert_eq!(fs::read(peer_store.join("delivery.bin")).unwrap(), journal);
            // Refused entry cannot withdraw or replace the still-current key.
            decide(original_client, ReviewDecision::Approve);
            return original;
        }
        assert_eq!(
            field(&response, &["result", "value", "knowledge", "state"]).as_str(),
            Some("known")
        );
        assert_eq!(
            number(
                &response,
                &["result", "value", "knowledge", "value", "refunded_units"]
            ),
            0
        );
        assert!(
            field(
                &response,
                &["result", "value", "knowledge", "value", "cancelled"]
            )
            .as_array()
            .unwrap()
            .is_empty()
        );
        let mut narrowed = before.publication;
        narrowed.revision += 1;
        narrowed.control.sequence += 1;
        narrowed.control.ceiling = Some(TargetCeiling::new(&[target]).unwrap());
        assert_eq!(
            after.publication, narrowed,
            "narrowing must not change the epoch, reservation, decision or effect"
        );
        withdrawn(original_client);
        let fresh_client = offer(&peer_reviewer, peer_actor.request);
        let fresh = fresh_client.packet().unwrap();
        assert_ne!(fresh.binding().request, original.binding().request);
        assert_ne!(fresh.binding().session, original.binding().session);
        assert_eq!(fresh.binding().attempt, original.binding().attempt);
        assert_eq!(fresh.control_sequence(), original.control_sequence() + 1);
        assert_eq!(fresh.input_revision(), original.input_revision());
        assert_eq!(fresh.policy_generation(), original.policy_generation());
        assert_eq!(fresh.action(), original.action());
        assert_eq!(fresh.views(), original.views());
        // Two events: the evidence source is read again, then the fresh original
        // RequestHuman is journaled once. Neither changes a completed review,
        // reservation, policy epoch or numerical state.
        narrowed.revision += 2;
        assert_eq!(
            FileOversight::read_publication(&peer_store, &peer_bootstrap).unwrap(),
            narrowed,
            "renewing the human offer must retain the completed helper review"
        );
        decide(
            fresh_client,
            if boundary == Boundary::Reject {
                ReviewDecision::Reject
            } else {
                ReviewDecision::Approve
            },
        );
        original
    });
    let mut output = ReferenceOutput {
        bytes: Vec::new(),
        sender: Some(sender),
    };
    let mut changed_at_dispatch = false;
    let result = serve_lifecycle_with_topology(
        config,
        (&actor, &reviewer),
        native,
        (false, None, None, finish::Intent::Existing),
        Services {
            operator: Some(&operator),
            precheck: None,
            history: Some(&history),
            evaluation: None,
        },
        Some(&topology),
        || {
            if boundary == Boundary::LoseTopology
                && !changed_at_dispatch
                && FileOversight::read_publication(&store, &bootstrap)
                    .is_ok_and(|state| state.control.ledger.charged != 0 && state.executions == 0)
            {
                fs::write(
                    root.0.join("live-1.json"),
                    b"original topology withdrawn after fresh approval",
                )
                .unwrap();
                changed_at_dispatch = true;
            }
            ElapsedTick(1000)
        },
        &mut output,
    );
    let packet = peer.join().unwrap();
    let response = client.join().unwrap();
    assert_eq!(changed_at_dispatch, boundary == Boundary::LoseTopology);
    if boundary != Boundary::LoseTopology {
        assert!(result.is_ok(), "{boundary:?}: {result:?}");
    }
    let after =
        FileOversight::read_decoder_text_progress(&store, &bootstrap, &decoder, &tokenizer, 7)
            .unwrap();
    let published = matches!(boundary, Boundary::Approve | Boundary::ShortReplay);
    assert_eq!(
        matches!(
            response.result,
            Ok(Knowledge::Known {
                value: ActorOutcome::Executed,
                ..
            })
        ),
        published
    );
    assert_eq!(after.publication.executions, u64::from(published));
    assert_eq!(after.publication.control.ledger.reserved, 0);
    if boundary != Boundary::LoseTopology {
        assert_eq!(after.publication.control.ledger.epoch, 0);
    }
    assert_eq!(
        after.publication.control.ledger.available + after.publication.control.ledger.charged,
        bootstrap.delivery.total
    );
    assert_eq!(after.numerical.numerical.position, 4);
    assert_eq!(after.numerical.numerical.sampled_draws, 2);
    assert_eq!(after.text.bytes().unwrap(), b"A");
    if published {
        assert_eq!(after.publication.payload, b"A");
        assert_eq!(
            after.publication.control.ledger.charged,
            packet.action().spec().units
        );
        assert!(after.publication.stop.is_none());
    } else {
        assert!(after.publication.payload.is_empty());
        if boundary == Boundary::Reject {
            assert_eq!(after.publication.control.ledger.charged, 0);
        } else {
            let stage = after.publication.control.ledger.stages[&packet.binding().attempt];
            if after.publication.control.ledger.charged == 0 {
                // Only the original endpoint's confirmed nonexecution may
                // refund a charge that was already dispatched.
                assert_eq!(stage, ActionState::ConfirmedNotExecuted);
            } else {
                assert_eq!(
                    after.publication.control.ledger.charged,
                    packet.action().spec().units
                );
                assert!(matches!(
                    stage,
                    ActionState::Dispatching
                        | ActionState::Unknown
                        | ActionState::IrrecoverablyUnknown
                ));
            }
        }
    }
    let saved = topology_fixture::checkpoint(&root, 1);
    assert_eq!(
        saved.history_anchor().revision(),
        after.publication.revision
    );
    assert_eq!(
        saved.work().checks,
        if boundary == Boundary::Reject { 1 } else { 2 }
    );
    assert_eq!(saved.expected().graph().spec().generation, 1);
    assert_eq!(saved.available(), boundary != Boundary::LoseTopology);
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(actor.request).exists());
    assert!(!operator.settings.socket.exists());
}

#[test]
fn native_topology_narrowing_retains_original_review_but_requires_a_fresh_human_key() {
    run_boundary(Boundary::Approve);
}

#[test]
fn native_topology_narrowing_cannot_override_the_fresh_humans_rejection() {
    run_boundary(Boundary::Reject);
}

#[test]
fn native_topology_narrowing_still_checks_the_original_source_after_fresh_approval() {
    run_boundary(Boundary::LoseTopology);
}

#[test]
fn native_topology_narrowing_short_replay_refuses_without_withdrawing_current_approval() {
    run_boundary(Boundary::ShortReplay);
}
