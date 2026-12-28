use super::*;

fn before_clock(args: &[String]) -> String {
    let mut output = Vec::new();
    let error = profile::command_with_clock(
        args,
        None,
        || panic!("unadmitted topology control sampled a clock or acquired an owner"),
        &mut output,
    )
    .unwrap_err();
    assert!(output.is_empty());
    error
}

#[test]
fn independent_control_does_not_select_unrelated_mutations_or_alias_later_numerical_inputs() {
    // Each refusal names what is missing for the change that was asked for.
    for (field, authority, missing) in [
        (
            "policy_promotion",
            "promote_approved_policy",
            "requires a separately selected governor",
        ),
        (
            "credibility_promotion",
            "promote_qualified_credibility",
            "requires independently selected joint accounting and evaluator profiles",
        ),
    ] {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let _custody = selection(&root, &config, Mode::Create, true);
        let path = operator_profile(&root, &entries[0].actor, 0, 2);
        let original = fs::read_to_string(&path).unwrap();
        let paid = format!(
            r#"{{"{field}":{{"queries":1,"max_replay_events":1024,"numerical_replay_events":1024,"authority":"{authority}"}},"#
        );
        fs::write(&path, original.replacen('{', &paid, 1)).unwrap();
        Settings::read(&path).unwrap(); // The rejection must not be a malformed grant.
        let args = command_arguments(&root, &config, &entries, Mode::Create, 0);
        fs::remove_file(root.0.join("recipe-91.json")).unwrap();
        let error = before_clock(&args);
        assert!(error.contains(missing), "{field}: {error}");
        fs::write(&path, original).unwrap();
        let valid = operator::Selection::read_mediated(&path, 41).unwrap();
        assert!(valid.is_topology_control() && !valid.is_governed());
        assert!(
            valid
                .settings
                .check_governed_generated_topology_operator()
                .is_err()
        );
        let control = before_clock(&args);
        assert!(
            control.contains("No such file") || control.contains("not found"),
            "{control}"
        );
        assert!(!config.store.exists());
        assert!(!root.0.join("operator.sock").exists());
        assert!(!root.0.join("history-1").exists());
        assert!(!root.0.join("source-1").exists());
        closed(
            &entries
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }

    for later_profile in [true, false] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        exact::select(&root, &mut entries, 1);
        let _custody = selection(&root, &config, Mode::Create, true);
        operator_profile(&root, &entries[0].actor, 0, 2);
        let args = command_arguments(&root, &config, &entries, Mode::Create, 1);
        let source_bytes = fs::read(root.0.join("selected-graph.json")).unwrap();
        let path = if later_profile {
            root.0.join("sequence.json")
        } else {
            root.0.join("recipe-91.json")
        };
        let original = fs::read_to_string(&path).unwrap();
        if later_profile {
            fs::write(
                &path,
                original.replace("precheck-93.json", "selected-graph.json"),
            )
            .unwrap();
            fs::remove_file(root.0.join("recipe-91.json")).unwrap();
        } else {
            // A different filename still reaches the selected successor inode.
            fs::hard_link(
                root.0.join("selected-graph.json"),
                root.0.join("aliased-weights"),
            )
            .unwrap();
            fs::write(
                &path,
                original.replace("model.safetensors", "aliased-weights"),
            )
            .unwrap();
        }
        let error = before_clock(&args);
        assert!(
            error.contains("topology successor input aliases"),
            "{error}"
        );
        assert_eq!(
            fs::read(root.0.join("selected-graph.json")).unwrap(),
            source_bytes
        );
        fs::write(&path, original).unwrap();
        if !later_profile {
            fs::remove_file(root.0.join("recipe-91.json")).unwrap();
        }
        let control = before_clock(&args);
        assert!(
            control.contains("No such file") || control.contains("not found"),
            "{control}"
        );
        assert!(!config.store.exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(
            &entries
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}

#[test]
fn independent_topology_control_admits_only_separately_funded_request_controls() {
    for (field, authority) in [
        ("resolution", "reconcile_existing_receipts"),
        ("cancellation", "cancel_undispatched_requests"),
        ("abandonment", "abandon_unknown_requests"),
        ("narrowing", "narrow_original_targets"),
    ] {
        for paid in [false, true] {
            check_request_control_funding(field, authority, paid);
        }
    }
}

fn check_request_control_funding(field: &str, authority: &str, paid: bool) {
    let root = Root::new();
    let (mut config, entries, peers) = selected(&root, true);
    config.profile.delivery.total = 4096;
    let mut custody = selection(&root, &config, Mode::Create, true);
    let path = operator_profile(&root, &entries[0].actor, 0, 2);
    let original = fs::read_to_string(&path).unwrap();
    let numerical = if paid {
        r#", "numerical_replay_events":1024"#
    } else {
        ""
    };
    let grant = format!(
        r#"{{"{field}":{{"queries":1,"operations":1,
        "max_replay_events":1024,"authority":"{authority}"{numerical}}},"#
    );
    fs::write(&path, original.replacen('{', &grant, 1)).unwrap();
    Settings::read(&path).unwrap();
    let source_work = config.source.status();
    let source_bytes = fs::read(config.source.path()).unwrap();
    let admission = custody.select_operator(&config, &path, 41);
    if paid {
        admission.unwrap();
        let selected = operator::Selection::read_mediated(&path, 41).unwrap();
        assert!(selected.is_topology_control() && !selected.is_governed());
        let numerical = match field {
            "resolution" => {
                selected
                    .settings
                    .resolution
                    .as_ref()
                    .unwrap()
                    .numerical_replay_events
            }
            "cancellation" => {
                selected
                    .settings
                    .cancellation
                    .as_ref()
                    .unwrap()
                    .numerical_replay_events
            }
            "abandonment" => {
                selected
                    .settings
                    .abandonment
                    .as_ref()
                    .unwrap()
                    .numerical_replay_events
            }
            "narrowing" => {
                selected
                    .settings
                    .narrowing
                    .as_ref()
                    .unwrap()
                    .numerical_replay_events
            }
            _ => unreachable!("only original request control grants are selected"),
        };
        assert_eq!(numerical, Some(1024));
        custody
            .check_actor(&config, &entries[0].actor, &peers, Mode::Create, None)
            .unwrap();
        custody
            .check_control_selection(Mode::Create, entries[0].release)
            .unwrap();
    } else {
        let error = admission.unwrap_err();
        assert!(
            error.contains("explicit numerical replay budget"),
            "{error}"
        );
    }
    let args = command_arguments(&root, &config, &entries, Mode::Create, 0);
    fs::remove_file(root.0.join("recipe-91.json")).unwrap();
    let error = before_clock(&args);
    if paid {
        // Both independently funded grants passed complete admission; the
        // first missing original recipe is now the actual blocker.
        assert!(
            error.contains("No such file") || error.contains("not found"),
            "{error}"
        );
    } else {
        assert!(
            error.contains("explicit numerical replay budget"),
            "{error}"
        );
    }
    assert_eq!(config.source.status(), source_work);
    assert_eq!(fs::read(config.source.path()).unwrap(), source_bytes);
    assert!(!config.store.exists());
    assert!(!root.0.join("operator.sock").exists());
    assert!(!root.0.join("history-1").exists());
    assert!(!root.0.join("source-1").exists());
    closed(
        &entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>(),
        &peers,
    );
}

#[test]
fn independent_control_requires_its_original_quiet_first_message_before_any_recipe_read() {
    {
        let root = Root::new();
        let (mut config, entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let _custody = selection(&root, &config, Mode::Create, true);
        let path = operator_profile(&root, &entries[0].actor, 1, 2);
        let args = command_arguments(&root, &config, &entries, Mode::Create, 0);
        fs::remove_file(root.0.join("recipe-91.json")).unwrap();
        let error = before_clock(&args);
        assert!(error.contains("draw zero"), "{error}");
        let selected = fs::read_to_string(&path).unwrap();
        fs::write(
            &path,
            selected.replace(
                "\"pause_after_sampled_draws\":1",
                "\"pause_after_sampled_draws\":0",
            ),
        )
        .unwrap();
        let control = before_clock(&args);
        assert!(
            control.contains("No such file") || control.contains("not found"),
            "{control}"
        );
        assert!(!config.store.exists());
        closed(
            &entries
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }

    for finish in [true, false] {
        let root = Root::new();
        let (reader, peers, mut entries, _) = recovery::prefix(&root);
        let original = reader.publication();
        let journal = fs::read(reader.store.join("delivery.bin")).unwrap();
        let source = checkpoint(&root, 1);
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        if finish {
            entries.truncate(1);
            entries[0].release = Release::Finish;
            entries[0].inputs.generation = 8;
        }
        let mode = if finish {
            Mode::AfterMessage(REQUESTS[1])
        } else {
            Mode::ContinueGeneration
        };
        let _custody = selection(&root, &config, mode, true);
        operator_profile(
            &root,
            &entries[0].actor,
            reader.progress(8).numerical.numerical.sampled_draws,
            3,
        );
        let args = command_arguments(
            &root,
            &config,
            &entries,
            mode,
            source.minimum().authority_epoch + 3,
        );
        fs::remove_file(root.0.join("recipe-93.json")).unwrap();
        let error = before_clock(&args);
        assert!(
            error.contains("first explicitly selected Message"),
            "{error}"
        );
        assert_eq!(reader.publication(), original);
        assert_eq!(
            fs::read(reader.store.join("delivery.bin")).unwrap(),
            journal
        );
        assert!(!root.0.join("history-2").exists());
        assert!(!root.0.join("source-2").exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(
            &entries
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>(),
            &peers,
        );
    }
}
