//! Independent target narrowing uses the original native owner and numerical
//! allowance. Admission never opens a model, clock, socket or retained output.
use super::*;
use crate::workflow::actor_service::native::operator;
use fa_reference::action::consequence::delivery::persistent::requests::actor::MAX_NARROW_REPLAY_EVENTS;
use std::path::Path;

fn operator_profile(
    root: &Root,
    actor: &Profile,
    numerical: Option<usize>,
    socket: &Path,
) -> PathBuf {
    let path = root.0.join("operator.json");
    let scope = actor.scope;
    let identity = actor.supervisor;
    let payment = numerical.map_or_else(String::new, |events| {
        format!(",\"numerical_replay_events\":{events}")
    });
    fs::write(
        &path,
        format!(
            r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":4,"connection_limit":4,"exchange_limit":16,
        "runtime_ms":15000,"poll_ms":1,"inspection_queries":0,
        "explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "narrowing":{{"queries":1,"operations":1,"max_replay_events":{MAX_NARROW_REPLAY_EVENTS},
        "authority":"narrow_original_targets"{payment}}}}}"#,
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            scope.authority,
            socket.display(),
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
            identity.uid(),
            identity.gid(),
            identity.pid().unwrap(),
        ),
    )
    .unwrap();
    path
}

fn arguments(root: &Root, config: &Config, operator: &Path) -> Vec<String> {
    let supervisor = write_supervisor(root, config);
    let (actor_document, reviewer_document) =
        super::super::fixture::profile_documents(root, config);
    let actor = root.0.join("actor.json");
    let reviewer = root.0.join("reviewer.json");
    fs::write(&actor, actor_document).unwrap();
    fs::write(&reviewer, reviewer_document).unwrap();
    vec![
        "serve-create".into(),
        supervisor.display().to_string(),
        actor.display().to_string(),
        reviewer.display().to_string(),
        "--native-text".into(),
        root.0.join("missing-recipe.json").display().to_string(),
        "--topology-profile".into(),
        creation(root).display().to_string(),
        "--retain-history-anchor".into(),
        root.0.join("history-1.bin").display().to_string(),
        "--operator-profile".into(),
        operator.display().to_string(),
        "--tower-generation".into(),
        "41".into(),
    ]
}

#[test]
fn original_native_topology_narrowing_admits_both_live_schedules() {
    // A positive but short allowance is a valid selection. The live original
    // journal determines whether it can fund a particular narrowing operation.
    for numerical in [1, MAX_NARROW_REPLAY_EVENTS] {
        let root = Root::new();
        let config = configured_at(&root, 0);
        let (actor, reviewer) = profiles(&root, &config);
        let history = history(&config, &root, None, 1);
        let topology =
            mediated::Selection::read(&config, &creation(&root), false, Some(&history), None)
                .unwrap();
        let selected = operator::Selection::read(
            &operator_profile(
                &root,
                &actor,
                Some(numerical),
                &root.0.join("operator.sock"),
            ),
            41,
        )
        .unwrap();
        let source_work = config.source.status();
        let source = fs::read(config.source.path()).unwrap();
        selected.check(&config, &actor, &reviewer).unwrap();
        topology
            .check_services(Some(&selected), None, None)
            .unwrap();
        topology
            .check_resident_services(Some(&selected), None, None)
            .unwrap();
        assert_eq!(
            selected
                .settings
                .narrowing
                .as_ref()
                .unwrap()
                .numerical_replay_events,
            Some(numerical)
        );
        assert_eq!(config.source.status(), source_work);
        assert_eq!(fs::read(config.source.path()).unwrap(), source);
        assert!(!config.store.exists());
        assert!(!selected.settings.socket.exists());
        assert!(!root.0.join("history-1.bin").exists());
        assert!(!root.0.join("source-1.bin").exists());
    }
}

#[test]
fn unfunded_native_topology_narrowing_refuses_before_recipe_clock_or_owner() {
    for (numerical, expected) in [
        (None, "explicit numerical replay budget"),
        (Some(0), "positive cumulative event budget"),
    ] {
        let root = Root::new();
        let config = super::super::fixture::configured(&root);
        let (actor, _) = profiles(&root, &config);
        let profile = operator_profile(&root, &actor, numerical, &root.0.join("operator.sock"));
        let args = arguments(&root, &config, &profile);
        let source = fs::read(config.source.path()).unwrap();
        let mut output = Vec::new();
        let error = command_with_clock(
            &args,
            None,
            || panic!("unfunded narrowing acquired time"),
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
fn topology_narrowing_does_not_upgrade_recorded_receipt_recovery() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let (actor, _) = profiles(&root, &config);
    let history = history(&config, &root, None, 1);
    let topology =
        mediated::Selection::read(&config, &creation(&root), false, Some(&history), None).unwrap();
    let mut selected = operator::Selection::read(
        &operator_profile(
            &root,
            &actor,
            Some(MAX_NARROW_REPLAY_EVENTS),
            &root.0.join("operator.sock"),
        ),
        41,
    )
    .unwrap();
    topology
        .check_services(Some(&selected), None, None)
        .unwrap();
    topology
        .check_resident_services(Some(&selected), None, None)
        .unwrap();
    let error = selected.check_recorded().unwrap_err();
    assert!(error.contains("only observation"), "{error}");
    selected.settings.narrowing = None;
    selected.check_recorded().unwrap();
    topology
        .check_services(Some(&selected), None, None)
        .unwrap();
    assert!(!config.store.exists());
    assert!(!selected.settings.socket.exists());
    assert!(!root.0.join("history-1.bin").exists());
    assert!(!root.0.join("source-1.bin").exists());
}

#[test]
fn narrowing_keeps_original_topology_inputs_and_output_in_separate_custody() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let (actor, _) = profiles(&root, &config);
    let history = history(&config, &root, None, 1);
    let topology =
        mediated::Selection::read(&config, &creation(&root), false, Some(&history), None).unwrap();
    let socket = root.0.join("operator.sock");
    let mut selected = operator::Selection::read(
        &operator_profile(&root, &actor, Some(MAX_NARROW_REPLAY_EVENTS), &socket),
        41,
    )
    .unwrap();
    topology
        .check_services(Some(&selected), None, None)
        .unwrap();
    let graph = root.0.join("live-1.json");
    let inventory = root.0.join("inventory-1.json");
    let profile = root.0.join("topology-create.json");
    let before: Vec<_> = [&graph, &inventory, &profile]
        .into_iter()
        .map(|path| (path.clone(), fs::read(path).unwrap()))
        .collect();
    let alias = root.0.join("graph-hard-link.sock");
    fs::hard_link(&graph, &alias).unwrap();
    let parent_alias = root.0.join("source-custody");
    std::os::unix::fs::symlink(&root.0, &parent_alias).unwrap();
    for endpoint in [
        graph,
        inventory,
        profile,
        root.0.join("source-1.bin"),
        alias,
        parent_alias.join("source-1.bin"),
    ] {
        selected.settings.socket = endpoint;
        let direct = topology
            .check_services(Some(&selected), None, None)
            .unwrap_err();
        let resident = topology
            .check_resident_services(Some(&selected), None, None)
            .unwrap_err();
        for error in [direct, resident] {
            assert!(error.contains("aliases original topology"), "{error}");
        }
        for (path, bytes) in &before {
            assert_eq!(fs::read(path).unwrap(), *bytes);
        }
    }
    selected.settings.socket = socket;
    topology
        .check_services(Some(&selected), None, None)
        .unwrap();
    topology
        .check_resident_services(Some(&selected), None, None)
        .unwrap();
    assert!(!config.store.exists());
    assert!(!selected.settings.socket.exists());
    assert!(!root.0.join("history-1.bin").exists());
    assert!(!root.0.join("source-1.bin").exists());
}

#[test]
fn narrowing_endpoint_cannot_claim_topology_output_before_recipe_or_clock() {
    let root = Root::new();
    let config = super::super::fixture::configured(&root);
    let (actor, _) = profiles(&root, &config);
    let profile = operator_profile(
        &root,
        &actor,
        Some(MAX_NARROW_REPLAY_EVENTS),
        &root.0.join("source-1.bin"),
    );
    let args = arguments(&root, &config, &profile);
    let source = fs::read(config.source.path()).unwrap();
    let mut output = Vec::new();
    let error = command_with_clock(
        &args,
        None,
        || panic!("conflicting narrowing custody acquired time"),
        &mut output,
    )
    .unwrap_err();
    assert!(error.contains("aliases original topology"), "{error}");
    assert!(output.is_empty());
    assert_eq!(fs::read(config.source.path()).unwrap(), source);
    assert!(!config.store.exists());
    for name in [
        "actor.sock",
        "operator.sock",
        "history-1.bin",
        "source-1.bin",
    ] {
        assert!(
            !root.0.join(name).exists(),
            "conflicting custody created {name}"
        );
    }
}
