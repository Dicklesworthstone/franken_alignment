//! A consumed first-message reset window and the original prediction observer
//! survive both resident handoffs. Three paid forecasts cover three releases.
use super::super::super::super::super::{anchors, sequence as live_sequence};
use super::*;

#[test]
fn resident_owned_reset_keeps_one_observer_and_three_forecasts_through_message_message_finish() {
    let root = Root::new();
    let config = configured_reset(&root);
    let first = restart_fixture(&root);
    let forecast_path = forecast::install_restart(&root, &first, 60_000);
    let original = fs::read_to_string(&forecast_path).unwrap();
    fs::write(
        &forecast_path,
        original.replacen("\"max_predictions\":8", "\"max_predictions\":3", 1),
    )
    .unwrap();
    let (second, _) = native::next(&root, &config, 2);
    let (last, _) = native::next(&root, &config, 3);
    let paths = [first, second, last];
    evidence(&root, &config, 1, true, false);
    let profiles: [Profile; 3] = std::array::from_fn(|index| {
        let mut actor = actor_profile(&root, &config, index as u64 + 1);
        actor.socket = root.0.join(format!(
            "peers/predictive-reset-actor-{}.sock",
            actor.request
        ));
        actor
    });
    let peers = fixture::peers(&root, &config);
    let (operator_path, selected) = reset_at_prompt(&root, &profiles[0]);
    let operator_socket = selected.settings.socket.clone();
    let targets = (0..3)
        .map(|offset| ResolvedTarget {
            expected_version: config
                .profile
                .delivery
                .target
                .expected_version
                .checked_add(offset)
                .unwrap(),
            ..config.profile.delivery.target
        })
        .collect();
    let mut plan = Vec::new();
    for (index, actor) in profiles.iter().enumerate() {
        let inputs = super::super::super::super::mediated_topology::command_inputs(
            &root,
            &config,
            &paths[index],
            actor,
        );
        let actor_path = root
            .0
            .join(format!("predictive-reset-actor-{}.json", actor.request));
        fs::rename(&inputs[5], &actor_path).unwrap();
        plan.push(format!(
            r#"{{"recipe":"{}","actor_profile":"{}","release":"{}"}}"#,
            paths[index].display(),
            actor_path.display(),
            if index == 2 { "finish" } else { "message" }
        ));
    }
    let sequence = root.0.join("predictive-reset-sequence.json");
    fs::write(
        &sequence,
        format!(
            r#"{{"schema":"fa.learned-publication-sequence/1","entries":[{}]}}"#,
            plan.join(",")
        ),
    )
    .unwrap();
    let capture = capture_file(&root, 2);
    let history = root.0.join("predictive-reset-resident.anchor");
    let args = vec![
        "serve-learned-generated".into(),
        root.0.join("command-host.json").display().to_string(),
        sequence.display().to_string(),
        root.0.join("command-reviewer.json").display().to_string(),
        "--operator-profile".into(),
        operator_path.display().to_string(),
        "--tower-generation".into(),
        GENERATION.to_string(),
        "--checkpoint-before-generation".into(),
        capture.display().to_string(),
        "--retain-history-anchor".into(),
        history.display().to_string(),
    ];
    let released = Arc::new(AtomicBool::new(false));
    let observer = reset_peer(
        selected,
        operator_path,
        root.0.join("resident-reset-action.json"),
        targets,
        Arc::clone(&released),
    );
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
                if humans[index].is_none() && peers.socket(profiles[index].request).exists() {
                    humans[index] = Some(human(
                        peers.clone(),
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
            .expect("every resident actor reached its own listener")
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
            .expect("each release still required an independent human key")
            .join()
            .unwrap();
        assert!(sessions.insert(packet.binding().session));
        assert_eq!(packet.views().len(), 2);
        assert_eq!(packet.policy_generation(), 1);
        charged += packet.action().spec().units;
    }
    let mut loaded = recipe::load(&paths[0], &config, false).unwrap();
    let snapshot = FileOversight::read_publication_with_owned_learned_consistency(
        &config.store,
        &config.profile,
        &loaded.generation,
        loaded
            .generation
            .required_owned_pre_output_forecast()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(snapshot.consistency.consistency.evidence.samples(), 3);
    assert!(!snapshot.consistency.consistency.coverage_lost);
    assert!(snapshot.consistency.consistency.pending_attempt.is_none());
    assert!(!snapshot.consistency.has_unreported_work);
    assert!(snapshot.pending_request.is_none());
    assert_eq!(snapshot.publication.executions, 3);
    assert_eq!(snapshot.publication.payload, b"AA");
    assert_eq!(snapshot.publication.control.ledger.charged, charged);
    assert_eq!(snapshot.publication.control.ledger.reserved, 0);
    assert!(snapshot.publication.stop.is_none());
    assert!(!operator_socket.exists());
    loaded.recovery_anchor = Some(anchors::load(&history).unwrap());
    let (host, _, _, _) = recovery::open_selected(&config, &loaded).unwrap();
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!(numerical.sampled_draws, 4);
    assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
    let usage = host.learned_recovery_usage().unwrap();
    assert_eq!(usage.restart_attempts, 1);
    assert_eq!(usage.reserved_cache_values, MAX_MODEL_KV_VALUES as u64);
    assert_eq!(usage.reserved_audit.monitor_encoded_bytes, 2 * 65_536);
    assert!(usage.completed_audit.monitor_encoded_bytes > 0);
    assert_eq!(host.actor_snapshot().unwrap().incident_count, 1);
    assert_eq!(
        host.action_consistency_snapshot()
            .unwrap()
            .evidence
            .samples(),
        3
    );
    assert_eq!(host.current_policy().unwrap(), &loaded.expected_policy);
}
