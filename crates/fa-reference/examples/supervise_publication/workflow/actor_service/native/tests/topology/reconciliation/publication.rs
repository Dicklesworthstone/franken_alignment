//! Retain every original publication contract when only its receipt is needed.
use super::super::abandonment::{POLICY as DIRECT_POLICY, publication as original};
use super::*;
use crate::workflow::actor_service::governor::protocol;

fn requirements(
    root: &Root,
    args: &[String],
    case: &Case,
    policy: original::PolicyKind,
) -> Option<(PathBuf, String)> {
    if policy == original::PolicyKind::Original {
        return None;
    }
    let supervisor = strict_json::parse(&fs::read(&args[1]).unwrap(), Limits::default()).unwrap();
    let effective = if policy == original::PolicyKind::Replaced {
        DIRECT_POLICY.to_owned()
    } else {
        protocol::json(supervisor.get("policy").unwrap())
    };
    let (schema, campaigns) = if policy == original::PolicyKind::Campaign {
        (
            "fa.native-recovery-requirements/1",
            r#"{"cases":16,"input_bytes":1048576,"max_campaigns":4}"#,
        )
    } else {
        ("fa.native-receipt-requirements/1", "null")
    };
    let before = progress(case).publication;
    let document = format!(
        r#"{{"schema":"{schema}","effective_policy":{effective},"guards":{{"campaigns":{campaigns},"decoder_stop":null,"identity":null,"credential":null}},"minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        before.revision, before.control.sequence, before.control.ledger.epoch
    );
    let path = root.0.join("receipt-requirements.json");
    fs::write(&path, &document).unwrap();
    Some((path, document))
}

#[test]
fn native_receipt_expiry_preserves_full_publication_effective_policy_and_campaign_requirements() {
    for (kind, accounted, policy) in [
        (original::Kind::Feed, true, original::PolicyKind::Original),
        (
            original::Kind::Waiting,
            false,
            original::PolicyKind::Replaced,
        ),
        (
            original::Kind::Snapshot,
            true,
            original::PolicyKind::Campaign,
        ),
        (original::Kind::Joint, false, original::PolicyKind::Campaign),
    ] {
        let root = Root::new();
        let selected = original::Case {
            kind,
            accounted,
            topology: true,
            policy,
        };
        let (config, native, document) = original::retained_unknown(&root, selected);
        let before = FileOversight::read_decoder_text_progress(
            &config.store,
            &config.profile,
            &native.decoder,
            &native.tokenizer,
            native.generation,
        )
        .unwrap();
        assert_eq!(before.publication.control.ledger.stages.len(), 1);
        let attempt = *before
            .publication
            .control
            .ledger
            .stages
            .keys()
            .next()
            .unwrap();
        assert_eq!(
            before.publication.control.ledger.stages[&attempt],
            ActionState::Unknown
        );
        assert!(before.publication.control.ledger.charged > 0);
        assert_eq!(before.publication.executions, 0);
        let saved = checkpoint(&root, 1);
        original::remove_live_inputs(&root, &config, &document, true);
        let case = Case {
            config,
            native,
            request: 91,
            after: None,
            attempt,
            accounted,
        };
        let mut selected_args = args(&root, &case, 1, 2);
        let inventory = requirements(&root, &selected_args, &case, policy);
        if let Some((path, _)) = &inventory {
            selected_args.extend(["--recovery-requirements".into(), path.display().to_string()]);
        }
        let weakened = selected_args.clone();
        selected_args.extend([
            "--publication-profile".into(),
            root.0.join("publication.json").display().to_string(),
        ]);
        let canonical = case.config.store.join("delivery.bin");
        let bytes = fs::read(&canonical).unwrap();
        let staging = case.config.store.join("delivery.pending");
        fs::write(&staging, b"full publication custody must survive refusal").unwrap();
        let refused = |args: &[String]| {
            let mut output = Vec::new();
            assert!(
                command::command_with_elapsed(
                    args,
                    &mut output,
                    || panic!("weaker publication selection reached clock"),
                    &mut || Duration::ZERO
                )
                .is_err(),
                "{kind:?}"
            );
            assert!(output.is_empty());
            assert_eq!(fs::read(&canonical).unwrap(), bytes);
            assert_eq!(
                fs::read(&staging).unwrap(),
                b"full publication custody must survive refusal"
            );
            assert!(
                !root.0.join("history-2.bin").exists() && !root.0.join("source-2.bin").exists()
            );
        };
        refused(&weakened);
        if let Some((path, document)) = &inventory {
            let at = selected_args
                .iter()
                .position(|arg| arg == "--recovery-requirements")
                .unwrap();
            let omitted: Vec<_> = selected_args[..at]
                .iter()
                .chain(&selected_args[at + 2..])
                .cloned()
                .collect();
            refused(&omitted);
            let altered = if policy == original::PolicyKind::Campaign {
                document.replace("\"max_campaigns\":4", "\"max_campaigns\":5")
            } else {
                document.replace("\"maximum\":256", "\"maximum\":255")
            };
            for changed in [
                altered,
                document.replace(
                    &format!("\"journal_revision\":{}", before.publication.revision),
                    &format!("\"journal_revision\":{}", before.publication.revision + 1),
                ),
            ] {
                assert_ne!(&changed, document);
                fs::write(path, changed).unwrap();
                refused(&selected_args);
            }
            fs::write(path, document).unwrap();
        }
        // The same schemas and sources with a looser freshness contract are
        // still a different selection; historical expiry cannot weaken it.
        assert!(document.contains("\"max_age_ms\":5000"));
        let changed = document.replace("\"max_age_ms\":5000", "\"max_age_ms\":5001");
        PublicationProfile::decode(changed.as_bytes()).unwrap();
        let wrong_profile = root.0.join("wrong-publication.json");
        fs::write(&wrong_profile, changed).unwrap();
        let mut wrong = selected_args.clone();
        replace(
            &mut wrong,
            "--publication-profile",
            wrong_profile.display().to_string(),
        );
        refused(&wrong);

        let mut output = Vec::new();
        command::command_with_elapsed(
            &selected_args,
            &mut output,
            || ElapsedTick(2000),
            &mut || Duration::ZERO,
        )
        .unwrap();
        outcome(&value(&output), Some("confirmed_not_executed"));
        let after = progress(&case);
        same_computation(&before, &after);
        assert_eq!(after.publication.revision, before.publication.revision + 3);
        assert_eq!(
            after.publication.control.ledger.stages[&attempt],
            ActionState::ConfirmedNotExecuted
        );
        assert_eq!(after.publication.control.ledger.charged, 0);
        assert_eq!(
            after.publication.control.ledger.available,
            before.publication.control.ledger.available + before.publication.control.ledger.charged
        );
        assert_eq!(after.publication.executions, 0);
        assert!(after.publication.payload.is_empty());
        assert!(!staging.exists());
        same_source(&saved, &checkpoint(&root, 2));
        let acknowledged = fs::read(&canonical).unwrap();
        let mut repair = args(&root, &case, 1, 3);
        if let Some((path, _)) = &inventory {
            repair.extend(["--recovery-requirements".into(), path.display().to_string()]);
        }
        repair.extend([
            "--publication-profile".into(),
            root.0.join("publication.json").display().to_string(),
            "--recover-receipt-checkpoint".into(),
        ]);
        let mut repeated = Vec::new();
        command::command_with_elapsed(
            &repair,
            &mut repeated,
            || panic!("publication receipt repair sampled clock"),
            &mut || Duration::ZERO,
        )
        .unwrap();
        assert_eq!(repeated, output);
        assert_eq!(fs::read(&canonical).unwrap(), acknowledged);
        assert!(checkpoint(&root, 3) == checkpoint(&root, 2));
        for path in PublicationProfile::decode(document.as_bytes())
            .unwrap()
            .input_paths()
        {
            assert!(!path.exists());
        }
        for name in [
            "evidence.json",
            "live-1.json",
            "inventory-1.json",
            "live-2.json",
            "inventory-2.json",
        ] {
            assert!(!root.0.join(name).exists());
        }
    }
}
