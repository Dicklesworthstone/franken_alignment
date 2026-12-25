//! The original rebound source and finite control grant survive both resident
//! handoffs; later publications reacquire current coverage and both keys.
use super::super::super::super::sequence as live_sequence;
use super::*;

#[test]
fn rebound_source_and_spent_checks_continue_across_resident_message_message_finish() {
    let root = Root::new();
    let case = selected(&root);
    let (second, _) = native::next(&root, &case.config, 2);
    let (last, _) = native::next(&root, &case.config, 3);
    let paths = [case.recipe.clone(), second, last];
    let profiles: [Profile; 3] = std::array::from_fn(|index| {
        if index == 0 {
            case.actor.clone()
        } else {
            let mut actor = actor_profile(&root, &case.config, index as u64 + 1);
            actor.socket = root
                .0
                .join(format!("peers/topology-actor-{}.sock", actor.request));
            actor
        }
    });
    let mut plan = Vec::new();
    for (index, actor) in profiles.iter().enumerate() {
        let inputs = mediated_topology::command_inputs(&root, &case.config, &paths[index], actor);
        let actor_path = root
            .0
            .join(format!("topology-actor-{}.json", actor.request));
        fs::rename(&inputs[5], &actor_path).unwrap();
        plan.push(format!(
            r#"{{"recipe":"{}","actor_profile":"{}","release":"{}"}}"#,
            paths[index].display(),
            actor_path.display(),
            if index == 2 { "finish" } else { "message" }
        ));
    }
    let sequence = root.0.join("topology-resident-sequence.json");
    fs::write(
        &sequence,
        format!(
            r#"{{"schema":"fa.learned-publication-sequence/1","entries":[{}]}}"#,
            plan.join(",")
        ),
    )
    .unwrap();
    let args = vec![
        "serve-learned-generated".into(),
        root.0.join("command-host.json").display().to_string(),
        sequence.display().to_string(),
        root.0.join("command-reviewer.json").display().to_string(),
        "--topology-profile".into(),
        root.0.join("create-topology.json").display().to_string(),
        "--retain-history-anchor".into(),
        root.0.join("history-1.bin").display().to_string(),
        "--operator-profile".into(),
        case.operator.display().to_string(),
        "--tower-generation".into(),
        GENERATION.to_string(),
    ];
    let released = Arc::new(AtomicBool::new(false));
    let checks = Arc::new(AtomicU64::new(0));
    let observer = completion_peer(&root, &case, Arc::clone(&released), Arc::clone(&checks));
    let mut actors: [Option<thread::JoinHandle<_>>; 3] = std::array::from_fn(|_| None);
    let mut humans: [Option<thread::JoinHandle<_>>; 3] = std::array::from_fn(|_| None);
    live_sequence::command_with_clock(&args, None, || {
        if released.load(Ordering::Acquire) {
            for index in 0..3 {
                if actors[index].is_none() && profiles[index].socket.exists() {
                    actors[index] = Some(actor(
                        profiles[index].clone(),
                        if index == 2 {
                            LearnedTextRelease::Finish
                        } else {
                            LearnedTextRelease::Message
                        },
                        ElapsedTick(50_000),
                        Behavior::Observe,
                    ));
                }
                if humans[index].is_none() && case.peers.socket(profiles[index].request).exists() {
                    humans[index] = Some(human(
                        case.peers.clone(),
                        profiles[index].request,
                        ReviewDecision::Approve,
                    ));
                }
            }
        }
        ElapsedTick(1000)
    })
    .unwrap();
    observer.join().unwrap();
    let mut charged = 0;
    let mut sessions = std::collections::BTreeSet::new();
    for (actor, human) in actors.into_iter().zip(humans) {
        let response = actor
            .expect("each resident actor reached its own listener")
            .join()
            .unwrap();
        assert!(matches!(
            response.result,
            Ok(Knowledge::Known {
                value: ActorOutcome::Executed,
                ..
            })
        ));
        let packet = human
            .expect("each release required a fresh independent human key")
            .join()
            .unwrap();
        assert!(sessions.insert(packet.binding().session));
        assert_eq!(packet.views().len(), 2);
        assert_eq!(packet.policy_generation(), 1);
        charged += packet.action().spec().units;
    }
    let state = observed(&case.config, &case.recipe);
    assert_eq!(state.executions, 3);
    assert_eq!(state.payload, b"AA");
    assert_eq!(state.control.ledger.charged, charged);
    assert_eq!(state.control.ledger.reserved, 0);
    assert!(state.stop.is_none());
    let saved = mediated_topology::checkpoint(&root, 1);
    assert_eq!(saved.expected().graph().spec().generation, 2);
    assert_eq!(saved.topology_bytes(), case.successor.as_bytes());
    assert!(saved.available());
    // One explicit refresh and each final publication spend the original
    // source's checks. Neither resident handoff starts a new source allowance.
    assert!(saved.work().checks >= checks.load(Ordering::Acquire) + 4);
    assert!(saved.work().checks <= 32);
    assert_eq!(
        saved.work().reserved_read_bytes,
        saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
    );
    assert_eq!(
        saved.history_anchor(),
        &anchors::load(&root.0.join("history-1.bin")).unwrap()
    );
    assert!(!case.selected.settings.socket.exists());
    assert!(profiles.iter().all(|profile| !profile.socket.exists()));
}
