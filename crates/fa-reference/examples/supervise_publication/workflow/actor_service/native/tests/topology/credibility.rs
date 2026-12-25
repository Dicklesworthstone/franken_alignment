//! Promotion admission keeps the original joint contract and separate live
//! evaluator. These checks precede numerical assets, clocks and owner startup.
use super::*;
use crate::workflow::actor_service::native::{evaluation, operator};
use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS;

fn operator_profile(root: &Root, actor: &Profile, numerical: bool) -> PathBuf {
    let path = root.0.join("operator.json");
    let scope = actor.scope;
    let identity = actor.supervisor;
    let payment = if numerical {
        format!("\"numerical_replay_events\":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},")
    } else {
        String::new()
    };
    fs::write(&path, format!(
        r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":4,"connection_limit":4,"exchange_limit":16,
        "response_bytes":65536,"runtime_ms":15000,"poll_ms":1,
        "inspection_queries":0,"explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "credibility_promotion":{{"queries":4,"max_replay_events":{MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS},
        {payment}"authority":"promote_qualified_credibility"}}}}"#,
        scope.tenant, scope.principal, scope.run, scope.branch, scope.authority,
        root.0.display(), identity.uid(), identity.gid(), identity.pid().unwrap(),
        identity.uid(), identity.gid(), identity.pid().unwrap(),
    )).unwrap();
    path
}

fn evaluation_files(root: &Root, actor: &Profile, joint: bool) -> (PathBuf, PathBuf) {
    let accounting = root.0.join("andon.json");
    let bytes = if joint {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/joint_native_andon_operator.json"
        ))
        .as_slice()
    } else {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/native_andon_operator.json"
        ))
        .as_slice()
    };
    fs::write(&accounting, bytes).unwrap();
    let peer = root.0.join("evaluator.json");
    let scope = actor.scope;
    let identity = actor.supervisor;
    let evaluator_pid = std::process::id().checked_add(100_000).unwrap();
    fs::write(
        &peer,
        format!(
            r#"{{"schema_version":"fa.native-evaluator-peer/1",
        "socket":"{}/evaluator.sock",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "deployment":101,"evaluator":202,
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "peer":{{"uid":{},"gid":{},"pid":{evaluator_pid}}},
        "candidate_limit":4,"runtime_ms":15000,"poll_ms":1}}"#,
            root.0.display(),
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
            identity.uid(),
            identity.gid(),
        ),
    )
    .unwrap();
    (accounting, peer)
}

fn evaluation_selection(
    root: &Root,
    config: &Config,
    actor: &Profile,
    joint: bool,
) -> evaluation::Selection {
    let (accounting, peer) = evaluation_files(root, actor, joint);
    evaluation::Options::live(accounting, peer, None)
        .load(config, |_, _| Ok(()))
        .unwrap()
}

#[test]
fn original_joint_native_topology_promotion_admits_both_live_schedules() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let (actor, reviewer) = profiles(&root, &config);
    let history = history(&config, &root, None, 1);
    let topology =
        mediated::Selection::read(&config, &creation(&root), false, Some(&history), None).unwrap();
    let selected = operator::Selection::read(&operator_profile(&root, &actor, true), 41).unwrap();
    let evaluation = evaluation_selection(&root, &config, &actor, true);
    selected.check(&config, &actor, &reviewer).unwrap();
    evaluation
        .check(
            &config,
            &actor,
            &reviewer,
            (Some(&selected), None, Some(&history)),
            (false, None, None),
        )
        .unwrap();
    topology
        .check_services(Some(&selected), None, Some(&evaluation))
        .unwrap();
    topology
        .check_resident_services(Some(&selected), None, Some(&evaluation))
        .unwrap();

    // Selecting this grant never upgrades an original marginal-only owner.
    // The same marginal service still remains available without the grant.
    let marginal = evaluation_selection(&root, &config, &actor, false);
    topology
        .check_services(None, None, Some(&marginal))
        .unwrap();
    marginal
        .check(
            &config,
            &actor,
            &reviewer,
            (None, None, Some(&history)),
            (false, None, None),
        )
        .unwrap();
    assert!(
        topology
            .check_services(Some(&selected), None, Some(&marginal))
            .is_err()
    );
    assert!(
        topology
            .check_resident_services(Some(&selected), None, Some(&marginal))
            .is_err()
    );
    assert!(
        marginal
            .check(
                &config,
                &actor,
                &reviewer,
                (Some(&selected), None, Some(&history)),
                (false, None, None),
            )
            .is_err()
    );
    assert!(!config.store.exists());
    assert!(!selected.settings.socket.exists());
    assert!(!evaluation.peer.socket_path().exists());
    assert!(!root.0.join("history-1.bin").exists());
    assert!(!root.0.join("source-1.bin").exists());
}

#[test]
fn incomplete_native_topology_promotion_refuses_before_recipe_clock_or_owner() {
    // Missing independent evaluation, an original marginal profile and an
    // unpaid numerical grant are distinct causal failures of the same route.
    for (evaluation, joint, numerical, expected) in [
        (
            false,
            false,
            true,
            "independently selected joint accounting",
        ),
        (true, false, true, "original joint evaluation/Andon profile"),
        (true, true, false, "explicit numerical replay budget"),
    ] {
        let root = Root::new();
        let config = super::super::fixture::configured(&root);
        let supervisor = write_supervisor(&root, &config);
        let (actor, _) = profiles(&root, &config);
        let (actor_document, reviewer_document) =
            super::super::fixture::profile_documents(&root, &config);
        let actor_path = root.0.join("actor.json");
        let reviewer_path = root.0.join("reviewer.json");
        fs::write(&actor_path, actor_document).unwrap();
        fs::write(&reviewer_path, reviewer_document).unwrap();
        let operator = operator_profile(&root, &actor, numerical);
        let source = fs::read(config.source.path()).unwrap();
        let mut args = vec![
            "serve-create".into(),
            supervisor.display().to_string(),
            actor_path.display().to_string(),
            reviewer_path.display().to_string(),
            "--native-text".into(),
            root.0.join("missing-recipe.json").display().to_string(),
            "--topology-profile".into(),
            creation(&root).display().to_string(),
            "--retain-history-anchor".into(),
            root.0.join("history-1.bin").display().to_string(),
            "--operator-profile".into(),
            operator.display().to_string(),
            "--tower-generation".into(),
            "41".into(),
        ];
        if evaluation {
            let (accounting, peer) = evaluation_files(&root, &actor, joint);
            args.extend([
                "--andon".into(),
                accounting.display().to_string(),
                "--evaluator-profile".into(),
                peer.display().to_string(),
            ]);
        }
        let mut output = Vec::new();
        let error = command_with_clock(
            &args,
            None,
            || panic!("unfunded or unqualified promotion acquired time"),
            &mut output,
        )
        .unwrap_err();
        assert!(error.contains(expected), "{error}");
        assert!(output.is_empty());
        assert!(!config.store.exists());
        assert_eq!(fs::read(config.source.path()).unwrap(), source);
        for name in [
            "actor.sock",
            "operator.sock",
            "evaluator.sock",
            "history-1.bin",
            "source-1.bin",
        ] {
            assert!(
                !root.0.join(name).exists(),
                "invalid admission created {name}"
            );
        }
    }
}

#[test]
fn joint_native_promotion_preserves_recorded_history_and_topology_custody_boundaries() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let (actor, _) = profiles(&root, &config);
    let history = history(&config, &root, None, 1);
    let topology =
        mediated::Selection::read(&config, &creation(&root), false, Some(&history), None).unwrap();
    let mut selected =
        operator::Selection::read(&operator_profile(&root, &actor, true), 41).unwrap();
    let evaluation = evaluation_selection(&root, &config, &actor, true);
    topology
        .check_services(Some(&selected), None, Some(&evaluation))
        .unwrap();
    assert!(
        selected
            .check_recorded()
            .unwrap_err()
            .contains("only observation")
    );
    assert!(
        topology
            .check_services(Some(&selected), None, None)
            .is_err()
    );

    let graph = root.0.join("live-1.json");
    let original = fs::read(&graph).unwrap();
    let alias = root.0.join("graph-hard-link.sock");
    fs::hard_link(&graph, &alias).unwrap();
    for endpoint in [graph.clone(), alias] {
        selected.settings.socket = endpoint;
        let error = topology
            .check_services(Some(&selected), None, Some(&evaluation))
            .unwrap_err();
        assert!(error.contains("aliases original topology"), "{error}");
        assert_eq!(fs::read(&graph).unwrap(), original);
    }
    assert!(!config.store.exists());
    assert!(!root.0.join("history-1.bin").exists());
    assert!(!root.0.join("source-1.bin").exists());
}

#[test]
fn original_joint_historical_evaluation_cannot_open_live_promotion() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let (actor, _) = profiles(&root, &config);
    let (accounting, peer) = evaluation_files(&root, &actor, true);
    let requirements = root.0.join("requirements.json");
    fs::write(&requirements,
        r#"{"schema":"fa.native-evaluation-recovery/1","minimum":{"journal_revision":0,"control_sequence":0,"authority_epoch":0}}"#,
    ).unwrap();
    let args = vec![
        "serve-open".into(),
        "config".into(),
        "actor".into(),
        "reviewer".into(),
        "--native-text".into(),
        "recipe".into(),
        "--andon".into(),
        accounting.display().to_string(),
        "--evaluator-profile".into(),
        peer.display().to_string(),
        "--evaluation-recovery".into(),
        requirements.display().to_string(),
        "--history-anchor".into(),
        "input.anchor".into(),
        "--retain-history-anchor".into(),
        "output.anchor".into(),
        "--evaluate-only".into(),
    ];
    let (_, options) = evaluation::take_options(&args).unwrap();
    let historical = options.unwrap().load(&config, |_, _| Ok(())).unwrap();
    assert!(historical.evaluate_only());
    assert!(historical.check_credibility_promotion().is_err());
    let mut live = args;
    live.extend([
        "--operator-profile".into(),
        "operator.json".into(),
        "--tower-generation".into(),
        "41".into(),
    ]);
    assert!(evaluation::take_options(&live).is_err());
    assert!(!config.store.exists());
    assert!(!historical.peer.socket_path().exists());
}
