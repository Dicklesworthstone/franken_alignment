//! The new composition admits the complete resident plan once. Neither a later
//! actor nor unanchored recovery can replace its original checkpoint or governor.
use super::*;
use super::super::super::super::forecast;

#[test]
fn governed_reset_rejects_forecasts_unfunded_promotion_and_unpinned_recovery_before_assets() {
    for case in 0..4 {
        let root = Root::new();
        let (config, paths, entries) = reset_selected(&root);
        let (_, operator, _) = reset_settings(&root, &entries[0].actor,
            std::process::id().checked_add(10_000).unwrap());
        let mut args = reset_inputs(&root, &config, &paths, &entries, None);
        let expected = match case {
            0 => {
                forecast::install(&root, &paths[1], false, 60_000);
                "predeclared exact policy domain"
            }
            1 => {
                // Prompt-audit forecasts are valid without governance, but
                // cannot be rebound to a subsequently promoted policy here.
                forecast::install_restart(&root, &paths[2], 60_000);
                "predeclared exact policy domain"
            }
            2 => {
                let original = fs::read_to_string(&operator).unwrap();
                let full = "\"policy_promotion\":{\"queries\":2,\"max_replay_events\":4096,\"numerical_replay_events\":4096,";
                assert!(original.contains(full));
                fs::write(operator, original.replacen(full,
                    "\"policy_promotion\":{\"queries\":2,\"max_replay_events\":4096,", 1)).unwrap();
                "explicit numerical replay budget"
            }
            3 => {
                let at = args.iter().position(|arg| arg == "--campaign-profile").unwrap();
                args.drain(at..at + 2);
                args.extend(["--continue-generation".into(), "--history-anchor".into(),
                    root.0.join("not-yet-read.anchor").display().to_string()]);
                "explicit full effective policy and exact original campaign limits"
            }
            _ => unreachable!(),
        };
        fs::remove_file(root.0.join("weights.safetensors")).unwrap();
        fs::remove_file(root.0.join("native-roster.json")).unwrap();
        fs::remove_file(root.0.join("evidence.json")).unwrap();
        let error = resident::command_with_clock(&args, None,
            || panic!("ineligible governed reset reached the original clock")).unwrap_err();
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
    let (_, operator, _) = reset_settings(&root, &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap());
    let selected = learned_operator::Selection::read_governed(&operator, GENERATION).unwrap();
    let peers = fixture::peers(&root, &config);
    let missing = selected.check_governed(&config, &entries[0].loaded,
        &entries[0].actor, &peers, None).unwrap_err();
    assert!(missing.contains("original first Message"), "{missing}");
    entries[0].loaded.checkpoint_on_generation = Some(checkpoint_selection());
    selected.check_governed(&config, &entries[0].loaded, &entries[0].actor, &peers, None).unwrap();
    for entry in &entries[1..] {
        selected.check_governed_resident_successor(&config, &entry.loaded,
            &entry.actor, &peers, None).unwrap();
    }
    entries[2].loaded.checkpoint_on_generation = Some(checkpoint_selection());
    let repeated = selected.check_governed_resident_successor(&config, &entries[2].loaded,
        &entries[2].actor, &peers, None).unwrap_err();
    assert!(repeated.contains("another live reset opportunity"), "{repeated}");
    entries[2].loaded.checkpoint_on_generation = None;
    entries[2].actor.socket = selected.settings.socket.clone();
    assert!(selected.check_governed_resident_successor(&config, &entries[2].loaded,
        &entries[2].actor, &peers, None).is_err());
    entries[0].loaded.checkpoint_on_generation = Some(
        super::super::super::super::super::checkpoint_on_generation::Selection::decode(
            br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"2","expected_position":"2","expected_sampled_draws":"0"}"#,
        ).unwrap(),
    );
    let foreign = selected.check_governed(&config, &entries[0].loaded,
        &entries[0].actor, &peers, None).unwrap_err();
    assert!(foreign.contains("explicitly selected original checkpoint"), "{foreign}");
    assert!(!config.store.exists());
    quiescent(&root);
}

#[test]
fn direct_governed_reset_recovery_requires_its_independently_retained_history() {
    let root = Root::new();
    let (config, _paths, mut entries) = reset_selected(&root);
    let (governor, operator, _) = reset_settings(&root, &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap());
    let selected = learned_operator::Selection::read_governed(&operator, GENERATION).unwrap();
    let governor = live_governor::Settings::read(&governor).unwrap();
    let peers = fixture::peers(&root, &config);
    entries[0].loaded.checkpoint_on_generation = Some(checkpoint_selection());
    for entry in &mut entries {
        entry.loaded.expected_campaigns = Some(governor.campaign_requirement());
    }
    let store = config.store.clone();
    let result = resident::run_with_services(config, entries, &peers, true, None, None,
        Some(&selected), Some(&governor),
        || panic!("direct recovered reset reached the original clock"));
    let Err(error) = result else { panic!("unanchored recovery acquired a governed reset opportunity"); };
    assert!(error.contains("independent history anchor"), "{error}");
    assert!(!store.exists());
    quiescent(&root);
}
