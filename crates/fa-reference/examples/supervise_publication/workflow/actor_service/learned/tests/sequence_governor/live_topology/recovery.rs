//! Recover the original governed numerical/source owner before a separately
//! funded live control invocation. The source and sampling budgets are lifetime
//! values; only transport/query grants belong to this new service invocation.
use super::*;
use crate::workflow::actor_service::learned::live_topology;
use fa_reference::action::consequence::{
    delivery::persistent::observed::{
        driver::topology::checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpoint},
        guarded::FileCampaignRequirement,
    },
    policy_campaign::ReplayLimits,
};
use std::io::Cursor;

#[path = "recovery/boundary.rs"]
mod boundary;
#[path = "recovery/command.rs"]
mod command;

const CHILD_ROOT: &str = "FA_RECOVERED_GOVERNED_TOPOLOGY_ROOT";
const CHILD_TEST: &str = "workflow::actor_service::learned::tests::resident_sequence::governor::live_topology::recovered::command::independent_recovered_topology_governor";

fn requirement() -> FileCampaignRequirement {
    FileCampaignRequirement {
        limits: ReplayLimits {
            cases: 16,
            input_bytes: 1_048_576,
        },
        max_campaigns: 4,
    }
}

fn seed(root: &Root, path: &Path) -> ReviewPacket {
    let config = configured(root);
    let mut loaded = recipe::load(path, &config, true).unwrap();
    campaigns::admit_selected(&mut loaded, requirement()).unwrap();
    loaded.anchor_output = Some(root.0.join("history-1.bin"));
    topology::admit(
        &config,
        &mut loaded,
        Some(&root.0.join("create-topology.json")),
        topology::Mode::Create,
    )
    .unwrap();
    let reviewer = fixture::peers(root, &config);
    let actor = peers::actor_profile(root, &config, loaded.request);
    let mut actor_peer = None;
    let mut human_peer = None;
    let result = run_with_actor(
        config,
        loaded,
        &reviewer,
        false,
        None,
        None,
        None,
        Some(&actor),
        || {
            if actor_peer.is_none() && actor.socket.exists() {
                actor_peer = Some(peers::actor(
                    actor.clone(),
                    LearnedTextRelease::Message,
                    DUE[0],
                    peers::Behavior::Observe,
                ));
            }
            if human_peer.is_none() && reviewer.socket(1).exists() {
                human_peer = Some(peers::human(reviewer.clone(), 1, ReviewDecision::Approve));
            }
            ElapsedTick(1000)
        },
    )
    .unwrap();
    assert!(result.failure.is_none(), "{:?}", result.failure);
    assert_eq!(result.cleanup_pending, 0);
    let reply = actor_peer.expect("original first actor").join().unwrap();
    assert!(confirmed(&reply));
    assert_eq!(reply.result, result.response.result);
    let packet = human_peer
        .expect("original independent human")
        .join()
        .unwrap();
    let saved = mediated_fixture::checkpoint(root, 1);
    assert_eq!(saved.work().checks, 2);
    assert_eq!(
        saved.history_anchor(),
        &anchors::load(&root.0.join("history-1.bin")).unwrap()
    );
    quiescent(root);
    packet
}

fn wrap_recipes(paths: &[PathBuf]) {
    for path in paths {
        let original = fs::read_to_string(path).unwrap();
        fs::write(path, format!(r#"{{"schema":"fa.learned-recovery-policy/2","effective_policy":{{"generation":1,"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":512}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}},"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"recipe":{original}}}"#)).unwrap();
    }
}

struct Prepared {
    config: Config,
    paths: Vec<PathBuf>,
    entries: Vec<resident::Entry>,
    first: ReviewPacket,
    previous: TopologyCheckpoint,
    source_profile: PathBuf,
    successor: String,
}

fn prepared(root: &Root) -> Prepared {
    let (config, paths, entries, _) = topology_selected(root);
    let first = seed(root, &paths[0]);
    let previous = mediated_fixture::checkpoint(root, 1);
    let source_profile = mediated_fixture::continuation_profile(root, &previous, 1);
    // Recovery itself selects generation 2 and retains source work. The live
    // operator must select a genuinely newer generation 3 on those SAME paths.
    let next = fs::read_to_string(root.0.join("live-2.json")).unwrap();
    let successor = next
        .replacen(
            "\"generation\":2,\"inventory_generation\":2",
            "\"generation\":3,\"inventory_generation\":3",
            1,
        )
        .replacen(
            "\"complete_inventory_generation\":2",
            "\"complete_inventory_generation\":3",
            1,
        );
    assert_ne!(successor, next);
    fs::write(root.0.join("selected-topology-3.json"), &successor).unwrap();
    fs::copy(
        root.0.join("inventory-2.json"),
        root.0.join("selected-inventory-3.json"),
    )
    .unwrap();
    wrap_recipes(&paths[1..]);
    Prepared {
        config,
        paths,
        entries,
        first,
        previous,
        source_profile,
        successor,
    }
}

fn settings(root: &Root, actor: &Profile, governor_pid: u32, draws: u64) -> PathBuf {
    let (_, path, _) = topology_settings(root, actor, governor_pid);
    let original = fs::read_to_string(&path).unwrap();
    assert!(original.contains("\"pause_after_sampled_draws\":0"));
    fs::write(
        &path,
        original
            .replacen(
                "\"pause_after_sampled_draws\":0",
                &format!("\"pause_after_sampled_draws\":{draws}"),
                1,
            )
            .replace("selected-topology-2.json", "selected-topology-3.json")
            .replace("selected-inventory-2.json", "selected-inventory-3.json"),
    )
    .unwrap();
    path
}

fn args(root: &Root, case: &Prepared, precheck: Option<&Path>) -> Vec<String> {
    let mut args = inputs(
        root,
        &case.config,
        &case.paths[1..],
        &case.entries[1..],
        None,
    );
    let at = args
        .iter()
        .position(|arg| arg == "--campaign-profile")
        .unwrap();
    args.drain(at..at + 2);
    args.extend([
        "--after-message".into(),
        "1".into(),
        "--history-anchor".into(),
        root.0.join("history-1.bin").display().to_string(),
        "--topology-profile".into(),
        case.source_profile.display().to_string(),
    ]);
    if let Some(path) = precheck {
        let manifest = root.0.join("sequence.json");
        let original = fs::read_to_string(&manifest).unwrap();
        assert!(original.contains("\"precheck_profile\":null"));
        fs::write(
            manifest,
            original.replacen(
                "\"precheck_profile\":null",
                &format!("\"precheck_profile\":{}", quote(path.to_str().unwrap())),
                1,
            ),
        )
        .unwrap();
    }
    args
}

fn checkpoint(path: &Path) -> TopologyCheckpoint {
    TopologyCheckpoint::read_trusted(
        &mut Cursor::new(fs::read(path).unwrap()),
        MAX_TOPOLOGY_CHECKPOINT_BYTES,
    )
    .unwrap()
}

/// Complete original historical verification, with no need to open the next
/// live source. The fresh recovery Fence is separate from the tested service.
pub(super) fn inspect_retained(
    root: &Root,
    recipe_path: &Path,
    expected_policy: Policy,
    cut: u64,
) -> (FileOversight, FileHumanReviewer) {
    let config = configured(root);
    let mut loaded = recipe::load(recipe_path, &config, false).unwrap();
    loaded.expected_policy = expected_policy;
    loaded.expected_campaigns = Some(requirement());
    loaded.recovery_anchor = Some(anchors::load(&root.0.join("final.anchor")).unwrap());
    let source = root.0.join(format!("source-{cut}.bin"));
    let saved = checkpoint(&source);
    let historical = root.0.join("inspect-recovered-topology.json");
    fs::write(&historical, format!(r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":{},"inventory_path":{}}},"next":{{"topology_path":{},"inventory_path":{}}},"operation":{},"source_checkpoint":{}}}"#,
        quote(root.0.join("initial.json").to_str().unwrap()),
        quote(root.0.join("initial-inventory.json").to_str().unwrap()),
        quote(root.0.join("missing-next.json").to_str().unwrap()),
        quote(root.0.join("missing-next-inventory.json").to_str().unwrap()),
        saved.last_operation() + 1,
        quote(source.to_str().unwrap()))).unwrap();
    topology::admit(
        &config,
        &mut loaded,
        Some(&historical),
        topology::Mode::Historical,
    )
    .unwrap();
    let (host, reviewer, _prediction, _identity) =
        recovery::open_selected(&config, &loaded).unwrap();
    (host, reviewer)
}

fn rebind_recovered(socket: &mut UnixStream, action: &str, before: FileTopologyBasis) -> Json {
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
            assert_eq!(number(field(after, "graph_generation")), 3);
            assert_eq!(number(field(after, "inventory_generation")), 3);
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
    panic!("recovered original source did not complete fresh successor certification");
}
