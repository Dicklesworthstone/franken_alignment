//! Original bounded catch-up retains the independent evaluator and never
//! converts its label into fresh evidence or a publication key.
use super::*;
use crate::workflow::actor_service::learned::tests::evaluation_tests as assessment;

fn run(mode: Review, phantom: bool) {
    let root = Root::new();
    // The evaluator reads the real clock, so the whole service has to.
    let start = crate::workflow::clock();
    let (config, _path, mut loaded, action) = setup_at(&root, mode, 1, true, true, start);
    let reader = Reader::new(&config, &loaded);
    let canonical = config.store.join("delivery.bin");
    let actor = peers::actor_profile(&root, &config, 1);
    let reviewer = fixture::peers(&root, &config);
    // The process recipe numbers its only review round 701.
    let round = match mode {
        Review::Native => 1,
        Review::Process => 701,
    };
    let mut child = assessment::EvaluatorChild::start_for(&root, "publication-wait", round);
    let (selection, _) =
        assessment::selected_profile(&root, &config, &mut loaded, &actor, child.id(), true);
    let cleanup_ms = config.timing.cleanup_ms;
    let poll_ms = config.timing.poll_ms;
    let mut submitted = None;
    let mut human = None;
    let mut signalled = false;
    let mut boundary = WaitBoundary::default();
    let mut caught_up = false;
    let mut report = (2, start);
    let result = assessment::run_retained(config, &loaded, &reviewer, &actor, &selection, || {
        if submitted.is_none() && actor.socket.exists() {
            submitted = Some(peers::actor(
                actor.clone(),
                LearnedTextRelease::Message,
                action.spec().deadline,
                peers::Behavior::Observe,
            ));
        }
        if !signalled && reviewer.socket(1).exists() {
            let before = reader.snapshot();
            assert_eq!(before.executions, 0);
            assert_eq!(before.control.ledger.charged, 0);
            fs::write(
                root.0.join("publication-wait-ready"),
                b"original review, no human key",
            )
            .unwrap();
            signalled = true;
        }
        if human.is_none() && root.0.join("receipt.json").exists() {
            let before = reader.snapshot();
            assert_eq!(before.executions, 0);
            assert_eq!(before.control.ledger.charged, 0);
            human = Some(peers::human(reviewer.clone(), 1, ReviewDecision::Approve));
        }
        if !caught_up && boundary.reached(human.is_some(), &canonical) {
            let waiting = reader.snapshot();
            assert_eq!(waiting.executions, 0);
            assert_eq!(waiting.control.ledger.charged, 0);
            let keys: &[u64] = if phantom {
                &[0, 2, 4, 7]
            } else {
                &[0, 2, 4, 99]
            };
            replace(&root, "current.bin", &capture(&action, 2, 1, keys));
            caught_up = true;
        }
        let now = crate::workflow::clock();
        // Reports expire after five seconds. This producer lags, but it lives.
        if now.0 >= report.1.0 + 2000 {
            report = (report.0 + 1, ElapsedTick(now.0 - 1000));
            feed_at(&root, 1, report.0, report.1);
        }
        now
    })
    .unwrap();
    fs::write(
        root.0.join("service.finished"),
        b"original bounded service retired",
    )
    .unwrap();
    eprintln!("the service ended with {:?}", result.failure);
    child.finish();
    assert!(signalled && boundary.observed && caught_up);
    let response = submitted.unwrap().join().unwrap();
    assert_eq!(response.result, result.response.result);
    assert_eq!(
        matches!(
            response.result,
            Ok(Knowledge::Known {
                value: ActorOutcome::Executed,
                ..
            })
        ),
        !phantom
    );
    let packet = human.unwrap().join().unwrap();
    assert_eq!(packet.action(), &action);
    assert_eq!(packet.views().len(), 2);
    assert!(
        boundary.before_human.unwrap() > 1,
        "native helper acquisition cannot consume the one final catch-up retry"
    );
    let host = result.driver.supervisor().host().unwrap();
    let state = host.inspect();
    assert_eq!(state.executions, u64::from(!phantom));
    assert_eq!(
        state.payload,
        if phantom { Vec::new() } else { b"A".to_vec() }
    );
    assert_eq!(
        state.control.ledger.charged,
        if phantom { 0 } else { action.spec().units }
    );
    assert_eq!(state.control.ledger.reserved, 0);
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (4, 2));
    assert_eq!(host.credibility_report().unwrap().benign_origins, 1);
    assert_eq!(host.credibility_report().unwrap().pending_cases, 0);
    let retained = anchor_files::load(&root.0.join("retained.anchor")).unwrap();
    assert_eq!(&host.history_anchor().unwrap(), &retained);
    let receipt = assessment::read_json(&root.0.join("receipt.json"));
    assert!(retained.revision() >= assessment::number(&receipt, &["after", "journal_revision"]));
    if phantom {
        assert!(
            result.failure.as_ref().unwrap().contains("Stale"),
            "{:?}",
            result.failure
        );
    } else {
        assert!(result.failure.is_none(), "{:?}", result.failure);
    }
    assert!(!actor.socket.exists());
    assert!(!selection.peer.socket_path().exists());
    drop(host);
    assert_eq!(result.process.is_some(), matches!(mode, Review::Process));
    if matches!(mode, Review::Process) {
        for name in ["alpha", "beta"] {
            let input = fs::read(root.0.join(format!("{name}.input"))).unwrap();
            assert!(input.windows(8).any(|window| window == b"FASIDE\0\x01"));
        }
    }
    assert_eq!(cleanup(result.driver, cleanup_ms, poll_ms), 0);
    assert_eq!(
        result
            .process
            .map_or(0, |history| history.cleanup(cleanup_ms, poll_ms)),
        0
    );
    drop(result.history);
}

#[test]
fn evaluated_learned_publication_waits_for_original_producer_catch_up_with_one_retry() {
    run(Review::Native, false);
    run(Review::Process, false);
}

#[test]
fn evaluated_catch_up_cannot_hide_a_new_member_in_the_original_empty_range() {
    run(Review::Native, true);
}
