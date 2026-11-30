//! One forecast and Andon lifetime through original Message/Message/Finish.
//! Late independent labels do not qualify these synthetic forecast fixtures.
use super::*;

fn run_predictive(owned: bool, joint: bool, exhausted: bool) {
    let root = Root::new();
    // Exactly three forecasts must cover two Messages and the separate Finish.
    let (config, paths, mut entries) = selected(&root, Some(owned), Some(3));
    let mut reader = Reader::new(&root, &paths[0]);
    let mode = if exhausted { "exhausted" } else { "both" };
    let mut child = EvaluatorChild::start(&root, mode);
    let mut selection = select_evaluation_profile(
        &root,
        &config,
        &mut entries,
        child.0.id(),
        if exhausted { 2 } else { 4 },
        joint,
    );
    let accounting = andon_settings::Settings::read(&root.0.join("andon.json")).unwrap();
    let mut peers = Peers::new(&root, &config, &entries);
    let reviewer = peers.reviewer.clone();
    let mut original_socket = None;
    let mut boundaries = [false; 2];
    let result = resident::run_with_evaluation(
        config,
        entries,
        &reviewer,
        None,
        &selection,
        || {
            use std::os::unix::fs::MetadataExt;
            if let Ok(metadata) = fs::symlink_metadata(selection.peer.socket_path()) {
                let identity = (metadata.dev(), metadata.ino());
                match original_socket {
                    Some(original) => assert_eq!(original, identity),
                    None => original_socket = Some(identity),
                }
            }
            for index in 1..3 {
                if !boundaries[index - 1] && peers.profiles[index].socket.exists() {
                    let saved = reader.snapshot();
                    assert_eq!(saved.executions, index as u64);
                    assert_eq!(saved.control.ledger.epoch, 0);
                    assert_eq!(saved.control.ledger.reserved, 0);
                    boundaries[index - 1] = true;
                }
            }
            poll(&mut peers, &root, [Some(ReviewDecision::Approve); 3]);
            crate::workflow::clock()
        },
    )
    .unwrap();
    fs::write(root.0.join("service.finished"), b"original resident owner ended").unwrap();
    child.finish();
    assert!(result.failure.is_none(), "{:?}", result.failure);
    assert_eq!(result.cleanup_pending, 0);
    assert_eq!(result.responses.len(), 3);
    assert!(original_socket.is_some());
    assert_eq!(boundaries, [true; 2]);
    assert_eq!(peers.seen_actor, [true; 3]);
    assert_eq!(peers.seen_human, [true; 3]);
    let (responses, packets) = peers.join();
    let mut sessions = BTreeSet::new();
    let mut charged = 0;
    for index in 0..3 {
        let response = responses[index].as_ref().unwrap();
        assert_eq!(response.result, result.responses[index].result);
        assert!(confirmed(response));
        let packet = packets[index].as_ref().unwrap();
        assert!(sessions.insert(packet.binding().session));
        assert_eq!(packet.views().len(), 2);
        charged += packet.action().spec().units;
        let frame = ReleaseFrame::decode(&packet.action().spec().payload).unwrap();
        assert_eq!(frame.prior_messages(), vec!["A"; index.min(2)].as_slice());
        assert_eq!(frame.message(), if index < 2 { Some("A") } else { None });
    }
    let saved = reader.snapshot();
    assert_eq!(saved.executions, 3);
    assert_eq!(saved.payload, b"AA");
    assert_eq!(saved.control.ledger.epoch, 0);
    assert_eq!(saved.control.ledger.charged, charged);
    assert_eq!(saved.control.ledger.reserved, 0);
    assert!(saved.stop.is_none());
    let anchor_path = root.0.join("resident.anchor");
    let anchor = archive::load(&anchor_path).unwrap();
    let old_anchor = fs::read(&anchor_path).unwrap();
    assert_eq!(anchor.revision(), saved.revision);
    if exhausted {
        assert!(root.0.join("budget.exhausted").exists());
        assert!(!root.0.join("receipt-final.json").exists());
    } else {
        let first = read_json(&root.0.join("receipt-first.json"));
        let last = read_json(&root.0.join("receipt-final.json"));
        assert!(
            number(&last, &["after", "evaluation_revision"])
                > number(&first, &["after", "evaluation_revision"])
        );
        assert!(anchor.revision() >= number(&last, &["after", "journal_revision"]));
        for name in [
            "evidence.json",
            "model.json",
            "weights.safetensors",
            "native-roster.json",
        ] {
            assert!(!root.0.join(name).exists());
        }
    }
    assert!(!selection.peer.socket_path().exists());
    assert!(!socket_path(&reviewer, 1).exists());
    quiescent(&root);

    // Reopen the exact acknowledged history for original Message1 only after
    // observing the completed resident owner. This must return both retained
    // roles and append one Fence without renewing numerical or forecast work.
    reader.loaded.recovery_anchor = Some(anchor);
    reader.loaded.anchor_output = Some(root.0.join("recovered-resident.anchor"));
    selection.history_input = Some(anchor_path.clone());
    let reads = reader.config.source.status().read_attempts;
    let mut control = Control::new(&reader.config, reader.loaded.request, None).unwrap();
    let ((host, _human, observer, identity), _evaluator) = selection
        .open_history(
            &reader.config,
            &reader.loaded,
            &mut control,
            &deadline(),
            &mut || ElapsedTick(1000),
            None,
        )
        .unwrap();
    assert!(observer.is_some() && identity.is_none());
    assert_eq!(host.revision(), saved.revision + 1);
    assert_eq!(host.inspect().control.ledger.charged, charged);
    let numerical = host.learned_generation_inspection().unwrap().numerical;
    assert_eq!((numerical.position, numerical.sampled_draws), (6, 4));
    assert_eq!(numerical.cumulative_work.sampling_attempts, 4);
    let stream = host.stream_snapshot().unwrap();
    assert_eq!(stream.confirmed.messages().collect::<Vec<_>>(), ["A", "A"]);
    assert!(stream.confirmed.finished());
    assert_eq!(stream.confirmed, stream.published);
    assert_eq!(stream.pending, None);
    let prediction = host.action_consistency_snapshot().unwrap();
    assert_eq!(prediction.evidence.samples(), 3);
    assert_eq!(prediction.pending_attempt, None);
    assert!(!prediction.coverage_lost && !prediction.evidence.crossed());
    if owned {
        let learned = host.learned_action_consistency_snapshot().unwrap();
        assert!(learned.work.probe_coordinates > 0);
        assert!(learned.retained_source_bytes > 0);
        assert!(!learned.has_unreported_work);
    }
    assert_eq!(host.andon_config().unwrap(), Some(&accounting.config));
    assert_eq!(host.joint_credibility_policy().unwrap(), accounting.joint);
    let report = host.credibility_report().unwrap();
    assert_eq!(report.benign_origins, if exhausted { 0 } else { 2 });
    assert_eq!(
        report.pending_cases + if exhausted { 0 } else { 2 },
        report.retained_cases
    );
    let window = &host.andon_ledger().unwrap().windows()[&1];
    assert_eq!(window.false_stops, 0);
    assert_eq!(window.total_cost, 0);
    assert!(window.incident.is_none());
    assert_eq!(reader.config.source.status().read_attempts, reads);
    assert_eq!(fs::read(anchor_path).unwrap(), old_anchor);
    assert!(!selection.peer.socket_path().exists());
}

#[test]
fn predictive_andon_resident_messages_and_finish_retain_all_original_lifetimes() {
    for owned in [false, true] {
        for joint in [false, true] {
            run_predictive(owned, joint, false);
        }
    }
}

#[test]
fn predictive_resident_boundaries_do_not_renew_exhausted_evaluator_candidates() {
    for owned in [false, true] {
        run_predictive(owned, true, true);
    }
}


#[test]
fn resident_forecast_inputs_refuse_missing_or_aliased_custody_before_owner_and_clock() {
    for owned in [false, true] {
        for aliased in [false, true] {
            let root = Root::new();
            let (config, paths, mut entries) = selected(&root, Some(owned), Some(3));
            let selection = select_evaluation_profile(
                &root,
                &config,
                &mut entries,
                std::process::id().checked_add(100_000).unwrap(),
                2,
                true,
            );
            let forecast = root.0.join("forecast.json");
            // A valid forecast recipe must first pass mode admission and
            // contribute its file to the complete pre-numerical inventory.
            let metadata = recipe::EvaluatedRecipe::read(&paths[0], &config, false).unwrap();
            assert!(metadata.input_paths().contains(&forecast.as_path()));
            let mut args = super::super::anchored_recovery::inputs(
                &root, &config, &paths, &entries,
            );
            args.extend([
                "--andon".into(),
                root.0.join("andon.json").display().to_string(),
                "--evaluator-profile".into(),
                root.0.join("evaluator.json").display().to_string(),
            ]);
            if aliased {
                let alias = root.0.join("alias");
                std::os::unix::fs::symlink(&root.0, &alias).unwrap();
                let future = alias.join("future/forecast.json");
                let original = fs::read_to_string(&paths[2]).unwrap();
                let changed = original.replace(
                    forecast.to_str().unwrap(),
                    future.to_str().unwrap(),
                );
                assert_ne!(changed, original);
                fs::write(&paths[2], changed).unwrap();
                let metadata = recipe::EvaluatedRecipe::read(&paths[2], &config, false).unwrap();
                assert!(metadata.input_paths().contains(&future.as_path()));
                let output = args
                    .iter()
                    .position(|value| value == "--retain-history-anchor")
                    .unwrap();
                args[output + 1] = root.0.join("future").display().to_string();
                // The alias collision must be found before any numerical
                // asset read, including this deliberately unavailable model.
                fs::remove_file(root.0.join("model.json")).unwrap();
            } else {
                fs::remove_file(&forecast).unwrap();
            }
            let error = resident::command_with_clock(&args, None, || {
                panic!("invalid forecast custody acquired owner time")
            })
            .unwrap_err();
            if aliased {
                assert!(
                    error.contains("history output conflicts with a selected input"),
                    "{error}"
                );
            }
            assert!(!config.store.exists());
            assert!(!root.0.join("future").exists());
            assert!(!root.0.join("final.anchor").exists());
            assert!(!selection.peer.socket_path().exists());
            for entry in entries {
                assert!(!entry.actor.socket.exists());
            }
            quiescent(&root);
        }
    }
}
