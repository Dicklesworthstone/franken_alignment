//! Historical policy comparison on ordinary and promoted accounted native journals.
use super::*;

fn plain_arguments(root: &Root, config: &Config, anchor: &Path, generation: u64) -> Vec<String> {
    let supervisor = topology_tests::write_supervisor(root, config);
    let candidate = root.0.join("comparison-candidate.json");
    fs::write(
        &candidate,
        format!(
            r#"{{
        "schema_version":"fa.policy-replay-request/1","expected_policy_generation":{generation},
        "limits":{{"cases":16,"input_bytes":1048576,"output_bytes":1048576}},
        "candidate":{{"generation":{},"nodes":[{{"op":"payload_at_most","maximum":0}}]}}
    }}"#,
            generation + 1
        ),
    )
    .unwrap();
    vec![
        "policy-replay".into(),
        supervisor.display().to_string(),
        candidate.display().to_string(),
        "--native-text".into(),
        root.0.join("recipe.json").display().to_string(),
        "--history-anchor".into(),
        anchor.display().to_string(),
    ]
}

fn comparison(root: &Root, original: &Original, generation: u64) -> Vec<String> {
    let mut args = plain_arguments(root, &original.config, &original.anchor, generation);
    let floors = root.0.join("comparison-floors.json");
    let cut = &original.before;
    fs::write(
        &floors,
        format!(
            r#"{{
        "schema":"fa.native-evaluation-recovery/1","minimum":{{
        "journal_revision":{},"control_sequence":{},"authority_epoch":{} }}
    }}"#,
            cut.revision, cut.control.sequence, cut.control.ledger.epoch
        ),
    )
    .unwrap();
    args.extend([
        "--andon".into(),
        original.accounting.display().to_string(),
        "--evaluation-recovery".into(),
        floors.display().to_string(),
    ]);
    args
}

fn refused(args: &[String]) {
    let mut output = Vec::new();
    assert!(crate::policy_replay::command(args, &mut output).is_err());
    assert!(output.is_empty());
}

#[test]
fn native_accounting_and_campaign_replay_require_the_original_contract_and_never_fence() {
    for governing in [false, true] {
        let root = Root::new();
        let (original, governance) = if governing {
            let seeded = seed_selected(&root, false, |host, config| {
                // The current-policy corpus begins after promotion. A real next
                // Finish proposes the confirmed prefix under the new policy,
                // without generating more tokens or acquiring a human key.
                let snapshot = host
                    .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1001))
                    .unwrap();
                host.observe_time(host.revision(), ElapsedTick(1001))
                    .unwrap();
                let intent = host
                    .prepare_decoder_text_finish(91, 92, ElapsedTick(10_000))
                    .unwrap();
                let spec = host.stream_finish_spec(intent.deadline).unwrap();
                let proposal = host
                    .submit_request(host.revision(), 92, spec, snapshot.snapshot().clone())
                    .unwrap();
                assert!(matches!(
                    proposal.disposition,
                    FileRequestDisposition::Admitted { .. }
                ));
            });
            (seeded.original, Some(seeded.requirements))
        } else {
            (
                super::super::super::recovery::prepared_selected(&root, true, None),
                None,
            )
        };
        let generation = if governing { 2 } else { 1 };
        let mut args = comparison(&root, &original, generation);
        let anchor = fs::read(&original.anchor).unwrap();
        let canonical = original.config.store.join("delivery.bin");
        let before = fs::read(&canonical).unwrap();
        let pending = original.config.store.join("delivery.pending");
        fs::write(&pending, b"save this unacknowledged image").unwrap();
        fs::remove_file(original.config.source.path()).unwrap();
        refused(&args[..7]); // A plain numerical opener must not discard Andon.
        if let Some(path) = &governance {
            refused(&args); // Andon alone does not select the promoted campaign.
            args.extend(["--recovery-requirements".into(), path.display().to_string()]);
            let mut no_accounting = args[..7].to_vec();
            no_accounting.extend_from_slice(&args[11..]);
            refused(&no_accounting);
            let document = fs::read_to_string(path).unwrap();
            for mismatch in [
                document.replace(r#""max_campaigns":4"#, r#""max_campaigns":5"#),
                document.replace(r#""maximum":256"#, r#""maximum":255"#),
            ] {
                assert_ne!(document, mismatch);
                fs::write(path, mismatch).unwrap();
                refused(&args);
            }
            fs::write(path, document).unwrap();
        }
        let floors = Path::new(&args[10]);
        let document = fs::read_to_string(floors).unwrap();
        let original_min = format!(r#""journal_revision":{}"#, original.before.revision);
        let raised_min = format!(r#""journal_revision":{}"#, original.before.revision + 1);
        let mismatch = document.replace(&original_min, &raised_min);
        assert_ne!(mismatch, document);
        fs::write(floors, mismatch).unwrap();
        refused(&args);
        fs::write(floors, document).unwrap();
        let mut output = Vec::new();
        crate::policy_replay::command(&args, &mut output).unwrap();
        let result = strict_json::parse(&output, KNOWLEDGE_JSON_LIMITS).unwrap();
        let value = result.get("knowledge").unwrap().get("value").unwrap();
        let cut = value.get("cut").unwrap();
        assert_eq!(
            cut.get("journal_revision").unwrap().as_u64(),
            Some(original.before.revision)
        );
        assert_eq!(
            cut.get("executions").unwrap().as_u64(),
            Some(original.before.executions)
        );
        assert_eq!(
            value
                .get("previous_policy")
                .unwrap()
                .get("generation")
                .unwrap()
                .as_u64(),
            Some(generation)
        );
        assert_eq!(value.get("case_count").unwrap().as_u64(), Some(1));
        assert_eq!(
            value
                .get("newly_blocked")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(value.get("authority").unwrap().as_str(), Some("not_issued"));
        assert_eq!(fs::read(canonical).unwrap(), before);
        assert_eq!(
            fs::read(pending).unwrap(),
            b"save this unacknowledged image"
        );
        assert_eq!(fs::read(&original.anchor).unwrap(), anchor);
        assert!(!original.config.source.path().exists());
    }
}

#[test]
fn plain_replay_verifies_a_direct_native_policy_replacement_without_campaign_metadata() {
    let root = Root::new();
    let mut config = configured(&root);
    let native = inputs(&root, &config);
    let selected = bootstrap::selection(&config, &native, None).unwrap();
    let (mut host, _human) = bootstrap::prepare(&config, &native, selected, false).unwrap();
    let control = host.inspect().control;
    let update =
        PolicyUpdate::new(701, control.sequence, control.ledger.epoch, candidate()).unwrap();
    host.replace_policy(host.revision(), &update).unwrap();
    let snapshot = host
        .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1000))
        .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1000))
        .unwrap();
    let numerical = host.decoder_inspection().unwrap().numerical;
    let command = FileTextGenerationCommand::new(
        native.generation,
        numerical.actor_revision,
        numerical.position,
        native.request.clone(),
    )
    .unwrap();
    host.generate_decoder_text(host.revision(), command)
        .unwrap();
    let state = host.inspect();
    let source = FileTextMessageRequest {
        request: 91,
        generation: native.generation,
        generation_revision: host
            .decoder_text_progress(native.generation)
            .unwrap()
            .generation_revision(),
        target: state.target,
        policy_epoch: state.control.ledger.epoch,
        deadline: ElapsedTick(10_000),
    };
    let receipt = host
        .submit_decoder_text_message(host.revision(), source, snapshot.snapshot().clone())
        .unwrap();
    assert!(matches!(
        receipt.disposition,
        FileRequestDisposition::Admitted { .. }
    ));
    let anchor = root.0.join("direct-update.anchor");
    archive::export_acknowledged(&host.history_anchor().unwrap(), &anchor).unwrap();
    let expected = host.inspect();
    drop(host);
    fs::remove_file(config.source.path()).unwrap();
    let canonical = config.store.join("delivery.bin");
    let before = fs::read(&canonical).unwrap();
    let pending = config.store.join("delivery.pending");
    fs::write(&pending, b"retain direct update staging").unwrap();
    let args = plain_arguments(&root, &config, &anchor, 2);
    let mut output = Vec::new();
    crate::policy_replay::command(&args, &mut output).unwrap();
    let result = strict_json::parse(&output, KNOWLEDGE_JSON_LIMITS).unwrap();
    let value = result.get("knowledge").unwrap().get("value").unwrap();
    assert_eq!(
        value
            .get("previous_policy")
            .unwrap()
            .get("generation")
            .unwrap()
            .as_u64(),
        Some(2)
    );
    assert_eq!(value.get("case_count").unwrap().as_u64(), Some(1));
    assert_eq!(
        value
            .get("newly_blocked")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        value
            .get("cut")
            .unwrap()
            .get("journal_revision")
            .unwrap()
            .as_u64(),
        Some(expected.revision)
    );
    assert_eq!(fs::read(canonical).unwrap(), before);
    assert_eq!(fs::read(pending).unwrap(), b"retain direct update staging");
}
