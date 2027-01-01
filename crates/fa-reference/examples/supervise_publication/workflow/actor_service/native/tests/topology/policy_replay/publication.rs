//! Full publication histories stay inspectable without fresh sources or roles.
use super::super::abandonment::{
    POLICY,
    publication::{self, Case, Kind, PolicyKind},
};
use super::*;
use crate::workflow::actor_service::governor::protocol;
use fa_reference::action::consequence::delivery::persistent::FileDeliverySnapshot;

fn without(args: &[String], flag: &str) -> Vec<String> {
    let mut selected = args[..7].to_vec();
    selected.extend(
        args[7..]
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|pair| pair[0] != flag)
            .flatten()
            .cloned(),
    );
    selected
}

fn policy_requirements(
    root: &Root,
    args: &[String],
    before: &FileDeliverySnapshot,
    policy: PolicyKind,
) -> String {
    let supervisor = strict_json::parse(&fs::read(&args[1]).unwrap(), Limits::default()).unwrap();
    let effective = if policy == PolicyKind::Replaced {
        POLICY.to_owned()
    } else {
        protocol::json(supervisor.get("policy").unwrap())
    };
    let (schema, campaigns) = if policy == PolicyKind::Campaign {
        (
            "fa.native-recovery-requirements/1",
            r#"{"cases":16,"input_bytes":1048576,"max_campaigns":4}"#,
        )
    } else {
        ("fa.native-historical-policy/1", "null")
    };
    let document = format!(
        r#"{{"schema":"{schema}","effective_policy":{effective},"guards":{{"campaigns":{campaigns},"decoder_stop":null,"identity":null,"credential":null}},"minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        before.revision, before.control.sequence, before.control.ledger.epoch
    );
    fs::write(root.0.join("historical-policy.json"), &document).unwrap();
    document
}

#[test]
fn historical_native_policy_replay_keeps_full_publication_and_current_guard_inventory() {
    for (kind, accounted, topology, policy) in [
        (Kind::Feed, false, true, PolicyKind::Original),
        (Kind::Snapshot, false, true, PolicyKind::Original),
        (Kind::Joint, false, true, PolicyKind::Original),
        (Kind::Waiting, true, true, PolicyKind::Original),
        (Kind::Snapshot, true, true, PolicyKind::Campaign),
        (Kind::Joint, false, true, PolicyKind::Campaign),
        (Kind::Waiting, false, true, PolicyKind::Replaced),
        (Kind::Waiting, true, true, PolicyKind::Replaced),
        (Kind::Feed, true, false, PolicyKind::Replaced),
    ] {
        let root = Root::new();
        let case = Case {
            kind,
            accounted,
            topology,
            policy,
        };
        let (config, native, original_profile) = publication::retained_unknown(&root, case);
        let before = FileOversight::read_decoder_text_progress(
            &config.store,
            &config.profile,
            &native.decoder,
            &native.tokenizer,
            native.generation,
        )
        .unwrap();
        let state = &before.publication;
        let anchor = root.0.join("history-1.bin");
        let anchor_bytes = fs::read(&anchor).unwrap();
        let saved = topology.then(|| checkpoint(&root, 1));
        let source_bytes = topology.then(|| fs::read(root.0.join("source-1.bin")).unwrap());
        let (mut args, path) = replay_arguments(
            &root,
            &config,
            &anchor,
            saved.as_ref().map_or(0, TopologyCheckpoint::last_operation),
        );
        let generation = if policy == PolicyKind::Replaced { 2 } else { 1 };
        fs::write(&args[2], format!(r#"{{"schema_version":"fa.policy-replay-request/1","expected_policy_generation":{generation},"limits":{{"cases":16,"input_bytes":1048576,"output_bytes":1048576}},"candidate":{{"generation":{},"nodes":[{{"op":"payload_at_most","maximum":0}}]}}}}"#, generation + 1)).unwrap();
        if topology {
            args.extend(["--topology-profile".into(), path.display().to_string()]);
        }
        if accounted {
            publication::append_accounting(&root, state, &mut args);
        }
        args.extend([
            "--publication-profile".into(),
            root.0.join("publication.json").display().to_string(),
        ]);
        let requirements = (policy != PolicyKind::Original).then(|| {
            let document = policy_requirements(&root, &args, state, policy);
            args.extend([
                "--recovery-requirements".into(),
                root.0.join("historical-policy.json").display().to_string(),
            ]);
            document
        });
        publication::remove_live_inputs(&root, &config, &original_profile, topology);
        let canonical = config.store.join("delivery.bin");
        let original = fs::read(&canonical).unwrap();
        let pending = config.store.join("delivery.pending");
        fs::write(&pending, b"independently retained unfinished image").unwrap();
        let unchanged = || {
            assert_eq!(fs::read(&canonical).unwrap(), original, "{case:?}");
            assert_eq!(
                fs::read(&pending).unwrap(),
                b"independently retained unfinished image"
            );
            assert_eq!(fs::read(&anchor).unwrap(), anchor_bytes);
            if let Some(bytes) = &source_bytes {
                assert_eq!(&fs::read(root.0.join("source-1.bin")).unwrap(), bytes);
            }
            assert!(!config.source.path().exists());
            assert!(!root.0.join("absent-graph").exists());
            assert!(!root.0.join("absent-inventory").exists());
            for path in PublicationProfile::decode(original_profile.as_bytes())
                .unwrap()
                .input_paths()
            {
                assert!(!path.exists());
            }
        };
        let refused = |args: &[String]| {
            assert_refused(args);
            unchanged();
        };
        if kind == Kind::Feed && policy == PolicyKind::Original {
            for (flag, path) in [
                ("--publication-profile", root.0.join("publication.json")),
                ("--operator", root.0.join("live-operator.json")),
                ("--andon", root.0.join("andon.json")),
            ] {
                let mut invalid = args.clone();
                invalid.extend([flag.into(), path.display().to_string()]);
                refused(&invalid);
            }
        }
        refused(&without(&args, "--publication-profile"));
        if topology {
            refused(&without(&args, "--topology-profile"));
        }
        if accounted {
            refused(&without(
                &without(&args, "--andon"),
                "--evaluation-recovery",
            ));
        }
        if let Some(document) = &requirements {
            refused(&without(&args, "--recovery-requirements"));
            let changed_policy = if policy == PolicyKind::Campaign {
                document.replace("\"max_campaigns\":4", "\"max_campaigns\":5")
            } else {
                document.replace("\"maximum\":256", "\"maximum\":255")
            };
            for changed in [
                changed_policy,
                document.replace(
                    &format!("\"journal_revision\":{}", state.revision),
                    &format!("\"journal_revision\":{}", state.revision + 1),
                ),
                document.replace("\"identity\":null", "\"identity\":{}"),
            ] {
                assert_ne!(&changed, document);
                fs::write(root.0.join("historical-policy.json"), changed).unwrap();
                refused(&args);
            }
            fs::write(root.0.join("historical-policy.json"), document).unwrap();
        }
        for changed in [
            original_profile.replace("\"source\":41", "\"source\":42"),
            original_profile.replace("\"max_age_ms\":5000", "\"max_age_ms\":4999"),
            publication::document(
                &root,
                &config,
                if kind == Kind::Snapshot {
                    Kind::Feed
                } else {
                    Kind::Snapshot
                },
            ),
        ] {
            assert_ne!(changed, original_profile);
            PublicationProfile::decode(changed.as_bytes()).unwrap();
            fs::write(root.0.join("publication.json"), changed).unwrap();
            refused(&args);
        }
        fs::write(root.0.join("publication.json"), &original_profile).unwrap();
        let mut output = Vec::new();
        crate::command_with_output(args.clone(), &mut output).unwrap();
        let report = strict_json::parse(&output, Limits::default()).unwrap();
        let value = report.get("knowledge").unwrap().get("value").unwrap();
        let cut = value.get("cut").unwrap();
        assert_eq!(
            cut.get("journal_revision").unwrap().as_u64(),
            Some(state.revision)
        );
        assert_eq!(cut.get("executions").unwrap().as_u64(), Some(0));
        assert_eq!(
            value
                .get("previous_policy")
                .unwrap()
                .get("generation")
                .unwrap()
                .as_u64(),
            Some(generation)
        );
        assert_eq!(value.get("authority").unwrap().as_str(), Some("not_issued"));
        assert_eq!(value.get("policy_changed").unwrap().as_bool(), Some(false));
        assert_eq!(value.get("case_count").unwrap().as_u64(), Some(2));
        let blocked = value.get("newly_blocked").unwrap().as_array().unwrap();
        assert_eq!(blocked.len(), 2);
        for kind in ["proposal", "review"] {
            assert!(
                blocked
                    .iter()
                    .any(|id| id.get("kind").unwrap().as_str() == Some(kind))
            );
        }
        unchanged();
        let mut again = Vec::new();
        crate::command_with_output(args, &mut again).unwrap();
        assert_eq!(again, output);
        unchanged();
        let after = FileOversight::read_decoder_text_progress(
            &config.store,
            &config.profile,
            &native.decoder,
            &native.tokenizer,
            native.generation,
        )
        .unwrap();
        assert_eq!(after.publication, before.publication);
        assert_eq!(after.numerical.numerical, before.numerical.numerical);
        assert_eq!(
            after.text.generation_revision(),
            before.text.generation_revision()
        );
    }
}
