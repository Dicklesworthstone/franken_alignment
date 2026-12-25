//! A retained, originally held Message outlives a direct policy replacement.
use super::*;

#[test]
fn historical_evaluator_labels_the_original_topology_case_under_a_replaced_policy() {
    for valid in [false, true] {
        let root = Root::new();
        let (mut config, native) = topology_tests::replaced_policy_history(&root, true, true);
        let before = FileOversight::read_decoder_text_progress(
            &config.store,
            &config.profile,
            &native.decoder,
            &native.tokenizer,
            native.generation,
        )
        .unwrap();
        let original_pair = topology_tests::checkpoint(&root, 1);
        config.programs.clear();
        let original = Original {
            config,
            native,
            accounting: root.0.join("andon.json"),
            anchor: root.0.join("history-1.bin"),
            before: before.publication.clone(),
        };
        let mut child = valid.then(|| pending_peer(&root, false));
        let pid = child
            .as_ref()
            .map_or(std::process::id() + 100_000, |peer| peer.0.id());
        let mut args = historical_args(&root, &original, pid, false);
        replace_output(&mut args, &root.0.join("history-2.bin"));
        let topology = topology_tests::recovery_profile(&root, 1, 2, 2, false);
        let policy = if valid {
            topology_tests::DIRECT_POLICY.to_owned()
        } else {
            topology_tests::DIRECT_POLICY.replace("256", "255")
        };
        let requirements = root.0.join("evaluation-policy.json");
        fs::write(&requirements, format!(r#"{{"schema":"fa.native-historical-policy/1","effective_policy":{policy},"guards":{{"campaigns":null,"decoder_stop":null,"identity":null,"credential":null}},"minimum":{{"journal_revision":0,"control_sequence":0,"authority_epoch":0}}}}"#)).unwrap();
        args.extend([
            "--topology-profile".into(),
            topology.display().to_string(),
            "--recovery-requirements".into(),
            requirements.display().to_string(),
        ]);
        let (args, path) = topology::take_option(&args).unwrap();
        let (actor, reviewer) = profiles(&root, &original.config);
        let (evaluation, history) = admit(&original.config, &actor, &reviewer, &args, true);
        let topology =
            topology::Selection::read(&original.config, &path.unwrap(), true, Some(&history), None)
                .unwrap();
        let store = original.config.store.clone();
        let profile = original.config.profile.clone();
        let decoder = original.native.decoder.clone();
        let tokenizer = original.native.tokenizer.clone();
        let bytes = fs::read(store.join("delivery.bin")).unwrap();
        let staged = store.join("delivery.pending");
        fs::write(&staged, b"preserve until complete preflight").unwrap();
        fs::remove_file(original.config.source.path()).unwrap();
        fs::remove_file(root.0.join("model.safetensors")).unwrap();
        let ready = root.0.join("history.ready");
        let result = evaluation.serve_history(
            original.config,
            (&actor, &reviewer),
            original.native,
            None,
            &history,
            Some(&topology),
            None,
            || {
                assert!(!actor.socket.exists() && !reviewer.socket(91).exists());
                if evaluation.peer.socket_path().exists() && !ready.exists() {
                    assert!(valid);
                    fs::write(&ready, b"ready for the original case").unwrap();
                }
                crate::workflow::clock()
            },
        );
        fs::write(root.0.join("history.finished"), b"retired").unwrap();
        assert_eq!(topology_tests::checkpoint(&root, 1), original_pair);
        if valid {
            result.unwrap();
            child.as_mut().unwrap().finish();
            let page = read_json(&root.0.join("history.case.json"));
            let cases = field(&page, &["knowledge", "value", "cases"])
                .as_array()
                .unwrap();
            assert_eq!(cases.len(), 1);
            assert_eq!(number(&cases[0], &["policy_generation"]), 1);
            assert_eq!(number(&cases[0], &["round"]), 91);
            let next = topology_tests::checkpoint(&root, 2);
            assert_eq!(next.work(), original_pair.work());
            assert_eq!(next.last_operation(), original_pair.last_operation());
            let after = FileOversight::read_decoder_text_progress(
                &store, &profile, &decoder, &tokenizer, 7,
            )
            .unwrap();
            assert_eq!(after.publication.revision, before.publication.revision + 3);
            assert_eq!(next.history_anchor().revision(), after.publication.revision);
            assert_eq!(after.numerical.numerical, before.numerical.numerical);
            assert_eq!(
                after.publication.control.ledger.charged,
                before.publication.control.ledger.charged
            );
            assert_eq!(after.publication.executions, 0);
        } else {
            assert!(result.is_err());
            assert!(!ready.exists());
            assert_eq!(fs::read(store.join("delivery.bin")).unwrap(), bytes);
            assert_eq!(
                fs::read(staged).unwrap(),
                b"preserve until complete preflight"
            );
            assert!(
                !root.0.join("history-2.bin").exists() && !root.0.join("source-2.bin").exists()
            );
        }
    }
}
