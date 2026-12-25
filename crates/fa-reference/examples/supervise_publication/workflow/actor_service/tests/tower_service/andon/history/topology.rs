//! Recorded ordinary topology cases remain assessable after live inputs vanish.
//! The actual command and a separately credentialed evaluator use one native owner.
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::{
    driver::topology::checkpoint::{MAX_TOPOLOGY_CHECKPOINT_BYTES, TopologyCheckpoint},
    guarded::mediated::FileTopologyRequirement,
};
use fa_reference::perimeter_inventory::topology::LoadedAuthorityTopology;

const TOPOLOGY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology.json"
));
const INVENTORY: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/authority_topology_inventory.json"
));

fn saved(root: &Directory, name: &str) -> TopologyCheckpoint {
    TopologyCheckpoint::read_trusted(
        &mut Cursor::new(fs::read(root.0.join(name)).unwrap()),
        MAX_TOPOLOGY_CHECKPOINT_BYTES,
    )
    .unwrap()
}

fn observed(
    root: &Directory,
    settings: &Settings,
    publication: Option<&PublicationProfile>,
    source: &str,
    history: &str,
) -> FileNativeAndonSnapshot {
    let config = configured(root);
    let source = saved(root, source);
    let anchor = FileHistoryAnchor::read_trusted(
        &mut Cursor::new(fs::read(root.0.join(history)).unwrap()),
        MAX_HISTORY_ANCHOR_BYTES,
    )
    .unwrap();
    assert_eq!(source.history_anchor(), &anchor);
    let initial = LoadedAuthorityTopology::from_json_bytes(TOPOLOGY, INVENTORY).unwrap();
    let expected = settings.requirements(&config, source.minimum()).unwrap();
    let expected = match publication {
        Some(publication) => expected
            .require_publication(publication.simple_limits().unwrap())
            .unwrap(),
        None => expected,
    };
    FileOversight::read_mediated_andon_guarded(
        &config.store,
        &config.profile,
        &expected,
        &FileTopologyRequirement {
            initial: initial.graph().clone(),
            current: source.expected().graph().clone(),
            available: source.available(),
        },
        &settings.protocol,
        &anchor,
    )
    .unwrap()
}

fn accounting_document(joint: bool) -> String {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/native_andon_operator.json"
    ));
    if !joint {
        return text.into();
    }
    text.replace("fa.native-andon-operator/1", "fa.native-andon-operator/2").replacen(
        '{',
        r#"{"joint":{"id":91,"generation":1,"maximum_escape_rate":{"numerator":1,"denominator":2},"maximum_benign_stop_rate":{"numerator":1,"denominator":2},"budget":{"cases":8,"member_outcomes":32}},"#,
        1,
    )
}

fn write_inputs(root: &Directory, config: &Config, actor: &Profile, joint: bool, checked: bool) {
    let text = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/supervised_publication.json"
    ))
    .replace(
        "/operator/publication-store",
        config.store.to_str().unwrap(),
    )
    .replace(
        "/operator/evidence.json",
        config.source.path().to_str().unwrap(),
    )
    .replace(
        "/operator/helpers",
        root.0.join("absent-helpers").to_str().unwrap(),
    )
    .replace("\"runtime_ms\": 120000", "\"runtime_ms\": 15000")
    .replace("\"poll_ms\": 10", "\"poll_ms\": 1");
    fs::write(root.0.join("config.json"), text).unwrap();
    fs::write(root.0.join("actor.json"), actor_json(root, config)).unwrap();
    let id = actor.supervisor;
    fs::write(root.0.join("reviewer.json"), format!(
        r#"{{"version":1,"clock":"unix_milliseconds","scope":{},"reviewer_id":{},"socket_directory":"{}/reviewers","supervisor":{{"uid":{},"gid":{},"pid":{}}},"reviewer":{{"uid":{},"gid":{},"pid":{}}},"candidate_limit":8,"runtime_ms":15000,"poll_ms":1}}"#,
        scope(config), config.profile.human.reviewer_id, root.0.display(),
        id.uid(), id.gid(), id.pid().unwrap(), id.uid(), id.gid(), id.pid().unwrap(),
    )).unwrap();
    fs::write(root.0.join("accounting.json"), accounting_document(joint)).unwrap();
    if checked {
        fs::write(root.0.join("witness.json"), format!(
            r#"{{"schema":"fa.supervised-witnesses/1","source":91,"original":{:?},"current":{:?},"limits":{{"bindings":8,"steps":10000,"value_bytes":1048576}},"requests":[{{"kind":"exact_value","key":0,"role":"subject"}}]}}"#,
            root.0.join("original.bin"), root.0.join("current.bin"),
        )).unwrap();
    }
}

fn seed(root: &Directory, checked: bool, joint: bool, hold: bool) {
    let mut config = configured(root);
    evidence(root, &config);
    if hold {
        config.programs.insert(
            "alpha".into(),
            HelperProgram::new(
                std::env::current_exe().unwrap(),
                root.0.clone(),
                vec!["--exact".into(), HOLD_TEST.into(), "--nocapture".into()],
                BTreeMap::from([(OsString::from(HOLD_ENV), OsString::from("1"))]),
            )
            .unwrap(),
        );
    }
    let (actor, reviewer) = profiles(root, &config);
    write_inputs(root, &config, &actor, joint, checked);
    let accounting = history_profile(joint, 1);
    let publication = checked.then(|| history_publication(root, 8));
    if checked {
        let capture = historical_capture(&config);
        fs::write(root.0.join("original.bin"), &capture).unwrap();
        fs::write(root.0.join("current.bin"), &capture).unwrap();
    }
    for path in ["initial-topology.json", "topology.json"] {
        fs::write(root.0.join(path), TOPOLOGY).unwrap();
    }
    for path in ["initial-inventory.json", "inventory.json"] {
        fs::write(root.0.join(path), INVENTORY).unwrap();
    }
    let selected = root.0.join("create-topology.json");
    fs::write(&selected, format!(
        r#"{{"schema_version":"fa.mediated-create/2","topology_path":{:?},"inventory_path":{:?},"retain_checkpoint":{:?}}}"#,
        root.0.join("topology.json"), root.0.join("inventory.json"), root.0.join("original-source.bin"),
    )).unwrap();
    let topology = service::TopologySelection::read(&selected, false).unwrap();
    let proposal = super::super::super::series::document(&config, 7, 1, "6669727374");
    let poll = super::super::super::series::poll(&config, 7);
    let actor_peer = actor.clone();
    let peer = std::thread::spawn(move || {
        let mut socket = connect(&actor_peer);
        let result = super::super::super::series::finish(&mut socket, &proposal, &poll);
        assert_eq!(super::super::super::series::executed(&result), !hold);
    });
    let human = (!hold).then(|| super::super::super::series::human_for(reviewer.clone(), 7));
    let output = root.0.join("original.anchor");
    service::serve_with_topology(
        config,
        &actor,
        &reviewer,
        publication.as_ref(),
        service::Selection {
            settings: &accounting,
            mode: service::Mode::Create(&output),
            requests: &[7],
            generation: GENERATION,
            operator: None,
            governor: None,
            evaluator: None,
            prechecks: None,
            inputs: &[&selected],
        },
        topology,
        || ElapsedTick(1000),
    )
    .unwrap();
    peer.join().unwrap();
    if let Some(human) = human {
        human.join().unwrap();
    }
    let before = observed(
        root,
        &accounting,
        publication.as_ref(),
        "original-source.bin",
        "original.anchor",
    );
    assert_eq!(before.credibility.report.pending_cases, 1);
    assert_eq!(before.credibility.journal.executions, u64::from(!hold));
    for path in ["evidence.json", "topology.json", "inventory.json"] {
        fs::remove_file(root.0.join(path)).unwrap();
    }
    if checked {
        fs::remove_file(root.0.join("original.bin")).unwrap();
        fs::remove_file(root.0.join("current.bin")).unwrap();
    }
}

fn arguments(root: &Directory, checked: bool, input: &str, output: &str) -> Vec<String> {
    let source = saved(root, &format!("{input}-source.bin"));
    let minimum = source.minimum();
    fs::write(root.0.join("guarded.json"), format!(
        r#"{{"schema_version":"fa.guarded-submit/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}},"history_anchor":{:?},"retain_history_anchor":{:?}}}"#,
        minimum.journal_revision, minimum.control_sequence, minimum.authority_epoch,
        root.0.join(format!("{input}.anchor")), root.0.join(format!("{output}.anchor")),
    )).unwrap();
    fs::write(root.0.join("historical-topology.json"), format!(
        r#"{{"schema_version":"fa.mediated-submit/2","initial":{{"topology_path":{:?},"inventory_path":{:?}}},"source_checkpoint":{:?},"next":{{"topology_path":{:?},"inventory_path":{:?}}},"operation":100,"retain_checkpoint":{:?}}}"#,
        root.0.join("initial-topology.json"), root.0.join("initial-inventory.json"),
        root.0.join(format!("{input}-source.bin")), root.0.join("topology.json"),
        root.0.join("inventory.json"), root.0.join(format!("{output}-source.bin")),
    )).unwrap();
    let mut args = vec![
        if checked {
            "serve-open-checked"
        } else {
            "serve-open"
        }
        .into(),
        root.0.join("config.json").display().to_string(),
        root.0.join("actor.json").display().to_string(),
        root.0.join("reviewer.json").display().to_string(),
    ];
    if checked {
        args.push(root.0.join("witness.json").display().to_string());
    }
    args.extend([
        "--tower-generation".into(),
        GENERATION.to_string(),
        "--requests".into(),
        "7".into(),
        "--andon".into(),
        root.0.join("accounting.json").display().to_string(),
        "--guarded".into(),
        root.0.join("guarded.json").display().to_string(),
        "--evaluator-profile".into(),
        root.0.join("history-evaluator.json").display().to_string(),
        "--topology-profile".into(),
        root.0
            .join("historical-topology.json")
            .display()
            .to_string(),
        "--evaluate-only".into(),
    ]);
    args
}

fn no_live_inputs(root: &Directory, actor: &Profile, reviewer: &PeerProfile) {
    for file in [
        "evidence.json",
        "topology.json",
        "inventory.json",
        "original.bin",
        "current.bin",
        "absent-helpers",
    ] {
        assert!(
            !root.0.join(file).exists(),
            "historical assessment reopened {file}"
        );
    }
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(7).exists());
}

#[test]
fn historical_topology_command_assesses_original_held_and_executed_cases_without_live_inputs() {
    for (checked, joint, hold) in [
        (false, false, false),
        (true, false, false),
        (false, true, true),
        (true, true, true),
    ] {
        let root = Directory::new();
        seed(&root, checked, joint, hold);
        let config = configured(&root);
        let (actor, reviewer) = profiles(&root, &config);
        let accounting = history_profile(joint, 1);
        let publication = checked.then(|| history_publication(&root, 8));
        let before = observed(
            &root,
            &accounting,
            publication.as_ref(),
            "original-source.bin",
            "original.anchor",
        );
        let old_source = saved(&root, "original-source.bin");
        let old_bytes = fs::read(root.0.join("original-source.bin")).unwrap();
        let old_anchor = fs::read(root.0.join("original.anchor")).unwrap();
        let child = EvaluatorProcess::start(&root, "label", 7);
        let evaluator = evaluator_profile(&root, &actor, child.pid(), 2);
        let args = arguments(&root, checked, "original", "evaluated");
        crate::workflow::actor_service::tower::command_with_clock(&args, None, || {
            no_live_inputs(&root, &actor, &reviewer);
            if evaluator.socket_path().exists() && !root.0.join("history.ready").exists() {
                fs::write(
                    root.0.join("history.ready"),
                    b"original independent evaluator",
                )
                .unwrap();
            }
            crate::workflow::clock()
        })
        .unwrap();
        fs::write(
            root.0.join("history.finished"),
            b"original evaluator retired",
        )
        .unwrap();
        child.finish();
        let after = observed(
            &root,
            &accounting,
            publication.as_ref(),
            "evaluated-source.bin",
            "evaluated.anchor",
        );
        let new_source = saved(&root, "evaluated-source.bin");
        assert_eq!(after.credibility.report.retained_cases, 1);
        assert_eq!(after.credibility.report.pending_cases, 0);
        assert_eq!(after.credibility.report.benign_origins, 1);
        assert_eq!(after.accounting.windows()[&1].false_stops, u64::from(hold));
        assert_eq!(
            after.accounting.windows()[&1].total_cost,
            u128::from(hold) * 7
        );
        assert_eq!(
            after.credibility.journal.executions,
            before.credibility.journal.executions
        );
        assert_eq!(
            after.credibility.journal.payload,
            before.credibility.journal.payload
        );
        assert_eq!(
            after.credibility.journal.control.ledger.charged,
            before.credibility.journal.control.ledger.charged
        );
        assert_eq!(
            after.credibility.journal.control.ledger.reserved,
            before.credibility.journal.control.ledger.reserved
        );
        assert_eq!(
            after.credibility.journal.revision,
            before.credibility.journal.revision + 3
        );
        assert_eq!(new_source.work(), old_source.work());
        assert_eq!(new_source.last_operation(), old_source.last_operation());
        assert_eq!(new_source.expected(), old_source.expected());
        assert!(
            !new_source.available(),
            "evaluation cannot recertify topology"
        );
        assert_eq!(
            fs::read(root.0.join("original-source.bin")).unwrap(),
            old_bytes
        );
        assert_eq!(
            fs::read(root.0.join("original.anchor")).unwrap(),
            old_anchor
        );
        no_live_inputs(&root, &actor, &reviewer);
        assert!(!evaluator.socket_path().exists());
    }
}

#[test]
fn historical_topology_command_refuses_incomplete_or_crossed_custody_before_fence() {
    for defect in [
        "new_request",
        "accounting",
        "initial_graph",
        "crossed_pair",
        "uncheckpointed_suffix",
        "shared_output",
        "missing_output",
    ] {
        let root = Directory::new();
        seed(&root, false, false, false);
        let config = configured(&root);
        let (actor, reviewer) = profiles(&root, &config);
        let evaluator = evaluator_profile(&root, &actor, std::process::id() + 100_000, 2);
        let mut args = arguments(&root, false, "original", "refused");
        match defect {
            "new_request" => {
                let index = args.iter().position(|arg| arg == "--requests").unwrap();
                args[index + 1] = "7,9".into();
            }
            "accounting" => {
                let path = root.0.join("accounting.json");
                let text = fs::read_to_string(&path).unwrap();
                let wrong = text.replace("\"cost_per_stop\": 7", "\"cost_per_stop\": 8");
                assert_ne!(wrong, text);
                fs::write(path, wrong).unwrap();
            }
            "initial_graph" => {
                let path = root.0.join("initial-topology.json");
                let text = fs::read_to_string(&path).unwrap();
                let wrong = text.replacen("\"generation\": 1", "\"generation\": 2", 1);
                assert_ne!(wrong, text);
                fs::write(path, wrong).unwrap();
            }
            "crossed_pair" | "uncheckpointed_suffix" => {
                let (host, _) = FileOversight::open(&config.store, config.profile.clone()).unwrap();
                if defect == "crossed_pair" {
                    let mut bytes = Vec::new();
                    host.history_anchor()
                        .unwrap()
                        .write_to(&mut bytes, MAX_HISTORY_ANCHOR_BYTES)
                        .unwrap();
                    fs::write(root.0.join("crossed.anchor"), bytes).unwrap();
                    let path = root.0.join("guarded.json");
                    fs::write(
                        &path,
                        fs::read_to_string(&path)
                            .unwrap()
                            .replace("original.anchor", "crossed.anchor"),
                    )
                    .unwrap();
                }
                drop(host);
            }
            "shared_output" => {
                let path = root.0.join("historical-topology.json");
                fs::write(
                    &path,
                    fs::read_to_string(&path)
                        .unwrap()
                        .replace("refused-source.bin", "refused.anchor"),
                )
                .unwrap();
            }
            "missing_output" => {
                let path = root.0.join("historical-topology.json");
                let text = fs::read_to_string(&path).unwrap();
                let field = format!(
                    ",\"retain_checkpoint\":{:?}",
                    root.0.join("refused-source.bin")
                );
                assert!(text.contains(&field));
                fs::write(&path, text.replace(&field, "")).unwrap();
            }
            _ => unreachable!(),
        }
        let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
        let original = fs::read(root.0.join("original-source.bin")).unwrap();
        let staging = config.store.join("delivery.pending");
        fs::write(&staging, b"preexisting unacknowledged staging").unwrap();
        let result = crate::workflow::actor_service::tower::command_with_clock(&args, None, || {
            no_live_inputs(&root, &actor, &reviewer);
            assert!(!evaluator.socket_path().exists());
            if matches!(defect, "shared_output" | "missing_output") {
                panic!("incomplete output custody reached the clock");
            }
            ElapsedTick(1001)
        });
        assert!(result.is_err(), "{defect} acquired historical authority");
        assert_eq!(
            fs::read(config.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&staging).unwrap(),
            b"preexisting unacknowledged staging"
        );
        assert_eq!(
            fs::read(root.0.join("original-source.bin")).unwrap(),
            original
        );
        assert!(!root.0.join("refused.anchor").exists());
        assert!(!root.0.join("refused-source.bin").exists());
        assert!(!evaluator.socket_path().exists());
        assert!(!crate::workflow::control::socket_path(&reviewer, 7).exists());
    }
}

#[test]
fn historical_topology_partial_assessment_retires_under_stop_or_deadline_and_keeps_paired_work() {
    for stopping in [true, false] {
        let root = Directory::new();
        seed(&root, false, false, false);
        let config = configured(&root);
        let (actor, reviewer) = profiles(&root, &config);
        let accounting = settings();
        let before = observed(
            &root,
            &accounting,
            None,
            "original-source.bin",
            "original.anchor",
        );
        let old_source = saved(&root, "original-source.bin");
        let child = EvaluatorProcess::start(&root, "partial", 7);
        let evaluator = evaluator_profile(&root, &actor, child.pid(), 2);
        let args = arguments(&root, false, "original", "partial");
        let mut stop = None;
        crate::workflow::actor_service::tower::command_with_clock(&args, None, || {
            no_live_inputs(&root, &actor, &reviewer);
            if evaluator.socket_path().exists() && !root.0.join("history.ready").exists() {
                fs::write(root.0.join("history.ready"), b"original evaluator only").unwrap();
            }
            if root.0.join("partial.ready").exists() {
                if !stopping {
                    return ElapsedTick(u64::MAX);
                }
                if stop.is_none() {
                    stop = Some(stop_peer(&reviewer));
                }
            }
            crate::workflow::clock()
        })
        .unwrap();
        fs::write(
            root.0.join("history.finished"),
            b"all endpoint custody retired",
        )
        .unwrap();
        child.finish();
        if let Some(stop) = stop {
            stop.join().unwrap();
        }
        let after = observed(
            &root,
            &accounting,
            None,
            "partial-source.bin",
            "partial.anchor",
        );
        let new_source = saved(&root, "partial-source.bin");
        assert_eq!(after.credibility.report, before.credibility.report);
        assert_eq!(after.accounting, before.accounting);
        assert_eq!(
            after.credibility.journal.executions,
            before.credibility.journal.executions
        );
        assert_eq!(
            after.credibility.journal.control.ledger.charged,
            before.credibility.journal.control.ledger.charged
        );
        assert_eq!(after.credibility.journal.stop.is_some(), stopping);
        assert_eq!(new_source.work(), old_source.work());
        assert_eq!(new_source.last_operation(), old_source.last_operation());
        assert!(!new_source.available());
        assert!(root.0.join("partial.closed").exists());
        assert!(!root.0.join("history.case.json").exists());
        assert!(!root.0.join("history.receipt.json").exists());
        assert!(!evaluator.socket_path().exists());
    }
}
