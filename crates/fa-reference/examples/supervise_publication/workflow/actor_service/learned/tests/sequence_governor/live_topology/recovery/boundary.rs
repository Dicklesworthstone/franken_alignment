//! Pair reachable original recovery with exact, nonmutating boundary refusals.
//! Post-Fence refusal retains the acknowledged history/source pair; it does
//! not pretend that guarded recovery or its required source rebind never ran.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::FileLearnedInspection;

#[test]
fn recovered_topology_requires_the_original_sealed_continuation_and_quiet_numerical_frontier() {
    let root = Root::new();
    let mut case = prepared(&root);
    let path = settings(
        &root,
        &case.entries[1].actor,
        std::process::id().checked_add(10_000).unwrap(),
        2,
    );
    let mut selected = learned_operator::Selection::read_governed(&path, GENERATION).unwrap();
    let mut loaded = recipe::load(&case.paths[1], &case.config, false).unwrap();
    loaded.recovery_anchor = Some(anchors::load(&root.0.join("history-1.bin")).unwrap());
    topology::admit(
        &case.config,
        &mut loaded,
        Some(&case.source_profile),
        topology::Mode::Live,
    )
    .unwrap();
    let limit = deadline();
    let mut control = Control::new(&case.config, loaded.request, None).unwrap();
    let (started, _governor) = topology::start_governed(
        &case.config,
        &loaded,
        true,
        &mut control,
        &limit,
        &mut || ElapsedTick(1000),
    )
    .unwrap();
    let topology::Started {
        custody: (host, reviewer, _, _),
        source,
        ..
    } = started;
    let original = host.learned_generation_inspection().unwrap();
    assert!(original.paused);
    assert_eq!(
        (
            original.numerical.position,
            original.numerical.sampled_draws
        ),
        (4, 2)
    );
    assert_eq!(
        source.as_ref().unwrap().source().work(),
        case.previous.work()
    );
    let continuation = request_preflight(&host, &loaded, true, None, Some(1), None).unwrap();
    assert_eq!(continuation.unwrap().after_request(), 1);
    let canonical = fs::read(case.config.store.join("delivery.bin")).unwrap();
    live_topology::check_recovered_boundary(
        Some(&selected),
        &host,
        LearnedTextRelease::Message,
        continuation.as_ref(),
    )
    .unwrap();
    assert!(
        live_topology::check_recovered_boundary(
            Some(&selected),
            &host,
            LearnedTextRelease::Message,
            None
        )
        .is_err()
    );
    assert!(
        live_topology::check_recovered_boundary(
            Some(&selected),
            &host,
            LearnedTextRelease::Finish,
            continuation.as_ref()
        )
        .is_err()
    );
    for draws in [1, 3] {
        selected
            .settings
            .topology_control
            .as_mut()
            .unwrap()
            .pause_after_sampled_draws = draws;
        assert!(
            live_topology::check_recovered_boundary(
                Some(&selected),
                &host,
                LearnedTextRelease::Message,
                continuation.as_ref()
            )
            .unwrap_err()
            .contains("quiet sampled-draw frontier")
        );
    }
    assert_eq!(host.learned_generation_inspection().unwrap(), original);
    assert_eq!(
        fs::read(case.config.store.join("delivery.bin")).unwrap(),
        canonical
    );

    let (_port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    topology::attach(&mut driver, source).unwrap();
    topology::certify(&mut driver, &limit, &mut || ElapsedTick(1000)).unwrap();
    assert!(
        crate::workflow::actor_service::learned::continuation::prepare(
            &mut driver,
            &reviewer,
            &mut case.config,
            continuation.unwrap(),
            &mut control,
            &limit,
            &mut || ElapsedTick(1000)
        )
        .unwrap()
    );
    selected
        .settings
        .topology_control
        .as_mut()
        .unwrap()
        .pause_after_sampled_draws = 2;
    let mut host = driver.supervisor_mut().host_mut().unwrap();
    let current = host.learned_generation_inspection().unwrap().numerical;
    let revision = host.revision();
    host.begin_learned_step(revision, current.actor_revision, current.position)
        .unwrap();
    assert!(
        host.learned_generation_inspection()
            .unwrap()
            .pending
            .is_some()
    );
    let pending = fs::read(case.config.store.join("delivery.bin")).unwrap();
    assert!(
        live_topology::check_recovered_boundary(
            Some(&selected),
            &host,
            LearnedTextRelease::Message,
            None
        )
        .is_err()
    );
    assert_eq!(
        fs::read(case.config.store.join("delivery.bin")).unwrap(),
        pending
    );
    let revision = host.revision();
    host.complete_learned_step(revision, current.actor_revision, current.position)
        .unwrap()
        .unwrap();
    let advanced = host.learned_generation_inspection().unwrap();
    assert_eq!(
        (
            advanced.numerical.position,
            advanced.numerical.sampled_draws
        ),
        (5, 3)
    );
    selected
        .settings
        .topology_control
        .as_mut()
        .unwrap()
        .pause_after_sampled_draws = 3;
    // The unfinished original Message is now a valid --continue-generation
    // boundary. Its old after-message token cannot be passed off as this cut.
    live_topology::check_recovered_boundary(
        Some(&selected),
        &host,
        LearnedTextRelease::Message,
        None,
    )
    .unwrap();
    let canonical = fs::read(case.config.store.join("delivery.bin")).unwrap();
    assert!(
        live_topology::check_recovered_boundary(
            Some(&selected),
            &host,
            LearnedTextRelease::Message,
            continuation.as_ref()
        )
        .is_err()
    );
    assert_eq!(host.learned_generation_inspection().unwrap(), advanced);
    assert_eq!(
        fs::read(case.config.store.join("delivery.bin")).unwrap(),
        canonical
    );
}

#[test]
fn refused_recovered_boundary_retains_the_same_acknowledged_pair_without_new_sampling_or_source_work()
 {
    for draws in [1, 3] {
        let root = Root::new();
        let case = prepared(&root);
        settings(
            &root,
            &case.entries[1].actor,
            std::process::id().checked_add(10_000).unwrap(),
            draws,
        );
        let args = args(&root, &case, None);
        let input_source = fs::read(root.0.join("source-1.bin")).unwrap();
        let input_history = fs::read(root.0.join("history-1.bin")).unwrap();
        let before = Reader::new(&root, &case.paths[0]).snapshot();
        let result = resident::command_with_clock(&args, None, || ElapsedTick(1000));
        assert!(result.unwrap_err().contains("quiet sampled-draw frontier"));
        let after = Reader::new(&root, &case.paths[0]).snapshot();
        // Guarded recovery and source2 rebind already happened; neither can be
        // erased or reported as no mutation merely because the boundary refused.
        assert!(after.revision > before.revision);
        assert!(after.control.ledger.epoch > before.control.ledger.epoch);
        assert_eq!(
            (after.executions, after.payload.as_slice()),
            (1, b"A".as_slice())
        );
        assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
        let saved = checkpoint(&root.0.join("source-2.bin"));
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.work(), case.previous.work());
        // The recovery Fence withdrew the old graph, and the rebind selected its
        // successor. The unchanged work above shows that no fresh cut was certified.
        assert!(saved.available());
        assert_eq!(
            saved.history_anchor(),
            &anchors::load(&root.0.join("final.anchor")).unwrap()
        );
        assert_eq!(saved.history_anchor().revision(), after.revision);
        assert_eq!(fs::read(root.0.join("source-1.bin")).unwrap(), input_source);
        assert_eq!(
            fs::read(root.0.join("history-1.bin")).unwrap(),
            input_history
        );
        let (host, _) = inspect_retained(
            &root,
            &case.paths[0],
            case.config.profile.delivery.policy.clone(),
            2,
        );
        let FileLearnedInspection {
            numerical, pending, ..
        } = host.learned_generation_inspection().unwrap();
        assert_eq!((numerical.position, numerical.sampled_draws), (4, 2));
        assert!(pending.is_none());
        quiescent(&root);
    }
}

#[test]
fn a_recovered_singleton_finish_cannot_silently_skip_a_selected_topology_opportunity() {
    let root = Root::new();
    let case = prepared(&root);
    settings(
        &root,
        &case.entries[2].actor,
        std::process::id().checked_add(10_000).unwrap(),
        2,
    );
    let mut args = inputs(
        &root,
        &case.config,
        &case.paths[2..],
        &case.entries[2..],
        None,
    );
    let at = args
        .iter()
        .position(|arg| arg == "--campaign-profile")
        .unwrap();
    args.drain(at..at + 2);
    args.extend([
        "--after-message".into(),
        "1".into(),
        "--history-anchor".into(),
        root.0.join("history-1.bin").display().to_string(),
        "--topology-profile".into(),
        case.source_profile.display().to_string(),
    ]);
    let error = resident::command_with_clock(&args, None, || ElapsedTick(1000)).unwrap_err();
    assert!(error.contains("remaining Message"), "{error}");
    let saved = checkpoint(&root.0.join("source-2.bin"));
    assert_eq!(saved.work(), case.previous.work());
    assert_eq!(saved.expected().graph().spec().generation, 2);
    assert_eq!(
        saved.history_anchor(),
        &anchors::load(&root.0.join("final.anchor")).unwrap()
    );
    let (host, _) = inspect_retained(
        &root,
        &case.paths[0],
        case.config.profile.delivery.policy.clone(),
        2,
    );
    let stream = host.stream_snapshot().unwrap();
    assert_eq!(stream.confirmed.messages().collect::<Vec<_>>(), ["A"]);
    assert!(!stream.confirmed.finished());
    assert_eq!(
        host.learned_generation_inspection()
            .unwrap()
            .numerical
            .sampled_draws,
        2
    );
    quiescent(&root);
}
