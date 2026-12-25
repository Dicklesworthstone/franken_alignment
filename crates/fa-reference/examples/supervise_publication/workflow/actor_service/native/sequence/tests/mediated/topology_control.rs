//! The original finite source-control grant needs no unrelated policy governor.
//! Real numerical, actor, helper, human and source work remain independently gated.
use super::super::{operator_tests as tower, precheck_tests as exact};
use super::*;
use crate::workflow::actor_service::operator::Settings;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileTopologyAction, FileTopologyBasis, FileTopologyRequest,
};
use fa_reference::strict_json::Json;
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, decode_request, encode_request};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
};

#[path = "topology_control/admission.rs"]
mod admission;
#[path = "topology_control/creation.rs"]
mod creation;
#[path = "topology_control/recovery.rs"]
mod recovery;

const OPERATION: u64 = 1901;
const SUCCESSOR: u64 = 7;

fn operator_profile(root: &Root, actor: &Profile, draws: u64, generation: u64) -> PathBuf {
    fs::write(root.0.join("selected-graph.json"), graph(generation)).unwrap();
    fs::write(root.0.join("selected-inventory.json"), INVENTORY).unwrap();
    let scope = actor.scope;
    let identity = actor.supervisor;
    let path = root.0.join("operator.json");
    fs::write(&path, format!(
        r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":8,"connection_limit":8,"exchange_limit":256,
        "runtime_ms":15000,"poll_ms":1,"inspection_queries":1,
        "explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none",
        "topology_control":{{"queries":96,"operations":1,"pause_after_sampled_draws":{draws},
        "successors":[{{"id":{SUCCESSOR},"topology_path":"{}/selected-graph.json",
        "inventory_path":"{}/selected-inventory.json"}}],"authority":"control_original_topology"}}}}"#,
        scope.tenant, scope.principal, scope.run, scope.branch, scope.authority,
        root.0.display(), identity.uid(), identity.gid(), identity.pid().unwrap(),
        identity.uid(), identity.gid(), identity.pid().unwrap(), root.0.display(), root.0.display(),
    )).unwrap();
    path
}

fn select_control(
    root: &Root,
    config: &Config,
    actor: &Profile,
    mode: Mode,
    draws: u64,
) -> (mediated::Selection, Settings) {
    let mut custody = selection(root, config, mode, true);
    let path = operator_profile(root, actor, draws, if mode.is_recovery() { 3 } else { 2 });
    let operator = operator::Selection::read_mediated(&path, 41).unwrap();
    assert!(operator.is_topology_control());
    assert!(!operator.is_governed());
    assert!(operator.settings.policy_promotion.is_none());
    custody.select_operator(config, &path, 41).unwrap();
    assert!(!root.0.join("governor.json").exists());
    (custody, operator.settings)
}

fn command_arguments(
    root: &Root,
    config: &Config,
    entries: &[Entry],
    mode: Mode,
    epoch: u64,
) -> Vec<String> {
    let template = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/supervised_publication.json"
    ));
    let executable = std::env::current_exe().unwrap();
    let mut supervisor = template
        .replace(
            "/operator/publication-store",
            config.store.to_str().unwrap(),
        )
        .replace(
            "/operator/evidence.json",
            config.source.path().to_str().unwrap(),
        )
        .replace("696e697469616c", "")
        .replace(r#""runtime_ms": 120000"#, r#""runtime_ms": 15000"#)
        .replace(r#""poll_ms": 10"#, r#""poll_ms": 1"#)
        .replace(
            r#""directory": "/operator/helpers""#,
            &format!(r#""directory": "{}""#, root.0.display()),
        )
        .replace(
            r#""arguments": []"#,
            r#""arguments": ["--exact","tests::synthetic_helper_process","--nocapture"]"#,
        );
    for member in ["alpha", "beta"] {
        supervisor = supervisor.replace(&format!("/operator/helpers/{member}"), executable.to_str().unwrap())
            .replacen(r#""environment": {}"#, &format!(
                r#""environment": {{"FA_EXAMPLE_HELPER_MEMBER":"{member}","FA_EXAMPLE_HELPER_POLICY_EPOCH":"{epoch}"}}"#), 1);
    }
    let config_path = root.0.join("supervisor.json");
    fs::write(&config_path, supervisor).unwrap();
    crate::config::assert_oversight_profiles_eq(
        &Config::read(&config_path).unwrap().profile,
        &config.profile,
    );
    let (actor, reviewer) = fixture::profile_documents(root, config);
    fs::write(root.0.join("reviewer.json"), reviewer).unwrap();
    let recipe = fs::read_to_string(root.0.join("recipe.json")).unwrap();
    let mut items = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let request = entry.actor.request;
        let document = actor
            .replace(r#""request":91"#, &format!(r#""request":{request}"#))
            .replace(
                root.0.join("actor.sock").to_str().unwrap(),
                entry.actor.socket.to_str().unwrap(),
            );
        fs::write(root.0.join(format!("actor-{request}.json")), document).unwrap();
        let generation = entry.inputs.generation;
        let release = if entry.release == Release::Finish {
            "finish"
        } else {
            "message"
        };
        fs::write(
            root.0.join(format!("recipe-{request}.json")),
            recipe.replace(
                r#""generation":7"#,
                &format!(r#""generation":{generation}"#),
            ),
        )
        .unwrap();
        let precheck = match &entry.precheck {
            Some(selected) => {
                let name = format!("precheck-{request}.json");
                fs::write(root.0.join(&name), format!(
                    r#"{{"schema":"fa.actor-precheck-service/1","policy_disclosure":"exact_predicates","socket":"{}","expected_policy_epoch":{},"disclosure_id":{},"query_limit":1,"exchange_limit":8,"candidate_limit":8,"connection_limit":8,"runtime_ms":15000}}"#,
                    selected.settings.socket_path().display(), selected.settings.expected_policy_epoch(), 81 + index,
                )).unwrap();
                format!("\"{name}\"")
            }
            None => "null".to_owned(),
        };
        items.push(format!(r#"{{"recipe":"recipe-{request}.json","actor_profile":"actor-{request}.json","release":"{release}","precheck_profile":{precheck}}}"#));
    }
    fs::write(
        root.0.join("sequence.json"),
        format!(
            r#"{{"schema":"fa.native-publication-sequence/2","entries":[{}]}}"#,
            items.join(",")
        ),
    )
    .unwrap();
    let file = |name: &str| root.0.join(name).display().to_string();
    let cut = if mode.is_recovery() { 2 } else { 1 };
    let mut args = vec![
        "serve-native-generated".into(),
        file("supervisor.json"),
        file("sequence.json"),
        file("reviewer.json"),
        "--topology-profile".into(),
        file(&format!("topology-{cut}.json")),
        "--retain-history-anchor".into(),
        file(&format!("history-{cut}")),
        "--operator-profile".into(),
        file("operator.json"),
        "--tower-generation".into(),
        "41".into(),
    ];
    match mode {
        Mode::Create => {}
        Mode::AfterMessage(previous) => args.extend([
            "--history-anchor".into(),
            file("history-1"),
            "--after-message".into(),
            previous.to_string(),
        ]),
        Mode::ContinueGeneration => args.extend([
            "--history-anchor".into(),
            file("history-1"),
            "--continue-generation".into(),
        ]),
        Mode::AfterStreamReset(_) => unreachable!("resident reset excludes topology"),
    }
    assert!(!args.iter().any(|arg| matches!(
        arg.as_str(),
        "--governor-profile" | "--recovery-requirements"
    )));
    args
}

fn value<'a>(response: &'a Json, kind: &str) -> &'a Json {
    assert_eq!(
        tower::field(response, &["result", "kind"]).as_str(),
        Some(kind)
    );
    assert_eq!(
        tower::field(response, &["result", "value", "knowledge", "state"]).as_str(),
        Some("known")
    );
    tower::field(response, &["result", "value", "knowledge", "value"])
}

fn number(value: &Json, key: &str) -> u64 {
    value.get(key).unwrap().as_str().unwrap().parse().unwrap()
}

fn await_window(
    settings: &Settings,
    actor: &Profile,
    action: FileTopologyAction,
) -> (UnixStream, TowerRequest, FileTopologyBasis) {
    let mut socket = tower::connect(settings);
    let mut next = tower::request(actor, "independent-topology-next", Verb::Next);
    next.arguments = ReadArguments::TopologyNext {
        operation: OPERATION,
        action,
    };
    for _ in 0..64 {
        let response = tower::exchange(&mut socket, &next, settings.response_bytes);
        let plan = value(&response, "topology-next");
        if plan.get("block_reason").unwrap().as_str() == Some("outside_opportunity") {
            pause(1);
            continue;
        }
        assert_eq!(
            plan.get("can_apply").unwrap().as_bool(),
            Some(true),
            "{response:?}"
        );
        let document =
            crate::workflow::actor_service::governor::protocol::json(plan.get("action").unwrap());
        let command = decode_request(document.as_bytes()).unwrap();
        let ReadArguments::TopologyControl { request } = &command.arguments else {
            panic!("topology opportunity did not return its original typed action");
        };
        let before = request.expected();
        assert!(before.source_checks > 0);
        return (socket, command, before);
    }
    panic!("independent native source opportunity never opened");
}

fn complete_control(
    socket: &mut UnixStream,
    settings: &Settings,
    command: &TowerRequest,
    before: FileTopologyBasis,
    rebound: bool,
) -> Json {
    let mut stale = command.clone();
    let ReadArguments::TopologyControl { request } = &command.arguments else {
        unreachable!()
    };
    let mut moved = before;
    moved.journal_revision += 1;
    stale.arguments = ReadArguments::TopologyControl {
        request: FileTopologyRequest::new(OPERATION, moved, request.action()).unwrap(),
    };
    let refused = tower::exchange(socket, &stale, settings.response_bytes);
    assert_eq!(
        tower::field(&refused, &["envelope", "reason_code"]).as_str(),
        Some("StaleGeneration")
    );
    let pending = tower::exchange(socket, command, settings.response_bytes);
    assert_eq!(
        value(&pending, "topology-control")
            .get("phase")
            .unwrap()
            .as_str(),
        Some("pending")
    );
    for _ in 0..32 {
        let response = tower::exchange(socket, command, settings.response_bytes);
        let receipt = value(&response, "topology-control");
        if receipt.get("phase").unwrap().as_str() == Some("completed") {
            let after = receipt.get("after").unwrap();
            assert_eq!(
                number(after, "graph_generation"),
                before.graph_generation + u64::from(rebound)
            );
            assert_eq!(
                number(after, "inventory_generation"),
                before.inventory_generation + u64::from(rebound)
            );
            assert_eq!(number(after, "actor_revision"), before.actor_revision);
            assert_eq!(
                number(after, "authority_epoch"),
                before.authority_epoch + u64::from(rebound)
            );
            assert_eq!(number(after, "source_checks"), before.source_checks + 1);
            assert_eq!(
                number(after, "source_read_bytes"),
                before.source_read_bytes + TOPOLOGY_REFRESH_READ_BYTES
            );
            assert_eq!(
                tower::field(receipt, &["refresh", "check"]).as_str(),
                Some("verified")
            );
            return response;
        }
        assert_ne!(
            receipt.get("phase").unwrap().as_str(),
            Some("failed"),
            "{response:?}"
        );
    }
    panic!("original independent topology operation did not finish");
}

fn remove_successors(root: &Path) {
    fs::remove_file(root.join("selected-graph.json")).unwrap();
    fs::remove_file(root.join("selected-inventory.json")).unwrap();
}

fn wait_flag(flag: &AtomicBool) {
    let started = Instant::now();
    while !flag.load(Ordering::Acquire) {
        assert!(started.elapsed() < Duration::from_secs(25));
        pause(1);
    }
}
