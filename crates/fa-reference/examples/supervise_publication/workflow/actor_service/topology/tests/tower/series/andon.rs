//! Actual Tower commands keep original topology checks and evaluation history.
use super::*;
use crate::workflow::actor_service::andon_settings::Settings as Accounting;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::{
    anchored::{FileHistoryAnchor, MAX_HISTORY_ANCHOR_BYTES},
    evaluation::andon::FileNativeAndonSnapshot,
    mediated::FileTopologyRequirement,
};
use fa_reference::perimeter_inventory::topology::LoadedAuthorityTopology;

const CHILD: &str = "workflow::continuation::guarded::mediated::tests::synthetic_helper_process";

fn accounting(root: &Root) -> Accounting {
    let bytes = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/native_andon_operator.json"
    ));
    fs::write(root.path("accounting.json"), bytes).unwrap();
    Accounting::decode(bytes).unwrap()
}
fn source_checkpoint(root: &Root, name: &str) -> TopologyCheckpoint {
    TopologyCheckpoint::read_trusted(
        &mut Cursor::new(fs::read(root.path(name)).unwrap()),
        MAX_TOPOLOGY_CHECKPOINT_BYTES,
    )
    .unwrap()
}
fn observed(root: &Root, source: &str, history: &str) -> FileNativeAndonSnapshot {
    let config = Config::read(&root.path("config.json")).unwrap();
    let settings = Accounting::read(&root.path("accounting.json")).unwrap();
    let saved = source_checkpoint(root, source);
    let anchor = FileHistoryAnchor::read_trusted(
        &mut Cursor::new(fs::read(root.path(history)).unwrap()),
        MAX_HISTORY_ANCHOR_BYTES,
    )
    .unwrap();
    assert_eq!(&anchor, saved.history_anchor());
    let initial = LoadedAuthorityTopology::from_json_bytes(
        &fs::read(root.path("initial-topology.json")).unwrap(),
        &fs::read(root.path("initial-inventory.json")).unwrap(),
    )
    .unwrap();
    let expected = settings.requirements(&config, saved.minimum()).unwrap();
    let before = fs::read(config.store.join("delivery.bin")).unwrap();
    let result = FileOversight::read_mediated_andon_guarded(
        &config.store,
        &config.profile,
        &expected,
        &FileTopologyRequirement {
            initial: initial.graph().clone(),
            current: saved.expected().graph().clone(),
            available: saved.available(),
        },
        &settings.protocol,
        &anchor,
    )
    .unwrap();
    assert_eq!(
        fs::read(config.store.join("delivery.bin")).unwrap(),
        before,
        "accounting inspection cannot fence or rewrite history"
    );
    result
}
fn arguments(root: &Root, open: bool, request: u64) -> Vec<String> {
    let mut args = vec![
        if open { "serve-open" } else { "serve-create" }.into(),
        root.path("config.json").display().to_string(),
        root.path("actor.json").display().to_string(),
        root.path("reviewer.json").display().to_string(),
        "--tower-generation".into(),
        GENERATION.to_string(),
        "--requests".into(),
        request.to_string(),
        "--andon".into(),
        root.path("accounting.json").display().to_string(),
        "--topology-profile".into(),
        root.path(if open {
            "continuation.json"
        } else {
            "topology-profile.json"
        })
        .display()
        .to_string(),
    ];
    if open {
        args.extend([
            "--guarded".into(),
            root.path("guarded.json").display().to_string(),
        ]);
    } else {
        args.extend([
            "--retain-history-anchor".into(),
            root.path("first.anchor").display().to_string(),
        ]);
    }
    args
}
fn prepare_creation(root: &Root) -> (Config, Profile, PeerProfile) {
    let config = configuration(root);
    evidence(root, &config);
    let (actor, reviewer) = profiles(root, &config);
    accounting(root);
    retained_selection(root, &root.path("first-source.bin"));
    fs::copy(
        root.path("topology.json"),
        root.path("initial-topology.json"),
    )
    .unwrap();
    fs::copy(
        root.path("inventory.json"),
        root.path("initial-inventory.json"),
    )
    .unwrap();
    (config, actor, reviewer)
}
fn seed(root: &Root) -> TopologyCheckpoint {
    let (config, actor, reviewer) = prepare_creation(root);
    let submit = document(&config, 7, 1, "6669727374");
    let poll = poll(&config, 7);
    let peer = std::thread::spawn(move || {
        let mut socket = connect_actor(&actor);
        assert_executed(&finish(&mut socket, &submit, &poll));
    });
    let human = human_for(reviewer, 7);
    tower_command(&arguments(root, false, 7), None, || ElapsedTick(1000)).unwrap();
    peer.join().unwrap();
    human.join().unwrap();
    let saved = source_checkpoint(root, "first-source.bin");
    assert_eq!(saved.work().checks, 2);
    let state = observed(root, "first-source.bin", "first.anchor");
    assert_eq!(state.credibility.journal.executions, 1);
    assert_eq!(state.credibility.report.retained_cases, 1);
    assert_eq!(state.credibility.report.pending_cases, 1);
    saved
}
fn prepare_recovery(root: &Root, saved: &TopologyCheckpoint) -> (Config, Profile, PeerProfile) {
    let mut text = fs::read_to_string(root.path("config.json"))
        .unwrap()
        .replace("tests::synthetic_helper_process", CHILD)
        .replace("FA_EXAMPLE_HELPER_MEMBER", "FA_MEDIATED_SUBMIT_MEMBER");
    for member in ["alpha", "beta"] {
        text = text.replace(
            &format!(r#""FA_MEDIATED_SUBMIT_MEMBER":"{member}""#),
            &format!(r#""FA_MEDIATED_SUBMIT_MEMBER":"{member}","FA_MEDIATED_SUBMIT_EPOCH":"3""#),
        );
    }
    fs::write(root.path("config.json"), &text).unwrap();
    let config = Config::decode(text.as_bytes()).unwrap();
    let text = fs::read_to_string(root.path("actor.json"))
        .unwrap()
        .replace("\"request\":7", "\"request\":8");
    fs::write(root.path("actor.json"), &text).unwrap();
    let actor = Profile::decode(text.as_bytes()).unwrap();
    let reviewer = PeerProfile::read(&root.path("reviewer.json")).unwrap();
    let next = graph(false)
        .replacen("\"generation\":1,", "\"generation\":2,", 1)
        .replace("\"inventory_generation\":1", "\"inventory_generation\":2")
        .replace(
            "\"complete_inventory_generation\":1",
            "\"complete_inventory_generation\":2",
        );
    fs::write(root.path("topology.json"), next).unwrap();
    let minimum = saved.minimum();
    fs::write(root.path("guarded.json"), format!(
        r#"{{"schema_version":"fa.guarded-submit/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}},"history_anchor":{:?},"retain_history_anchor":{:?}}}"#,
        minimum.journal_revision, minimum.control_sequence, minimum.authority_epoch,
        root.path("first.anchor"), root.path("second.anchor"),
    )).unwrap();
    fs::write(root.path("continuation.json"), format!(
        r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":{:?},"inventory_path":{:?}}},"source_checkpoint":{:?},"next":{{"topology_path":{:?},"inventory_path":{:?}}},"operation":100,"retain_checkpoint":{:?}}}"#,
        root.path("initial-topology.json"), root.path("initial-inventory.json"), root.path("first-source.bin"),
        root.path("topology.json"), root.path("inventory.json"), root.path("second-source.bin"),
    )).unwrap();
    (config, actor, reviewer)
}

#[test]
fn accounted_tower_commands_publish_then_resume_with_original_cases_and_spent_source_work() {
    let root = Root::new();
    let before = seed(&root);
    let (config, actor, reviewer) = prepare_recovery(&root, &before);
    let submit = document(&config, 8, 2, "7365636f6e64").replace(
        "\"expected_policy_epoch\":\"0\"",
        "\"expected_policy_epoch\":\"3\"",
    );
    let poll = poll(&config, 8);
    let peer = std::thread::spawn(move || {
        let mut socket = connect_actor(&actor);
        assert_executed(&finish(&mut socket, &submit, &poll));
    });
    let human = human_for(reviewer, 8);
    tower_command(&arguments(&root, true, 8), None, || ElapsedTick(2000)).unwrap();
    peer.join().unwrap();
    human.join().unwrap();
    let after = source_checkpoint(&root, "second-source.bin");
    assert_eq!(after.work().checks, before.work().checks + 2);
    assert!(after.last_operation() > before.last_operation());
    assert_eq!(after.expected().graph().spec().generation, 2);
    let state = observed(&root, "second-source.bin", "second.anchor");
    assert_eq!(state.credibility.journal.executions, 2);
    assert_eq!(state.credibility.journal.payload, b"second");
    assert_eq!(state.credibility.journal.control.ledger.charged, 14);
    assert_eq!(state.credibility.report.retained_cases, 2);
    assert_eq!(state.credibility.report.pending_cases, 2);
    assert_eq!(state.accounting.windows()[&1].false_stops, 0);
}

#[test]
fn accounted_tower_final_cut_rejects_source_mutation_after_independent_human_approval() {
    for changed in [false, true] {
        let root = Root::new();
        let (config, actor, reviewer) = prepare_creation(&root);
        let submit = document(&config, 7, 1, "6669727374");
        let peer = std::thread::spawn(move || {
            let mut socket = connect_actor(&actor);
            let reply = exchange(&mut socket, &submit);
            assert_eq!(
                field(request_knowledge(&reply), "state").as_str(),
                Some("pending")
            );
        });
        let path = root.path("topology.json");
        let human = std::thread::spawn(move || {
            let mut client = reviewer
                .connect_client_waiting(7, Duration::from_secs(10))
                .unwrap();
            let started = Instant::now();
            loop {
                assert!(started.elapsed() < Duration::from_secs(10));
                match client.step().unwrap() {
                    ReviewClientProgress::NeedsDecision => {
                        if changed {
                            fs::write(&path, graph(true)).unwrap();
                        }
                        client.respond(ReviewDecision::Approve).unwrap();
                    }
                    ReviewClientProgress::Complete => break,
                    _ => pause(1),
                }
            }
        });
        let result = tower_command(&arguments(&root, false, 7), None, || ElapsedTick(1000));
        peer.join().unwrap();
        human.join().unwrap();
        if !changed {
            result.unwrap();
        }
        let state = observed(&root, "first-source.bin", "first.anchor");
        assert_eq!(state.credibility.journal.executions, u64::from(!changed));
        assert_eq!(state.credibility.report.retained_cases, 1);
        assert_eq!(state.credibility.report.pending_cases, 1);
        assert_eq!(
            state.accounting.windows()[&1].false_stops,
            0,
            "a topology refusal is not an independently labeled helper false stop"
        );
        assert_eq!(
            source_checkpoint(&root, "first-source.bin").work().checks,
            2
        );
    }
}

#[test]
fn accounted_topology_admission_rejects_shared_outputs_and_unretained_source_before_time() {
    for defect in ["same_output", "no_source_output"] {
        let root = Root::new();
        let (config, actor, _) = prepare_creation(&root);
        let mut text = fs::read_to_string(root.path("topology-profile.json")).unwrap();
        if defect == "same_output" {
            text = text.replace("first-source.bin", "first.anchor");
        } else {
            text = format!(
                r#"{{"schema_version":"fa.mediated-create/1","topology_path":{:?},"inventory_path":{:?}}}"#,
                root.path("topology.json"),
                root.path("inventory.json")
            );
        }
        fs::write(root.path("topology-profile.json"), text).unwrap();
        assert!(
            tower_command(&arguments(&root, false, 7), None, || panic!(
                "incomplete custody reached clock"
            ))
            .is_err()
        );
        assert!(!config.store.exists());
        assert!(!actor.socket.exists());
        assert!(!root.path("first.anchor").exists());
        assert!(!root.path("first-source.bin").exists());
    }
}

#[test]
fn wrong_accounting_or_changed_source_cut_cannot_recover_through_weaker_ordinary_profile() {
    for defect in ["window", "source_cut", "recorded_only"] {
        let root = Root::new();
        let saved = seed(&root);
        prepare_recovery(&root, &saved);
        let before = fs::read(root.path("store/delivery.bin")).unwrap();
        let mut request = 8;
        match defect {
            "window" => {
                let text = fs::read_to_string(root.path("accounting.json"))
                    .unwrap()
                    .replace("\"cost_per_stop\": 7", "\"cost_per_stop\": 8");
                assert_ne!(
                    text,
                    fs::read_to_string(root.path("accounting.json")).unwrap()
                );
                fs::write(root.path("accounting.json"), text).unwrap();
            }
            "source_cut" => {
                let mut host = FileOversight::open(
                    root.path("store"),
                    Config::read(&root.path("config.json")).unwrap().profile,
                )
                .unwrap()
                .0;
                host.observe_time(host.revision(), ElapsedTick(1500))
                    .unwrap();
                drop(host);
            }
            "recorded_only" => {
                request = 7;
                let text = fs::read_to_string(root.path("actor.json"))
                    .unwrap()
                    .replace("\"request\":8", "\"request\":7");
                fs::write(root.path("actor.json"), text).unwrap();
            }
            _ => unreachable!(),
        }
        let selected = fs::read(root.path("store/delivery.bin")).unwrap();
        let result = tower_command(&arguments(&root, true, request), None, || ElapsedTick(2000));
        assert!(result.is_err(), "{defect}");
        assert_eq!(fs::read(root.path("store/delivery.bin")).unwrap(), selected);
        if defect != "source_cut" {
            assert_eq!(selected, before);
        }
        assert!(!root.path("second.anchor").exists());
        assert!(!root.path("second-source.bin").exists());
    }
}
