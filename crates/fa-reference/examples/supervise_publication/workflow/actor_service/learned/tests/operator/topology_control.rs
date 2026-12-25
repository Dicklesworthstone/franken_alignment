//! Live authenticated source succession retains the original observer, fixed
//! input paths and spent checks. Native coverage and both publication keys are
//! still required after a rebind acknowledgment.
use super::super::super::anchors;
use super::super::{continuation as native, mediated_topology};
use super::*;
use crate::workflow::actor_service::tower::client::operator_command;
use fa_reference::action::consequence::delivery::persistent::observed::mediation::source::TOPOLOGY_REFRESH_READ_BYTES;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileTopologyAction, FileTopologyBasis, FileTopologyRequest,
};
use fa_reference::tower::ReadArguments;
use std::sync::atomic::AtomicU64;

#[path = "topology_control/predictive.rs"]
mod predictive;
#[path = "topology_control/resident.rs"]
mod resident;
#[path = "topology_control/source_loss.rs"]
mod source_loss;
#[path = "topology_control/stop.rs"]
mod stop;

const OPERATION: u64 = 1801;
const SUCCESSOR: u64 = 7;

struct Case {
    config: Config,
    recipe: PathBuf,
    peers: PeerProfile,
    actor: Profile,
    operator: PathBuf,
    selected: live_operator::Selection,
    args: Vec<String>,
    successor: String,
}

fn selected(root: &Root) -> Case {
    let config = configured(root);
    let recipe = native::write(root);
    evidence(root, &config, 1, true, false);
    let topology = mediated_topology::creation_profile(root, false);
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
    let peers = fixture::peers(root, &config);
    let actor = actor_profile(root, &config, 1);
    let (operator, _) = selection(root, &actor);
    let original = fs::read_to_string(&operator).unwrap();
    fs::write(&operator, original.replace("\"inspection_queries\":3", "\"inspection_queries\":0")
        .replace("\"exchange_limit\":16", "\"exchange_limit\":128")
        .replacen('{', &format!(
            r#"{{"topology_control":{{"queries":96,"operations":1,"pause_after_sampled_draws":0,"successors":[{{"id":{SUCCESSOR},"topology_path":"{}","inventory_path":"{}"}}],"authority":"control_original_topology"}},"#,
            root.0.join("selected-topology-2.json").display(),
            root.0.join("selected-inventory-2.json").display()), 1)).unwrap();
    let selected = live_operator::Selection::read(&operator, GENERATION).unwrap();
    let mut args = mediated_topology::command_inputs(root, &config, &recipe, &actor);
    args.extend([
        "--topology-profile".into(),
        topology.display().to_string(),
        "--retain-history-anchor".into(),
        root.0.join("history-1.bin").display().to_string(),
        "--operator-profile".into(),
        operator.display().to_string(),
        "--tower-generation".into(),
        GENERATION.to_string(),
    ]);
    Case {
        config,
        recipe,
        peers,
        actor,
        operator,
        selected,
        args,
        successor,
    }
}

fn exchange(socket: &mut UnixStream, request: &TowerRequest) -> Json {
    let mut bytes = encode_request(request).unwrap().into_bytes();
    bytes.push(b'\n');
    socket.write_all(&bytes).unwrap();
    let mut response = Vec::new();
    loop {
        let mut byte = [0; 1];
        socket.read_exact(&mut byte).unwrap();
        response.push(byte[0]);
        assert!(response.len() <= MAX_REQUEST_BYTES * 4);
        if byte[0] == b'\n' {
            break;
        }
    }
    strict_json::parse(&response, KNOWLEDGE_JSON_LIMITS).unwrap()
}

fn number(value: &Json) -> u64 {
    value.as_str().unwrap().parse().unwrap()
}
fn observed(
    config: &Config,
    recipe: &Path,
) -> fa_reference::action::consequence::delivery::persistent::FileDeliverySnapshot {
    let loaded = recipe::load(recipe, config, false).unwrap();
    FileOversight::read_publication_with_learned_generation(
        &config.store,
        &config.profile,
        &loaded.generation,
    )
    .unwrap()
}

fn next(selected: &live_operator::Selection) -> TowerRequest {
    let scope = selected.settings.scope;
    let mut request = TowerRequest::new(
        "live-topology-next",
        Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(GENERATION),
        )
        .unwrap(),
        Verb::Next,
    );
    request.arguments = ReadArguments::TopologyNext {
        operation: OPERATION,
        action: FileTopologyAction::Rebind {
            selection: SUCCESSOR,
        },
    };
    request
}

fn await_action(socket: &mut UnixStream, selected: &live_operator::Selection) -> TowerRequest {
    let next = next(selected);
    for _ in 0..64 {
        let plan = exchange(socket, &next);
        assert_eq!(
            field(&plan, &["result", "kind"]).as_str(),
            Some("topology-next")
        );
        let value = field(&plan, &["result", "value", "knowledge", "value"]);
        if field(value, &["block_reason"]).as_str() == Some("outside_opportunity") {
            thread::sleep(Duration::from_millis(1));
            continue;
        }
        assert_eq!(field(value, &["can_apply"]).as_bool(), Some(true));
        let basis = field(&plan, &["result", "value", "knowledge", "basis"]);
        let scope = selected.settings.scope;
        let mut action = TowerRequest::new(
            format!("topology-{OPERATION}"),
            next.address.clone(),
            Verb::Propose,
        );
        action.idempotency_key = Some(OPERATION.to_string());
        action.arguments = ReadArguments::TopologyControl {
            request: FileTopologyRequest::new(
                OPERATION,
                FileTopologyBasis {
                    scope,
                    journal_revision: number(field(basis, &["journal_revision"])),
                    control_sequence: number(field(basis, &["control_sequence"])),
                    actor_revision: number(field(basis, &["actor_revision"])),
                    authority_epoch: number(field(basis, &["authority_epoch"])),
                    recorded_at: match field(basis, &["recorded_at"]) {
                        Json::Null => None,
                        at => Some(ElapsedTick(number(at))),
                    },
                    graph_generation: number(field(basis, &["graph_generation"])),
                    inventory_generation: number(field(basis, &["inventory_generation"])),
                    source_checks: number(field(basis, &["source_checks"])),
                    source_read_bytes: number(field(basis, &["source_read_bytes"])),
                },
                FileTopologyAction::Rebind {
                    selection: SUCCESSOR,
                },
            )
            .unwrap(),
        };
        assert_eq!(
            &strict_json::parse(
                encode_request(&action).unwrap().as_bytes(),
                KNOWLEDGE_JSON_LIMITS
            )
            .unwrap(),
            field(value, &["action"])
        );
        return action;
    }
    panic!("original quiet topology opportunity did not open within the granted query bound");
}

fn basis(action: &TowerRequest) -> FileTopologyBasis {
    let ReadArguments::TopologyControl { request } = &action.arguments else {
        panic!("wrong action");
    };
    request.expected()
}

fn completion_peer(
    root: &Root,
    case: &Case,
    released: Arc<AtomicBool>,
    initial_checks: Arc<AtomicU64>,
) -> thread::JoinHandle<()> {
    let selected = live_operator::Selection::read(&case.operator, GENERATION).unwrap();
    let operator = case.operator.clone();
    let action_path = root.0.join("explicit-topology-action.json");
    let live = root.0.join("live-1.json");
    let declaration = root.0.join("selected-topology-2.json");
    let inventory_declaration = root.0.join("selected-inventory-2.json");
    let successor = case.successor.clone();
    thread::spawn(move || {
        let mut socket = connect(&selected);
        let action = await_action(&mut socket, &selected);
        let before = basis(&action);
        initial_checks.store(before.source_checks, Ordering::Release);
        assert_eq!(
            (before.graph_generation, before.inventory_generation),
            (1, 1)
        );
        // Change only the independently watched ORIGINAL path. The operator
        // action cannot supply a pathname or replace the selected expectation.
        fs::write(live, successor).unwrap();
        // Startup already froze the independently selected successor. Neither
        // Propose, client validation nor final checkpoint export may reread it.
        fs::write(declaration, b"replaced after independent admission").unwrap();
        fs::remove_file(inventory_declaration).unwrap();
        drop(socket);
        fs::write(&action_path, encode_request(&action).unwrap()).unwrap();
        let mut args = vec![
            "tower-operator-exchange".into(),
            operator.display().to_string(),
        ];
        args.extend((0..8).map(|_| action_path.display().to_string()));
        let mut output = Vec::new();
        operator_command(&args, &mut output).unwrap();
        let replies = output
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| strict_json::parse(line, KNOWLEDGE_JSON_LIMITS).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(replies.len(), 8);
        assert_eq!(
            field(
                &replies[0],
                &["result", "value", "knowledge", "value", "phase"]
            )
            .as_str(),
            Some("pending")
        );
        let completed = replies
            .iter()
            .find(|reply| {
                field(reply, &["result", "value", "knowledge", "value", "phase"]).as_str()
                    == Some("completed")
            })
            .expect("explicit bounded polling observed the fresh source check");
        let value = field(completed, &["result", "value", "knowledge", "value"]);
        let after = field(value, &["after"]);
        assert_eq!(number(field(after, &["graph_generation"])), 2);
        assert_eq!(number(field(after, &["inventory_generation"])), 2);
        assert_eq!(
            number(field(after, &["actor_revision"])),
            before.actor_revision
        );
        assert!(number(field(after, &["authority_epoch"])) > before.authority_epoch);
        assert_eq!(
            number(field(after, &["source_checks"])),
            before.source_checks + 1
        );
        assert_eq!(
            number(field(after, &["source_read_bytes"])),
            before.source_read_bytes + TOPOLOGY_REFRESH_READ_BYTES
        );
        assert_eq!(
            field(value, &["refresh", "check"]).as_str(),
            Some("verified")
        );
        assert_eq!(field(value, &["refresh", "refusal"]), &Json::Null);
        released.store(true, Ordering::Release);
    })
}

#[test]
fn live_rebind_certifies_original_source_then_still_requires_native_review_and_a_human_key() {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Root::new();
        let case = selected(&root);
        let released = Arc::new(AtomicBool::new(false));
        let checks = Arc::new(AtomicU64::new(0));
        let observer = completion_peer(&root, &case, Arc::clone(&released), Arc::clone(&checks));
        let mut actor_thread = None;
        let mut human_thread = None;
        let outcome = command_with_clock(&case.args, None, || {
            if actor_thread.is_none()
                && released.load(Ordering::Acquire)
                && case.actor.socket.exists()
            {
                actor_thread = Some(actor(
                    case.actor.clone(),
                    LearnedTextRelease::Message,
                    ElapsedTick(50_000),
                    Behavior::Observe,
                ));
            }
            if human_thread.is_none()
                && released.load(Ordering::Acquire)
                && case.peers.socket(1).exists()
            {
                human_thread = Some(human(case.peers.clone(), 1, decision));
            }
            ElapsedTick(1000)
        });
        observer.join().unwrap();
        let response = actor_thread
            .expect("certified continuation reached actor intake")
            .join()
            .unwrap();
        let packet = human_thread
            .expect("native review reached independent human custody")
            .join()
            .unwrap();
        let approved = decision == ReviewDecision::Approve;
        assert_eq!(outcome.is_ok(), approved, "{outcome:?}");
        assert_eq!(
            matches!(
                response.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            ),
            approved
        );
        assert_eq!(packet.views().len(), 2);
        let state = observed(&case.config, &case.recipe);
        assert_eq!(state.executions, u64::from(approved));
        assert_eq!(
            state.payload,
            if approved { b"A".to_vec() } else { Vec::new() }
        );
        assert_eq!(
            state.control.ledger.charged,
            if approved {
                packet.action().spec().units
            } else {
                0
            }
        );
        assert_eq!(state.control.ledger.reserved, 0);
        let saved = mediated_topology::checkpoint(&root, 1);
        assert_eq!(saved.expected().graph().spec().generation, 2);
        assert_eq!(saved.expected().graph().spec().inventory_generation, 2);
        assert!(saved.work().checks >= checks.load(Ordering::Acquire) + 1);
        assert_eq!(
            saved.work().reserved_read_bytes,
            saved.work().checks * TOPOLOGY_REFRESH_READ_BYTES
        );
        assert_eq!(
            saved.history_anchor(),
            &anchors::load(&root.0.join("history-1.bin")).unwrap()
        );
        assert!(!case.selected.settings.socket.exists());
    }
}

#[test]
fn topology_control_requires_original_source_and_independent_frozen_inputs_before_time() {
    for failure in 0..5 {
        let root = Root::new();
        let mut case = selected(&root);
        match failure {
            0 => {
                let at = case
                    .args
                    .iter()
                    .position(|arg| arg == "--topology-profile")
                    .unwrap();
                case.args.drain(at..at + 2);
            }
            1 | 2 => {
                super::super::forecast::install(&root, &case.recipe, failure == 2, 60_000);
                let profile = fs::read_to_string(&case.operator).unwrap();
                fs::write(
                    &case.operator,
                    profile.replace(
                        "\"pause_after_sampled_draws\":0",
                        "\"pause_after_sampled_draws\":1",
                    ),
                )
                .unwrap();
            }
            3 => {
                let profile = fs::read_to_string(&case.operator).unwrap();
                fs::write(
                    &case.operator,
                    profile.replace(
                        root.0.join("selected-topology-2.json").to_str().unwrap(),
                        root.0.join("live-1.json").to_str().unwrap(),
                    ),
                )
                .unwrap();
            }
            4 => {
                fs::remove_file(root.0.join("selected-topology-2.json")).unwrap();
                fs::hard_link(
                    root.0.join("live-1.json"),
                    root.0.join("selected-topology-2.json"),
                )
                .unwrap();
            }
            _ => unreachable!(),
        }
        assert!(
            command_with_clock(&case.args, None, || panic!(
                "ineligible topology control reached the original clock"
            ))
            .is_err(),
            "case {failure}"
        );
        assert!(!case.config.store.exists());
        assert!(!case.selected.settings.socket.exists());
        assert!(!case.actor.socket.exists());
        assert!(!root.0.join("source-1.bin").exists());
        assert!(!root.0.join("history-1.bin").exists());
    }
}
