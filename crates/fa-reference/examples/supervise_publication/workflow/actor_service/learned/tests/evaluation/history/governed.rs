//! Late truth remains attached to its original learned case after promotion.
//! Fixture inference proves custody and accounting behavior, not model quality.
use super::*;
use crate::workflow::actor_service::learned::{prediction, tests::forecast};
use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::learned::predictive::FileAndonPredictor;
use fa_reference::action::consequence::{
    delivery::persistent::{
        governance::PolicyUpdate, observed::guarded::FileCampaignRequirement,
    },
    gate::containment::session::policy::Policy,
    oversight::credibility::EvaluationCase,
    policy_campaign::ReplayLimits,
};

const POLICY: &str = r#"{"generation":2,"nodes":[{"op":"exact_value","key":7,"value_hex":"6f6b"},{"op":"payload_at_most","maximum":256},{"op":"units_at_most","maximum":512},{"op":"all","children":[0,1,2]}]}"#;

fn candidate() -> Policy {
    crate::config::policy_from_json(
        strict_json::parse(POLICY.as_bytes(), KNOWLEDGE_JSON_LIMITS).unwrap(),
    )
    .unwrap()
}

fn campaigns() -> FileCampaignRequirement {
    FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    }
}

struct Governed {
    historical: Historical,
    case: EvaluationCase,
    recipe: PathBuf,
}

fn seed(root: &Root, hold: bool, joint: bool) -> Governed {
    seed_with_forecast(root, hold, joint, None)
}

fn original_predictor(loaded: &Loaded) -> Option<FileAndonPredictor> {
    let generation = &loaded.generation;
    generation
        .required_pre_output_forecast()
        .cloned()
        .map(FileAndonPredictor::Raw)
        .or_else(|| {
            generation
                .required_owned_pre_output_forecast()
                .cloned()
                .map(FileAndonPredictor::Owned)
        })
}

fn seed_with_forecast(root: &Root, hold: bool, joint: bool, owned: Option<bool>) -> Governed {
    let mut config = configured(root);
    let path = fixture::write(
        root,
        if hold {
            b"hold".as_slice()
        } else {
            b"allow".as_slice()
        },
    );
    if let Some(owned) = owned {
        let file = forecast::install(root, &path, owned, 60_000);
        let raw = fs::read_to_string(&file).unwrap();
        let bootstrap = POLICY
            .replace("\"generation\":2", "\"generation\":1")
            .replace("\"maximum\":256", "\"maximum\":512");
        let domain = format!(
            r#""schema":"fa.learned-forecast/5","reset":"disabled","terminal_stop":null,"progressive":null,"policy_domain":[{bootstrap},{POLICY}]"#
        );
        let declared = raw.replace(r#""schema":"fa.learned-forecast/1""#, &domain);
        assert_ne!(declared, raw);
        fs::write(file, declared).unwrap();
    }
    evidence(root, &config, 1, true, false);
    let mut loaded = recipe::load(&path, &config, true).unwrap();
    loaded.expected_campaigns = Some(campaigns());
    let actor = peers::actor_profile(root, &config, loaded.request);
    let (_, accounting) = super::super::super::selected_profile(
        root,
        &config,
        &mut loaded,
        &actor,
        std::process::id().checked_add(100_000).unwrap(),
        joint,
    );
    let settings = andon_settings::Settings::read(&accounting).unwrap();
    let guards = recovery::requirements(&config, &loaded).guards;
    let (mut host, reviewer, governor, evaluator, observer) =
        if let Some(predictor) = original_predictor(&loaded) {
            let (host, roles) =
                FileOversight::create_predictive_andon_guarded_with_learned_generation_reserved(
                    &config.store,
                    config.profile.clone(),
                    &guards,
                    None,
                    predictor,
                    settings.protocol.clone(),
                    settings.joint,
                    &settings.config,
                    loaded.generation.clone(),
                    RecoveryReserve::terminal(),
                )
                .unwrap();
            (
                host,
                roles.oversight.human,
                roles.oversight.policy_governor.unwrap(),
                roles.evaluator.unwrap(),
                Some(roles.consistency_observer),
            )
        } else {
            let (host, roles) = match settings.joint {
                Some(joint) => {
                    FileOversight::create_joint_andon_guarded_with_learned_generation_reserved(
                        &config.store,
                        config.profile.clone(),
                        &guards,
                        None,
                        settings.protocol.clone(),
                        joint,
                        &settings.config,
                        loaded.generation.clone(),
                        RecoveryReserve::terminal(),
                    )
                }
                None => FileOversight::create_andon_guarded_with_learned_generation_reserved(
                    &config.store,
                    config.profile.clone(),
                    &guards,
                    None,
                    settings.protocol.clone(),
                    &settings.config,
                    loaded.generation.clone(),
                    RecoveryReserve::terminal(),
                ),
            }
            .unwrap();
            (
                host,
                roles.oversight.human,
                roles.oversight.policy_governor.unwrap(),
                roles.evaluator,
                None,
            )
        };
    let mut forecast = observer.map(|observer| prediction::Session::new(loaded.request, observer));
    host.register_andon_window(
        host.revision(),
        AndonBudget {
            window: 2,
            start: 100,
            end: 200,
            false_stops_allowed: 2,
            cost_per_stop: 9,
        },
    )
    .unwrap();
    let pre_generation = fs::read(config.store.join("delivery.bin")).unwrap();
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let limit = deadline();
    let mut control = Control::new(&config, loaded.request, None).unwrap();
    assert!(
        generate_selected(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &limit,
            &mut || ElapsedTick(1000),
            forecast.as_mut()
        )
        .unwrap()
    );
    submit(
        &mut driver,
        &mut wire,
        &mut config,
        &loaded,
        &limit,
        &mut || ElapsedTick(1000),
    )
    .unwrap();
    let reviewed = review::run(
        driver,
        &mut config,
        &loaded,
        &reviewer,
        &mut control,
        &limit,
        &mut || ElapsedTick(1000),
    );
    assert!(reviewed.failure.is_none(), "{:?}", reviewed.failure);
    assert!(!reviewed.stop_requested);
    let history = reviewed.history.unwrap();
    assert_eq!(history.status(), NativeReviewStatus::Finished);
    driver = reviewed.driver;
    if hold {
        assert!(!matches!(
            driver.phase(),
            FileDriverPhase::AwaitingDispatch { .. }
        ));
        cancel_unspent(&mut driver, loaded.request).unwrap();
    } else {
        assert!(matches!(
            driver.phase(),
            FileDriverPhase::AwaitingDispatch { .. }
        ));
        let human = native::approve(&mut driver, &mut config, &reviewer, loaded.request);
        native::publish(&mut driver, &mut config, &human);
        assert!(executed(&mut wire, loaded.request));
    }
    let anchor = root.0.join("governed-original.anchor");
    let (before, numerical, request, case) = {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let case = evaluator.evaluation_case(&host, 1).unwrap().case().clone();
        assert_eq!(case.policy_generation, 1);
        assert_eq!(case.stopped, hold);
        let numerical = host.learned_generation_inspection().unwrap();
        let control = host.inspect().control;
        let update =
            PolicyUpdate::new(900, control.sequence, control.ledger.epoch, candidate()).unwrap();
        let revision = host.revision();
        let campaign = host.request_policy_campaign(revision, &update).unwrap();
        let revision = host.revision();
        let approval = governor
            .approve(&mut host, revision, &campaign, false)
            .unwrap();
        let revision = host.revision();
        host.promote_policy_campaign(revision, &approval).unwrap();
        assert_eq!(host.current_policy().unwrap(), &candidate());
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            numerical.numerical
        );
        assert_eq!(
            host.inspect().control.ledger.charged,
            control.ledger.charged
        );
        assert_eq!(host.inspect().executions, u64::from(!hold));
        assert_eq!(host.credibility_report().unwrap().revision, 1);
        assert!(host.evaluation_history(1).unwrap().is_empty());
        archive::export_acknowledged(&host.history_anchor().unwrap(), &anchor).unwrap();
        (
            host.inspect(),
            numerical,
            host.request_status(loaded.request).unwrap(),
            case,
        )
    };
    drop(evaluator);
    drop(governor);
    drop(reviewer);
    drop(wire);
    assert_eq!(cleanup(driver, 1000, 1), 0);
    drop(history);
    loaded.expected_policy = candidate();
    loaded.floor.journal_revision = before.revision;
    loaded.floor.control_sequence = before.control.sequence;
    loaded.floor.authority_epoch = before.control.ledger.epoch;
    let recipe = root.0.join("governed-history-recipe.json");
    let inner = fs::read_to_string(&path).unwrap().replace(
        r#""recovery_floor":{"journal_revision":0,"control_sequence":0,"authority_epoch":0}"#,
        &format!(r#""recovery_floor":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}"#,
            loaded.floor.journal_revision, loaded.floor.control_sequence, loaded.floor.authority_epoch),
    );
    fs::write(&recipe, format!(r#"{{"schema":"fa.learned-recovery-policy/2","effective_policy":{POLICY},"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"recipe":{inner}}}"#)).unwrap();
    let original = Original {
        config,
        loaded,
        accounting,
        anchor,
        before,
        pre_generation,
        evaluation_revision: 1,
    };
    Governed {
        historical: Historical {
            original,
            numerical,
            request,
        },
        case,
        recipe,
    }
}

fn invocation(root: &Root, seeded: &Governed, pid: u32) -> (Vec<String>, PathBuf) {
    let original = &seeded.historical.original;
    let actor = peers::actor_profile(root, &original.config, 1);
    let peer = peer_file(root, &actor, pid);
    let accounting = accounting_for(original, root, 1, "governed-history");
    let output = root.0.join("governed-history.anchor");
    (
        arguments(
            root,
            original,
            &seeded.recipe,
            &actor,
            &accounting,
            &peer,
            &original.anchor,
            &output,
            &["--evaluate-only"],
        ),
        accounting,
    )
}

#[test]
fn governed_learned_history_labels_old_policy_cases_without_reviving_live_work() {
    for (hold, joint, predictor) in [
        (false, false, None),
        (true, false, None),
        (true, true, None),
        (false, false, Some(false)),
        (true, true, Some(true)),
    ] {
        let root = Root::new();
        let seeded = seed_with_forecast(&root, hold, joint, predictor);
        let original = &seeded.historical.original;
        let actor = peers::actor_profile(&root, &original.config, 1);
        let reviewer = fixture::peers(&root, &original.config);
        let mut child = historical_child(&root, false);
        let (args, accounting) = invocation(&root, &seeded, child.0.id());
        let input = fs::read(&original.anchor).unwrap();
        forget_live_inputs(&root);
        let peer = evaluator::Settings::read(&root.0.join("evaluator.json")).unwrap();
        let result = command_with_clock(&args, None, || {
            assert!(!actor.socket.exists() && !reviewer.socket(1).exists());
            assert!(!root.0.join("governor.sock").exists());
            assert!(!root.0.join("operator.sock").exists());
            if peer.socket_path().exists() {
                fs::write(
                    root.0.join("evaluation.ready"),
                    b"governed historical evaluator",
                )
                .unwrap();
            }
            crate::workflow::clock()
        });
        fs::write(
            root.0.join("service-1.finished"),
            b"historical service retired",
        )
        .unwrap();
        eprintln!("the service ended with {result:?}");
        child.finish();
        assert!(result.is_ok(), "{result:?}");
        let saved = archive::load(&root.0.join("governed-history.anchor")).unwrap();
        let settings = andon_settings::Settings::read(&accounting).unwrap();
        let expected = independent_requirements(&original.config, &original.loaded, &settings, 2);
        let host = if let Some(predictor) = original_predictor(&original.loaded) {
            let (host, _roles) =
                FileOversight::open_predictive_andon_guarded_anchored_with_learned_generation(
                    &original.config.store,
                    original.config.profile.clone(),
                    &expected,
                    &settings.protocol,
                    &predictor,
                    &original.loaded.generation,
                    &saved,
                )
                .unwrap();
            let forecast = host.action_consistency_snapshot().unwrap();
            assert_eq!(forecast.evidence.samples(), 1);
            assert!(forecast.pending_attempt.is_none() && !forecast.coverage_lost);
            let FileRequestDisposition::Admitted { attempt, .. } =
                host.request_status(1).unwrap().disposition
            else {
                panic!("historical forecast lost the original request")
            };
            let generation = match predictor {
                FileAndonPredictor::Raw(_) => host
                    .action_consistency_observation(attempt)
                    .unwrap()
                    .prediction()
                    .policy_generation(),
                FileAndonPredictor::Owned(_) => host
                    .learned_action_consistency_observation(attempt)
                    .unwrap()
                    .prediction()
                    .policy_generation(),
            };
            assert_eq!(generation, 1);
            host
        } else {
            FileOversight::open_andon_guarded_anchored_with_learned_generation(
                &original.config.store,
                original.config.profile.clone(),
                &expected,
                &settings.protocol,
                &original.loaded.generation,
                &saved,
            )
            .unwrap()
            .0
        };
        assert_eq!(saved.revision(), original.before.revision + 3);
        assert_eq!(host.current_policy().unwrap(), &candidate());
        assert_eq!(
            host.learned_generation_inspection().unwrap().numerical,
            seeded.historical.numerical.numerical
        );
        assert_eq!(host.request_status(1).unwrap(), seeded.historical.request);
        assert_eq!(host.inspect().executions, original.before.executions);
        assert_eq!(host.inspect().payload, original.before.payload);
        assert_eq!(
            host.inspect().control.ledger.charged,
            original.before.control.ledger.charged
        );
        assert_eq!(
            host.inspect().control.ledger.reserved,
            original.before.control.ledger.reserved
        );
        let report = host.credibility_report().unwrap();
        assert_eq!(report.policy_generation, 2);
        assert_eq!(
            (report.revision, report.pending_cases, report.retained_cases),
            (2, 0, 1)
        );
        assert_eq!((report.scoped_cases, report.benign_origins), (0, 0));
        assert_eq!(report.lifetime_false_stops, u64::from(hold));
        assert_eq!(host.joint_credibility_policy().unwrap(), settings.joint);
        let window = &host.andon_ledger().unwrap().windows()[&1];
        assert_eq!(window.false_stops, u64::from(hold));
        assert_eq!(window.total_cost, if hold { 7 } else { 0 });
        assert_eq!(window.incident.is_some(), hold);
        let case = read_json(&root.0.join("case-1.json"));
        assert_eq!(
            number(&case, &["knowledge", "value", "policy_generation"]),
            1
        );
        assert_eq!(
            number(&case, &["knowledge", "value", "round"]),
            seeded.case.round
        );
        let evidence: String = seeded
            .case
            .evidence_root
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            field(&case, &["knowledge", "value", "case_evidence_root_hex"]).as_str(),
            Some(evidence.as_str())
        );
        assert_eq!(fs::read(&original.anchor).unwrap(), input);
        drop(host);
        for path in [
            "evidence.json",
            "native-roster.json",
            "helper-weights.safetensors",
            "model.json",
            "weights.safetensors",
        ] {
            assert!(!root.0.join(path).exists());
        }
        assert!(!peer.socket_path().exists());
        assert!(!crate::workflow::control::socket_path(&reviewer, 1).exists());
    }
}

#[test]
fn governed_learned_history_requires_exact_policy_campaigns_floors_and_original_cut() {
    for defect in 0..12 {
        let root = Root::new();
        let seeded = seed(&root, false, false);
        let original = &seeded.historical.original;
        let (mut args, accounting) = invocation(
            &root,
            &seeded,
            std::process::id().checked_add(100_000).unwrap(),
        );
        let raw = fs::read_to_string(&seeded.recipe).unwrap();
        let mut changed = raw.clone();
        match defect {
            0 => args[2] = root.0.join("recipe.json").display().to_string(),
            1 => {
                changed = raw
                    .replace(
                        "fa.learned-recovery-policy/2",
                        "fa.learned-recovery-policy/1",
                    )
                    .replace(
                        r#""campaigns":{"cases":16,"input_bytes":1048576,"max_campaigns":4},"#,
                        "",
                    )
            }
            2 => {
                changed = raw.replace(
                    POLICY,
                    &POLICY.replace("\"generation\":2", "\"generation\":3"),
                )
            }
            3 => {
                changed = raw.replace(
                    POLICY,
                    &POLICY.replace("\"maximum\":256", "\"maximum\":255"),
                )
            }
            4 => changed = raw.replace("\"cases\":16", "\"cases\":17"),
            5 => changed = raw.replace("\"input_bytes\":1048576", "\"input_bytes\":1048577"),
            6 => changed = raw.replace("\"max_campaigns\":4", "\"max_campaigns\":5"),
            7..=9 => {
                let (coordinate, value) = match defect {
                    7 => ("journal_revision", original.before.revision),
                    8 => ("control_sequence", original.before.control.sequence),
                    _ => ("authority_epoch", original.before.control.ledger.epoch),
                };
                changed = raw.replace(
                    &format!("\"{coordinate}\":{value}"),
                    &format!("\"{coordinate}\":{}", value + 1),
                );
            }
            10 => {
                let document = fs::read_to_string(&accounting).unwrap();
                fs::write(
                    &accounting,
                    document.replace(
                        "\"minimum_evaluation_revision\": 1",
                        "\"minimum_evaluation_revision\": 2",
                    ),
                )
                .unwrap();
            }
            11 => fs::write(
                original.config.store.join("delivery.bin"),
                &original.pre_generation,
            )
            .unwrap(),
            _ => unreachable!(),
        }
        if (1..=9).contains(&defect) {
            assert_ne!(
                raw, changed,
                "defect {defect} did not alter its independent contract"
            );
            fs::write(&seeded.recipe, changed).unwrap();
        }
        fs::write(
            original.config.store.join("delivery.pending"),
            b"unacknowledged staging",
        )
        .unwrap();
        let before = files(&original.config.store);
        let input = fs::read(&original.anchor).unwrap();
        forget_live_inputs(&root);
        assert!(
            command_with_clock(&args, None, || ElapsedTick(1000)).is_err(),
            "defect {defect} admitted governed history"
        );
        assert_eq!(
            files(&original.config.store),
            before,
            "defect {defect} mutated before Fence"
        );
        assert_eq!(fs::read(&original.anchor).unwrap(), input);
        assert!(!root.0.join("governed-history.anchor").exists());
        let reviewer = fixture::peers(&root, &original.config);
        assert!(!reviewer.socket(1).exists());
        assert!(!crate::workflow::control::socket_path(&reviewer, 1).exists());
        assert!(
            !evaluator::Settings::read(&root.0.join("evaluator.json"))
                .unwrap()
                .socket_path()
                .exists()
        );
    }
}

#[test]
fn predictive_governed_history_checks_the_domain_forecast_and_campaign_before_fencing() {
    let root = Root::new();
    let seeded = seed_with_forecast(&root, false, false, Some(true));
    let original = &seeded.historical.original;
    let (args, _) = invocation(
        &root,
        &seeded,
        std::process::id().checked_add(100_000).unwrap(),
    );
    let forecast_path = root.0.join("forecast.json");
    let forecast = fs::read_to_string(&forecast_path).unwrap();
    let recipe = fs::read_to_string(&seeded.recipe).unwrap();
    let input = fs::read(&original.anchor).unwrap();
    fs::write(
        original.config.store.join("delivery.pending"),
        b"retain staging on refusal",
    )
    .unwrap();
    let before = files(&original.config.store);
    forget_live_inputs(&root);
    // Even an otherwise valid forecast covering both policies must match the
    // original budget. The sealed cursor independently checks the campaign.
    for (path, changed) in [
        (
            &forecast_path,
            forecast.replace("\"maximum\":256", "\"maximum\":255"),
        ),
        (
            &forecast_path,
            forecast.replace("\"max_predictions\":8", "\"max_predictions\":7"),
        ),
        (
            &seeded.recipe,
            recipe.replace("\"cases\":16", "\"cases\":17"),
        ),
    ] {
        fs::write(&forecast_path, &forecast).unwrap();
        fs::write(&seeded.recipe, &recipe).unwrap();
        assert_ne!(fs::read_to_string(path).unwrap(), changed);
        fs::write(path, changed).unwrap();
        assert!(command_with_clock(&args, None, || ElapsedTick(1000)).is_err());
        assert_eq!(files(&original.config.store), before);
        assert_eq!(fs::read(&original.anchor).unwrap(), input);
        assert!(!root.0.join("governed-history.anchor").exists());
        assert!(!root.0.join("evaluator.sock").exists());
    }
}

#[test]
fn governed_historical_ready_stop_and_deadline_never_issue_evaluator_or_governor() {
    for stopping in [false, true] {
        let root = Root::new();
        let seeded = seed(&root, true, false);
        let original = &seeded.historical.original;
        let actor = peers::actor_profile(&root, &original.config, 1);
        let reviewer = fixture::peers(&root, &original.config);
        let (args, _) = invocation(
            &root,
            &seeded,
            std::process::id().checked_add(100_000).unwrap(),
        );
        let (remaining, options) = evaluation::take_options(&args, None).unwrap();
        let selected = options.unwrap().read().unwrap();
        let mut loaded = recipe::load(&seeded.recipe, &original.config, false).unwrap();
        let (_, anchors) = archive::take_options(&remaining).unwrap();
        anchors.admit(&original.config, &mut loaded, true).unwrap();
        selected
            .check_history(&original.config, &loaded, &actor, &reviewer, None)
            .unwrap();
        forget_live_inputs(&root);
        let before = files(&original.config.store);
        let input = fs::read(&original.anchor).unwrap();
        let limit = deadline();
        let final_selection = usize::try_from(original.before.revision).unwrap() + 2;
        let mut calls = 0;
        let mut client = None;
        let mut control = Control::new(&original.config, 1, Some(&reviewer)).unwrap();
        let result = selected.open_history(
            &original.config,
            &loaded,
            &mut control,
            &limit,
            &mut || {
                let at = calls;
                calls += 1;
                if at == final_selection {
                    if !stopping {
                        return limit.logical;
                    }
                    let mut peer = reviewer.connect_stop_client(1).unwrap();
                    client = Some(std::thread::spawn(move || {
                        let start = Instant::now();
                        loop {
                            assert!(start.elapsed() < Duration::from_secs(15));
                            match peer.step().unwrap() {
                                StopClientProgress::NeedsDecision => peer.request_stop().unwrap(),
                                StopClientProgress::Complete => return peer.receipt().unwrap(),
                                _ => crate::workflow::pause(1),
                            }
                        }
                    }));
                }
                ElapsedTick(1000)
            },
            None,
        );
        let error = result
            .err()
            .expect("Ready interruption cannot issue historical roles");
        if stopping {
            assert!(
                error.starts_with("native admission Stop acknowledged at revision"),
                "{error}"
            );
            let receipt = client.unwrap().join().unwrap();
            let application = control.recovery_application().unwrap();
            let applied = application.result.as_ref().unwrap();
            assert_nothing_to_drain(receipt, applied.snapshot());
            assert_eq!(applied.appended_events(), 2);
            assert_eq!(applied.snapshot().executions, original.before.executions);
            assert_eq!(
                applied.snapshot().control.ledger.charged,
                original.before.control.ledger.charged
            );
            assert_eq!(
                &archive::load(loaded.anchor_output.as_ref().unwrap()).unwrap(),
                applied.history_anchor()
            );
        } else {
            assert_eq!(error, "one-shot workflow deadline reached");
            assert_eq!(files(&original.config.store), before);
            assert!(!loaded.anchor_output.as_ref().unwrap().exists());
        }
        assert_eq!(fs::read(&original.anchor).unwrap(), input);
        assert!(!selected.peer.socket_path().exists());
        assert!(!actor.socket.exists() && !reviewer.socket(1).exists());
        assert!(!root.0.join("governor.sock").exists());
    }
}

#[test]
fn historical_campaign_selection_cannot_open_live_evaluation_or_change_output_custody() {
    let root = Root::new();
    let seeded = seed(&root, true, false);
    let original = &seeded.historical.original;
    let (args, _) = invocation(
        &root,
        &seeded,
        std::process::id().checked_add(100_000).unwrap(),
    );
    let before = files(&original.config.store);
    let input = fs::read(&original.anchor).unwrap();
    let actor = peers::actor_profile(&root, &original.config, 1);
    let reviewer = fixture::peers(&root, &original.config);
    let (remaining, options) = evaluation::take_options(&args, None).unwrap();
    let selected = options.unwrap().read().unwrap();
    let mut loaded = recipe::load(&seeded.recipe, &original.config, false).unwrap();
    let (_, anchors) = archive::take_options(&remaining).unwrap();
    anchors.admit(&original.config, &mut loaded, true).unwrap();
    selected
        .check_history(&original.config, &loaded, &actor, &reviewer, None)
        .unwrap();
    assert!(
        selected
            .check(
                &original.config,
                &loaded,
                Some(&actor),
                &reviewer,
                (None, None),
                true,
                None,
                None,
                None
            )
            .is_err(),
        "the same complete campaign contract must remain historical-only"
    );
    for option in ["--governor-profile", "--campaign-profile"] {
        let mut with_authority = args.clone();
        with_authority.extend([option.into(), "not-opened".into()]);
        assert!(
            command_with_clock(&with_authority, None, || panic!(
                "historical evaluation accepted a live campaign option"
            ))
            .is_err()
        );
    }
    let mut live = args.clone();
    let at = live
        .iter()
        .position(|arg| arg == "--evaluate-only")
        .unwrap();
    live[at] = "--continue-generation".into();
    assert!(
        command_with_clock(&live, None, || panic!(
            "historical campaign selection opened live evaluation"
        ))
        .is_err()
    );
    forget_live_inputs(&root);
    for protected in [
        original.anchor.clone(),
        seeded.recipe.clone(),
        original.config.source.path().to_path_buf(),
        root.0.join("evaluator.sock"),
    ] {
        let mut aliased = args.clone();
        let at = aliased
            .iter()
            .position(|arg| arg == "--retain-history-anchor")
            .unwrap();
        aliased[at + 1] = protected.display().to_string();
        assert!(
            command_with_clock(&aliased, None, || panic!(
                "historical campaign output alias reached time"
            ))
            .is_err()
        );
    }
    assert_eq!(files(&original.config.store), before);
    assert_eq!(fs::read(&original.anchor).unwrap(), input);
    assert!(!root.0.join("governed-history.anchor").exists());
}
