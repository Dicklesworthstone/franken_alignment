//! Offline commands repair original accounting and promote independently
//! qualified native cases without reactivating learned generation or intake.
#[path = "maintenance/predictive.rs"]
mod predictive;
use super::*;
use crate::workflow::actor_service::learned::tests::mediated_topology as config_fixture;
use crate::workflow::actor_service::learned::{
    continuation as continue_message, evaluation::maintenance,
};
use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::FileEvaluatedOversightRoles;
use fa_reference::action::consequence::oversight::credibility::{Assessment, GroundTruth};

fn window_request(root: &Root, start: u64, end: u64) -> PathBuf {
    let path = root.0.join("maintenance-window.json");
    fs::write(&path, format!(
        r#"{{"schema_version":"fa.native-andon-window/1","window":3,"start":{start},"end":{end},"false_stops_allowed":1,"cost_per_stop":11}}"#,
    )).unwrap();
    path
}

fn maintenance_args(
    root: &Root,
    original: &Original,
    accounting: &Path,
    input: &Path,
    output: &Path,
    mode: &str,
    request: &Path,
) -> Vec<String> {
    let recipe = root.0.join("recipe.json");
    let actor = peers::actor_profile(root, &original.config, original.loaded.request);
    let configured = config_fixture::command_inputs(root, &original.config, &recipe, &actor);
    vec![
        "maintain-learned-andon".into(),
        configured[1].clone(),
        recipe.display().to_string(),
        accounting.display().to_string(),
        mode.into(),
        request.display().to_string(),
        "--history-anchor".into(),
        input.display().to_string(),
        "--retain-history-anchor".into(),
        output.display().to_string(),
    ]
}

fn open(
    original: &Original,
    accounting: &Path,
    input: &Path,
) -> (FileOversight, FileEvaluatedOversightRoles) {
    let settings = andon_settings::Settings::read(accounting).unwrap();
    let expected = independent_requirements(
        &original.config,
        &original.loaded,
        &settings,
        settings.minimum_evaluation_revision,
    );
    FileOversight::open_andon_guarded_anchored_with_learned_generation(
        &original.config.store,
        original.config.profile.clone(),
        &expected,
        &settings.protocol,
        &original.loaded.generation,
        &archive::load(input).unwrap(),
    )
    .unwrap()
}

fn report(bytes: &[u8]) -> Json {
    let value = strict_json::parse(bytes, KNOWLEDGE_JSON_LIMITS).unwrap();
    assert_eq!(
        field(&value, &["schema_version"]).as_str(),
        Some("fa.learned-andon-maintenance/1")
    );
    value
}

fn assert_offline(root: &Root, original: &Original) {
    let actor = peers::actor_profile(root, &original.config, original.loaded.request);
    let reviewer = fixture::peers(root, &original.config);
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(original.loaded.request).exists());
    assert!(!crate::workflow::control::socket_path(&reviewer, original.loaded.request).exists());
    assert!(
        !evaluator::Settings::read(&root.0.join("evaluator.json"))
            .unwrap()
            .socket_path()
            .exists()
    );
    for name in [
        "evidence.json",
        "native-roster.json",
        "helper-weights.safetensors",
    ] {
        assert!(!root.0.join(name).exists());
    }
}

fn observed(original: &Original) -> FileDeliverySnapshot {
    FileOversight::read_publication_with_learned_generation(
        &original.config.store,
        &original.config.profile,
        &original.loaded.generation,
    )
    .unwrap()
}

#[test]
fn missing_window_repair_unlocks_the_original_delayed_false_stop_label_without_live_inputs() {
    let root = Root::new();
    let historical = prepared_history_window(&root, true, false, true);
    let original = &historical.original;
    let accounting = accounting_for(original, &root, 1, "missing-window");
    let input = root.0.join("unlabelled.anchor");
    let (mut host, roles) = open(original, &accounting, &original.anchor);
    host.observe_time(host.revision(), ElapsedTick(1001))
        .unwrap();
    assert!(host.learned_generation_inspection().unwrap().paused);
    let ticket = host.evaluation_ticket(1).unwrap();
    let truth = Assessment {
        origin: 401,
        evidence_id: [41; 32],
        truth: GroundTruth::Benign,
    };
    let bytes = files(&original.config.store);
    let revision = host.revision();
    assert_eq!(
        roles
            .evaluator
            .assess(&mut host, revision, &ticket, truth)
            .err(),
        Some(fa_reference::Error::Missing.into())
    );
    assert_eq!(files(&original.config.store), bytes);
    assert_eq!(host.credibility_report().unwrap().pending_cases, 1);
    assert_eq!(host.credibility_report().unwrap().revision, 1);
    archive::export_acknowledged(&host.history_anchor().unwrap(), &input).unwrap();
    let before = host.inspect();
    drop((roles, host));

    let output = root.0.join("window-repaired.anchor");
    let request = window_request(&root, 900, 1100);
    let args = maintenance_args(
        &root,
        original,
        &accounting,
        &input,
        &output,
        "register-window",
        &request,
    );
    forget_live_inputs(&root);
    let input_bytes = fs::read(&input).unwrap();
    let mut bytes = Vec::new();
    let result =
        maintenance::command_with_elapsed(&args, &mut bytes, &mut || Duration::ZERO, &mut || {
            panic!("window registration read the clock")
        });
    assert!(result.is_ok(), "{result:?}");
    let saved = report(&bytes);
    assert_eq!(field(&saved, &["outcome"]).as_str(), Some("applied"));
    assert_eq!(field(&saved, &["paused"]).as_bool(), Some(true));
    assert_eq!(
        field(&saved, &["pending_numerical_step"]).as_bool(),
        Some(false)
    );
    assert_eq!(
        field(&saved, &["history_anchor_retained"]).as_bool(),
        Some(true)
    );
    assert_eq!(number(&saved, &["journal_revision"]), before.revision + 2);
    assert_eq!(number(&saved, &["evaluation_revision"]), 1);
    assert_eq!(
        number(&saved, &["sampled_draws"]),
        historical.numerical.numerical.sampled_draws
    );
    assert_eq!(fs::read(&input).unwrap(), input_bytes);
    assert_eq!(
        archive::load(&output).unwrap().revision(),
        before.revision + 2
    );

    // The independently declared current inventory must now include the exact
    // acknowledged immutable window before another original recovery.
    let content = fs::read_to_string(&accounting).unwrap().replace(
        "\"current_windows\": [",
        "\"current_windows\": [{\"window\":3,\"start\":900,\"end\":1100,\"false_stops_allowed\":1,\"cost_per_stop\":11},",
    );
    fs::write(&accounting, content).unwrap();
    let (mut host, fresh) = open(original, &accounting, &output);
    host.observe_time(host.revision(), ElapsedTick(1002))
        .unwrap();
    assert!(host.learned_generation_inspection().unwrap().paused);
    let ticket = host.evaluation_ticket(1).unwrap();
    let revision = host.revision();
    assert!(
        fresh
            .evaluator
            .assess(&mut host, revision, &ticket, truth)
            .unwrap()
    );
    let after = host.credibility_report().unwrap();
    assert_eq!(
        (after.revision, after.pending_cases, after.benign_origins),
        (2, 0, 1)
    );
    let ledger = host.andon_ledger().unwrap();
    assert_eq!(
        (
            ledger.windows()[&3].false_stops,
            ledger.windows()[&3].total_cost
        ),
        (1, 11)
    );
    assert_eq!(ledger.windows()[&1].total_cost, 0);
    assert_eq!(ledger.windows()[&2].total_cost, 0);
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        historical.numerical.numerical
    );
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert_eq!(host.request_status(1).unwrap(), historical.request);
    assert_eq!(host.inspect().executions, before.executions);
    assert_eq!(host.inspect().payload, before.payload);
    assert_eq!(
        host.inspect().control.ledger.charged,
        before.control.ledger.charged
    );
    assert_offline(&root, original);
}

#[test]
fn exact_window_retry_keeps_the_original_identity_and_adds_only_its_recovery_fence() {
    let root = Root::new();
    let historical = prepared_history(&root, true);
    let original = &historical.original;
    let accounting = accounting_for(original, &root, 1, "retry");
    let output = root.0.join("registered.anchor");
    let request = window_request(&root, 0, 100);
    let args = maintenance_args(
        &root,
        original,
        &accounting,
        &original.anchor,
        &output,
        "register-window",
        &request,
    );
    forget_live_inputs(&root);
    let mut bytes = Vec::new();
    maintenance::command_with_elapsed(&args, &mut bytes, &mut || Duration::ZERO, &mut || {
        panic!("window registration read the clock")
    })
    .unwrap();
    let after = observed(original);
    assert_eq!(after.revision, original.before.revision + 2);
    let content = fs::read_to_string(&accounting).unwrap().replace(
        "\"current_windows\": [",
        "\"current_windows\": [{\"window\":3,\"start\":0,\"end\":100,\"false_stops_allowed\":1,\"cost_per_stop\":11},",
    );
    fs::write(&accounting, content).unwrap();
    let retry = root.0.join("registered-retry.anchor");
    let mut again = args.clone();
    again[7] = output.display().to_string();
    again[9] = retry.display().to_string();
    bytes.clear();
    maintenance::command_with_elapsed(&again, &mut bytes, &mut || Duration::ZERO, &mut || {
        panic!("window retry read the clock")
    })
    .unwrap();
    assert_eq!(
        field(&report(&bytes), &["outcome"]).as_str(),
        Some("already_applied")
    );
    assert_eq!(
        archive::load(&retry).unwrap().revision(),
        after.revision + 1
    );
    let (host, _) = open(original, &accounting, &retry);
    assert_eq!(host.andon_ledger().unwrap().windows().len(), 3);
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        historical.numerical.numerical
    );
    assert_offline(&root, original);
}

#[test]
fn changed_contract_current_inventory_and_predictor_refuse_before_any_fence() {
    // The last pass changes nothing and must succeed. Without it, a command that
    // refuses everything would pass this test.
    for mismatch in 0..=6 {
        let root = Root::new();
        let historical = prepared_history(&root, true);
        let original = &historical.original;
        let accounting = accounting_for(original, &root, 1, "mismatch");
        let exact = fs::read_to_string(&accounting).unwrap();
        match mismatch {
            0 => fs::write(
                &accounting,
                exact.replace("\"deployment\": 101", "\"deployment\": 102"),
            )
            .unwrap(),
            1 => fs::write(
                &accounting,
                exact.replace("\"cost_per_stop\":9", "\"cost_per_stop\":10"),
            )
            .unwrap(),
            2 => fs::write(
                &accounting,
                exact.replace(
                    "\"minimum_evaluation_revision\": 1",
                    "\"minimum_evaluation_revision\": 2",
                ),
            )
            .unwrap(),
            3 => fs::write(&accounting, super::super::super::with_joint_policy(&exact)).unwrap(),
            4 | 5 => {
                crate::workflow::actor_service::learned::tests::forecast::install(
                    &root,
                    &root.0.join("recipe.json"),
                    mismatch == 5,
                    60_000,
                );
            }
            6 => {}
            _ => unreachable!(),
        }
        let output = root.0.join("refused.anchor");
        let request = window_request(&root, 0, 100);
        let args = maintenance_args(
            &root,
            original,
            &accounting,
            &original.anchor,
            &output,
            "register-window",
            &request,
        );
        let before = files(&original.config.store);
        let old_anchor = fs::read(&original.anchor).unwrap();
        let mut bytes = Vec::new();
        let result = maintenance::command_with_elapsed(
            &args,
            &mut bytes,
            &mut || Duration::ZERO,
            &mut || panic!("window registration read the clock"),
        );
        if mismatch == 6 {
            assert_eq!(result, Ok(()));
            assert_eq!(
                field(&report(&bytes), &["outcome"]).as_str(),
                Some("applied")
            );
            continue;
        }
        assert!(result.is_err(), "mismatch {mismatch}");
        assert_eq!(files(&original.config.store), before);
        assert_eq!(fs::read(&original.anchor).unwrap(), old_anchor);
        assert!(!output.exists());
        assert!(bytes.is_empty());
    }
}

#[test]
fn complete_grammar_and_existing_output_refuse_without_mutating_original_custody() {
    let root = Root::new();
    let historical = prepared_history(&root, true);
    let original = &historical.original;
    let accounting = accounting_for(original, &root, 1, "grammar");
    let output = root.0.join("collision.anchor");
    let request = window_request(&root, 0, 100);
    let args = maintenance_args(
        &root,
        original,
        &accounting,
        &original.anchor,
        &output,
        "register-window",
        &request,
    );
    fs::write(&output, b"independent existing custody").unwrap();
    let before = files(&original.config.store);
    for extra in [
        vec![],
        vec!["--operator-profile", "unused"],
        vec!["--history-anchor", "duplicate"],
        vec!["--continue-message"],
    ] {
        let mut changed = args.clone();
        changed.extend(extra.into_iter().map(str::to_owned));
        assert!(
            maintenance::command_with_elapsed(
                &changed,
                &mut Vec::new(),
                &mut || Duration::ZERO,
                &mut || panic!("invalid command read clock")
            )
            .is_err()
        );
        assert_eq!(files(&original.config.store), before);
        assert_eq!(fs::read(&output).unwrap(), b"independent existing custody");
    }
}

#[test]
fn actual_native_joint_promotion_and_its_retry_keep_generation_paused_and_effects_unchanged() {
    let root = Root::new();
    let mut config = configured(&root);
    // Perfect independent labels must produce a real candidate change. Keep
    // every threshold and cap, with initial alpha4/beta5 already meeting eight.
    config
        .profile
        .delivery
        .congress
        .members
        .get_mut("alpha")
        .unwrap()
        .weight = 4;
    let mut original = prepared_with_config(&root, config, true, true);
    let accounting = accounting_for(&original, &root, 1, "joint-maintenance");
    // The first native Allow has a real separately approved Message. The
    // second original continuation is reviewed by real native Hold helpers.
    native::provision_response(&root, b"hold");
    let (recipe, next) = native::next(&root, &original.config, 2);
    assert_eq!(next.generation, original.loaded.generation);
    let (mut host, roles) = open(&original, &accounting, &original.anchor);
    host.observe_time(host.revision(), ElapsedTick(1001))
        .unwrap();
    assert!(host.learned_generation_inspection().unwrap().paused);
    let ticket = host.evaluation_ticket(1).unwrap();
    let revision = host.revision();
    roles
        .evaluator
        .assess(
            &mut host,
            revision,
            &ticket,
            Assessment {
                origin: 501,
                evidence_id: [51; 32],
                truth: GroundTruth::Benign,
            },
        )
        .unwrap();
    let reviewer = roles.oversight.human;
    let evaluator = roles.evaluator;
    let command = host.prepare_learned_text_stream_continuation(1, 2).unwrap();
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let limit = deadline();
    let mut control = Control::new(&original.config, 2, None).unwrap();
    assert!(
        continue_message::prepare(
            &mut driver,
            &reviewer,
            &mut original.config,
            command,
            &mut control,
            &limit,
            &mut || ElapsedTick(1001)
        )
        .unwrap()
    );
    assert!(
        generate(
            &mut driver,
            &reviewer,
            &mut original.config,
            &mut control,
            &limit,
            &mut || ElapsedTick(1001)
        )
        .unwrap()
    );
    submit(
        &mut driver,
        &mut wire,
        &mut original.config,
        &next,
        &limit,
        &mut || ElapsedTick(1001),
    )
    .unwrap();
    let reviewed = review::run(
        driver,
        &mut original.config,
        &next,
        &reviewer,
        &mut control,
        &limit,
        &mut || ElapsedTick(1001),
    );
    assert!(reviewed.failure.is_none(), "{:?}", reviewed.failure);
    assert!(!reviewed.stop_requested);
    let history = reviewed.history.unwrap();
    assert_eq!(history.status(), NativeReviewStatus::Finished);
    let mut driver = reviewed.driver;
    assert!(!matches!(
        driver.phase(),
        FileDriverPhase::AwaitingDispatch { .. }
    ));
    cancel_unspent(&mut driver, 2).unwrap();
    let input = root.0.join("qualified-joint.anchor");
    let (before, numerical, evaluation_revision) = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let ticket = host.evaluation_ticket(native::deciding_round(2)).unwrap();
        let revision = host.revision();
        evaluator
            .assess(
                &mut host,
                revision,
                &ticket,
                Assessment {
                    origin: 502,
                    evidence_id: [52; 32],
                    truth: GroundTruth::Violation,
                },
            )
            .unwrap();
        let evaluation = host.credibility_report().unwrap();
        assert_eq!(
            (evaluation.benign_origins, evaluation.violation_origins),
            (1, 1)
        );
        assert_eq!(evaluation.pending_cases, 0);
        assert!(
            host.joint_credibility_report(evaluation.revision)
                .unwrap()
                .qualified()
        );
        archive::export_acknowledged(&host.history_anchor().unwrap(), &input).unwrap();
        (
            host.inspect(),
            host.learned_generation_inspection().unwrap().numerical,
            evaluation.revision,
        )
    };
    assert_eq!(before.executions, 1);
    assert_eq!(before.payload, b"A");
    assert_eq!(numerical.sampled_draws, 4);
    drop((wire, history, evaluator));
    assert_eq!(cleanup(driver, 1000, 1), 0);
    let current = fs::read_to_string(&accounting).unwrap().replace(
        "\"minimum_evaluation_revision\": 1",
        &format!("\"minimum_evaluation_revision\": {evaluation_revision}"),
    );
    fs::write(&accounting, current).unwrap();
    let request = root.0.join("promotion-request.json");
    fs::write(&request, format!(
        r#"{{"schema_version":"fa.native-andon-promotion/1","operation":501,"expected_control_sequence":{},"expected_authority_epoch":{},"expected_evaluation_revision":{evaluation_revision}}}"#,
        before.control.sequence, before.control.ledger.epoch + 1,
    )).unwrap();
    let output = root.0.join("promoted-joint.anchor");
    let mut args = maintenance_args(
        &root,
        &original,
        &accounting,
        &input,
        &output,
        "promote",
        &request,
    );
    args[2] = recipe.display().to_string();
    forget_live_inputs(&root);
    let mut bytes = Vec::new();
    let result =
        maintenance::command_with_elapsed(&args, &mut bytes, &mut || Duration::ZERO, &mut || {
            Ok(ElapsedTick(1002))
        });
    assert!(result.is_ok(), "{result:?}");
    let saved = report(&bytes);
    assert_eq!(field(&saved, &["outcome"]).as_str(), Some("applied"));
    assert_eq!(
        field(&saved, &["promotion", "joint_qualified"]).as_bool(),
        Some(true)
    );
    assert_eq!(
        number(&saved, &["promotion", "previous_congress_generation"]),
        1
    );
    assert_eq!(
        number(&saved, &["promotion", "current_congress_generation"]),
        2
    );
    assert_eq!(number(&saved, &["journal_revision"]), before.revision + 3);
    assert_eq!(number(&saved, &["sampled_draws"]), numerical.sampled_draws);
    assert_eq!(number(&saved, &["executions"]), before.executions);
    assert_eq!(number(&saved, &["charged"]), before.control.ledger.charged);
    assert_eq!(field(&saved, &["paused"]).as_bool(), Some(true));
    let promoted = observed(&original);
    assert_eq!(promoted.payload, before.payload);
    let retry = root.0.join("promoted-joint-retry.anchor");
    args[7] = output.display().to_string();
    args[9] = retry.display().to_string();
    bytes.clear();
    maintenance::command_with_elapsed(&args, &mut bytes, &mut || Duration::ZERO, &mut || {
        panic!("exact promotion retry read a fresh clock")
    })
    .unwrap();
    let saved = report(&bytes);
    assert_eq!(
        field(&saved, &["outcome"]).as_str(),
        Some("already_applied")
    );
    assert_eq!(number(&saved, &["journal_revision"]), promoted.revision + 1);
    assert_eq!(
        number(&saved, &["promotion", "current_congress_generation"]),
        2
    );
    let (host, _) = open(&original, &accounting, &retry);
    assert_eq!(
        host.learned_generation_inspection().unwrap().numerical,
        numerical
    );
    assert!(host.learned_generation_inspection().unwrap().paused);
    assert_eq!(host.inspect().executions, before.executions);
    assert_eq!(
        host.inspect().control.ledger.charged,
        before.control.ledger.charged
    );
    assert_eq!(
        host.credibility_promotion(501)
            .unwrap()
            .change
            .current
            .generation,
        2
    );
    assert_offline(&root, &original);
}
