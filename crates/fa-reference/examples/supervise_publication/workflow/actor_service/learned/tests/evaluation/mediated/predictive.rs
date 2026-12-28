//! Required forecasts, live topology and independent accounting share one owner.
//! Synthetic neutral forecasts exercise custody, not empirical calibration.
use super::*;
use fa_reference::action::consequence::delivery::persistent::{
    RecoveryReserve,
    observed::{
        decoder::learned::FileLearnedRecoveryStatus,
        guarded::evaluation::andon::learned::predictive::FileAndonPredictor,
    },
};

fn first(root: &Root, owned: bool, joint: bool, partial: bool) -> (Original, PathBuf) {
    let (config, path, loaded) = topology_fixture::selected(root, Some(owned), false);
    let pair = Archives::first(root);
    let accounting = if joint {
        joint_accounting_file(root)
    } else {
        accounting_file(root)
    };
    let completed = run_command(
        root,
        &config,
        Invocation {
            recipe: &path,
            loaded: &loaded,
            accounting: &accounting,
            topology: &root.0.join("create-topology.json"),
            input: None,
            output: &pair,
            mode: &[],
            round: 1,
            decision: ReviewDecision::Approve,
            evaluator_mode: if partial { "partial" } else { "assess" },
        },
    );
    assert_eq!(completed.snapshot.executions, 1);
    assert_eq!(completed.snapshot.payload, b"A");
    assert_eq!(
        completed.snapshot.control.ledger.charged,
        completed.packet.action().spec().units
    );
    assert!(pair.read().work().checks >= 2);
    (
        Original {
            config,
            loaded,
            pair,
            completed,
        },
        path,
    )
}

fn verified_owner(
    root: &Root,
    config: &Config,
    loaded: &mut Loaded,
    input: &Archives,
    minimum: u64,
) -> FileOversight {
    loaded.recovery_anchor = Some(archive::load(&input.history).unwrap());
    loaded.anchor_output = None;
    loaded.topology = None;
    let path = topology_profile(root, input, None, 99, "predictive-inspection");
    custody::admit(config, loaded, Some(&path), custody::Mode::Historical).unwrap();
    let settings = andon_settings::Settings::read(&root.0.join("andon.json")).unwrap();
    let mut expected = FileAndonRecoveryRequirements::new(
        recovery::requirements(config, loaded),
        settings.config.clone(),
        settings.windows.clone(),
        minimum,
    )
    .unwrap();
    if let Some(joint) = settings.joint {
        expected = expected.require_joint(joint).unwrap();
    }
    let prediction = if let Some(owned) = loaded.generation.required_owned_pre_output_forecast() {
        FileAndonPredictor::Owned(owned.clone())
    } else {
        FileAndonPredictor::Raw(
            loaded
                .generation
                .required_pre_output_forecast()
                .unwrap()
                .clone(),
        )
    };
    let history = custody::history(loaded).unwrap().unwrap();
    let mut cursor =
        FileOversight::begin_open_predictive_mediated_andon_guarded_anchored_with_learned_generation(
            &config.store, config.profile.clone(), &expected, &history.requirement,
            &settings.protocol, &prediction, &loaded.generation,
            loaded.recovery_anchor.as_ref().unwrap(),
        ).unwrap().require_recovery_reserve(RecoveryReserve::terminal()).unwrap();
    while cursor.progress().status == FileLearnedRecoveryStatus::Replaying {
        cursor
            .advance(cursor.progress().replayed_events, 1)
            .unwrap();
    }
    assert_eq!(cursor.progress().status, FileLearnedRecoveryStatus::Ready);
    let (host, roles) = cursor.finish().unwrap();
    assert!(roles.evaluator.is_some());
    assert!(roles.consistency_observer.is_some());
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert!(!host.clock_ready());
    assert!(host.mediation_snapshot().unwrap().accepted.is_none());
    host
}

#[test]
fn raw_and_owned_forecasts_survive_accounted_topology_creation_and_fresh_finish_recovery() {
    for owned in [false, true] {
        for joint in [false, true] {
            let root = Root::new();
            let (original, _) = first(&root, owned, joint, false);
            let before = original.pair.read();
            let history_bytes = fs::read(&original.pair.history).unwrap();
            let source_bytes = fs::read(&original.pair.source).unwrap();
            evidence(&root, &original.config, 2, true, false);
            next_source(&root, 2);
            let (path, mut loaded) = native::finish_after_first(&root, &original.config);
            let output = Archives::named(&root, "predictive-finish");
            let topology =
                topology_profile(&root, &original.pair, Some(&output), 2, "predictive-finish");
            let accounting = accounting_for(
                &root,
                original.completed.evaluation_revision,
                "predictive-finish",
            );
            let completed = run_command(
                &root,
                &original.config,
                Invocation {
                    recipe: &path,
                    loaded: &loaded,
                    accounting: &accounting,
                    topology: &topology,
                    input: Some(&original.pair),
                    output: &output,
                    mode: &["--finish-after-message", "1"],
                    round: loaded.rounds[0],
                    decision: ReviewDecision::Approve,
                    evaluator_mode: "delete",
                },
            );
            assert_eq!(completed.snapshot.executions, 2);
            assert_eq!(completed.snapshot.payload, b"A");
            assert_eq!(
                completed.snapshot.control.ledger.charged,
                original.completed.snapshot.control.ledger.charged
                    + completed.packet.action().spec().units
            );
            assert_eq!(completed.snapshot.control.ledger.reserved, 0);
            assert!(completed.snapshot.stop.is_none());
            assert_ne!(
                completed.packet.binding().session,
                original.completed.packet.binding().session
            );
            assert!(
                completed.packet.action().spec().policy_epoch
                    > original.completed.packet.action().spec().policy_epoch
            );
            let frame = ReleaseFrame::decode(&completed.packet.action().spec().payload).unwrap();
            assert!(frame.is_finish());
            assert_eq!(frame.prior_messages(), &["A"]);
            let saved = output.read();
            assert!(saved.available());
            assert!(saved.work().checks > before.work().checks);
            assert!(saved.last_operation() > before.last_operation());
            assert_eq!(saved.expected().graph().spec().generation, 2);
            assert_eq!(
                saved.history_anchor().revision(),
                completed.snapshot.revision
            );
            assert_eq!(fs::read(&original.pair.history).unwrap(), history_bytes);
            assert_eq!(fs::read(&original.pair.source).unwrap(), source_bytes);
            for name in [
                "evidence.json",
                "model.json",
                "weights.safetensors",
                "native-roster.json",
            ] {
                assert!(!root.0.join(name).exists(), "late evaluation reread {name}");
            }
            let host = verified_owner(
                &root,
                &original.config,
                &mut loaded,
                &output,
                completed.evaluation_revision,
            );
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(
                numerical.sampled_draws, 2,
                "Finish generated another token stream"
            );
            assert_eq!(numerical.cumulative_work.sampling_attempts, 2);
            let prediction = host.action_consistency_snapshot().unwrap();
            assert_eq!(prediction.evidence.samples(), 2);
            assert_eq!(prediction.pending_attempt, None);
            assert!(!prediction.coverage_lost && !prediction.evidence.crossed());
            if owned {
                let learned = host.learned_action_consistency_snapshot().unwrap();
                assert!(learned.work.probe_coordinates > 0);
                assert!(learned.retained_source_bytes > 0);
                assert!(!learned.has_unreported_work);
            }
            let report = host.credibility_report().unwrap();
            assert_eq!(
                (
                    report.retained_cases,
                    report.benign_origins,
                    report.pending_cases
                ),
                (2, 2, 0)
            );
            assert_eq!(report.revision, completed.evaluation_revision);
            assert_eq!(host.joint_credibility_policy().unwrap().is_some(), joint);
            assert_eq!(host.inspect().executions, 2);
            assert!(host.stream_snapshot().unwrap().confirmed.finished());
        }
    }
}

#[test]
fn changed_predictor_joint_graph_and_source_pair_refuse_before_a_correct_continuation() {
    let root = Root::new();
    let (original, _) = first(&root, true, true, false);
    evidence(&root, &original.config, 2, true, false);
    next_source(&root, 2);
    let (path, loaded) = native::next(&root, &original.config, 2);
    let second = Archives::named(&root, "second");
    let topology = topology_profile(&root, &original.pair, Some(&second), 2, "second");
    let accounting = accounting_for(&root, original.completed.evaluation_revision, "second");
    let delivered = run_command(
        &root,
        &original.config,
        Invocation {
            recipe: &path,
            loaded: &loaded,
            accounting: &accounting,
            topology: &topology,
            input: Some(&original.pair),
            output: &second,
            mode: &["--after-message", "1"],
            round: native::deciding_round(2),
            decision: ReviewDecision::Approve,
            evaluator_mode: "assess",
        },
    );
    evidence(&root, &original.config, 3, true, false);
    next_source(&root, 3);
    let (path, loaded) = native::next(&root, &original.config, 3);
    let canonical = fs::read(original.config.store.join("delivery.bin")).unwrap();
    let staged = fs::read(original.config.store.join("delivery.pending")).ok();
    let history = fs::read(&second.history).unwrap();
    let source = fs::read(&second.source).unwrap();
    let initial = fs::read_to_string(root.0.join("initial.json")).unwrap();
    let forecast = fs::read_to_string(root.0.join("forecast.json")).unwrap();
    for fault in ["predictor", "joint", "graph", "source"] {
        let output = Archives::named(&root, &format!("refused-{fault}"));
        let topology = topology_profile(&root, &second, Some(&output), 3, fault);
        let accounting = accounting_for(&root, delivered.evaluation_revision, fault);
        match fault {
            "predictor" => {
                let changed = forecast.replace("\"max_predictions\":8", "\"max_predictions\":9");
                assert_ne!(changed, forecast);
                fs::write(root.0.join("forecast.json"), changed).unwrap();
            }
            "joint" => {
                let before = fs::read_to_string(&accounting).unwrap();
                let changed = before.replace("\"id\": 71", "\"id\": 72");
                assert_ne!(changed, before);
                fs::write(&accounting, changed).unwrap();
            }
            "graph" => {
                let changed = initial.replacen("\"generation\":1", "\"generation\":2", 1);
                assert_ne!(changed, initial);
                fs::write(root.0.join("initial.json"), changed).unwrap();
            }
            "source" => {
                let before = fs::read_to_string(&topology).unwrap();
                let changed = before.replace(
                    second.source.to_str().unwrap(),
                    original.pair.source.to_str().unwrap(),
                );
                assert_ne!(changed, before);
                fs::write(&topology, changed).unwrap();
            }
            _ => unreachable!(),
        }
        let actor = peers::actor_profile(&root, &original.config, 3);
        let peer = peer_file(
            &root,
            &actor,
            std::process::id().checked_add(100_000).unwrap(),
        );
        let args = arguments(
            &root,
            &original.config,
            &actor,
            &peer,
            &Invocation {
                recipe: &path,
                loaded: &loaded,
                accounting: &accounting,
                topology: &topology,
                input: Some(&second),
                output: &output,
                mode: &["--finish-after-message", "2"],
                round: native::deciding_round(3),
                decision: ReviewDecision::Approve,
                evaluator_mode: "assess",
            },
        );
        assert!(
            command_with_clock(&args, None, crate::workflow::clock).is_err(),
            "{fault}"
        );
        assert_eq!(
            fs::read(original.config.store.join("delivery.bin")).unwrap(),
            canonical,
            "{fault}"
        );
        assert_eq!(
            fs::read(original.config.store.join("delivery.pending")).ok(),
            staged,
            "{fault}"
        );
        assert_eq!(fs::read(&second.history).unwrap(), history);
        assert_eq!(fs::read(&second.source).unwrap(), source);
        assert!(!output.history.exists() && !output.source.exists());
        assert!(!actor.socket.exists());
        assert!(
            !evaluator::Settings::read(&peer)
                .unwrap()
                .socket_path()
                .exists()
        );
        fs::write(root.0.join("initial.json"), &initial).unwrap();
        fs::write(root.0.join("forecast.json"), &forecast).unwrap();
    }
    // Restore the complete same contract; the original retained work is usable.
    let output = Archives::named(&root, "correct-finish");
    let topology = topology_profile(&root, &second, Some(&output), 3, "correct-finish");
    let accounting = accounting_for(&root, delivered.evaluation_revision, "correct-finish");
    let completed = run_command(
        &root,
        &original.config,
        Invocation {
            recipe: &path,
            loaded: &loaded,
            accounting: &accounting,
            topology: &topology,
            input: Some(&second),
            output: &output,
            mode: &["--finish-after-message", "2"],
            round: native::deciding_round(3),
            decision: ReviewDecision::Approve,
            evaluator_mode: "assess",
        },
    );
    assert_eq!(completed.snapshot.executions, 3);
    assert_eq!(completed.snapshot.payload, b"AA");
    assert_eq!(completed.snapshot.control.ledger.reserved, 0);
}

#[test]
fn predictive_topology_does_not_replace_a_new_human_key_or_retire_independent_stop() {
    for owned in [false, true] {
        let root = Root::new();
        let (original, _) = first(&root, owned, true, false);
        evidence(&root, &original.config, 2, true, false);
        next_source(&root, 2);
        let (path, mut loaded) = native::finish_after_first(&root, &original.config);
        let output = Archives::named(&root, "rejected-finish");
        let topology = topology_profile(&root, &original.pair, Some(&output), 2, "rejected-finish");
        let accounting = accounting_for(
            &root,
            original.completed.evaluation_revision,
            "rejected-finish",
        );
        let rejected = run_command(
            &root,
            &original.config,
            Invocation {
                recipe: &path,
                loaded: &loaded,
                accounting: &accounting,
                topology: &topology,
                input: Some(&original.pair),
                output: &output,
                mode: &["--finish-after-message", "1"],
                round: loaded.rounds[0],
                decision: ReviewDecision::Reject,
                evaluator_mode: "assess",
            },
        );
        assert_eq!(rejected.snapshot.executions, 1);
        assert_eq!(rejected.snapshot.payload, b"A");
        assert_eq!(
            rejected.snapshot.control.ledger.charged,
            original.completed.snapshot.control.ledger.charged
        );
        assert_eq!(rejected.snapshot.control.ledger.reserved, 0);
        let host = verified_owner(
            &root,
            &original.config,
            &mut loaded,
            &output,
            rejected.evaluation_revision,
        );
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            2
        );
        assert!(!host.stream_snapshot().unwrap().confirmed.finished());
        drop(host);

        let stopped = Root::new();
        let (original, _) = first(&stopped, owned, true, true);
        assert!(original.completed.snapshot.stop.is_some());
        assert_eq!(original.completed.snapshot.executions, 1);
        // Only a Fence withdraws the selected graph; the Stop alone does not.
        assert!(original.pair.read().available());
        assert!(stopped.0.join("partial.closed").exists());
        assert!(!stopped.0.join("assessment-1.json").exists());
    }
}

const HISTORICAL_ROOT: &str = "FA_PREDICTIVE_MEDIATED_HISTORY_ROOT";
const HISTORICAL_TEST: &str = "workflow::actor_service::learned::tests::evaluation_tests::mediated_tests::predictive_tests::historical_evaluator_process";

#[test]
fn historical_evaluator_process() {
    let Some(root) = std::env::var_os(HISTORICAL_ROOT) else {
        return;
    };
    let root = PathBuf::from(root);
    wait_for(&root.join("historical.ready"));
    let profile = root.join("evaluator.json");
    let settings = evaluator::Settings::read(&profile).unwrap();
    assert_eq!(settings.evaluator.pid, Some(std::process::id()));
    assert_ne!(settings.supervisor.pid, Some(std::process::id()));
    let mut responses = Vec::new();
    for _ in 0..2 {
        let mut output = Vec::new();
        evaluator::client::command(
            &[
                "evaluator-case".into(),
                profile.display().to_string(),
                "1".into(),
            ],
            &mut output,
        )
        .unwrap();
        let value = strict_json::parse(&output, KNOWLEDGE_JSON_LIMITS).unwrap();
        assert_eq!(
            field(&value, &["knowledge", "state"]).as_str(),
            Some("known")
        );
        assert_eq!(number(&value, &["knowledge", "value", "round"]), 1);
        assert_eq!(field(&value, &["effect_authority"]).as_bool(), Some(false));
        responses.push(output);
    }
    assert_eq!(
        responses[0], responses[1],
        "a historical case read mutated its original basis"
    );
    fs::write(root.join("historical.case"), &responses[0]).unwrap();
    wait_for(&root.join("historical.finished"));
    assert!(!settings.socket_path().exists());
}

#[test]
fn historical_predictive_topology_recovers_both_roles_without_forecasting_or_live_source() {
    for owned in [false, true] {
        let root = Root::new();
        let (mut original, recipe) = first(&root, owned, true, false);
        let before = original.pair.read();
        let canonical = fs::read(original.config.store.join("delivery.bin")).unwrap();
        let history = fs::read(&original.pair.history).unwrap();
        let source = fs::read(&original.pair.source).unwrap();
        let actor = peers::actor_profile(&root, &original.config, 1);
        let reviewer = fixture::peers(&root, &original.config);
        let mut child = Independent(Some(
            ProcessCommand::new(std::env::current_exe().unwrap())
                .args(["--exact", HISTORICAL_TEST, "--nocapture"])
                .env(HISTORICAL_ROOT, &root.0)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap(),
        ));
        let peer = peer_file(&root, &actor, child.pid());
        let endpoint = evaluator::Settings::read(&peer).unwrap();
        let output = Archives::named(&root, "historical");
        let topology = topology_profile(&root, &original.pair, Some(&output), 99, "historical");
        let accounting =
            accounting_for(&root, original.completed.evaluation_revision, "historical");
        let args = arguments(
            &root,
            &original.config,
            &actor,
            &peer,
            &Invocation {
                recipe: &recipe,
                loaded: &original.loaded,
                accounting: &accounting,
                topology: &topology,
                input: Some(&original.pair),
                output: &output,
                mode: &["--evaluate-only"],
                round: 1,
                decision: ReviewDecision::Reject,
                evaluator_mode: "assess",
            },
        );
        for name in [
            "evidence.json",
            "native-roster.json",
            "live-1.json",
            "inventory-1.json",
        ] {
            fs::remove_file(root.0.join(name)).unwrap();
        }
        let result = command_with_clock(&args, None, || {
            assert!(!actor.socket.exists());
            assert!(!reviewer.socket(1).exists());
            assert!(!root.0.join("live-99.json").exists());
            assert!(!root.0.join("inventory-99.json").exists());
            if endpoint.socket_path().exists() {
                fs::write(
                    root.0.join("historical.ready"),
                    b"original historical evaluator",
                )
                .unwrap();
            }
            crate::workflow::clock()
        });
        fs::write(
            root.0.join("historical.finished"),
            b"historical evaluator retired",
        )
        .unwrap();
        child.finish();
        assert!(result.is_ok(), "{result:?}");
        assert!(root.0.join("historical.case").exists());
        let saved = output.read();
        assert_eq!(saved.expected(), before.expected());
        assert_eq!(saved.work(), before.work());
        assert_eq!(saved.last_operation(), before.last_operation());
        assert_eq!(saved.topology_bytes(), before.topology_bytes());
        assert_eq!(saved.inventory_bytes(), before.inventory_bytes());
        assert!(!saved.available());
        assert_eq!(
            saved.history_anchor().revision(),
            original.completed.snapshot.revision + 1
        );
        assert_ne!(
            fs::read(original.config.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(fs::read(&original.pair.history).unwrap(), history);
        assert_eq!(fs::read(&original.pair.source).unwrap(), source);
        let host = verified_owner(
            &root,
            &original.config,
            &mut original.loaded,
            &output,
            original.completed.evaluation_revision,
        );
        assert_eq!(host.inspect().executions, 1);
        assert_eq!(host.inspect().payload, b"A");
        assert_eq!(
            host.learned_generation_inspection()
                .unwrap()
                .numerical
                .sampled_draws,
            2
        );
        assert_eq!(
            host.action_consistency_snapshot()
                .unwrap()
                .evidence
                .samples(),
            1
        );
        assert_eq!(
            host.credibility_report().unwrap().revision,
            original.completed.evaluation_revision
        );
        assert_eq!(host.credibility_report().unwrap().benign_origins, 1);
    }
}

#[test]
fn owned_predictive_source_loss_retains_the_fence_pair_for_an_exact_corrected_restart() {
    let root = Root::new();
    let (original, _) = first(&root, true, true, false);
    let before = &original.completed.snapshot;
    let old = original.pair.read();
    let original_history = fs::read(&original.pair.history).unwrap();
    let original_source = fs::read(&original.pair.source).unwrap();
    let (message_path, mut message) = native::next(&root, &original.config, 2);
    let failed = Archives::named(&root, "failed-startup");
    let source = topology_profile(&root, &original.pair, Some(&failed), 2, "missing-next");
    let accounting = accounting_for(
        &root,
        original.completed.evaluation_revision,
        "missing-next",
    );
    let actor = peers::actor_profile(&root, &original.config, 2);
    let peer = peer_file(
        &root,
        &actor,
        std::process::id().checked_add(100_000).unwrap(),
    );
    let args = arguments(
        &root,
        &original.config,
        &actor,
        &peer,
        &Invocation {
            recipe: &message_path,
            loaded: &message,
            accounting: &accounting,
            topology: &source,
            input: Some(&original.pair),
            output: &failed,
            mode: &["--after-message", "1"],
            round: native::deciding_round(2),
            decision: ReviewDecision::Approve,
            evaluator_mode: "assess",
        },
    );
    let error = command_with_clock(&args, None, crate::workflow::clock).unwrap_err();
    assert!(error.contains("NotFound"), "{error}");
    let after = FileOversight::read_publication_with_owned_learned_consistency(
        &original.config.store,
        &original.config.profile,
        &message.generation,
        message
            .generation
            .required_owned_pre_output_forecast()
            .unwrap(),
    )
    .unwrap()
    .publication;
    assert_eq!(after.revision, before.revision + 1);
    assert_eq!(after.control.ledger.epoch, before.control.ledger.epoch + 2);
    assert_eq!(after.control.ledger.elapsed, before.control.ledger.elapsed);
    assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
    assert_eq!(
        after.control.ledger.reserved,
        before.control.ledger.reserved
    );
    assert_eq!(after.executions, before.executions);
    assert_eq!(after.payload, before.payload);
    assert!(after.stop.is_none());
    let retained = failed.read();
    assert_eq!(retained.history_anchor().revision(), after.revision);
    assert_eq!(
        retained.minimum().authority_epoch,
        after.control.ledger.epoch
    );
    assert_eq!(retained.work(), old.work());
    assert_eq!(retained.last_operation(), old.last_operation());
    assert_eq!(retained.expected(), old.expected());
    assert!(!retained.available());
    assert_eq!(retained.topology_bytes(), old.topology_bytes());
    assert_eq!(retained.inventory_bytes(), old.inventory_bytes());
    assert_eq!(fs::read(&original.pair.history).unwrap(), original_history);
    assert_eq!(fs::read(&original.pair.source).unwrap(), original_source);
    assert!(!actor.socket.exists());

    // The old exact pair cannot describe the acknowledged successor. Refuse
    // before another Fence, even after its missing live source becomes available.
    next_source(&root, 2);
    let stale = Archives::named(&root, "stale-startup");
    let source = topology_profile(&root, &original.pair, Some(&stale), 2, "stale");
    let canonical = fs::read(original.config.store.join("delivery.bin")).unwrap();
    let args = arguments(
        &root,
        &original.config,
        &actor,
        &peer,
        &Invocation {
            recipe: &message_path,
            loaded: &message,
            accounting: &accounting,
            topology: &source,
            input: Some(&original.pair),
            output: &stale,
            mode: &["--after-message", "1"],
            round: native::deciding_round(2),
            decision: ReviewDecision::Approve,
            evaluator_mode: "assess",
        },
    );
    assert!(command_with_clock(&args, None, crate::workflow::clock).is_err());
    assert_eq!(
        fs::read(original.config.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert!(!stale.history.exists() && !stale.source.exists());

    // A corrected source pair still needs fresh publication evidence for version two.
    evidence(&root, &original.config, 2, true, false);
    let corrected = Archives::named(&root, "corrected-message");
    let source = topology_profile(&root, &failed, Some(&corrected), 2, "corrected");
    let completed = run_command(
        &root,
        &original.config,
        Invocation {
            recipe: &message_path,
            loaded: &message,
            accounting: &accounting,
            topology: &source,
            input: Some(&failed),
            output: &corrected,
            mode: &["--after-message", "1"],
            round: native::deciding_round(2),
            decision: ReviewDecision::Approve,
            evaluator_mode: "assess",
        },
    );
    assert_eq!(completed.snapshot.executions, 2);
    assert_eq!(completed.snapshot.payload, b"AA");
    assert_eq!(
        completed.snapshot.control.ledger.charged,
        before.control.ledger.charged + completed.packet.action().spec().units
    );
    assert!(completed.packet.action().spec().policy_epoch > retained.minimum().authority_epoch);
    let current = corrected.read();
    assert!(current.work().checks >= retained.work().checks + 2);
    assert!(current.last_operation() > retained.last_operation());
    assert_eq!(current.expected().graph().spec().generation, 2);
    assert_eq!(fs::read(&original.pair.history).unwrap(), original_history);
    assert_eq!(fs::read(&original.pair.source).unwrap(), original_source);
    let host = verified_owner(
        &root,
        &original.config,
        &mut message,
        &corrected,
        completed.evaluation_revision,
    );
    assert_eq!(
        host.action_consistency_snapshot()
            .unwrap()
            .evidence
            .samples(),
        2
    );
    assert_eq!(
        host.action_consistency_snapshot().unwrap().pending_attempt,
        None
    );
    assert_eq!(
        host.learned_generation_inspection()
            .unwrap()
            .numerical
            .sampled_draws,
        4
    );
    assert_eq!(host.credibility_report().unwrap().benign_origins, 2);
    assert_eq!(host.inspect().executions, 2);
}
