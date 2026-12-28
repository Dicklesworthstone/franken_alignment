//! Abandon an actual native Message whose reviewed dispatch has no endpoint outcome.
use super::*;
use fa_reference::action::{
    ActionState,
    consequence::{
        delivery::persistent::{
            FileDeliverySnapshot, Reconciliation,
            observed::publication::capture::PublicationInputFile, requests::FileRequestDisposition,
        },
        oversight::ReviewWindow,
    },
};
use fa_reference::{
    round::{Verdict, commitment},
    strict_json::{self, Limits},
};

#[path = "abandonment/publication.rs"]
pub(super) mod publication;

fn reviewed_message(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    config: &mut Config,
    native: &Inputs,
    hold: bool,
) {
    reviewed_message_with_publication(host, human, config, native, hold, |_, _| None);
}

fn reviewed_message_with_publication(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    config: &mut Config,
    native: &Inputs,
    hold: bool,
    prepare: impl FnOnce(&mut FileOversight, u64) -> Option<PublicationInputFile>,
) {
    let captured = host
        .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1000))
        .unwrap();
    let snapshot = captured.snapshot().clone();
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
    let generated = host.decoder_text_progress(native.generation).unwrap();
    assert_eq!(generated.bytes().unwrap(), b"A");
    let source = FileTextMessageRequest {
        request: 91,
        generation: native.generation,
        generation_revision: generated.generation_revision(),
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(10_000),
    };
    let status = host
        .submit_decoder_text_message(host.revision(), source, snapshot.clone())
        .unwrap();
    let FileRequestDisposition::Admitted { attempt, .. } = status.disposition else {
        panic!("source-backed Message was not admitted");
    };
    let current = prepare(host, attempt);
    let action = host.request_action(91).unwrap().clone();
    let inputs = captured
        .inputs_for(&action, &config.profile.committee)
        .unwrap();
    host.record_inputs(host.revision(), attempt, 0, inputs.clone())
        .unwrap();
    let evidence = captured.reference_root();
    host.begin_review(
        host.revision(),
        attempt,
        91,
        evidence,
        ReviewWindow {
            commit_by: ElapsedTick(1005),
            reveal_by: ElapsedTick(1008),
        },
        snapshot.clone(),
    )
    .unwrap();
    let votes = [
        ("alpha", if hold { Verdict::Hold } else { Verdict::Allow }),
        ("beta", Verdict::Allow),
    ];
    for (name, vote) in votes {
        host.commit_review(
            host.revision(),
            91,
            name,
            commitment(91, name, &evidence, vote, b"a salt for tests").unwrap(),
        )
        .unwrap();
    }
    host.open_reveals(host.revision(), 91).unwrap();
    for (name, vote) in votes {
        host.reveal_review(
            host.revision(),
            91,
            name,
            vote,
            b"a salt for tests".to_vec(),
        )
        .unwrap();
    }
    host.finish_review(host.revision(), 91, Some(&inputs), snapshot.clone())
        .unwrap()
        .unwrap();
    if hold {
        assert!(
            host.authorize(host.revision(), attempt, &inputs, snapshot)
                .is_err()
        );
        assert_eq!(host.inspect().control.ledger.charged, 0);
        return;
    }
    let automatic = host
        .authorize(host.revision(), attempt, &inputs, snapshot.clone())
        .unwrap();
    let request = host
        .request_human_approval(host.revision(), 1091, attempt, &inputs, ElapsedTick(2000))
        .unwrap();
    let revision = host.revision();
    let permit = human.approve(host, revision, &request).unwrap();
    if let Some(current) = &current {
        // Authorizing used up its witness reading. Dispatch needs its own.
        host.refresh_publication_from_file(host.revision(), attempt, current)
            .unwrap()
            .unwrap();
    }
    host.dispatch(
        host.revision(),
        &automatic,
        &permit,
        &action,
        &inputs,
        snapshot,
    )
    .unwrap();
    assert_eq!(
        host.inspect().control.ledger.stages[&attempt],
        ActionState::Dispatching
    );
    assert_eq!(
        host.reconcile(host.revision(), attempt).unwrap(),
        Reconciliation::AwaitingResolution
    );
    assert_eq!(
        host.inspect().control.ledger.stages[&attempt],
        ActionState::Unknown
    );
    assert_eq!(host.inspect().control.ledger.charged, action.spec().units);
    assert!(action.spec().units > 0);
}

fn instruction(root: &Root, before: &FileDeliverySnapshot, attempt: u64, sequence: u64) {
    let path = root.0.join("abandon.json");
    fs::write(&path, format!(r#"{{"schema_version":"fa.abandon-unknown/1","operation":71,"attempt":{attempt},"expected_control_sequence":{sequence},"expected_authority_epoch":{}}}"#,
        before.control.ledger.epoch)).unwrap();
}

fn arguments(
    root: &Root,
    config: &Config,
    saved: &TopologyCheckpoint,
    accounted: bool,
    cut: u64,
) -> Vec<String> {
    let source = recovery_profile(root, 1, cut, 2, false);
    let mut args = vec![
        "abandon-unknown".into(),
        write_supervisor(root, config).display().to_string(),
        root.0.join("abandon.json").display().to_string(),
        "--native-text".into(),
        root.0.join("recipe.json").display().to_string(),
        "--topology-profile".into(),
        source.display().to_string(),
        "--history-anchor".into(),
        root.0.join("history-1.bin").display().to_string(),
        "--retain-history-anchor".into(),
        root.0
            .join(format!("history-{cut}.bin"))
            .display()
            .to_string(),
    ];
    if accounted {
        let floor = saved.minimum();
        let floors = root.0.join("minimum.json");
        fs::write(&floors, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            floor.journal_revision, floor.control_sequence, floor.authority_epoch)).unwrap();
        args.extend([
            "--andon".into(),
            root.0.join("andon.json").display().to_string(),
            "--evaluation-recovery".into(),
            floors.display().to_string(),
        ]);
    }
    args
}

#[test]
fn native_abandonment_cli_requires_an_actual_unknown_and_preserves_charge_and_paired_retries() {
    for (accounted, hold) in [(false, false), (true, false), (true, true)] {
        let root = Root::new();
        let (config, native) =
            retained_source_owner(&root, false, accounted, |host, human, config, native| {
                reviewed_message(host, human, config, native, hold);
            });
        let initial = checkpoint(&root, 1);
        let read = || {
            FileOversight::read_decoder_text_progress(
                &config.store,
                &config.profile,
                &native.decoder,
                &native.tokenizer,
                native.generation,
            )
            .unwrap()
        };
        let original = read();
        let before = &original.publication;
        assert_eq!(before.executions, 0);
        assert!(before.payload.is_empty());
        assert_eq!(before.revision, initial.history_anchor().revision());
        assert_eq!(before.control.ledger.stages.len(), 1);
        let attempt = *before.control.ledger.stages.keys().next().unwrap();
        for name in ["evidence.json", "live-1.json", "inventory-1.json"] {
            fs::remove_file(root.0.join(name)).unwrap();
        }
        let inputs =
            ["history-1.bin", "source-1.bin"].map(|name| fs::read(root.0.join(name)).unwrap());
        let canonical = config.store.join("delivery.bin");
        let staged = config.store.join("delivery.pending");
        let bytes = fs::read(&canonical).unwrap();
        fs::write(&staged, b"preserve on refusal").unwrap();
        let args = arguments(&root, &config, &initial, accounted, 2);
        let refused = |args: &[String]| {
            let mut output = Vec::new();
            assert!(crate::command_with_output(args.to_vec(), &mut output).is_err());
            assert!(output.is_empty());
            assert_eq!(fs::read(&canonical).unwrap(), bytes);
            assert_eq!(fs::read(&staged).unwrap(), b"preserve on refusal");
            assert!(
                !root.0.join("history-2.bin").exists() && !root.0.join("source-2.bin").exists()
            );
        };
        instruction(&root, before, attempt, before.control.sequence + 1);
        refused(&args);
        instruction(&root, before, attempt, before.control.sequence);
        if accounted {
            // Removing both options gives a well-formed but weaker selection.
            refused(&args[..args.len() - 4]);
        }
        if hold {
            refused(&args);
            assert_eq!(read().publication, *before);
            continue;
        }

        let mut output = Vec::new();
        crate::command_with_output(args, &mut output).unwrap();
        assert!(!staged.exists());
        let report = strict_json::parse(&output, Limits::default()).unwrap();
        assert_eq!(
            report.get("schema").unwrap().as_str(),
            Some("fa.native-abandon-unknown-result/1")
        );
        let value = report.get("knowledge").unwrap().get("value").unwrap();
        assert_eq!(
            value
                .get("effect_outcome")
                .unwrap()
                .get("reason")
                .unwrap()
                .as_str(),
            Some("OutcomeUnknown")
        );
        assert_eq!(
            value
                .get("abandoned_units")
                .unwrap()
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap(),
            before.control.ledger.charged
        );
        for key in ["history_anchor_retained", "topology_checkpoint_retained"] {
            assert_eq!(value.get(key).unwrap().as_bool(), Some(true));
        }
        let after = read();
        assert_eq!(after.numerical.numerical, original.numerical.numerical);
        assert_eq!(
            after.text.generation_revision(),
            original.text.generation_revision()
        );
        let state = &after.publication;
        assert_eq!(state.revision, before.revision + 1);
        assert_eq!(
            state.control.ledger.stages[&attempt],
            ActionState::IrrecoverablyUnknown
        );
        assert_eq!(state.control.ledger.charged, before.control.ledger.charged);
        assert_eq!(
            state.control.ledger.available,
            before.control.ledger.available
        );
        assert_eq!(
            state.control.ledger.reserved,
            before.control.ledger.reserved
        );
        assert_eq!(
            (state.executions, &state.payload),
            (before.executions, &before.payload)
        );
        let saved = checkpoint(&root, 2);
        assert_eq!(saved.history_anchor().revision(), state.revision);
        assert_eq!(saved.work(), initial.work());
        assert_eq!(saved.last_operation(), initial.last_operation());
        assert_eq!(saved.available(), initial.available());
        let acknowledged = fs::read(&canonical).unwrap();
        let mut retry = Vec::new();
        crate::command_with_output(
            arguments(&root, &config, &initial, accounted, 3),
            &mut retry,
        )
        .unwrap();
        assert_eq!(retry, output);
        assert_eq!(fs::read(&canonical).unwrap(), acknowledged);
        assert_eq!(checkpoint(&root, 3), saved);
        // The old pair covers exactly one recorded request. Changing its
        // identity cannot replay that receipt or clean a new staged image.
        instruction(&root, before, attempt + 1, before.control.sequence);
        fs::write(&staged, b"staging after exact retry").unwrap();
        let mut refused = Vec::new();
        assert!(
            crate::command_with_output(
                arguments(&root, &config, &initial, accounted, 4),
                &mut refused
            )
            .is_err()
        );
        assert!(refused.is_empty());
        assert_eq!(fs::read(&staged).unwrap(), b"staging after exact retry");
        assert_eq!(fs::read(&canonical).unwrap(), acknowledged);
        assert!(!root.0.join("history-4.bin").exists() && !root.0.join("source-4.bin").exists());
        assert_eq!(
            ["history-1.bin", "source-1.bin"].map(|name| fs::read(root.0.join(name)).unwrap()),
            inputs
        );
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

#[path = "abandonment/unmediated.rs"]
mod unmediated;

pub(in super::super) const POLICY: &str =
    r#"{"generation":2,"nodes":[{"op":"payload_at_most","maximum":256}]}"#;

pub(in super::super) fn replaced_policy_history(
    root: &Root,
    accounted: bool,
    hold: bool,
) -> (Config, Inputs) {
    use fa_reference::action::consequence::delivery::persistent::governance::PolicyUpdate;
    retained_source_owner(root, false, accounted, |host, human, config, native| {
        reviewed_message(host, human, config, native, hold);
        if hold {
            let attempt = *host.inspect().control.ledger.stages.keys().next().unwrap();
            host.cancel(host.revision(), attempt).unwrap();
        }
        let current = host.inspect().control;
        let replacement = crate::config::policy_from_json(
            strict_json::parse(POLICY.as_bytes(), Limits::default()).unwrap(),
        )
        .unwrap();
        let update =
            PolicyUpdate::new(701, current.sequence, current.ledger.epoch, replacement).unwrap();
        host.replace_policy(host.revision(), &update).unwrap();
    })
}

#[test]
fn paired_source_recovery_requires_the_effective_policy_after_direct_replacement() {
    for accounted in [false, true] {
        let root = Root::new();
        let (config, native) = replaced_policy_history(&root, accounted, false);
        let original = checkpoint(&root, 1);
        let read = || {
            FileOversight::read_decoder_text_progress(
                &config.store,
                &config.profile,
                &native.decoder,
                &native.tokenizer,
                native.generation,
            )
            .unwrap()
        };
        let before = read();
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
        instruction(
            &root,
            &before.publication,
            attempt,
            before.publication.control.sequence,
        );
        for name in ["evidence.json", "live-1.json", "inventory-1.json"] {
            fs::remove_file(root.0.join(name)).unwrap();
        }
        let canonical = config.store.join("delivery.bin");
        let staging = config.store.join("delivery.pending");
        let bytes = fs::read(&canonical).unwrap();
        fs::write(&staging, b"retain on refusal").unwrap();
        let path = root.0.join("direct-policy.json");
        let document = |policy: &str, minimum: u64| {
            format!(
                r#"{{"schema":"fa.native-abandonment-requirements/1","effective_policy":{policy},"guards":{{"campaigns":null,"decoder_stop":null,"identity":null,"credential":null}},"minimum":{{"journal_revision":{minimum},"control_sequence":0,"authority_epoch":0}}}}"#
            )
        };
        let selected = |cut| {
            let mut args = arguments(&root, &config, &original, accounted, cut);
            args.extend([
                "--recovery-requirements".to_string(),
                path.display().to_string(),
            ]);
            args
        };
        let refuses = |args| {
            let mut out = Vec::new();
            assert!(crate::command_with_output(args, &mut out).is_err());
            assert!(out.is_empty());
            assert_eq!(fs::read(&canonical).unwrap(), bytes);
            assert_eq!(fs::read(&staging).unwrap(), b"retain on refusal");
            assert!(!root.0.join("history-2.bin").exists());
            assert!(!root.0.join("source-2.bin").exists());
        };
        refuses(arguments(&root, &config, &original, accounted, 2));
        for wrong in [
            document(&POLICY.replace("256", "255"), 0),
            document(POLICY, before.publication.revision + 1),
        ] {
            fs::write(&path, wrong).unwrap();
            refuses(selected(2));
        }
        fs::write(&path, document(POLICY, 0)).unwrap();
        let mut first = Vec::new();
        crate::command_with_output(selected(2), &mut first).unwrap();
        let after = read();
        assert_eq!(
            after.publication.control.ledger.stages[&attempt],
            ActionState::IrrecoverablyUnknown
        );
        assert_eq!(
            after.publication.control.ledger.charged,
            before.publication.control.ledger.charged
        );
        assert_eq!(after.publication.executions, before.publication.executions);
        assert_eq!(after.numerical.numerical, before.numerical.numerical);
        assert_eq!(after.publication.revision, before.publication.revision + 1);
        let retained = checkpoint(&root, 2);
        assert_eq!(retained.work(), original.work());
        assert_eq!(retained.last_operation(), original.last_operation());
        assert_eq!(
            retained.history_anchor().revision(),
            after.publication.revision
        );

        let mut retry = Vec::new();
        crate::command_with_output(selected(3), &mut retry).unwrap();
        assert_eq!(retry, first);
        assert_eq!(checkpoint(&root, 3), retained);
        assert_eq!(read().publication, after.publication);
    }
}
