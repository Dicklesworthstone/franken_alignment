//! The new composition admits the complete resident plan once. Neither a later
//! actor nor unanchored recovery can replace its original checkpoint or governor.
use super::super::super::super::forecast;
use super::*;

#[test]
fn governed_reset_rejects_forecasts_unfunded_promotion_and_unpinned_recovery_before_assets() {
    for case in 0..4 {
        let root = Root::new();
        let (config, paths, entries) = reset_selected(&root);
        let (_, operator, _) = reset_settings(
            &root,
            &entries[0].actor,
            std::process::id().checked_add(10_000).unwrap(),
        );
        let mut args = reset_inputs(&root, &config, &paths, &entries, None);
        let expected = match case {
            0 => {
                forecast::install(&root, &paths[1], false, 60_000);
                "predeclared exact policy domain"
            }
            1 => {
                // This legacy prompt-audit artifact has no predeclared policy
                // domain and still cannot acquire governance through reset.
                forecast::install_restart(&root, &paths[2], 60_000);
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
            panic!("ineligible governed reset reached the original clock")
        })
        .unwrap_err();
        assert!(error.contains(expected), "case {case}: {error}");
        assert!(!config.store.exists());
        assert!(!root.0.join("final.anchor").exists());
        quiescent(&root);
    }
}

#[test]
fn governed_reset_requires_only_the_first_capture_and_checks_every_successor_custody() {
    let root = Root::new();
    let (config, _paths, mut entries) = reset_selected(&root);
    let (_, operator, _) = reset_settings(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let selected = learned_operator::Selection::read_governed(&operator, GENERATION).unwrap();
    let peers = fixture::peers(&root, &config);
    let missing = selected
        .check_governed(&config, &entries[0].loaded, &entries[0].actor, &peers, None)
        .unwrap_err();
    assert!(missing.contains("original first Message"), "{missing}");
    entries[0].loaded.checkpoint_on_generation = Some(checkpoint_selection());
    selected
        .check_governed(&config, &entries[0].loaded, &entries[0].actor, &peers, None)
        .unwrap();
    for entry in &entries[1..] {
        selected
            .check_governed_resident_successor(&config, &entry.loaded, &entry.actor, &peers, None)
            .unwrap();
    }
    entries[2].loaded.checkpoint_on_generation = Some(checkpoint_selection());
    let repeated = selected
        .check_governed_resident_successor(
            &config,
            &entries[2].loaded,
            &entries[2].actor,
            &peers,
            None,
        )
        .unwrap_err();
    assert!(
        repeated.contains("another live reset opportunity"),
        "{repeated}"
    );
    entries[2].loaded.checkpoint_on_generation = None;
    entries[2].actor.socket = selected.settings.socket.clone();
    assert!(
        selected
            .check_governed_resident_successor(
                &config,
                &entries[2].loaded,
                &entries[2].actor,
                &peers,
                None
            )
            .is_err()
    );
    entries[0].loaded.checkpoint_on_generation = Some(
        super::super::super::super::super::checkpoint_on_generation::Selection::decode(
            br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"2","expected_position":"2","expected_sampled_draws":"0"}"#,
        ).unwrap(),
    );
    let foreign = selected
        .check_governed(&config, &entries[0].loaded, &entries[0].actor, &peers, None)
        .unwrap_err();
    assert!(
        foreign.contains("explicitly selected original checkpoint"),
        "{foreign}"
    );
    assert!(!config.store.exists());
    quiescent(&root);
}

#[test]
fn direct_governed_reset_recovery_requires_its_independently_retained_history() {
    let root = Root::new();
    let (config, _paths, mut entries) = reset_selected(&root);
    let (governor, operator, _) = reset_settings(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let selected = learned_operator::Selection::read_governed(&operator, GENERATION).unwrap();
    let governor = live_governor::Settings::read(&governor).unwrap();
    let peers = fixture::peers(&root, &config);
    entries[0].loaded.checkpoint_on_generation = Some(checkpoint_selection());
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
        || panic!("direct recovered reset reached the original clock"),
    );
    let Err(error) = result else {
        panic!("unanchored recovery acquired a governed reset opportunity");
    };
    assert!(error.contains("independent history anchor"), "{error}");
    assert!(!store.exists());
    quiescent(&root);
}

#[test]
fn governed_owned_prompt_reset_requires_exact_policies_and_the_original_unsampled_opportunity() {
    let root = Root::new();
    let (config, paths, entries) = predictive_reset_selected(&root);
    let governor_pid = std::process::id().checked_add(10_000).unwrap();
    let (_, operator_path, _) = predictive_reset_settings(&root, &entries[0].actor, governor_pid);
    let selected = learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let peers = fixture::peers(&root, &config);
    let forecast = root.0.join("forecast.json");
    let original = fs::read_to_string(&forecast).unwrap();

    for (index, entry) in entries.iter().enumerate() {
        let check = |loaded: &Loaded| {
            if index == 0 {
                selected.check_governed(&config, loaded, &entry.actor, &peers, None)
            } else {
                selected.check_governed_resident_successor(
                    &config,
                    loaded,
                    &entry.actor,
                    &peers,
                    None,
                )
            }
        };
        let load = || {
            let mut loaded = recipe::load(&paths[index], &config, true).unwrap();
            if index == 0 {
                loaded.checkpoint_on_generation = Some(checkpoint_selection());
            }
            loaded
        };
        let mut loaded = load();
        check(&loaded).unwrap();

        // The generation label alone does not admit a different policy.
        loaded.expected_policy = Policy::new(2, vec![Predicate::PayloadAtMost(255)]).unwrap();
        assert!(check(&loaded).is_err());

        let mut no_domain = original.clone();
        let start = no_domain.find(",\"policy_domain\":").unwrap();
        let end = no_domain.find(",\"model_identity\":").unwrap();
        assert!(start < end);
        no_domain.replace_range(start..end, ",\"policy_domain\":null");
        fs::write(&forecast, no_domain).unwrap();
        let error = check(&load()).unwrap_err();
        assert!(error.contains("predeclared exact policy domain"), "{error}");

        fs::write(
            &forecast,
            original.replacen(
                "\"reset\":\"owned_prompt_audit\"",
                "\"reset\":\"disabled\"",
                1,
            ),
        )
        .unwrap();
        let error = check(&load()).unwrap_err();
        assert!(
            error.contains("original owned prompt-audit recipe"),
            "{error}"
        );

        fs::write(&forecast, &original).unwrap();
        check(&load()).unwrap(); // A refusal cannot poison the permitted recipe.
    }

    // A different operator pause cannot legitimize sampling before reset.
    let (_, late_path, _) = reset_settings(&root, &entries[0].actor, governor_pid);
    let late = learned_operator::Selection::read_governed(&late_path, GENERATION).unwrap();
    let mut first = recipe::load(&paths[0], &config, true).unwrap();
    first.checkpoint_on_generation = Some(checkpoint_selection());
    let error = late
        .check_governed(&config, &first, &entries[0].actor, &peers, None)
        .unwrap_err();
    assert!(error.contains("original unsampled prompt"), "{error}");
    let mut successor = recipe::load(&paths[1], &config, true).unwrap();
    successor.checkpoint_on_generation = Some(checkpoint_selection());
    let error = selected
        .check_governed_resident_successor(&config, &successor, &entries[1].actor, &peers, None)
        .unwrap_err();
    assert!(error.contains("another live reset opportunity"), "{error}");
    assert!(!config.store.exists());
    quiescent(&root);
}

#[test]
fn an_exact_policy_domain_does_not_enable_raw_forecast_reset() {
    let root = Root::new();
    let (config, paths, entries) = selected(&root, Some(false), Some(3));
    let forecast = root.0.join("forecast.json");
    let original = fs::read_to_string(&forecast).unwrap();
    fs::write(forecast, declared_forecast(&original, 256)).unwrap();
    let (_, operator_path, _) = predictive_reset_settings(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    let selected = learned_operator::Selection::read_governed(&operator_path, GENERATION).unwrap();
    let peers = fixture::peers(&root, &config);
    for (index, entry) in entries.iter().enumerate() {
        let mut loaded = recipe::load(&paths[index], &config, true).unwrap();
        let error = if index == 0 {
            loaded.checkpoint_on_generation = Some(checkpoint_selection());
            selected.check_governed(&config, &loaded, &entry.actor, &peers, None)
        } else {
            selected.check_governed_resident_successor(&config, &loaded, &entry.actor, &peers, None)
        }
        .unwrap_err();
        assert!(
            error.contains("original owned prompt-audit recipe"),
            "{error}"
        );
    }
    assert!(!config.store.exists());
    quiescent(&root);
}
