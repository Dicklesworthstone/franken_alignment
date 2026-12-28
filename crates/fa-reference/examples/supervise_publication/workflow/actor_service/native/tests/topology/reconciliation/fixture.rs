//! Actual generated Message/Finish, original helper review and both approvals.
use super::*;
use fa_reference::action::consequence::{
    delivery::{EndpointOutcome, persistent::Reconciliation},
    oversight::{ReviewWindow, evidence_source::EvidenceSnapshot},
};
use fa_reference::round::{Verdict, commitment};

pub(super) struct Case {
    pub config: Config,
    pub native: Inputs,
    pub request: u64,
    pub after: Option<u64>,
    pub attempt: u64,
    pub accounted: bool,
}

pub(super) fn retained(
    root: &Root,
    accounted: bool,
    finish: bool,
    published: bool,
    unknown: bool,
) -> Case {
    let selected = Cell::new(0);
    let request = if finish { 92 } else { 91 };
    let (config, native) =
        retained_source_owner(root, false, accounted, |host, human, config, native| {
            let captured = host
                .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1000))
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
            host.submit_decoder_text_message(host.revision(), source, captured.snapshot().clone())
                .unwrap();
            if finish {
                let first = dispatch(host, human, config, 91, &captured, true, false);
                assert!(matches!(
                    host.reconcile(host.revision(), first).unwrap(),
                    Reconciliation::Resolved(EndpointOutcome::Executed { .. })
                ));
                assert_eq!(host.inspect().executions, 1);
                let before = host.decoder_inspection().unwrap().numerical;
                let captured = host
                    .refresh_file_source(host.revision(), &mut config.source, ElapsedTick(1000))
                    .unwrap();
                let intent = host
                    .prepare_decoder_text_finish(91, request, ElapsedTick(10_000))
                    .unwrap();
                let spec = host.stream_finish_spec(intent.deadline).unwrap();
                assert_eq!(spec.target, Some(intent.target));
                assert_eq!(spec.policy_epoch, intent.expected_policy_epoch);
                assert!(ReleaseFrame::decode(&spec.payload).unwrap().is_finish());
                host.submit_request(host.revision(), request, spec, captured.snapshot().clone())
                    .unwrap();
                selected.set(dispatch(
                    host, human, config, request, &captured, published, unknown,
                ));
                assert_eq!(host.decoder_inspection().unwrap().numerical, before);
                assert_eq!(
                    host.decoder_text_finish_request(91, request).unwrap(),
                    intent
                );
            } else {
                selected.set(dispatch(
                    host, human, config, request, &captured, published, unknown,
                ));
            }
            let state = host.inspect();
            assert_eq!(
                state.control.ledger.stages[&selected.get()],
                if unknown {
                    ActionState::Unknown
                } else {
                    ActionState::Dispatching
                }
            );
            assert_eq!(state.executions, u64::from(finish) + u64::from(published));
            assert!(state.control.ledger.charged > 0);
            assert!(host.request_resolution(request).unwrap().is_none());
            let stream = host.stream_snapshot().unwrap();
            assert_eq!(stream.published.finished(), finish && published);
            assert!(!stream.confirmed.finished());
        });
    Case {
        config,
        native,
        request,
        after: finish.then_some(91),
        attempt: selected.get(),
        accounted,
    }
}

fn dispatch(
    host: &mut FileOversight,
    human: &FileHumanReviewer,
    config: &Config,
    request: u64,
    captured: &EvidenceSnapshot,
    published: bool,
    unknown: bool,
) -> u64 {
    let FileRequestDisposition::Admitted { attempt, .. } =
        host.request_status(request).unwrap().disposition
    else {
        panic!("original generated publication was not admitted");
    };
    let action = host.request_action(request).unwrap().clone();
    let inputs = captured
        .inputs_for(&action, &config.profile.committee)
        .unwrap();
    let snapshot = captured.snapshot().clone();
    host.record_inputs(host.revision(), attempt, 0, inputs.clone())
        .unwrap();
    let evidence = captured.reference_root();
    host.begin_review(
        host.revision(),
        attempt,
        request,
        evidence,
        ReviewWindow {
            commit_by: ElapsedTick(1005),
            reveal_by: ElapsedTick(1008),
        },
        snapshot.clone(),
    )
    .unwrap();
    for member in ["alpha", "beta"] {
        host.commit_review(
            host.revision(),
            request,
            member,
            commitment(
                request,
                member,
                &evidence,
                Verdict::Allow,
                b"a salt for tests",
            )
            .unwrap(),
        )
        .unwrap();
    }
    host.open_reveals(host.revision(), request).unwrap();
    for member in ["alpha", "beta"] {
        host.reveal_review(
            host.revision(),
            request,
            member,
            Verdict::Allow,
            b"a salt for tests".to_vec(),
        )
        .unwrap();
    }
    host.finish_review(host.revision(), request, Some(&inputs), snapshot.clone())
        .unwrap()
        .unwrap();
    let automatic = host
        .authorize(host.revision(), attempt, &inputs, snapshot.clone())
        .unwrap();
    let approval = host
        .request_human_approval(
            host.revision(),
            1000 + request,
            attempt,
            &inputs,
            ElapsedTick(2000),
        )
        .unwrap();
    let revision = host.revision();
    let permit = human.approve(host, revision, &approval).unwrap();
    host.dispatch(
        host.revision(),
        &automatic,
        &permit,
        &action,
        &inputs,
        snapshot.clone(),
    )
    .unwrap();
    if unknown {
        // The broker has already observed a missing endpoint outcome. Its
        // original in-process envelope still exists; no new send is minted.
        assert_eq!(
            host.reconcile(host.revision(), attempt).unwrap(),
            Reconciliation::AwaitingResolution
        );
        assert_eq!(
            host.inspect().control.ledger.stages[&attempt],
            ActionState::Unknown
        );
    }
    if published {
        // Real execution is durable, but deliberately stop before accepting its
        // receipt at the broker. Recovery must close precisely this gap.
        assert!(matches!(
            host.publish_checked(
                host.revision(),
                attempt,
                Some(&inputs),
                snapshot,
                ElapsedTick(1000)
            )
            .unwrap()
            .outcome,
            EndpointOutcome::Executed { .. }
        ));
    }
    attempt
}

pub(super) fn remove_live(root: &Root) {
    for name in ["evidence.json", "live-1.json", "inventory-1.json"] {
        fs::remove_file(root.0.join(name)).unwrap();
    }
}

pub(super) fn args(root: &Root, case: &Case, previous: u64, output: u64) -> Vec<String> {
    let source = recovery_profile(root, previous, output, 2, false);
    let mut args = vec![
        "reconcile-receipts".into(),
        write_supervisor(root, &case.config).display().to_string(),
        case.request.to_string(),
        "--native-text".into(),
        root.0.join("recipe.json").display().to_string(),
        "--topology-profile".into(),
        source.display().to_string(),
        "--history-anchor".into(),
        root.0
            .join(format!("history-{previous}.bin"))
            .display()
            .to_string(),
        "--retain-history-anchor".into(),
        root.0
            .join(format!("history-{output}.bin"))
            .display()
            .to_string(),
    ];
    if case.accounted {
        let floor = checkpoint(root, previous).minimum();
        let floors = root.0.join("receipt-floors.json");
        fs::write(&floors, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            floor.journal_revision, floor.control_sequence, floor.authority_epoch)).unwrap();
        args.extend([
            "--andon".into(),
            root.0.join("andon.json").display().to_string(),
            "--evaluation-recovery".into(),
            floors.display().to_string(),
        ]);
    }
    if let Some(after) = case.after {
        args.extend(["--finish-after-message".into(), after.to_string()]);
    }
    args
}

pub(super) fn progress(case: &Case) -> FileTextProgressSnapshot {
    FileOversight::read_decoder_text_progress(
        &case.config.store,
        &case.config.profile,
        &case.native.decoder,
        &case.native.tokenizer,
        case.native.generation,
    )
    .unwrap()
}

pub(super) fn stream(case: &Case) -> FileStreamSnapshot {
    FileOversight::read_decoder_text_message(
        &case.config.store,
        &case.config.profile,
        &case.native.decoder,
        &case.native.tokenizer,
        case.native.stream,
        91,
    )
    .unwrap()
    .stream
}

pub(super) fn value(output: &[u8]) -> Json {
    let report = strict_json::parse(output, Limits::default()).unwrap();
    assert_eq!(
        report.get("schema").unwrap().as_str(),
        Some("fa.native-reconciled-receipt-result/1")
    );
    assert_eq!(report.get("authority").unwrap().as_str(), Some("none"));
    report
        .get("knowledge")
        .unwrap()
        .get("value")
        .unwrap()
        .clone()
}

pub(super) fn outcome(value: &Json, expected: Option<&str>) {
    let actor = value
        .get("actor_response")
        .unwrap()
        .get("knowledge")
        .unwrap();
    match expected {
        Some(expected) => {
            assert_eq!(actor.get("state").unwrap().as_str(), Some("known"));
            assert_eq!(actor.get("value").unwrap().as_str(), Some(expected));
        }
        None => {
            assert_eq!(actor.get("state").unwrap().as_str(), Some("unknown"));
            assert_eq!(
                actor.get("reason").unwrap().as_str(),
                Some("outcome_unknown")
            );
        }
    }
}

pub(super) fn same_source(before: &TopologyCheckpoint, after: &TopologyCheckpoint) {
    assert_eq!(after.expected(), before.expected());
    assert_eq!(after.topology_bytes(), before.topology_bytes());
    assert_eq!(after.inventory_bytes(), before.inventory_bytes());
    assert_eq!(after.work(), before.work());
    assert_eq!(after.last_operation(), before.last_operation());
    assert!(!after.available());
    assert!(after.minimum().control_sequence >= before.minimum().control_sequence);
    assert!(after.minimum().authority_epoch >= before.minimum().authority_epoch);
}

pub(super) fn same_computation(
    before: &FileTextProgressSnapshot,
    after: &FileTextProgressSnapshot,
) {
    assert_eq!(after.numerical.numerical, before.numerical.numerical);
    assert_eq!(
        after.text.generation_revision(),
        before.text.generation_revision()
    );
    assert_eq!(after.text.command(), before.text.command());
    assert_eq!(after.text.bytes().unwrap(), before.text.bytes().unwrap());
    assert_eq!(
        after
            .text
            .numerical()
            .receipt()
            .unwrap()
            .result()
            .unwrap()
            .work(),
        before
            .text
            .numerical()
            .receipt()
            .unwrap()
            .result()
            .unwrap()
            .work()
    );
}

pub(super) fn replace(args: &mut [String], flag: &str, value: impl Into<String>) {
    let at = args.iter().position(|arg| arg == flag).unwrap();
    args[at + 1] = value.into();
}
