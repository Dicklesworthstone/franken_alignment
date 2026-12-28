//! One original source opportunity retains the independent governor, original
//! campaigns and paid work across real learned Message/Message/Finish.
//! Controlled fixtures exercise custody; they make no model-quality claim.
use super::super::super::mediated_topology as mediated_fixture;
use super::*;
use crate::workflow::actor_service::learned::{anchors, campaigns, topology};
use fa_reference::action::Scope;
use fa_reference::action::consequence::delivery::persistent::{
    observed::mediation::source::TOPOLOGY_REFRESH_READ_BYTES,
    requests::actor::{FileTopologyAction, FileTopologyBasis},
};
use std::sync::atomic::AtomicU64;

#[path = "live_topology/admission.rs"]
mod admission;
#[path = "live_topology/command.rs"]
mod command;
#[path = "live_topology/recovery.rs"]
mod recovered;
#[path = "live_topology/stale.rs"]
mod stale;
#[path = "live_topology/stop.rs"]
mod stop;

const TOPOLOGY_OPERATION: u64 = 1801;
const SUCCESSOR: u64 = 7;
const TOPOLOGY_CHILD_ROOT: &str = "FA_GOVERNED_LIVE_TOPOLOGY_ROOT";
const TOPOLOGY_CHILD_TEST: &str = "workflow::actor_service::learned::tests::resident_sequence::governor::live_topology::command::independent_governor_after_live_topology";

fn topology_selected(root: &Root) -> (Config, Vec<PathBuf>, Vec<resident::Entry>, String) {
    topology_selected_for(root, None)
}

fn topology_selected_for(
    root: &Root,
    predictor: Option<bool>,
) -> (Config, Vec<PathBuf>, Vec<resident::Entry>, String) {
    let (config, paths, mut entries) = selected(root, predictor, predictor.map(|_| 3));
    if predictor.is_some() {
        let forecast = root.0.join("forecast.json");
        let original = fs::read_to_string(&forecast).unwrap();
        fs::write(forecast, declared_forecast(&original, 256)).unwrap();
        for (recipe, entry) in paths.iter().zip(&mut entries) {
            entry.loaded = recipe::load(recipe, &config, true).unwrap();
        }
    }
    mediated_fixture::creation_profile(root, false);
    let original = fs::read_to_string(root.0.join("live-1.json")).unwrap();
    let successor = original
        .replacen(
            "\"generation\":1,\"inventory_generation\":1",
            "\"generation\":2,\"inventory_generation\":2",
            1,
        )
        .replacen(
            "\"complete_inventory_generation\":1",
            "\"complete_inventory_generation\":2",
            1,
        );
    assert_ne!(successor, original);
    fs::write(root.0.join("selected-topology-2.json"), &successor).unwrap();
    fs::copy(
        root.0.join("inventory-1.json"),
        root.0.join("selected-inventory-2.json"),
    )
    .unwrap();
    (config, paths, entries, successor)
}

fn topology_settings(
    root: &Root,
    actor: &Profile,
    governor_pid: u32,
) -> (PathBuf, PathBuf, PathBuf) {
    let paths = selections(root, actor, governor_pid);
    let original = fs::read_to_string(&paths.1).unwrap();
    fs::write(&paths.1, original
        .replacen("\"candidate_limit\":1", "\"candidate_limit\":4", 1)
        .replacen("\"connection_limit\":1", "\"connection_limit\":4", 1)
        .replacen("\"exchange_limit\":8", "\"exchange_limit\":256", 1)
        .replacen('{', &format!(
            r#"{{"topology_control":{{"queries":96,"operations":1,"pause_after_sampled_draws":0,"successors":[{{"id":{SUCCESSOR},"topology_path":{},"inventory_path":{}}}],"authority":"control_original_topology"}},"#,
            quote(root.0.join("selected-topology-2.json").to_str().unwrap()),
            quote(root.0.join("selected-inventory-2.json").to_str().unwrap())), 1)).unwrap();
    paths
}

fn topology_inputs(
    root: &Root,
    config: &Config,
    paths: &[PathBuf],
    entries: &[resident::Entry],
    precheck: Option<&Path>,
) -> Vec<String> {
    let mut args = inputs(root, config, paths, entries, precheck);
    args.extend([
        "--topology-profile".into(),
        root.0.join("create-topology.json").display().to_string(),
    ]);
    args
}

fn topology_child(root: &Root) -> GovernorChild {
    GovernorChild(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", TOPOLOGY_CHILD_TEST, "--nocapture"])
            .env(TOPOLOGY_CHILD_ROOT, &root.0)
            .spawn()
            .unwrap(),
    )
}

fn connect_operator(selected: &learned_operator::Selection) -> UnixStream {
    wait(&selected.settings.socket);
    let socket = crate::test_directory::connect(&selected.settings.socket);
    selected.settings.supervisor.verify(&socket).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
        .set_write_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    socket
}

fn at<'a>(value: &'a Json, path: &[&str]) -> &'a Json {
    path.iter().fold(value, |value, name| field(value, name))
}
fn number(value: &Json) -> u64 {
    value.as_str().unwrap().parse().unwrap()
}

fn topology_next(scope: Scope) -> TowerRequest {
    let mut request = TowerRequest::new(
        "governed-live-topology-next",
        Address::parse(&format!(
            "fa://{}/run/{}@{GENERATION}",
            scope.tenant, scope.run
        ))
        .unwrap(),
        Verb::Next,
    );
    request.arguments = ReadArguments::TopologyNext {
        operation: TOPOLOGY_OPERATION,
        action: FileTopologyAction::Rebind {
            selection: SUCCESSOR,
        },
    };
    request
}

fn await_window(socket: &mut UnixStream, scope: Scope) -> (String, FileTopologyBasis) {
    for _ in 0..64 {
        let reply = operator_exchange(socket, &encode_request(&topology_next(scope)).unwrap());
        let value = operator_known(&reply, "topology-next");
        if field(value, "block_reason").as_str() == Some("outside_opportunity") {
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        assert_eq!(field(value, "can_apply").as_bool(), Some(true), "{reply:?}");
        let basis = at(&reply, &["result", "value", "knowledge", "basis"]);
        return (
            live_governor::protocol::json(field(value, "action")),
            FileTopologyBasis {
                scope,
                journal_revision: number(field(basis, "journal_revision")),
                control_sequence: number(field(basis, "control_sequence")),
                actor_revision: number(field(basis, "actor_revision")),
                authority_epoch: number(field(basis, "authority_epoch")),
                recorded_at: match field(basis, "recorded_at") {
                    Json::Null => None,
                    value => Some(ElapsedTick(number(value))),
                },
                graph_generation: number(field(basis, "graph_generation")),
                inventory_generation: number(field(basis, "inventory_generation")),
                source_checks: number(field(basis, "source_checks")),
                source_read_bytes: number(field(basis, "source_read_bytes")),
            },
        );
    }
    panic!("the original first Message never opened its selected topology opportunity");
}

/// Four acknowledged operator turns prove the queued governor had opportunities
/// to run. A missing reply is checked only after those actual turns.
fn check_deferred_governor(root: &Path, socket: &mut UnixStream, scope: Scope) {
    write_complete(
        &root.join("defer-ready"),
        b"original topology window is open",
    );
    wait(&root.join("governor-queued"));
    for _ in 0..4 {
        let reply = operator_exchange(socket, &encode_request(&topology_next(scope)).unwrap());
        assert_eq!(
            field(operator_known(&reply, "topology-next"), "can_apply").as_bool(),
            Some(true)
        );
    }
    write_complete(
        &root.join("check-deferred"),
        b"four original operator turns acknowledged",
    );
    wait(&root.join("governor-deferred"));
}

fn rebind(socket: &mut UnixStream, action: &str, before: FileTopologyBasis) -> Json {
    let first = operator_exchange(socket, action);
    assert_eq!(
        field(operator_known(&first, "topology-control"), "phase").as_str(),
        Some("pending")
    );
    for _ in 0..32 {
        let reply = operator_exchange(socket, action);
        let value = operator_known(&reply, "topology-control");
        if field(value, "phase").as_str() == Some("completed") {
            let after = field(value, "after");
            assert_eq!(number(field(after, "graph_generation")), 2);
            assert_eq!(number(field(after, "inventory_generation")), 2);
            assert_eq!(
                number(field(after, "actor_revision")),
                before.actor_revision
            );
            assert_eq!(
                number(field(after, "authority_epoch")),
                before.authority_epoch + 1
            );
            assert_eq!(
                number(field(after, "source_checks")),
                before.source_checks + 1
            );
            assert_eq!(
                number(field(after, "source_read_bytes")),
                before.source_read_bytes + TOPOLOGY_REFRESH_READ_BYTES
            );
            assert_eq!(at(value, &["refresh", "check"]).as_str(), Some("verified"));
            assert_eq!(at(value, &["refresh", "refusal"]), &Json::Null);
            return reply;
        }
        assert_ne!(field(value, "phase").as_str(), Some("failed"), "{reply:?}");
    }
    panic!("original rebind did not reach acknowledged fresh certification");
}
