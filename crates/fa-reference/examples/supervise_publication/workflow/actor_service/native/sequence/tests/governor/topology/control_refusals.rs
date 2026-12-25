//! The one native source opportunity cannot migrate to an unselected recovery
//! or release frontier, or a future actor/model input. These checks run
//! through the same resident admission paths before the original clock.
use super::control::selected_control;
use super::recovery::command_arguments;
use super::*;
use crate::workflow::actor_service::native::sequence::live_topology;

fn declarations(selected: &operator::Selection) -> Vec<(PathBuf, Vec<u8>)> {
    selected
        .settings
        .topology_control
        .as_ref()
        .unwrap()
        .input_paths()
        .into_iter()
        .map(|path| (path.to_path_buf(), fs::read(path).unwrap()))
        .collect()
}

fn untouched(
    root: &Root,
    store: &Path,
    profiles: &[Profile],
    peers: &PeerProfile,
    output: &[u8],
    declarations: &[(PathBuf, Vec<u8>)],
) {
    assert!(output.is_empty());
    assert!(!store.exists());
    for path in ["governor.sock", "operator.sock", "history-1", "source-1"] {
        assert!(!root.0.join(path).exists(), "unexpected custody: {path}");
    }
    for (path, bytes) in declarations {
        assert_eq!(&fs::read(path).unwrap(), bytes);
    }
    closed(profiles, peers);
}

#[test]
fn native_topology_control_requires_selected_first_message_and_original_governed_source_before_clock()
 {
    for refused in 0..6 {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let (custody, governor, mut operator) = selected_control(&root, &config, &entries[0].actor);
        // This exact finite selection is admitted at its intended frontier.
        live_topology::check_selection(Mode::Create, Release::Message, true, Some(&operator), true)
            .unwrap();
        live_topology::check_selection(
            Mode::AfterMessage(REQUESTS[0]),
            Release::Message,
            true,
            Some(&operator),
            true,
        )
        .unwrap();
        if refused == 5 {
            operator
                .settings
                .topology_control
                .as_mut()
                .unwrap()
                .pause_after_sampled_draws = 1;
        }
        let frozen = declarations(&operator);
        let evidence_path = config.source.path().to_path_buf();
        let evidence = fs::read(&evidence_path).unwrap();
        let store = config.store.clone();
        let mode = match refused {
            1 => Mode::AfterMessage(0),
            2 => Mode::ContinueGeneration,
            _ => Mode::Create,
        };
        if refused == 3 {
            entries[0].release = Release::Finish;
        }
        let mut retention = if refused == 0 {
            anchors::Retention::new(None)
        } else {
            custody.retention(&config).unwrap()
        };
        let mut output = Vec::new();
        let error = run_retained(
            config,
            entries,
            &peers,
            None,
            (mode, Some(&operator)),
            None,
            None,
            (refused != 4).then_some(&governor),
            None,
            None,
            &mut retention,
            || panic!("ineligible native source opportunity sampled the clock"),
            &mut output,
        )
        .unwrap_err();
        assert!(error.contains("topology"), "context {refused}: {error}");
        assert_eq!(fs::read(evidence_path).unwrap(), evidence);
        untouched(&root, &store, &profiles, &peers, &output, &frozen);
    }
}

#[test]
fn resident_topology_control_cannot_enter_the_single_request_owner_before_clock() {
    let root = Root::new();
    let (mut config, mut entries, peers) = selected(&root, true);
    config.profile.delivery.total = 4096;
    let profiles = entries
        .iter()
        .map(|entry| entry.actor.clone())
        .collect::<Vec<_>>();
    let (_custody, _governor, operator) = selected_control(&root, &config, &entries[0].actor);
    live_topology::check_selection(Mode::Create, Release::Message, true, Some(&operator), true)
        .unwrap();
    operator.check(&config, &entries[0].actor, &peers).unwrap();
    let frozen = declarations(&operator);
    let store = config.store.clone();
    let evidence_path = config.source.path().to_path_buf();
    let evidence = fs::read(&evidence_path).unwrap();
    let Entry { actor, inputs, .. } = entries.remove(0);
    let mut output = Vec::new();
    // The CLI cannot select this resident-only variant for a single request.
    // An already admitted direct selection must still fail before new custody.
    let error = crate::workflow::actor_service::native::serve_lifecycle_selected(
        config,
        &actor,
        &peers,
        inputs,
        (false, None, None, finish::Intent::Existing),
        Some(&operator),
        || panic!("resident topology grant reached a single-request owner clock"),
        &mut output,
    )
    .unwrap_err();
    assert!(error.contains("governed resident Message"), "{error}");
    assert_eq!(fs::read(evidence_path).unwrap(), evidence);
    untouched(&root, &store, &profiles, &peers, &output, &frozen);
}

#[test]
fn native_topology_control_reserves_successor_inputs_against_every_future_actor_endpoint() {
    for through_command in [false, true] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let (custody, governor, operator) = selected_control(&root, &config, &entries[0].actor);
        let frozen = declarations(&operator);
        let store = config.store.clone();
        let mut output = Vec::new();
        let error = if through_command {
            let args = command_arguments(&root, &config, &entries, Mode::Create, 0);
            let (admitted, _) = profile::load_selected_services(
                Path::new(&args[2]),
                &config,
                &peers,
                Mode::Create,
                Some(&operator),
                None,
                None,
                Some(&governor),
                None,
                None,
                &[],
                Some(&custody),
            )
            .unwrap();
            assert_eq!(admitted.len(), entries.len());
            let actor_path = root.0.join(format!("actor-{}.json", REQUESTS[2]));
            let original = fs::read_to_string(&actor_path).unwrap();
            let previous = entries[2].actor.socket.to_str().unwrap();
            assert!(original.contains(previous));
            fs::write(
                actor_path,
                original.replace(previous, frozen[1].0.to_str().unwrap()),
            )
            .unwrap();
            // The future endpoint is checked before even the first model load.
            fs::remove_file(root.0.join("model.safetensors")).unwrap();
            profile::command_with_clock(
                &args,
                None,
                || panic!("aliased future actor sampled the original clock"),
                &mut output,
            )
            .unwrap_err()
        } else {
            for entry in &entries {
                custody
                    .check_actor(&config, &entry.actor, &peers, Mode::Create, None)
                    .unwrap();
            }
            entries[2].actor.socket = frozen[1].0.clone();
            mediated::run(
                config,
                entries,
                &peers,
                None,
                Mode::Create,
                &custody,
                || panic!("aliased future actor sampled the original clock"),
                &mut output,
            )
            .unwrap_err()
        };
        assert!(
            error.contains("custody"),
            "through_command={through_command}: {error}"
        );
        untouched(&root, &store, &profiles, &peers, &output, &frozen);
    }
}

#[test]
fn native_topology_control_rejects_later_model_asset_path_and_inode_aliases_before_reading_them() {
    for hard_link in [false, true] {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let (custody, governor, operator) = selected_control(&root, &config, &entries[0].actor);
        let frozen = declarations(&operator);
        let store = config.store.clone();
        let args = command_arguments(&root, &config, &entries, Mode::Create, 0);
        let (admitted, _) = profile::load_selected_services(
            Path::new(&args[2]),
            &config,
            &peers,
            Mode::Create,
            Some(&operator),
            None,
            None,
            Some(&governor),
            None,
            None,
            &[],
            Some(&custody),
        )
        .unwrap();
        assert_eq!(admitted.len(), entries.len());
        let target = if hard_link {
            let alias = root.0.join("later-monitor.json");
            fs::hard_link(&frozen[0].0, &alias).unwrap();
            alias
        } else {
            frozen[0].0.clone()
        };
        let recipe_path = root.0.join(format!("recipe-{}.json", REQUESTS[2]));
        let original = fs::read_to_string(&recipe_path).unwrap();
        let monitor = r#""monitor":"monitor.json""#;
        assert!(original.contains(monitor));
        fs::write(
            recipe_path,
            original.replace(monitor, &format!(r#""monitor":"{}""#, target.display())),
        )
        .unwrap();
        let mut output = Vec::new();
        let error = profile::command_with_clock(
            &args,
            None,
            || panic!("aliased later numerical asset sampled the original clock"),
            &mut output,
        )
        .unwrap_err();
        // A topology declaration cannot be misdiagnosed as a malformed monitor:
        // the source contract owns these bytes before the recipe reads them.
        assert!(error.contains("custody"), "hard_link={hard_link}: {error}");
        assert_eq!(fs::read(target).unwrap(), frozen[0].1);
        untouched(&root, &store, &profiles, &peers, &output, &frozen);
    }
}

#[test]
fn native_topology_control_reserves_evaluator_contract_inodes_selected_before_governance() {
    use super::super::super::andon_tests::peer_profile;
    use crate::workflow::actor_service::native::evaluation as native_evaluation;
    use std::os::unix::fs::MetadataExt;

    for hard_link in [false, true] {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let profiles = entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>();
        let (_, governor, operator) = selected_control(&root, &config, &entries[0].actor);
        let mut custody = mediation::selection(&root, &config, Mode::Create, true);
        let accounting = root.0.join("andon.json");
        let evaluator = root.0.join("evaluator.json");
        fs::write(
            &accounting,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/fixtures/native_andon_operator.json"
            )),
        )
        .unwrap();
        fs::write(
            &evaluator,
            peer_profile(
                &root,
                &entries[0].actor,
                std::process::id().checked_add(20_000).unwrap(),
                4,
            ),
        )
        .unwrap();
        custody
            .select_evaluation(
                &config,
                native_evaluation::Options::live(accounting.clone(), evaluator, None),
            )
            .unwrap();
        custody
            .check_actor(&config, &entries[0].actor, &peers, Mode::Create, None)
            .unwrap();

        // Evaluation already owns its frozen configuration. Later source
        // selection must still respect that contract's original inode, even
        // when its on-disk bytes now describe a valid topology successor.
        let successor = root.0.join("selected-topology-2.json");
        fs::write(&accounting, mediation::graph(2)).unwrap();
        if hard_link {
            fs::remove_file(&successor).unwrap();
            fs::hard_link(&accounting, &successor).unwrap();
        }
        assert_eq!(
            fs::read(&accounting).unwrap(),
            fs::read(&successor).unwrap()
        );
        let left = fs::metadata(&accounting).unwrap();
        let right = fs::metadata(&successor).unwrap();
        assert_eq!(
            (left.dev(), left.ino()) == (right.dev(), right.ino()),
            hard_link
        );
        custody
            .select_governance(
                &config,
                mediated::GovernancePaths {
                    governor: root.0.join("governor.json"),
                    operator: root.0.join("operator.json"),
                    generation: GENERATION,
                    requirements: None,
                },
            )
            .unwrap();
        let frozen = declarations(&operator);
        let store = config.store.clone();
        let mut output = Vec::new();
        if hard_link {
            let error = mediated::run(
                config,
                entries,
                &peers,
                None,
                Mode::Create,
                &custody,
                || panic!("aliased original evaluator contract reached the owner clock"),
                &mut output,
            )
            .unwrap_err();
            assert!(error.contains("custody"), "{error}");
        } else {
            // The same ordering, bytes and independent roles admit the entire
            // resident manifest when the source owns a different inode.
            let args = command_arguments(&root, &config, &entries, Mode::Create, 0);
            let (admitted, _) = profile::load_selected_services(
                Path::new(&args[2]),
                &config,
                &peers,
                Mode::Create,
                Some(&operator),
                None,
                None,
                Some(&governor),
                None,
                None,
                &[],
                Some(&custody),
            )
            .unwrap();
            assert_eq!(admitted.len(), entries.len());
        }
        assert_eq!(
            fs::read(accounting).unwrap(),
            mediation::graph(2).as_bytes()
        );
        assert!(!root.0.join("evaluator.sock").exists());
        untouched(&root, &store, &profiles, &peers, &output, &frozen);
    }
}
