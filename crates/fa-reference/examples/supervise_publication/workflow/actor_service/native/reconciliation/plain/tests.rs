//! Real original native receipts through the source-free operator command.
use super::super::{command_with_elapsed, options};
use super::*;
use crate::workflow::actor_service::native::{
    FileTextGenerationCommand, FileTextMessageRequest, PeerProfile, Profile,
};
use fa_reference::action::consequence::{
    delivery::{
        EndpointOutcome,
        persistent::{FileDeliverySnapshot, Reconciliation, requests::FileRequestDisposition},
        stream::ReleaseFrame,
    },
    oversight::ReviewWindow,
};
use fa_reference::round::{Verdict, commitment};
use fa_reference::strict_json::{self, Json, Limits};
use std::{cell::Cell, fs, os::unix::net::UnixStream, time::Duration};

#[allow(dead_code)]
#[path = "../../tests/fixture.rs"]
mod fixture;
use fixture::{Root, configured, inputs};

const CONFIG: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/fixtures/supervised_publication.json"
));

// Preserve the original fixture's complete policy, including any predicate
// tree. This test-only extraction ignores braces in quoted/escaped strings;
// production admission still uses the original strict JSON policy decoder.
fn policy_document(document: &str) -> &str {
    let mut keys = document.match_indices("\"policy\"");
    let (at, key) = keys.next().unwrap();
    assert!(
        keys.next().is_none(),
        "fixture must have one original policy"
    );
    let value = document[at + key.len()..]
        .trim_start()
        .strip_prefix(':')
        .unwrap()
        .trim_start();
    assert!(value.starts_with('{'));
    let mut depth = 0_usize;
    let mut quoted = false;
    let mut escaped = false;
    for (offset, byte) in value.bytes().enumerate() {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
            continue;
        }
        match byte {
            b'"' => quoted = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return &value[..=offset];
                }
            }
            _ => {}
        }
    }
    panic!("fixture policy was incomplete")
}

fn json(bytes: &[u8]) -> Json {
    strict_json::parse(
        bytes,
        Limits {
            max_bytes: 64 * 1024,
            max_depth: 16,
            max_items: 4096,
            max_string_bytes: 8192,
        },
    )
    .unwrap()
}

fn field<'a>(mut value: &'a Json, names: &[&str]) -> &'a Json {
    for name in names {
        let Json::Object(fields) = value else {
            panic!("expected JSON object")
        };
        value = fields.get(*name).unwrap();
    }
    value
}

struct Seed {
    config: Config,
    native: Inputs,
    before: FileDeliverySnapshot,
    args: Vec<String>,
}

fn seed(root: &Root, evaluated: bool, published: bool) -> Seed {
    seed_release(root, evaluated, published, false)
}

fn seed_release(root: &Root, evaluated: bool, published: bool, finish: bool) -> Seed {
    let original = configured(root); // original evidence fixture; no peer is launched
    let config_path = root.0.join("config.json");
    let document = CONFIG
        .replace(
            "/operator/publication-store",
            original.store.to_str().unwrap(),
        )
        .replace(
            "/operator/evidence.json",
            original.source.path().to_str().unwrap(),
        )
        .replace("696e697469616c", "");
    fs::write(&config_path, &document).unwrap();
    let mut config = Config::read(&config_path).unwrap();
    let native = inputs(root, &config);
    let selection = bootstrap::selection(&config, &native, None).unwrap();
    let accounting = root.0.join("andon.json");
    let settings = evaluated.then(|| {
        fs::write(
            &accounting,
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/fixtures/native_andon_operator.json"
            )),
        )
        .unwrap();
        andon_settings::Settings::read(&accounting).unwrap()
    });
    let (mut host, human) = match &settings {
        Some(settings) => {
            let (host, human, _, _) =
                bootstrap::prepare_andon_selected(&config, &native, selection, settings, None)
                    .unwrap();
            (host, human)
        }
        None => bootstrap::prepare(&config, &native, selection, false).unwrap(),
    };
    let captured = host
        .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1))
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
    let generation_revision = host
        .decoder_generation_progress(native.generation)
        .unwrap()
        .generation_revision();
    let request = FileTextMessageRequest {
        request: 91,
        generation: native.generation,
        generation_revision,
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(100),
    };
    let status = host
        .submit_decoder_text_message(host.revision(), request, captured.snapshot().clone())
        .unwrap();
    let FileRequestDisposition::Admitted { attempt, .. } = status.disposition else {
        panic!("original native Message was not admitted")
    };
    let action = host.request_action(91).unwrap().clone();
    let views = captured
        .inputs_for(&action, &config.profile.committee)
        .unwrap();
    host.record_inputs(host.revision(), attempt, 0, views.clone())
        .unwrap();
    host.begin_review(
        host.revision(),
        attempt,
        100,
        [9; 32],
        ReviewWindow {
            commit_by: ElapsedTick(5),
            reveal_by: ElapsedTick(8),
        },
        captured.snapshot().clone(),
    )
    .unwrap();
    for member in ["alpha", "beta"] {
        let digest =
            commitment(100, member, &[9; 32], Verdict::Allow, b"a salt for tests").unwrap();
        host.commit_review(host.revision(), 100, member, digest)
            .unwrap();
    }
    host.open_reveals(host.revision(), 100).unwrap();
    for member in ["alpha", "beta"] {
        host.reveal_review(
            host.revision(),
            100,
            member,
            Verdict::Allow,
            b"a salt for tests".to_vec(),
        )
        .unwrap();
    }
    host.finish_review(
        host.revision(),
        100,
        Some(&views),
        captured.snapshot().clone(),
    )
    .unwrap()
    .unwrap();
    let automatic = host
        .authorize(
            host.revision(),
            attempt,
            &views,
            captured.snapshot().clone(),
        )
        .unwrap();
    let request = host
        .request_human_approval(host.revision(), 101, attempt, &views, ElapsedTick(10))
        .unwrap();
    let revision = host.revision();
    let approved = human.approve(&mut host, revision, &request).unwrap();
    host.dispatch(
        host.revision(),
        &automatic,
        &approved,
        &action,
        &views,
        captured.snapshot().clone(),
    )
    .unwrap();
    assert_eq!(
        host.reconcile(host.revision(), attempt).unwrap(),
        Reconciliation::AwaitingResolution
    );
    if published || finish {
        assert!(matches!(
            host.publish_checked(
                host.revision(),
                attempt,
                Some(&views),
                captured.snapshot().clone(),
                ElapsedTick(1)
            )
            .unwrap()
            .outcome,
            EndpointOutcome::Executed { .. }
        ));
    }
    let attempt = if finish {
        // The original Message must have an accepted Executed receipt before
        // its native Finish can bind the exact cumulative prefix and target.
        assert!(matches!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::Resolved(EndpointOutcome::Executed { .. })
        ));
        assert_eq!(
            host.inspect().control.ledger.stages[&attempt],
            ActionState::Confirmed
        );
        assert_eq!(host.inspect().executions, 1);
        let numerical = host.decoder_inspection().unwrap().numerical;
        let captured = host
            .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1))
            .unwrap();
        let intent = host
            .prepare_decoder_text_finish(91, 92, ElapsedTick(100))
            .unwrap();
        let spec = host.stream_finish_spec(intent.deadline).unwrap();
        assert_eq!(spec.target, Some(intent.target));
        assert_eq!(spec.policy_epoch, intent.expected_policy_epoch);
        let frame = ReleaseFrame::decode(&spec.payload).unwrap();
        assert!(frame.is_finish());
        assert_eq!(frame.prior_messages(), &["A"]);
        host.submit_request(host.revision(), 92, spec, captured.snapshot().clone())
            .unwrap();
        let FileRequestDisposition::Admitted { attempt, .. } =
            host.request_status(92).unwrap().disposition
        else {
            panic!("original native Finish was not admitted")
        };
        // Finish receives its own complete review and both effect keys. The
        // original Message's approvals cannot authorize this second effect.
        let action = host.request_action(92).unwrap().clone();
        let views = captured
            .inputs_for(&action, &config.profile.committee)
            .unwrap();
        host.record_inputs(host.revision(), attempt, 0, views.clone())
            .unwrap();
        host.begin_review(
            host.revision(),
            attempt,
            200,
            [8; 32],
            ReviewWindow {
                commit_by: ElapsedTick(5),
                reveal_by: ElapsedTick(8),
            },
            captured.snapshot().clone(),
        )
        .unwrap();
        for member in ["alpha", "beta"] {
            host.commit_review(
                host.revision(),
                200,
                member,
                commitment(
                    200,
                    member,
                    &[8; 32],
                    Verdict::Allow,
                    b"finish-salt-long-enough-salt",
                )
                .unwrap(),
            )
            .unwrap();
        }
        host.open_reveals(host.revision(), 200).unwrap();
        for member in ["alpha", "beta"] {
            host.reveal_review(
                host.revision(),
                200,
                member,
                Verdict::Allow,
                b"finish-salt-long-enough-salt".to_vec(),
            )
            .unwrap();
        }
        host.finish_review(
            host.revision(),
            200,
            Some(&views),
            captured.snapshot().clone(),
        )
        .unwrap()
        .unwrap();
        let automatic = host
            .authorize(
                host.revision(),
                attempt,
                &views,
                captured.snapshot().clone(),
            )
            .unwrap();
        let approval = host
            .request_human_approval(host.revision(), 201, attempt, &views, ElapsedTick(10))
            .unwrap();
        let revision = host.revision();
        let human_key = human.approve(&mut host, revision, &approval).unwrap();
        host.dispatch(
            host.revision(),
            &automatic,
            &human_key,
            &action,
            &views,
            captured.snapshot().clone(),
        )
        .unwrap();
        assert_eq!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::AwaitingResolution
        );
        if published {
            assert!(matches!(
                host.publish_checked(
                    host.revision(),
                    attempt,
                    Some(&views),
                    captured.snapshot().clone(),
                    ElapsedTick(1)
                )
                .unwrap()
                .outcome,
                EndpointOutcome::Executed { .. }
            ));
        }
        assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
        assert_eq!(host.decoder_text_finish_request(91, 92).unwrap(), intent);
        assert!(host.request_resolution(92).unwrap().is_none());
        let stream = host.stream_snapshot().unwrap();
        assert_eq!(stream.confirmed.message_count(), 1);
        assert!(!stream.confirmed.finished());
        assert_eq!(stream.published.finished(), published);
        attempt
    } else {
        attempt
    };
    let before = host.inspect();
    assert_eq!(before.control.ledger.stages[&attempt], ActionState::Unknown);
    let original_anchor = root.0.join("history-before.bin");
    anchors::Options::from_paths(None, Some(original_anchor.display().to_string()))
        .unwrap()
        .admit(&config, false)
        .unwrap()
        .unwrap()
        .retain(&host, Ok(()))
        .unwrap();
    let requirements = root.0.join("requirements.json");
    fs::write(
        &requirements,
        format!(
            r#"{{"schema":"fa.native-receipt-requirements/1","effective_policy":{},
        "guards":{{"campaigns":null,"decoder_stop":null,"identity":null,"credential":null}},
        "minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            policy_document(&document),
            before.revision,
            before.control.sequence,
            before.control.ledger.epoch,
        ),
    )
    .unwrap();
    let mut args = vec![
        "reconcile-receipts".into(),
        config_path.display().to_string(),
        if finish { "92".into() } else { "91".into() },
        "--native-text".into(),
        root.0.join("recipe.json").display().to_string(),
        "--recovery-requirements".into(),
        requirements.display().to_string(),
        "--history-anchor".into(),
        original_anchor.display().to_string(),
        "--retain-history-anchor".into(),
        root.0.join("history-after.bin").display().to_string(),
    ];
    if evaluated {
        let floors = root.0.join("evaluation-floors.json");
        fs::write(&floors, format!(
            r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            before.revision, before.control.sequence, before.control.ledger.epoch,
        )).unwrap();
        args.extend([
            "--andon".into(),
            accounting.display().to_string(),
            "--evaluation-recovery".into(),
            floors.display().to_string(),
        ]);
    }
    if finish {
        args.extend(["--finish-after-message".into(), "91".into()]);
    }
    drop(host);
    fs::remove_file(config.source.path()).unwrap();
    Seed {
        config,
        native,
        before,
        args,
    }
}

fn set(args: &mut [String], key: &str, value: &Path) {
    let at = args.iter().position(|arg| arg == key).unwrap();
    args[at + 1] = value.display().to_string();
}

fn publication(seed: &Seed) -> FileDeliverySnapshot {
    FileOversight::read_decoder_text_progress(
        &seed.config.store,
        &seed.config.profile,
        &seed.native.decoder,
        &seed.native.tokenizer,
        seed.native.generation,
    )
    .unwrap()
    .publication
}

#[test]
fn plain_receipt_command_retains_acknowledged_history_and_original_actor_knowledge() {
    for evaluated in [false, true] {
        for published in [false, true] {
            let root = Root::new();
            let mut seed = seed(&root, evaluated, published);
            let before = FileOversight::read_decoder_text_progress(
                &seed.config.store,
                &seed.config.profile,
                &seed.native.decoder,
                &seed.native.tokenizer,
                seed.native.generation,
            )
            .unwrap();
            let mut output = Vec::new();
            let calls = Cell::new(0);
            let result = command_with_elapsed(
                &seed.args,
                &mut output,
                || {
                    calls.set(calls.get() + 1);
                    ElapsedTick(2)
                },
                &mut || Duration::ZERO,
            );
            assert_eq!(result.is_ok(), published);
            assert_eq!(calls.get(), 1);
            let report = json(&output);
            assert_eq!(
                field(&report, &["schema"]).as_str(),
                Some("fa.native-reconciled-history-result/1")
            );
            assert_eq!(
                field(&report, &["knowledge", "kind"]).as_str(),
                Some("known")
            );
            assert_eq!(
                field(&report, &["knowledge", "value", "history_anchor_retained"]).as_bool(),
                Some(true)
            );
            assert_eq!(field(&report, &["authority"]).as_str(), Some("none"));
            assert!(
                !String::from_utf8(output.clone())
                    .unwrap()
                    .contains("topology_checkpoint_retained")
            );
            assert!(root.0.join("history-after.bin").is_file());
            let after = FileOversight::read_decoder_text_progress(
                &seed.config.store,
                &seed.config.profile,
                &seed.native.decoder,
                &seed.native.tokenizer,
                seed.native.generation,
            )
            .unwrap();
            assert_eq!(after.numerical.numerical, before.numerical.numerical);
            assert_eq!(after.publication.revision, seed.before.revision + 3);
            assert_eq!(after.publication.executions, u64::from(published));
            assert_eq!(after.publication.payload, seed.before.payload);
            assert_eq!(
                after.publication.control.ledger.charged,
                seed.before.control.ledger.charged
            );
            assert_eq!(
                after.publication.control.ledger.stages[&1],
                if published {
                    ActionState::Confirmed
                } else {
                    ActionState::Unknown
                }
            );
            let canonical = fs::read(seed.config.store.join("delivery.bin")).unwrap();
            set(
                &mut seed.args,
                "--retain-history-anchor",
                &root.0.join("history-repaired.bin"),
            );
            seed.args.push("--recover-receipt-checkpoint".into());
            let mut retry = Vec::new();
            assert_eq!(
                command_with_elapsed(
                    &seed.args,
                    &mut retry,
                    || panic!("exact receipt repair must not sample time"),
                    &mut || Duration::ZERO
                )
                .is_ok(),
                published
            );
            assert_eq!(json(&retry), report);
            assert_eq!(
                fs::read(root.0.join("history-repaired.bin")).unwrap(),
                fs::read(root.0.join("history-after.bin")).unwrap()
            );
            assert_eq!(
                fs::read(seed.config.store.join("delivery.bin")).unwrap(),
                canonical
            );
            for name in [
                "evidence.json",
                "actor.sock",
                "reviewer.sock",
                "operator.sock",
            ] {
                assert!(!root.0.join(name).exists());
            }
        }
    }
}

#[test]
fn original_native_finish_receipt_preserves_confirmed_prefix_without_regeneration_or_resend() {
    for evaluated in [false, true] {
        for published in [false, true] {
            let root = Root::new();
            let seed = seed_release(&root, evaluated, published, true);
            let before = FileOversight::read_decoder_text_progress(
                &seed.config.store,
                &seed.config.profile,
                &seed.native.decoder,
                &seed.native.tokenizer,
                seed.native.generation,
            )
            .unwrap();
            let canonical = fs::read(seed.config.store.join("delivery.bin")).unwrap();
            assert_eq!(
                seed.before.control.ledger.stages[&1],
                ActionState::Confirmed
            );
            assert_eq!(seed.before.control.ledger.stages[&2], ActionState::Unknown);
            assert_eq!(seed.before.executions, 1 + u64::from(published));
            assert_eq!(seed.before.payload, b"A");
            let mut wrong = seed.args.clone();
            let at = wrong
                .iter()
                .position(|arg| arg == "--finish-after-message")
                .unwrap();
            wrong[at + 1] = "90".into();
            let mut refused = Vec::new();
            assert!(
                command_with_elapsed(
                    &wrong,
                    &mut refused,
                    || panic!("wrong Finish predecessor read time"),
                    &mut || Duration::ZERO
                )
                .is_err()
            );
            assert!(refused.is_empty());
            assert_eq!(
                fs::read(seed.config.store.join("delivery.bin")).unwrap(),
                canonical
            );
            let calls = Cell::new(0);
            let mut output = Vec::new();
            let result = command_with_elapsed(
                &seed.args,
                &mut output,
                || {
                    calls.set(calls.get() + 1);
                    ElapsedTick(2)
                },
                &mut || Duration::ZERO,
            );
            assert_eq!(result.is_ok(), published);
            assert_eq!(calls.get(), 1);
            let report = json(&output);
            assert_eq!(
                field(&report, &["knowledge", "value", "request"]).as_str(),
                Some("92")
            );
            assert_eq!(
                field(&report, &["knowledge", "value", "finish_after_message"]).as_str(),
                Some("91")
            );
            assert_eq!(
                field(&report, &["knowledge", "value", "history_anchor_retained"]).as_bool(),
                Some(true)
            );
            let actor = field(
                &report,
                &["knowledge", "value", "actor_response", "knowledge"],
            );
            assert_eq!(
                field(actor, &["state"]).as_str(),
                Some(if published { "known" } else { "unknown" })
            );
            if published {
                assert_eq!(field(actor, &["value"]).as_str(), Some("executed"));
            } else {
                assert_eq!(field(actor, &["reason"]).as_str(), Some("outcome_unknown"));
            }
            let after = FileOversight::read_decoder_text_progress(
                &seed.config.store,
                &seed.config.profile,
                &seed.native.decoder,
                &seed.native.tokenizer,
                seed.native.generation,
            )
            .unwrap();
            assert_eq!(after.numerical.numerical, before.numerical.numerical);
            assert_eq!(
                after.text.generation_revision(),
                before.text.generation_revision()
            );
            assert_eq!(after.text.command(), before.text.command());
            assert_eq!(after.text.bytes().unwrap(), before.text.bytes().unwrap());
            assert_eq!(after.publication.revision, seed.before.revision + 3);
            assert_eq!(
                after.publication.control.ledger.stages[&1],
                ActionState::Confirmed
            );
            assert_eq!(
                after.publication.control.ledger.stages[&2],
                if published {
                    ActionState::Confirmed
                } else {
                    ActionState::Unknown
                }
            );
            assert_eq!(after.publication.executions, seed.before.executions);
            assert_eq!(after.publication.payload, seed.before.payload);
            assert_eq!(
                after.publication.control.ledger.charged,
                seed.before.control.ledger.charged
            );
            let stream = FileOversight::read_decoder_text_message(
                &seed.config.store,
                &seed.config.profile,
                &seed.native.decoder,
                &seed.native.tokenizer,
                seed.native.stream,
                91,
            )
            .unwrap()
            .stream;
            assert_eq!(stream.confirmed.message_count(), 1);
            assert_eq!(stream.published.message_count(), 1);
            assert_eq!(stream.confirmed.finished(), published);
            assert_eq!(stream.published.finished(), published);
            assert!(root.0.join("history-after.bin").is_file());
            assert!(!seed.config.source.path().exists());
        }
    }
}

#[test]
fn plain_receipt_command_requires_complete_independent_requirements_and_exact_raw_request() {
    for evaluated in [false, true] {
        let root = Root::new();
        let seed = seed(&root, evaluated, true);
        let original = fs::read(seed.config.store.join("delivery.bin")).unwrap();
        let pending = seed.config.store.join("delivery.pending");
        fs::write(&pending, b"keep refused plain receipt staging").unwrap();
        let mut missing = seed.args.clone();
        let at = missing
            .iter()
            .position(|arg| arg == "--recovery-requirements")
            .unwrap();
        missing.drain(at..at + 2);
        assert!(options(&missing).is_err());
        for invalid in 0..3 {
            let mut args = seed.args.clone();
            if invalid == 0 {
                args[2] = "92".into();
            }
            if invalid == 1 {
                args.extend(["--finish-after-message".into(), "90".into()]);
            }
            if invalid == 2 {
                fs::write(root.0.join("prompt.txt"), b"ba").unwrap();
            }
            let mut output = Vec::new();
            assert!(
                command_with_elapsed(
                    &args,
                    &mut output,
                    || panic!("wrong native request read time"),
                    &mut || Duration::ZERO
                )
                .is_err()
            );
            assert!(output.is_empty());
        }
        assert_eq!(
            fs::read(seed.config.store.join("delivery.bin")).unwrap(),
            original
        );
        assert_eq!(
            fs::read(pending).unwrap(),
            b"keep refused plain receipt staging"
        );
        assert!(!root.0.join("history-after.bin").exists());
    }
}

#[test]
fn plain_receipt_command_refuses_accounting_downgrade_and_guard_policy_or_floor_changes() {
    let root = Root::new();
    let seed = seed(&root, true, true);
    let original = fs::read(seed.config.store.join("delivery.bin")).unwrap();
    let requirements = root.0.join("requirements.json");
    let document = fs::read_to_string(&requirements).unwrap();
    let mut omitted = seed.args.clone();
    omitted.truncate(11);
    let mut output = Vec::new();
    assert!(
        command_with_elapsed(
            &omitted,
            &mut output,
            || panic!("omitted accounting read time"),
            &mut || Duration::ZERO
        )
        .is_err()
    );
    assert!(output.is_empty());
    for changed in [
        document.replace("\"identity\":null", "\"identity\":{}"),
        document.replace(
            &format!("\"authority_epoch\":{}", seed.before.control.ledger.epoch),
            &format!("\"authority_epoch\":{}", u64::MAX),
        ),
        document.replace(
            policy_document(CONFIG),
            r#"{"generation":99,"nodes":[{"op":"payload_at_most","maximum":128}]}"#,
        ),
    ] {
        assert_ne!(changed, document);
        fs::write(&requirements, changed).unwrap();
        let mut output = Vec::new();
        assert!(
            command_with_elapsed(
                &seed.args,
                &mut output,
                || panic!("changed independent contract read time"),
                &mut || Duration::ZERO
            )
            .is_err()
        );
        assert!(output.is_empty());
        assert_eq!(
            fs::read(seed.config.store.join("delivery.bin")).unwrap(),
            original
        );
    }
    assert!(!root.0.join("history-after.bin").exists());
}

#[test]
fn late_response_failure_keeps_acknowledged_history_and_repairs_without_another_transaction() {
    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("injected response failure"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let root = Root::new();
    let mut seed = seed(&root, true, true);
    let error = command_with_elapsed(&seed.args, &mut Broken, || ElapsedTick(2), &mut || {
        Duration::ZERO
    })
    .unwrap_err();
    assert!(error.contains("acknowledged at revision"), "{error}");
    assert!(error.contains("no effect retry was sent"), "{error}");
    assert!(root.0.join("history-after.bin").is_file());
    let after = publication(&seed);
    assert_eq!(after.revision, seed.before.revision + 3);
    assert_eq!(after.executions, 1);
    let canonical = fs::read(seed.config.store.join("delivery.bin")).unwrap();
    set(
        &mut seed.args,
        "--retain-history-anchor",
        &root.0.join("repaired.bin"),
    );
    seed.args.push("--recover-receipt-checkpoint".into());
    command_with_elapsed(
        &seed.args,
        &mut Vec::new(),
        || panic!("response failure cannot repeat reconciliation"),
        &mut || Duration::ZERO,
    )
    .unwrap();
    assert_eq!(
        fs::read(seed.config.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert_eq!(
        fs::read(root.0.join("repaired.bin")).unwrap(),
        fs::read(root.0.join("history-after.bin")).unwrap()
    );
}

#[test]
fn interrupted_history_export_keeps_the_old_anchor_and_repairs_only_the_exact_visible_successor() {
    let root = Root::new();
    let mut seed = seed(&root, false, true);
    let retained_input = fs::read(root.0.join("history-before.bin")).unwrap();
    let output_path = root.0.join("history-after.bin");
    let mut output = Vec::new();
    let error = command_with_elapsed(
        &seed.args,
        &mut output,
        || {
            // The output was absent at admission. A competing creation may not be
            // overwritten or turn an acknowledged transaction into permission to
            // resend the effect or append another recovery sweep.
            fs::write(&output_path, b"preserve competing output").unwrap();
            ElapsedTick(2)
        },
        &mut || Duration::ZERO,
    )
    .unwrap_err();
    assert!(error.contains("acknowledged at revision"), "{error}");
    assert!(error.contains("history retention failed"), "{error}");
    let report = json(&output);
    assert_eq!(
        field(&report, &["knowledge", "value", "history_anchor_retained"]).as_bool(),
        Some(false)
    );
    assert_eq!(
        fs::read(&output_path).unwrap(),
        b"preserve competing output"
    );
    assert_eq!(
        fs::read(root.0.join("history-before.bin")).unwrap(),
        retained_input
    );
    let after = publication(&seed);
    assert_eq!(after.revision, seed.before.revision + 3);
    assert_eq!(after.executions, 1);
    assert_eq!(
        after.control.ledger.charged,
        seed.before.control.ledger.charged
    );
    let canonical = fs::read(seed.config.store.join("delivery.bin")).unwrap();
    set(
        &mut seed.args,
        "--retain-history-anchor",
        &root.0.join("repaired.bin"),
    );
    seed.args.push("--recover-receipt-checkpoint".into());
    let mut repaired = Vec::new();
    command_with_elapsed(
        &seed.args,
        &mut repaired,
        || panic!("archive export repair cannot repeat the transaction"),
        &mut || Duration::ZERO,
    )
    .unwrap();
    assert!(root.0.join("repaired.bin").is_file());
    assert_eq!(
        field(
            &json(&repaired),
            &["knowledge", "value", "history_anchor_retained"]
        )
        .as_bool(),
        Some(true)
    );
    assert_eq!(publication(&seed), after);
    assert_eq!(
        fs::read(seed.config.store.join("delivery.bin")).unwrap(),
        canonical
    );
}

#[test]
fn receipt_deadline_before_ready_preserves_history_and_late_deadline_retains_acknowledgment() {
    for late in [false, true] {
        let root = Root::new();
        let seed = seed(&root, false, true);
        let canonical = fs::read(seed.config.store.join("delivery.bin")).unwrap();
        let committed = Cell::new(false);
        let mut output = Vec::new();
        let error = command_with_elapsed(
            &seed.args,
            &mut output,
            || {
                committed.set(true);
                ElapsedTick(2)
            },
            &mut || {
                if !late || committed.get() {
                    Duration::from_millis(seed.config.timing.runtime_ms)
                } else {
                    Duration::ZERO
                }
            },
        )
        .unwrap_err();
        assert!(error.contains("deadline"), "{error}");
        assert_eq!(committed.get(), late);
        assert!(output.is_empty());
        assert_eq!(root.0.join("history-after.bin").exists(), late);
        if late {
            assert_eq!(publication(&seed).revision, seed.before.revision + 3);
        } else {
            assert_eq!(
                fs::read(seed.config.store.join("delivery.bin")).unwrap(),
                canonical
            );
        }
    }
}
