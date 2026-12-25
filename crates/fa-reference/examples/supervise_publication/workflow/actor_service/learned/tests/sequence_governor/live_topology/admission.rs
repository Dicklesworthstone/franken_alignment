//! Every governed topology input is admitted before authority startup. The
//! selected successor and original governor must retain independent custody.
use super::super::super::super::forecast;
use super::*;

#[test]
fn governed_topology_rejects_prediction_unfunded_promotion_and_incomplete_recovery_before_assets() {
    for case in 0..4 {
        let root = Root::new();
        let (config, paths, entries, _) = topology_selected(&root);
        let (_, operator, _) = topology_settings(
            &root,
            &entries[0].actor,
            std::process::id().checked_add(10_000).unwrap(),
        );
        let mut args = topology_inputs(&root, &config, &paths, &entries, None);
        let expected = match case {
            0 => {
                forecast::install(&root, &paths[1], false, 60_000);
                "predeclared exact policy domain"
            }
            1 => {
                forecast::install(&root, &paths[2], true, 60_000);
                "predeclared exact policy domain"
            }
            2 => {
                let original = fs::read_to_string(&operator).unwrap();
                let full = "\"policy_promotion\":{\"queries\":2,\"max_replay_events\":4096,\"numerical_replay_events\":4096,";
                assert!(original.contains(full));
                fs::write(
                    operator,
                    original.replacen(
                        full,
                        "\"policy_promotion\":{\"queries\":2,\"max_replay_events\":4096,",
                        1,
                    ),
                )
                .unwrap();
                "explicit numerical replay budget"
            }
            3 => {
                let at = args
                    .iter()
                    .position(|arg| arg == "--campaign-profile")
                    .unwrap();
                args.drain(at..at + 2);
                args.extend([
                    "--continue-generation".into(),
                    "--history-anchor".into(),
                    root.0.join("not-yet-read.anchor").display().to_string(),
                ]);
                "explicit full effective policy and exact original campaign limits"
            }
            _ => unreachable!(),
        };
        fs::remove_file(root.0.join("weights.safetensors")).unwrap();
        fs::remove_file(root.0.join("native-roster.json")).unwrap();
        fs::remove_file(root.0.join("evidence.json")).unwrap();
        let error = resident::command_with_clock(&args, None, || {
            panic!("ineligible governed topology reached the original clock")
        })
        .unwrap_err();
        assert!(error.contains(expected), "case {case}: {error}");
        assert!(!config.store.exists());
        assert!(!root.0.join("final.anchor").exists());
        assert!(!root.0.join("source-1.bin").exists());
        quiescent(&root);
    }
}

#[test]
fn governor_topology_custody_rejects_path_and_inode_aliases_before_model_assets() {
    for hard_link in [false, true] {
        for inventory in [false, true] {
            let root = Root::new();
            let (config, paths, entries, _) = topology_selected(&root);
            let (governor_path, operator_path, _) = topology_settings(
                &root,
                &entries[0].actor,
                std::process::id().checked_add(10_000).unwrap(),
            );
            let selected =
                learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
            let governor = live_governor::Settings::read(&governor_path).unwrap();
            // This near-identical independently named selection is accepted.
            selected
                .settings
                .topology_control
                .as_ref()
                .unwrap()
                .prepare(&config, &[governor.socket.as_path()])
                .unwrap();
            let input = root.0.join(if inventory {
                "selected-inventory-2.json"
            } else {
                "selected-topology-2.json"
            });
            if hard_link {
                fs::hard_link(&input, &governor.socket).unwrap();
            } else {
                let original = fs::read_to_string(&governor_path).unwrap();
                let old = quote(governor.socket.to_str().unwrap());
                assert!(original.contains(&old));
                fs::write(
                    &governor_path,
                    original.replacen(&old, &quote(input.to_str().unwrap()), 1),
                )
                .unwrap();
            }
            let governor = live_governor::Settings::read(&governor_path).unwrap();
            let bytes = fs::read(&input).unwrap();
            // Frozen settings still recheck custody. An earlier successful
            // preparation cannot turn a new alias into an accepted source.
            let error = selected
                .settings
                .topology_control
                .as_ref()
                .unwrap()
                .prepare(&config, &[governor.socket.as_path()])
                .unwrap_err();
            assert!(error.contains("custody"), "{error}");
            let args = topology_inputs(&root, &config, &paths, &entries, None);
            fs::remove_file(root.0.join("weights.safetensors")).unwrap();
            fs::remove_file(root.0.join("native-roster.json")).unwrap();
            let error = resident::command_with_clock(&args, None, || {
                panic!("aliased successor reached authority startup")
            })
            .unwrap_err();
            assert!(
                error.contains("custody"),
                "hard_link={hard_link}, inventory={inventory}: {error}"
            );
            assert_eq!(fs::read(input).unwrap(), bytes);
            assert!(!config.store.exists());
            assert!(!root.0.join("source-1.bin").exists());
            assert!(!root.0.join("final.anchor").exists());
        }
    }
}

#[test]
fn later_governed_entries_retain_one_source_opportunity_and_check_each_endpoint() {
    let root = Root::new();
    let (config, _paths, mut entries, _) = topology_selected(&root);
    let (_, operator_path, _) = topology_settings(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let selected = learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let peers = fixture::peers(&root, &config);
    let missing = selected
        .check_governed(&config, &entries[0].loaded, &entries[0].actor, &peers, None)
        .unwrap_err();
    assert!(
        missing.contains("original independently selected topology source"),
        "{missing}"
    );
    topology::admit(
        &config,
        &mut entries[0].loaded,
        Some(&root.0.join("create-topology.json")),
        topology::Mode::Create,
    )
    .unwrap();
    selected
        .check_governed(&config, &entries[0].loaded, &entries[0].actor, &peers, None)
        .unwrap();
    for entry in &entries[1..] {
        selected
            .check_governed_resident_successor(&config, &entry.loaded, &entry.actor, &peers, None)
            .unwrap();
    }
    assert!(
        recovery::check_governed_recovery(&entries[0].loaded).is_err(),
        "a creation source without independent history cannot become recovered custody"
    );
    entries[2].actor.socket = root.0.join("selected-inventory-2.json");
    let collision = selected
        .check_governed_resident_successor(
            &config,
            &entries[2].loaded,
            &entries[2].actor,
            &peers,
            None,
        )
        .unwrap_err();
    assert!(collision.contains("custody"), "{collision}");
    assert!(!config.store.exists());
    quiescent(&root);
}

#[test]
fn direct_governed_runner_requires_independent_history_before_recovered_topology_control() {
    let root = Root::new();
    let (config, _paths, mut entries, _) = topology_selected(&root);
    let (governor_path, operator_path, _) = topology_settings(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let selected = learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let governor = live_governor::Settings::read(&governor_path).unwrap();
    let peers = fixture::peers(&root, &config);
    for entry in &mut entries {
        entry.loaded.expected_campaigns = Some(governor.campaign_requirement());
    }
    let store = config.store.clone();
    let result = resident::run_with_services(
        config,
        entries,
        &peers,
        true,
        None,
        None,
        Some(&selected),
        Some(&governor),
        || panic!("direct recovered topology reached the original clock"),
    );
    let Err(error) = result else {
        panic!("recovery acquired a new governed topology opportunity");
    };
    assert!(error.contains("independent history anchor"), "{error}");
    assert!(!store.exists());
    quiescent(&root);
}

#[test]
fn governed_predictive_topology_requires_the_declared_domain_and_original_unspent_prompt() {
    use crate::workflow::actor_service::learned::{generation, live_topology, prediction, refresh};

    for owned in [false, true] {
        let root = Root::new();
        let (mut config, _, mut entries, _) = topology_selected_for(&root, Some(owned));
        let (governor_path, operator_path, _) = topology_settings(
            &root,
            &entries[0].actor,
            std::process::id().checked_add(10_000).unwrap(),
        );
        let mut selected =
            learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
        let governor = live_governor::Settings::read(&governor_path).unwrap();
        let first = &mut entries[0];
        campaigns::admit_selected(&mut first.loaded, governor.campaign_requirement()).unwrap();
        first.loaded.anchor_output = Some(root.0.join("final.anchor"));
        topology::admit(
            &config,
            &mut first.loaded,
            Some(&root.0.join("create-topology.json")),
            topology::Mode::Create,
        )
        .unwrap();
        let peers = fixture::peers(&root, &config);
        selected
            .check_governed(&config, &first.loaded, &first.actor, &peers, None)
            .unwrap();
        selected
            .settings
            .topology_control
            .as_mut()
            .unwrap()
            .pause_after_sampled_draws = 1;
        let error = selected
            .check_governed(&config, &first.loaded, &first.actor, &peers, None)
            .unwrap_err();
        assert!(error.contains("unsampled prompt"), "{error}");
        selected
            .settings
            .topology_control
            .as_mut()
            .unwrap()
            .pause_after_sampled_draws = 0;
        first.loaded.expected_policy = Policy::new(2, vec![Predicate::PayloadAtMost(255)]).unwrap();
        let error = selected
            .check_governed(&config, &first.loaded, &first.actor, &peers, None)
            .unwrap_err();
        assert!(
            error.contains("exact bootstrap or effective policy"),
            "{error}"
        );
        first.loaded.expected_policy = config.profile.delivery.policy.clone();
        assert!(!config.store.exists());

        let limit = deadline();
        let mut control = Control::new(&config, first.loaded.request, None).unwrap();
        let (started, _governor) = topology::start_governed(
            &config,
            &first.loaded,
            false,
            &mut control,
            &limit,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
        let (host, _human, observer, _identity) = started.custody;
        let mut forecast = prediction::Session::new(first.loaded.request, observer.unwrap());
        let (_port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
        let mut driver = FileSupervisedDriver::new(supervisor);
        topology::attach(&mut driver, started.source).unwrap();
        topology::certify(&mut driver, &limit, &mut || ElapsedTick(1000)).unwrap();
        let mut numerical = generation::Session::new();
        for _ in 0..1024 {
            if driver
                .supervisor()
                .host()
                .unwrap()
                .learned_generation_inspection()
                .unwrap()
                .numerical
                .status
                == GenerationStatus::Generating
            {
                break;
            }
            refresh(&mut driver, &mut config, &limit, &mut || ElapsedTick(1000)).unwrap();
            numerical
                .advance_quantum(&mut driver.supervisor_mut().host_mut().unwrap())
                .unwrap();
        }
        let source_work = driver.topology().unwrap().source().work();
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        numerical.retain_for_control(&mut host).unwrap();
        let boundary = |host: &FileOversight| {
            live_topology::check_recovered_boundary(
                Some(&selected),
                host,
                LearnedTextRelease::Message,
                None,
            )
        };
        boundary(&host).unwrap();
        forecast.begin_message(&mut host).unwrap();
        for expired in [false, true] {
            if expired {
                let due = host.action_consistency_deadline().unwrap().unwrap();
                assert!(
                    forecast
                        .expire_forecast(&mut host, due, due.expires_at)
                        .unwrap()
                );
            }
            let original = fs::read(config.store.join("delivery.bin")).unwrap();
            let state = host.action_consistency_snapshot().unwrap();
            assert_eq!(state.coverage_lost, expired);
            assert_eq!(
                host.learned_generation_inspection()
                    .unwrap()
                    .numerical
                    .sampled_draws,
                0
            );
            // A newly issued session would have no local message. Its durable
            // predecessor still has the pending forecast or the expired coverage.
            let error = boundary(&host).unwrap_err();
            assert!(error.contains("before any forecast"), "{error}");
            assert_eq!(host.action_consistency_snapshot().unwrap(), state);
            assert_eq!(
                fs::read(config.store.join("delivery.bin")).unwrap(),
                original
            );
        }
        drop(host);
        assert_eq!(driver.topology().unwrap().source().work(), source_work);
        assert_eq!(cleanup(driver, 1000, 1), 0);
    }
}
