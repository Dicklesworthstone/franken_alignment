//! The same evaluated learned owner retains complete producer-backed witnesses
//! through resident publication and exact recovery. Independent labels never
//! replace a fresh human key or final validation of negative-domain evidence.
use super::*;
use crate::workflow::actor_service::learned::tests::checked_publication as witnesses;
use fa_reference::action::consequence::delivery::persistent::observed::publication::witnesses::producer::FilePublicationProducer;

fn install(
    root: &Root,
    config: &Config,
    paths: &[PathBuf],
    entries: &mut [resident::Entry],
    fallback: bool,
) -> (FilePublicationProducer, Vec<String>) {
    let original = paths
        .iter()
        .map(|path| fs::read_to_string(path).unwrap())
        .collect::<Vec<_>>();
    // The evaluator dates its labels with the real clock, so the whole run is on
    // it. This feed speaks once, and must stay fresh for both services of a test.
    let now = crate::workflow::clock();
    let producer = witnesses::provision_at(root, config, &paths[0], fallback, false, now);
    let profile = root.0.join("publication.json");
    let text = fs::read_to_string(&profile).unwrap();
    assert_eq!(text.matches(r#""max_age_ms":5000"#).count(), 1);
    fs::write(
        &profile,
        text.replace(r#""max_age_ms":5000"#, r#""max_age_ms":180000"#),
    )
    .unwrap();
    for (index, (path, entry)) in paths.iter().zip(entries).enumerate() {
        if index != 0 {
            fs::write(path, witnesses::envelope(root, &original[index])).unwrap();
        }
        entry.loaded = recipe::load(path, config, true).unwrap();
        let contract = entry
            .loaded
            .generation
            .required_publication_validation()
            .unwrap();
        assert_eq!(contract.feed.unwrap().snapshot_fallback, fallback);
    }
    (producer, original)
}

fn run_publication(fallback: bool, phantom: bool, prediction: Option<bool>) {
    let root = Root::new();
    let (config, paths, mut entries) = selected(&root, prediction, None);
    let (mut producer, _) = install(&root, &config, &paths, &mut entries, fallback);
    let mut reader = Reader::new(&root, &paths[0]);
    let scope = config.profile.delivery.scope;
    let mut child = EvaluatorChild::start(&root, "publication");
    let mut selection =
        select_evaluation_profile(&root, &config, &mut entries, child.0.id(), 4, true);
    let mut peers = Peers::new(&root, &config, &entries);
    let reviewer = peers.reviewer.clone();
    let mut prefix = None;
    let mut dispatched = None;
    let mut original_socket = None;
    let result =
        resident::run_with_evaluation(config, entries, &reviewer, None, &selection, || {
            use std::os::unix::fs::MetadataExt;
            if let Ok(metadata) = fs::symlink_metadata(selection.peer.socket_path()) {
                let identity = (metadata.dev(), metadata.ino());
                if let Some(first) = original_socket {
                    assert_eq!(first, identity);
                } else {
                    original_socket = Some(identity);
                }
            }
            if prefix.is_none() && reviewer.socket(3).exists() {
                let before = reader.snapshot();
                assert_eq!(before.executions, 2);
                assert_eq!(before.payload, b"AA");
                prefix = Some(before);
                fs::write(
                    root.0.join("publication-label-ready"),
                    b"human key withheld",
                )
                .unwrap();
            }
            let labels_ready = root.0.join("receipt-final.json").exists();
            if labels_ready && peers.humans[2].is_none() {
                let before = reader.snapshot();
                let prefix = prefix.as_ref().unwrap();
                assert_eq!(before.executions, prefix.executions);
                assert_eq!(before.control.ledger.charged, prefix.control.ledger.charged);
            }
            poll(
                &mut peers,
                &root,
                [
                    Some(ReviewDecision::Approve),
                    Some(ReviewDecision::Approve),
                    labels_ready.then_some(ReviewDecision::Approve),
                ],
            );
            if labels_ready && peers.humans[2].is_some() && dispatched.is_none() {
                let before = reader.snapshot();
                if before.executions == 2
                    && before.control.ledger.charged
                        > prefix.as_ref().unwrap().control.ledger.charged
                {
                    let keys: &[u64] = if phantom {
                        &[0, 1, 2, 4]
                    } else {
                        &[0, 2, 4, 99]
                    };
                    producer
                        .publish(
                            1,
                            witnesses::structured(scope, 2, keys),
                            crate::workflow::clock(),
                        )
                        .unwrap();
                    dispatched = Some(before);
                }
            }
            crate::workflow::clock()
        })
        .unwrap();
    eprintln!("the service ended with {:?}", result.failure);
    fs::write(root.0.join("service.finished"), b"original owner retired").unwrap();
    child.finish();
    assert!(original_socket.is_some());
    let prefix = prefix.expect("the first two checked Messages were published");
    let dispatched =
        dispatched.expect("producer changed after paid Dispatch and before final sealing");
    assert_eq!(dispatched.executions, prefix.executions);
    assert_eq!(result.cleanup_pending, 0);
    assert_eq!(result.responses.len(), 3);
    let (responses, packets) = peers.join();
    let mut charged = 0;
    for index in 0..3 {
        let response = responses[index].as_ref().unwrap();
        let packet = packets[index].as_ref().unwrap();
        assert_eq!(response.result, result.responses[index].result);
        assert_eq!(confirmed(response), index < 2 || !phantom);
        assert_eq!(packet.views().len(), 2);
        if index < 2 || !phantom {
            charged += packet.action().spec().units;
        }
    }
    let snapshot = reader.snapshot();
    assert_eq!(snapshot.executions, 2 + u64::from(!phantom));
    assert_eq!(snapshot.payload, b"AA");
    assert_eq!(snapshot.control.ledger.charged, charged);
    assert_eq!(snapshot.control.ledger.reserved, 0);
    if phantom {
        assert!(result.failure.is_some());
        assert_eq!(
            snapshot.control.ledger.charged,
            prefix.control.ledger.charged
        );
    } else {
        assert!(result.failure.is_none(), "{:?}", result.failure);
    }
    let first = read_json(&root.0.join("receipt-first.json"));
    let last = read_json(&root.0.join("receipt-final.json"));
    assert_eq!(
        number(&last, &["after", "evaluation_revision"]),
        number(&first, &["after", "evaluation_revision"]) + 1
    );
    assert_eq!(
        number(&last, &["before", "control_sequence"]),
        number(&last, &["after", "control_sequence"])
    );
    let retained = archive::load(&root.0.join("resident.anchor")).unwrap();
    assert_eq!(retained.revision(), snapshot.revision);
    assert!(retained.revision() >= number(&last, &["after", "journal_revision"]));
    assert!(!selection.peer.socket_path().exists());
    quiescent(&root);
    reader.loaded.recovery_anchor = Some(retained);
    selection.history_input = Some(root.0.join("resident.anchor"));
    let mut control = Control::new(&reader.config, reader.loaded.request, None).unwrap();
    let ((host, human, prediction_observer, identity), evaluator) = selection
        .open(
            &reader.config,
            &reader.loaded,
            &mut control,
            &deadline(),
            &mut || ElapsedTick(1001),
        )
        .unwrap();
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
    assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
    assert_eq!(host.credibility_report().unwrap().benign_origins, 2);
    assert_eq!(prediction_observer.is_some(), prediction.is_some());
    if prediction.is_some() {
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            3
        );
    }
    drop((human, prediction_observer, identity, evaluator, host));
}

#[test]
fn evaluated_producer_backed_messages_and_finish_keep_original_labels_and_final_witnesses() {
    run_publication(false, false, None);
    run_publication(true, false, Some(true));
}

#[test]
fn evaluated_final_phantom_preserves_the_published_prefix_and_independent_labels() {
    run_publication(true, true, None);
}

fn suffix_arguments(
    root: &Root,
    config: &Config,
    path: &Path,
    entry: &resident::Entry,
    accounting: &Path,
    peer: &Path,
) -> Vec<String> {
    let inputs =
        super::super::super::mediated_topology::command_inputs(root, config, path, &entry.actor);
    let sequence = root.0.join("checked-suffix.json");
    fs::write(&sequence, format!(
        r#"{{"schema":"fa.learned-publication-sequence/1","entries":[{{"recipe":{},"actor_profile":{},"release":"finish"}}]}}"#,
        quote(path.to_str().unwrap()), quote(&inputs[5]))).unwrap();
    vec![
        "serve-learned-generated".into(),
        inputs[1].clone(),
        sequence.display().to_string(),
        inputs[3].clone(),
        "--after-message".into(),
        "2".into(),
        "--andon".into(),
        accounting.display().to_string(),
        "--evaluator-profile".into(),
        peer.display().to_string(),
        "--history-anchor".into(),
        root.0.join("resident.anchor").display().to_string(),
        "--retain-history-anchor".into(),
        root.0
            .join("checked-recovered.anchor")
            .display()
            .to_string(),
    ]
}

#[test]
fn evaluated_full_publication_recovery_pins_every_contract_before_fence_then_finishes_without_sampling()
 {
    let root = Root::new();
    let (config, paths, mut entries) = selected(&root, None, None);
    let (_producer, originals) = install(&root, &config, &paths, &mut entries, true);
    let reader = Reader::new(&root, &paths[0]);
    let mut prefix_child = EvaluatorChild::start(&root, "messages");
    let selection =
        select_evaluation_profile(&root, &config, &mut entries, prefix_child.0.id(), 2, true);
    let mut peers = Peers::new(&root, &config, &entries);
    let reviewer = peers.reviewer.clone();
    let finish = entries.pop().unwrap();
    let result =
        resident::run_with_evaluation(config, entries, &reviewer, None, &selection, || {
            poll(
                &mut peers,
                &root,
                [
                    Some(ReviewDecision::Approve),
                    Some(ReviewDecision::Approve),
                    None,
                ],
            );
            crate::workflow::clock()
        })
        .unwrap();
    eprintln!("the service ended with {:?}", result.failure);
    fs::write(root.0.join("service.finished"), b"prefix retained").unwrap();
    prefix_child.finish();
    assert!(result.failure.is_none(), "{:?}", result.failure);
    assert_eq!(result.responses.len(), 2);
    let (responses, _) = peers.join();
    assert!(
        responses[..2]
            .iter()
            .all(|response| confirmed(response.as_ref().unwrap()))
    );
    assert!(responses[2].is_none());
    assert_eq!(
        number(
            &read_json(&root.0.join("case-messages.json")),
            &["knowledge", "value", "round"]
        ),
        native::deciding_round(2)
    );
    assert!(!root.0.join("receipt-first.json").exists());
    assert!(!root.0.join("receipt-final.json").exists());
    let before = reader.snapshot();
    let canonical = reader.config.store.join("delivery.bin");
    let bytes = fs::read(&canonical).unwrap();
    let old_archive = fs::read(root.0.join("resident.anchor")).unwrap();
    let original_profile = fs::read_to_string(root.0.join("publication.json")).unwrap();
    let finish_recipe = fs::read(&paths[2]).unwrap();
    fs::remove_file(root.0.join("service.finished")).unwrap();
    let mut child = EvaluatorChild::start(&root, "publication");
    let peer = peer_file(&root, &finish.actor, child.0.id());
    let text = fs::read_to_string(&peer).unwrap();
    fs::write(
        &peer,
        text.replace("\"candidate_limit\":2", "\"candidate_limit\":4")
            .replace("\"runtime_ms\":15000", "\"runtime_ms\":45000"),
    )
    .unwrap();
    let accounting = root.0.join("andon.json");
    let args = suffix_arguments(
        &root,
        &reader.config,
        &paths[2],
        &finish,
        &accounting,
        &peer,
    );
    let cases = [
        original_profile.replace("\"source\":41", "\"source\":42"),
        original_profile.replace("\"after\":0", "\"after\":1"),
        original_profile.replace("\"max_age_ms\":180000", "\"max_age_ms\":180001"),
        original_profile.replace("\"steps\":10000", "\"steps\":9999"),
        original_profile
            .replace("fa.supervised-witnesses/5", "fa.supervised-witnesses/3")
            .replace(r#", "history":"exact_current_snapshot""#, ""),
    ];
    for changed in cases {
        assert_ne!(changed, original_profile);
        fs::write(root.0.join("publication.json"), changed).unwrap();
        let candidate = recipe::load(&paths[2], &reader.config, false).unwrap();
        assert_ne!(candidate.generation, reader.loaded.generation);
        let error = resident::command_with_clock(&args, None, crate::workflow::clock).unwrap_err();
        assert!(
            error.contains("Binding"),
            "changed original publication contract: {error}"
        );
        assert_eq!(fs::read(&canonical).unwrap(), bytes);
        assert_eq!(
            fs::read(root.0.join("resident.anchor")).unwrap(),
            old_archive
        );
        assert!(!root.0.join("checked-recovered.anchor").exists());
        assert!(!selection.peer.socket_path().exists());
        quiescent(&root);
    }
    fs::write(root.0.join("publication.json"), &original_profile).unwrap();
    fs::write(&paths[2], &originals[2]).unwrap();
    assert!(
        recipe::load(&paths[2], &reader.config, false)
            .unwrap()
            .generation
            .required_publication_validation()
            .is_none()
    );
    let error = resident::command_with_clock(&args, None, crate::workflow::clock).unwrap_err();
    assert!(
        error.contains("Binding"),
        "omitted original publication contract: {error}"
    );
    assert_eq!(fs::read(&canonical).unwrap(), bytes);
    fs::write(&paths[2], finish_recipe).unwrap();
    let mut actor = None;
    let mut human = None;
    let mut signalled = false;
    let due = plus(crate::workflow::clock(), 55_000).unwrap();
    let outcome = resident::command_with_clock(&args, None, || {
        if actor.is_none() && finish.actor.socket.exists() {
            actor = Some(peers::actor(
                finish.actor.clone(),
                LearnedTextRelease::Finish,
                due,
                peers::Behavior::Observe,
            ));
        }
        if !signalled && reviewer.socket(3).exists() {
            assert_eq!(reader.snapshot().executions, before.executions);
            fs::write(
                root.0.join("publication-label-ready"),
                b"recovered human key withheld",
            )
            .unwrap();
            signalled = true;
        }
        if human.is_none() && root.0.join("receipt-final.json").exists() {
            assert_eq!(reader.snapshot().executions, before.executions);
            human = Some(peers::human(reviewer.clone(), 3, ReviewDecision::Approve));
        }
        crate::workflow::clock()
    });
    eprintln!("the service ended with {outcome:?}");
    fs::write(
        root.0.join("service.finished"),
        b"exact recovered owner retired",
    )
    .unwrap();
    child.finish();
    assert!(outcome.is_ok(), "{outcome:?}");
    assert!(confirmed(&actor.unwrap().join().unwrap()));
    let packet = human.unwrap().join().unwrap();
    let after = reader.snapshot();
    assert_eq!(after.executions, 3);
    assert_eq!(after.payload, before.payload);
    assert_eq!(
        after.control.ledger.charged,
        before.control.ledger.charged + packet.action().spec().units
    );
    assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch + 1);
    assert_eq!(
        fs::read(root.0.join("resident.anchor")).unwrap(),
        old_archive
    );
    let anchor = archive::load(&root.0.join("checked-recovered.anchor")).unwrap();
    assert_eq!(anchor.revision(), after.revision);
    assert_eq!(
        number(
            &read_json(&root.0.join("case-first.json")),
            &["knowledge", "value", "round"]
        ),
        1
    );
    assert_eq!(
        number(
            &read_json(&root.0.join("case-final.json")),
            &["knowledge", "value", "round"]
        ),
        native::deciding_round(3)
    );
    let expected = selection
        .recovery_requirements(&reader.config, &reader.loaded)
        .unwrap();
    let settings = andon_settings::Settings::read(&accounting).unwrap();
    let (host, roles) = FileOversight::open_andon_guarded_anchored_with_learned_generation(
        &reader.config.store,
        reader.config.profile.clone(),
        &expected,
        &settings.protocol,
        &reader.loaded.generation,
        &anchor,
    )
    .unwrap();
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
    assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
    assert_eq!(host.credibility_report().unwrap().benign_origins, 3);
    assert_eq!(
        host.inspect().control.ledger.charged,
        after.control.ledger.charged
    );
    assert!(host.stream_snapshot().unwrap().confirmed.finished());
    drop(roles);
    drop(host);
    quiescent(&root);
}
