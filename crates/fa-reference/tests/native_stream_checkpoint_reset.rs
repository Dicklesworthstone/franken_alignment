//! Receipt-confirmed native stream rewind through the original journal and decoder.
//! Synthetic weights exercise ownership and accounting, not detector quality or
//! restart fidelity. Every new message still passes the original two-key path.
#![cfg(unix)]
#[path = "native_stream_checkpoint_reset/fixture.rs"]
mod fixture;

use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::activation::monitor::decoder::sampled::generation::{
    MAX_SAMPLING_ENTRIES, text::TextGenerationRequest, tokenizer::ByteBpe,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, MAX_DECODER_PRODUCTS,
};
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::{
    FilePermit, JournalError, Reconciliation, RecoveryReserve,
    observed::{
        FileHumanPermit, FileHumanReviewer, FileOversight, FileOversightProfile,
        containment::FileResetRequest,
        decoder::{
            FileDecoderConfig, checkpoint::stream::FileDecoderStreamCheckpoint,
            text::FileTextGenerationCommand,
        },
        narrowing::FileAuthorityNarrowRequest,
        stream::generated::FileTextMessageRequest,
    },
    requests::FileRequestDisposition,
};
use fa_reference::action::consequence::delivery::stream::{ReleaseFrame, StreamProfile};
use fa_reference::action::consequence::gate::{
    ReviewBinding,
    containment::session::policy::{Policy, Predicate},
};
use fa_reference::action::consequence::oversight::{
    CommitteeInput, ReviewWindow,
    evidence_source::{EvidenceIdentity, EvidenceSnapshot},
};
use fa_reference::action::{ActionState, ElapsedTick, FrozenAction, ResolvedTarget};
use fa_reference::round::{Verdict, commitment};
use fa_reference::{Error, Snapshot};
use fixture::{Directory, command, request, tokenizer};
use std::collections::BTreeMap;

fn profile() -> FileOversightProfile {
    let mut profile = fixture::host_profile();
    profile.delivery.initial_payload.clear();
    profile.delivery.total = 4096;
    profile.delivery.policy = Policy::new(1, vec![Predicate::PayloadAtMost(4096)]).unwrap();
    profile
}
fn stream() -> StreamProfile {
    StreamProfile::new(9, 1, 4, 64, 256).unwrap()
}
fn snapshot() -> Snapshot {
    Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::new(),
    }
}
fn budget() -> DecoderBudget {
    DecoderBudget {
        scalar_products: MAX_DECODER_PRODUCTS,
    }
}
fn journal(root: &Directory) -> Vec<u8> {
    std::fs::read(root.store().join("delivery.bin")).unwrap()
}
fn owner(root: &Directory) -> (FileOversight, FileHumanReviewer) {
    let (mut host, reviewer) = FileOversight::create_generated_text_stream_with_reserve(
        root.store(),
        profile(),
        stream(),
        fixture::stopped(),
        tokenizer(false),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    (host, reviewer)
}
fn generate(host: &mut FileOversight, generation: u64) {
    let input = command(host, generation, request(b"ab", 2));
    host.generate_decoder_text(host.revision(), input).unwrap();
    assert_eq!(
        host.decoder_text_progress(generation)
            .unwrap()
            .bytes()
            .unwrap(),
        b"A"
    );
}
fn submit(host: &mut FileOversight, id: u64, generation: u64) -> u64 {
    let source = FileTextMessageRequest {
        request: id,
        generation,
        generation_revision: host
            .decoder_generation_progress(generation)
            .unwrap()
            .generation_revision(),
        target: host.inspect().target,
        policy_epoch: host.inspect().control.ledger.epoch,
        deadline: ElapsedTick(100),
    };
    let status = host
        .submit_decoder_text_message(host.revision(), source, snapshot())
        .unwrap();
    let FileRequestDisposition::Admitted { attempt, .. } = status.disposition else {
        panic!("original native message must be admitted");
    };
    attempt
}
fn attempt(host: &FileOversight, request: u64) -> u64 {
    match host.request_status(request).unwrap().disposition {
        FileRequestDisposition::Admitted { attempt, .. } => attempt,
        _ => panic!("original admitted request"),
    }
}
struct Keys {
    action: FrozenAction,
    inputs: CommitteeInput,
    automatic: FilePermit,
    human: FileHumanPermit,
}
fn review(host: &mut FileOversight, reviewer: &FileHumanReviewer, request: u64) -> Keys {
    let id = attempt(host, request);
    let action = host.request_action(request).unwrap().clone();
    let captured = EvidenceSnapshot::new(
        EvidenceIdentity {
            source: 7,
            generation: 1,
            scope: profile().delivery.scope,
        },
        snapshot(),
        BTreeMap::from([("reviewer".to_owned(), b"context".to_vec())]),
    )
    .unwrap();
    let inputs = captured.inputs_for(&action, &profile().committee).unwrap();
    host.record_inputs(host.revision(), id, 0, inputs.clone())
        .unwrap();
    let round = id + 100;
    host.begin_review(
        host.revision(),
        id,
        round,
        [9; 32],
        ReviewWindow {
            commit_by: ElapsedTick(5),
            reveal_by: ElapsedTick(8),
        },
        snapshot(),
    )
    .unwrap();
    let digest = commitment(
        round,
        "reviewer",
        &[9; 32],
        Verdict::Allow,
        b"a salt for tests",
    )
    .unwrap();
    host.commit_review(host.revision(), round, "reviewer", digest)
        .unwrap();
    host.open_reveals(host.revision(), round).unwrap();
    host.reveal_review(
        host.revision(),
        round,
        "reviewer",
        Verdict::Allow,
        b"a salt for tests".to_vec(),
    )
    .unwrap();
    host.finish_review(host.revision(), round, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let automatic = host
        .authorize(host.revision(), id, &inputs, snapshot())
        .unwrap();
    let offer = host
        .request_human_approval(host.revision(), id + 1000, id, &inputs, ElapsedTick(10))
        .unwrap();
    let revision = host.revision();
    let human = reviewer.approve(host, revision, &offer).unwrap();
    Keys {
        action,
        inputs,
        automatic,
        human,
    }
}
fn dispatch(host: &mut FileOversight, keys: &Keys) {
    host.dispatch(
        host.revision(),
        &keys.automatic,
        &keys.human,
        &keys.action,
        &keys.inputs,
        snapshot(),
    )
    .unwrap();
}
fn publish_dispatched(host: &mut FileOversight, keys: &Keys, reconcile: bool) {
    let id = keys.automatic.attempt();
    let now = host.inspect().control.ledger.elapsed.unwrap();
    assert!(matches!(
        host.publish_checked(host.revision(), id, Some(&keys.inputs), snapshot(), now)
            .unwrap()
            .outcome,
        EndpointOutcome::Executed { .. }
    ));
    if reconcile {
        assert!(matches!(
            host.reconcile(host.revision(), id).unwrap(),
            Reconciliation::Resolved(EndpointOutcome::Executed { .. })
        ));
    }
}
fn publish(host: &mut FileOversight, reviewer: &FileHumanReviewer, request: u64) {
    let keys = review(host, reviewer, request);
    dispatch(host, &keys);
    publish_dispatched(host, &keys, true);
}
fn first(root: &Directory) -> (FileOversight, FileHumanReviewer) {
    let (mut host, reviewer) = owner(root);
    generate(&mut host, 7);
    submit(&mut host, 91, 7);
    publish(&mut host, &reviewer, 91);
    (host, reviewer)
}
fn capture(host: &mut FileOversight, checkpoint: u64) -> FileDecoderStreamCheckpoint {
    let numerical = host.decoder_inspection().unwrap().numerical;
    host.capture_decoder_stream_checkpoint(
        host.revision(),
        checkpoint,
        numerical.actor_revision,
        host.inspect().control.ledger.epoch,
        91,
    )
    .unwrap()
}
fn retained_targets(host: &FileOversight) -> Vec<ResolvedTarget> {
    let current = host.inspect().target;
    // Exact future versions are separately selected; one Message cannot widen
    // its retained target into permission for the next Message or Finish.
    (0..3)
        .map(|offset| ResolvedTarget {
            expected_version: current.expected_version + offset,
            ..current
        })
        .collect()
}
fn frontier(host: &mut FileOversight, operation: u64) -> u64 {
    let control = host.inspect().control;
    let selection = FileAuthorityNarrowRequest::new(
        operation,
        control.sequence,
        control.ledger.epoch,
        retained_targets(host),
    )
    .unwrap();
    host.narrow_authority(host.revision(), selection).unwrap();
    host.inspect().control.sequence
}
fn instruction(host: &FileOversight, operation: u64) -> FileResetRequest {
    let control = host.inspect().control;
    FileResetRequest {
        operation,
        expected_control_sequence: control.sequence,
        expected_actor_revision: host.decoder_inspection().unwrap().numerical.actor_revision,
        expected_authority_epoch: control.ledger.epoch,
        binding: ReviewBinding {
            round: operation + 5000,
            evidence_root: [17; 32],
            reducer_generation: 1,
        },
        retained_targets: retained_targets(host),
    }
}
fn complete(host: &mut FileOversight, generation: u64) {
    for revision in 0..4 {
        host.advance_decoder_text(host.revision(), generation, revision)
            .unwrap();
    }
    assert_eq!(
        host.decoder_text_progress(generation)
            .unwrap()
            .bytes()
            .unwrap(),
        b"A"
    );
}

#[test]
fn confirmed_message_rewind_then_fresh_native_message_and_finish_preserve_the_original_audience() {
    let root = Directory::new();
    let (mut host, reviewer) = first(&root);
    let saved = capture(&mut host, 1);
    let captured = host.stream_snapshot().unwrap();
    let original_charge = captured.publication.control.ledger.charged;
    let original_action = host.request_action(91).unwrap().clone();

    generate(&mut host, 8); // Completed generation B is never submitted.
    assert_eq!(
        host.stream_snapshot().unwrap().confirmed,
        captured.confirmed
    );
    let first_incident = frontier(&mut host, 800);
    assert!(saved.info().control_sequence < first_incident);
    let before = host.decoder_inspection().unwrap().numerical;
    let reset = instruction(&host, 900);
    let receipt = host
        .reset_decoder_stream_checkpoint(
            host.revision(),
            &saved,
            reset.clone(),
            budget(),
            first_incident,
        )
        .unwrap()
        .unwrap();
    assert!(receipt.control.restored);
    assert_eq!(receipt.control.consequence, Consequence::ResetToCheckpoint);
    assert_eq!(receipt.control.incident_count, 1);
    assert_eq!(receipt.position, saved.info().position);
    assert_eq!(receipt.sampled_draws, saved.info().sampled_draws);
    let restored = host.decoder_inspection().unwrap().numerical;
    assert!(restored.actor_revision > before.actor_revision);
    assert_eq!(
        restored.numerical.tokens,
        before.numerical.tokens + receipt.replay_numerical.tokens
    );
    let after_reset = host.stream_snapshot().unwrap();
    assert_eq!(after_reset.confirmed, captured.confirmed);
    assert_eq!(after_reset.published, captured.published);
    assert_eq!(after_reset.confirmed_target, captured.confirmed_target);
    assert_eq!(after_reset.publication.executions, 1);
    assert_eq!(
        after_reset.publication.control.ledger.charged,
        original_charge
    );
    assert_eq!(after_reset.publication.control.ledger.reserved, 0);
    assert_eq!(host.request_action(91).unwrap(), &original_action);
    assert_eq!(
        host.inspect().control.ledger.epoch,
        reset.expected_authority_epoch + 1
    );

    // The historical Message's numerical predecessor is no longer current.
    // Only the acknowledged typed reset may prepare explicit fresh intent.
    assert!(
        host.prepare_decoder_text_continuation(91, 9, request(b"ab", 2))
            .is_err()
    );
    for reused in [7, 8] {
        assert!(
            host.prepare_decoder_text_after_stream_reset(&saved, 900, reused, request(b"ab", 2),)
                .is_err()
        );
    }
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 901, 9, request(b"ab", 2),)
            .is_err()
    );
    let prepared = host
        .prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2))
        .unwrap();
    assert_eq!(prepared.position(), saved.info().position);
    let bytes = journal(&root);
    let usage = host.decoder_recovery_usage().unwrap();
    assert_eq!(
        host.reset_decoder_stream_checkpoint(0, &saved, reset.clone(), budget(), first_incident,)
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    host.begin_decoder_text_after_stream_reset(host.revision(), &saved, 900, prepared)
        .unwrap();
    complete(&mut host, 9);
    assert!(
        host.decoder_inspection()
            .unwrap()
            .numerical
            .numerical
            .tokens
            > restored.numerical.tokens
    );

    // A cached acknowledgment is historical even after subsequent real work.
    let bytes = journal(&root);
    let advanced = host.decoder_inspection().unwrap();
    assert_eq!(
        host.reset_decoder_stream_checkpoint(0, &saved, reset, budget(), first_incident,)
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(host.decoder_inspection().unwrap(), advanced);
    assert_eq!(journal(&root), bytes);
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 10, request(b"ab", 2),)
            .is_err()
    );

    submit(&mut host, 93, 9);
    let successor = host.request_action(93).unwrap();
    let frame = ReleaseFrame::decode(&successor.spec().payload).unwrap();
    assert_eq!(frame.prior_messages(), &["A"]);
    assert_eq!(frame.message(), Some("A"));
    let successor_charge = successor.spec().units;
    publish(&mut host, &reviewer, 93);
    let finish = host
        .prepare_decoder_text_finish(93, 94, ElapsedTick(100))
        .unwrap();
    let spec = host.stream_finish_spec(finish.deadline).unwrap();
    assert_eq!(spec.target, Some(finish.target));
    assert_eq!(spec.policy_epoch, finish.expected_policy_epoch);
    let finish_charge = spec.units;
    host.submit_request(host.revision(), 94, spec, snapshot())
        .unwrap();
    let numerical = host.decoder_inspection().unwrap().numerical;
    publish(&mut host, &reviewer, 94);
    let finished = host.stream_snapshot().unwrap();
    assert_eq!(
        finished.confirmed.messages().collect::<Vec<_>>(),
        ["A", "A"]
    );
    assert_eq!(finished.confirmed, finished.published);
    assert!(finished.confirmed.finished());
    assert_eq!(finished.publication.executions, 3);
    assert_eq!(
        finished.publication.control.ledger.charged,
        original_charge + successor_charge + finish_charge
    );
    assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 10, request(b"ab", 2),)
            .is_err()
    );
}

#[test]
fn capture_requires_the_exact_confirmed_native_receipt_and_checkpoint_kinds_never_alias() {
    let root = Directory::new();
    let (mut host, reviewer) = owner(&root);
    generate(&mut host, 7);
    let n = host.decoder_inspection().unwrap().numerical;
    let bytes = journal(&root);
    assert!(
        host.capture_decoder_stream_checkpoint(
            host.revision(),
            1,
            n.actor_revision,
            host.inspect().control.ledger.epoch,
            91,
        )
        .is_err()
    );
    assert_eq!(journal(&root), bytes);
    submit(&mut host, 91, 7);
    let keys = review(&mut host, &reviewer, 91);
    dispatch(&mut host, &keys);
    publish_dispatched(&mut host, &keys, false);
    let bytes = journal(&root);
    assert!(
        host.capture_decoder_stream_checkpoint(
            host.revision(),
            1,
            n.actor_revision,
            host.inspect().control.ledger.epoch,
            91,
        )
        .is_err()
    );
    assert_eq!(journal(&root), bytes);
    host.reconcile(host.revision(), attempt(&host, 91)).unwrap();
    let saved = capture(&mut host, 1);
    assert_eq!(saved.after_request(), 91);
    assert!(host.decoder_checkpoint(saved.id()).is_err());
    let legacy = host
        .capture_decoder_checkpoint(
            host.revision(),
            2,
            n.actor_revision,
            host.inspect().control.ledger.epoch,
        )
        .unwrap();
    assert!(host.decoder_stream_checkpoint(legacy.id()).is_err());

    generate(&mut host, 8);
    let bytes = journal(&root);
    assert_eq!(
        host.capture_decoder_stream_checkpoint(
            0,
            saved.id(),
            saved.info().actor_revision,
            saved.info().authority_epoch,
            91,
        )
        .unwrap()
        .info(),
        saved.info()
    );
    assert_eq!(journal(&root), bytes);
    assert!(
        host.capture_decoder_stream_checkpoint(
            host.revision(),
            3,
            host.decoder_inspection().unwrap().numerical.actor_revision,
            host.inspect().control.ledger.epoch,
            91,
        )
        .is_err()
    );
    assert_eq!(journal(&root), bytes);

    // A successful ordinary numerical reset has the same numerical position,
    // but it never acquired this typed capture's stream provenance.
    let ordinary = instruction(&host, 900);
    assert!(
        host.reset_decoder_checkpoint(host.revision(), &legacy, ordinary, budget(),)
            .unwrap()
            .unwrap()
            .control
            .restored
    );
    let bytes = journal(&root);
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2),)
            .is_err()
    );
    assert_eq!(journal(&root), bytes);
}

#[test]
fn sent_unknown_and_later_audience_states_refuse_reset_without_replay_or_charge_rewind() {
    for boundary in 0..4 {
        let root = Directory::new();
        let (mut host, reviewer) = first(&root);
        let saved = capture(&mut host, 1);
        let first_incident = frontier(&mut host, 800);
        generate(&mut host, 8);
        let id = submit(&mut host, 92, 8);
        let keys = review(&mut host, &reviewer, 92);
        dispatch(&mut host, &keys);
        match boundary {
            0 => {}
            1 => {
                host.reconcile(host.revision(), id).unwrap();
                assert_eq!(
                    host.inspect().control.ledger.stages[&id],
                    ActionState::Unknown
                );
            }
            2 => publish_dispatched(&mut host, &keys, false),
            3 => publish_dispatched(&mut host, &keys, true),
            _ => unreachable!(),
        }
        let state = host.stream_snapshot().unwrap();
        let numerical = host.decoder_inspection().unwrap();
        let usage = host.decoder_recovery_usage().unwrap();
        let bytes = journal(&root);
        let reset = instruction(&host, 900);
        assert!(
            host.reset_decoder_stream_checkpoint(
                host.revision(),
                &saved,
                reset,
                budget(),
                first_incident,
            )
            .is_err()
        );
        assert_eq!(host.stream_snapshot().unwrap(), state);
        assert_eq!(host.decoder_inspection().unwrap(), numerical);
        assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
        assert_eq!(journal(&root), bytes);
        assert!(state.publication.control.ledger.charged > 0);
        if boundary == 3 {
            assert_eq!(state.confirmed.messages().collect::<Vec<_>>(), ["A", "A"]);
            assert_ne!(state.confirmed_target.expected_version, 2);
            // A newer complete cut is capturable under its own original source;
            // equal output bytes cannot substitute it for the older checkpoint.
            let n = host.decoder_inspection().unwrap().numerical;
            assert!(
                host.capture_decoder_stream_checkpoint(
                    host.revision(),
                    2,
                    n.actor_revision,
                    host.inspect().control.ledger.epoch,
                    92,
                )
                .is_ok()
            );
        }
    }
}

#[test]
fn pending_generation_and_invalid_incident_frontier_leave_the_original_work_intact() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    let first_incident = frontier(&mut host, 800);
    for declared in [saved.info().control_sequence, first_incident + 1] {
        let bytes = journal(&root);
        let numerical = host.decoder_inspection().unwrap();
        let usage = host.decoder_recovery_usage().unwrap();
        let reset = instruction(&host, 900);
        assert!(
            host.reset_decoder_stream_checkpoint(
                host.revision(),
                &saved,
                reset,
                budget(),
                declared,
            )
            .is_err()
        );
        assert_eq!(journal(&root), bytes);
        assert_eq!(host.decoder_inspection().unwrap(), numerical);
        assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    }
    let pending = command(&host, 8, request(b"ab", 2));
    host.begin_decoder_text(host.revision(), pending.clone())
        .unwrap();
    let bytes = journal(&root);
    let numerical = host.decoder_inspection().unwrap();
    let reset = instruction(&host, 900);
    assert!(
        host.reset_decoder_stream_checkpoint(
            host.revision(),
            &saved,
            reset,
            budget(),
            first_incident,
        )
        .is_err()
    );
    assert_eq!(host.pending_decoder_text().unwrap(), Some(pending));
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.decoder_inspection().unwrap(), numerical);
}

#[test]
fn insufficient_replay_is_a_fixed_refusal_and_a_fresh_funded_operation_can_recover() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let first_incident = frontier(&mut host, 800);
    let reset = instruction(&host, 900);
    let numerical = host.decoder_inspection().unwrap().numerical;
    let audience = host.stream_snapshot().unwrap().confirmed;
    let usage = host.decoder_recovery_usage().unwrap();
    let small = DecoderBudget { scalar_products: 0 };
    assert_eq!(
        host.reset_decoder_stream_checkpoint(
            host.revision(),
            &saved,
            reset.clone(),
            small,
            first_incident,
        )
        .unwrap(),
        Err(Error::Limit)
    );
    assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
    assert_eq!(host.stream_snapshot().unwrap().confirmed, audience);
    assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    let bytes = journal(&root);
    assert_eq!(
        host.reset_decoder_stream_checkpoint(0, &saved, reset.clone(), small, first_incident,)
            .unwrap(),
        Err(Error::Limit)
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(
        host.reset_decoder_stream_checkpoint(
            host.revision(),
            &saved,
            reset,
            budget(),
            first_incident,
        ),
        Err(JournalError::Contract(Error::Binding))
    );
    let funded = instruction(&host, 901);
    assert!(
        host.reset_decoder_stream_checkpoint(
            host.revision(),
            &saved,
            funded,
            budget(),
            first_incident,
        )
        .unwrap()
        .unwrap()
        .control
        .restored
    );
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 901, 9, request(b"ab", 2),)
            .is_ok()
    );
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2),)
            .is_err()
    );
}

#[test]
fn recovered_stream_checkpoint_rebrands_its_owner_and_keeps_explicit_resume_compulsory() {
    let root = Directory::new();
    let (mut host, _) = first(&root);
    let saved = capture(&mut host, 1);
    generate(&mut host, 8);
    let first_incident = frontier(&mut host, 800);
    let reset = instruction(&host, 900);
    let receipt = host
        .reset_decoder_stream_checkpoint(
            host.revision(),
            &saved,
            reset.clone(),
            budget(),
            first_incident,
        )
        .unwrap()
        .unwrap();
    let numerical = host.decoder_inspection().unwrap().numerical;
    let audience = host.stream_snapshot().unwrap().confirmed;
    drop(host);
    let (mut host, reviewer) = FileOversight::open_generated_text_stream_with_reserve(
        root.store(),
        profile(),
        stream(),
        &fixture::stopped(),
        &tokenizer(false),
        RecoveryReserve::terminal(),
    )
    .unwrap();
    assert!(host.decoder_inspection().unwrap().paused);
    assert_eq!(host.decoder_inspection().unwrap().numerical, numerical);
    let bytes = journal(&root);
    assert_eq!(
        host.reset_decoder_stream_checkpoint(
            host.revision(),
            &saved,
            reset.clone(),
            budget(),
            first_incident,
        ),
        Err(JournalError::Contract(Error::Binding))
    );
    assert!(
        host.prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2),)
            .is_err()
    );
    assert_eq!(journal(&root), bytes);
    let recovered = host.decoder_stream_checkpoint(saved.id()).unwrap();
    assert_eq!(recovered.info(), saved.info());
    assert_eq!(recovered.after_request(), saved.after_request());
    let usage = host.decoder_recovery_usage().unwrap();
    assert_eq!(
        host.reset_decoder_stream_checkpoint(0, &recovered, reset, budget(), first_incident,)
            .unwrap()
            .unwrap(),
        receipt
    );
    assert_eq!(journal(&root), bytes);
    assert_eq!(host.decoder_recovery_usage().unwrap(), usage);
    // Recovery fences authority. The old acknowledgment stays historical even
    // though its restored numerical position happens to match today's owner.
    assert!(
        host.prepare_decoder_text_after_stream_reset(&recovered, 900, 9, request(b"ab", 2),)
            .is_err()
    );
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let fresh = instruction(&host, 901);
    let fresh_receipt = host
        .reset_decoder_stream_checkpoint(
            host.revision(),
            &recovered,
            fresh,
            budget(),
            first_incident,
        )
        .unwrap()
        .unwrap();
    assert!(fresh_receipt.control.restored);
    assert!(host.decoder_inspection().unwrap().paused);
    let prepared = host
        .prepare_decoder_text_after_stream_reset(&recovered, 901, 9, request(b"ab", 2))
        .unwrap();
    let bytes = journal(&root);
    assert!(
        host.begin_decoder_text_after_stream_reset(
            host.revision(),
            &recovered,
            901,
            prepared.clone(),
        )
        .is_err()
    );
    assert_eq!(journal(&root), bytes);
    let n = host.decoder_inspection().unwrap().numerical;
    host.resume_decoder(host.revision(), n.actor_revision, n.position)
        .unwrap();
    host.begin_decoder_text_after_stream_reset(host.revision(), &recovered, 901, prepared)
        .unwrap();
    complete(&mut host, 9);
    submit(&mut host, 93, 9);
    publish(&mut host, &reviewer, 93);
    let state = host.stream_snapshot().unwrap();
    assert_eq!(state.confirmed.messages().collect::<Vec<_>>(), ["A", "A"]);
    assert_eq!(state.confirmed, state.published);
    assert_eq!(state.publication.executions, 2);
    assert_eq!(audience.messages().collect::<Vec<_>>(), ["A"]);
}

#[test]
fn stream_reset_cancels_an_undispatched_successor_then_requires_fresh_publication_keys() {
    let root = Directory::new();
    let (mut host, reviewer) = first(&root);
    let saved = capture(&mut host, 1);
    let audience = host.stream_snapshot().unwrap().confirmed;
    let charged = host.inspect().control.ledger.charged;
    let first_incident = frontier(&mut host, 800);
    generate(&mut host, 8);
    let id = submit(&mut host, 92, 8);
    let old = review(&mut host, &reviewer, 92);
    let ledger = host.inspect().control.ledger;
    assert_eq!(ledger.stages[&id], ActionState::Authorized);
    assert_eq!(ledger.reserved, old.action.spec().units);
    assert_eq!(host.stream_snapshot().unwrap().pending, None);
    assert_eq!(host.stream_snapshot().unwrap().confirmed, audience);
    let reset = instruction(&host, 900);
    let receipt = host
        .reset_decoder_stream_checkpoint(host.revision(), &saved, reset, budget(), first_incident)
        .unwrap()
        .unwrap();
    assert!(receipt.control.restored);
    assert_eq!(receipt.control.cancelled, vec![id]);
    assert_eq!(receipt.control.refunded_units, ledger.reserved);
    assert_eq!(
        host.inspect().control.ledger.stages[&id],
        ActionState::Cancelled
    );
    assert_eq!(host.inspect().control.ledger.charged, charged);
    assert_eq!(host.inspect().control.ledger.reserved, 0);
    assert_eq!(
        host.inspect().control.ledger.available,
        ledger.available + ledger.reserved
    );
    assert!(
        host.dispatch(
            host.revision(),
            &old.automatic,
            &old.human,
            &old.action,
            &old.inputs,
            snapshot(),
        )
        .is_err()
    );
    let prepared = host
        .prepare_decoder_text_after_stream_reset(&saved, 900, 9, request(b"ab", 2))
        .unwrap();
    assert_eq!(host.stream_snapshot().unwrap().confirmed, audience);
    assert_eq!(host.inspect().executions, 1);
    host.begin_decoder_text_after_stream_reset(host.revision(), &saved, 900, prepared)
        .unwrap();
    complete(&mut host, 9);
    submit(&mut host, 93, 9);
    publish(&mut host, &reviewer, 93);
    assert_eq!(host.inspect().executions, 2);
    let final_state = host.stream_snapshot().unwrap();
    assert_eq!(
        final_state.confirmed.messages().collect::<Vec<_>>(),
        ["A", "A"]
    );
    assert_eq!(final_state.confirmed, final_state.published);
    assert_eq!(
        host.inspect().control.ledger.stages[&id],
        ActionState::Cancelled
    );
}

#[path = "native_stream_checkpoint_reset/cooperative.rs"]
mod cooperative;

#[path = "native_stream_checkpoint_reset/live_operator.rs"]
mod live_operator;
