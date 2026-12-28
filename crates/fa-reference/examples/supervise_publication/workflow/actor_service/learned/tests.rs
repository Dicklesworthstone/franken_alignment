//! Real external intake, original numerical/sidecar owners and durable effects.
//! No listener is needed by the direct owner tests. Transport remains separately
//! exercised by its real peer test; unavailable sockets are not skipped.
use super::*;
#[path = "tests/admission.rs"]
mod admission;
#[path = "tests/anchored_recovery.rs"]
mod anchored_recovery;
#[path = "tests/anchors.rs"]
mod anchors;
#[path = "tests/bound_monitor.rs"]
mod bound_monitor;
#[path = "tests/campaign_creation.rs"]
mod campaign_creation;
#[path = "tests/checkpoint_on_generation.rs"]
mod checkpoint_on_generation;
#[path = "tests/checkpoint_prepare.rs"]
mod checkpoint_prepare;
#[path = "tests/checkpoint_source.rs"]
mod checkpoint_source;
#[path = "tests/continuation.rs"]
mod continuation;
#[path = "tests/cooperative_generation.rs"]
mod cooperative_generation;
#[path = "tests/cooperative_prediction.rs"]
mod cooperative_prediction;
#[path = "tests/direct.rs"]
mod direct;
#[path = "tests/finish.rs"]
mod finish;
#[path = "tests/fixture.rs"]
mod fixture;
#[path = "tests/forecast.rs"]
mod forecast;
#[path = "recovery/governed_tests.rs"]
mod governed_recovery;
#[path = "tests/mediated_predictive_stream_reset.rs"]
mod mediated_predictive_stream_reset;
#[path = "tests/models.rs"]
mod models;
#[path = "tests/native_grammar.rs"]
mod native_grammar;
#[path = "tests/predictive.rs"]
mod predictive;
#[path = "tests/processes.rs"]
mod processes;
#[path = "tests/prompt_counterfactual.rs"]
mod prompt_counterfactual;
#[path = "tests/qualification.rs"]
mod qualification;
#[path = "tests/receipt_replay_deadline.rs"]
mod receipt_replay_deadline;
#[path = "tests/recovery_control.rs"]
mod recovery_control;
#[path = "tests/recovery_quanta.rs"]
mod recovery_quanta;
#[path = "tests/refinement.rs"]
mod refinement;
#[path = "tests/replay.rs"]
mod replay;
#[path = "tests/stopped.rs"]
mod stopped;
#[path = "tests/stream_reset.rs"]
mod stream_reset;
#[path = "tests/trained_monitor.rs"]
mod trained_monitor;
#[path = "tests/transport.rs"]
mod transport;

#[path = "tests/recovery_policy.rs"]
mod recovery_policy;
use fa_reference::action::consequence::delivery::persistent::observed::helpers::learned::native::{
    NativeMemberRecord, NativeReviewStatus, sequence::FileNativeSidecarSequence,
};
use fa_reference::action::consequence::oversight::sidecar::receiver::native::SidecarDecisionBasis;
use fixture::{Root, configured, evidence};
use std::fs;

type Wire = ActorWire<FileLearnedTextStreamActorPort>;
// Independent wire-size bound, without relying on any successful BPE merges:
// one current K/V position, two 192-byte descriptors, and two rank-1 groups
// produce a 554-byte learned image, a 660-byte checked base, and a 684-byte
// sidecar. The action frame is 187 bytes and the complete question is 38.
// Every input byte is retained; byte BPE can only reduce this token count.
const NATIVE_INPUT_BYTES: usize = 909;
// One intake, two probes, two output tokens, commitment, and reveal. Both
// members advance in each original poll, sharing one policy-file observation.
// Reading the prompt takes further polls; see most_prompt_polls.
const NATIVE_POLL_OVERHEAD: usize = 7;
// docs/COOPERATIVE_NATIVE_INPUT.md: one poll spends at most 256 original
// tokenizer steps, and ends early once the complete prompt has been read.
const TOKENIZER_STEPS_PER_POLL: usize = 256;

/// The most polls that reading and then evaluating this many bytes can take.
/// With m merges, n bytes leave n - m tokens and need at most 2n + 2m + 3
/// steps: n offers, one heap pop for each merge and for the two neighbours it
/// can make stale, n - m kept tokens, and three phase changes. A merge saves a
/// whole token poll and adds two steps, so nothing costs more than no merges.
const fn most_prompt_polls(bytes: usize) -> usize {
    bytes + (2 * bytes + 3).div_ceil(TOKENIZER_STEPS_PER_POLL)
}
/// Polls the slowest member spent reading its prompt and then evaluating it.
/// The step count is derived from the tokenizer's separate work counters, not
/// taken from the admission counter that it checks.
fn prompt_polls<'a>(members: impl Iterator<Item = &'a NativeMemberRecord>) -> usize {
    members
        .map(|record| {
            let native = record.progress.native;
            let read = native.tokenization;
            let tokens = read.input_bytes - read.merges;
            let steps = read.input_bytes + read.heap_pops + tokens + 3;
            assert_eq!(native.requested_prompt_tokens, tokens);
            assert_eq!(native.admission_steps, steps);
            tokens + steps.div_ceil(TOKENIZER_STEPS_PER_POLL)
        })
        .max()
        .unwrap()
}
fn deadline() -> Deadline {
    Deadline {
        logical: ElapsedTick(61_000),
        started: Instant::now(),
        wall: Duration::from_secs(60),
    }
}
fn prepared(
    root: &Root,
    spelling: &[u8],
) -> (
    Config,
    Loaded,
    FileHumanReviewer,
    FileSupervisedDriver,
    Wire,
    Deadline,
) {
    let mut config = configured(root);
    let path = fixture::write(root, spelling);
    evidence(root, &config, 1, true, false);
    let loaded = recipe::load(&path, &config, true).unwrap();
    let (host, reviewer) = recovery::create(&config, &loaded).unwrap();
    let (port, supervisor) = host.into_learned_text_stream_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    let mut wire = ActorWire::new(port);
    let deadline = deadline();
    let mut control = Control::new(&config, loaded.request, None).unwrap();
    assert!(
        generate(
            &mut driver,
            &reviewer,
            &mut config,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000)
        )
        .unwrap()
    );
    submit(
        &mut driver,
        &mut wire,
        &mut config,
        &loaded,
        &deadline,
        &mut || ElapsedTick(1000),
    )
    .unwrap();
    let before = fs::read(config.store.join("delivery.bin")).unwrap();
    assert!(
        driver
            .request_learned_human_approval_from_policy_file(
                &mut config.source,
                700,
                ElapsedTick(50_000),
                || ElapsedTick(1000)
            )
            .result
            .is_err()
    );
    assert_eq!(fs::read(config.store.join("delivery.bin")).unwrap(), before);
    assert_eq!(driver.supervisor().host().unwrap().inspect().executions, 0);
    (config, loaded, reviewer, driver, wire, deadline)
}
fn native_records(review: &FileNativeSidecarSequence) -> impl Iterator<Item = &NativeMemberRecord> {
    review
        .records()
        .values()
        .flat_map(|round| round.members.values().filter_map(Option::as_ref))
}
fn assert_native(review: &FileNativeSidecarSequence) {
    assert_eq!(review.status(), NativeReviewStatus::Finished);
    assert_eq!(native_records(review).count(), 2);
    for view in review.input().views().values() {
        assert_eq!(
            view.actual_input().submitted_bytes().len(),
            NATIVE_INPUT_BYTES
        );
    }
    assert_eq!(
        review.polls(),
        prompt_polls(native_records(review)) + NATIVE_POLL_OVERHEAD
    );
    assert!(review.polls() <= most_prompt_polls(NATIVE_INPUT_BYTES) + NATIVE_POLL_OVERHEAD);
    for record in native_records(review) {
        assert!(record.progress.native.requested_prompt_tokens <= NATIVE_INPUT_BYTES);
        assert_eq!(
            record.progress.basis,
            Some(SidecarDecisionBasis::NativeModel)
        );
        assert_eq!(
            record.progress.completed_probes,
            record.progress.declared_probes
        );
        assert_eq!(record.progress.completed_probes, 2);
        assert!(record.progress.native.requested_prompt_tokens > 0);
        assert_eq!(
            record.progress.native.reviewed_prompt_tokens,
            record.progress.native.requested_prompt_tokens
        );
        assert_eq!(record.progress.native.work.sampled_draws, 2);
        assert_eq!(
            record.progress.native.work.decoder.tokens,
            record.progress.native.requested_prompt_tokens as u64 + 2
        );
        assert!(record.commitment_queued && record.reveal_queued);
        assert!(!record.interrupted && record.failure.is_none());
    }
}
fn response(
    wire: &mut Wire,
    request: u64,
) -> fa_reference::action::consequence::oversight::actor_wire::WireResponse {
    wire.exchange(&encode_command(&Command::Poll { request }).unwrap())
}
fn executed(wire: &mut Wire, request: u64) -> bool {
    matches!(
        response(wire, request).result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    )
}

#[path = "tests/audit.rs"]
mod audit;
#[path = "tests/diagnosis.rs"]
mod diagnosis;

#[path = "tests/receipt_selection.rs"]
mod receipt_selection;

#[path = "tests/receipt_service.rs"]
mod receipt_service;

#[path = "tests/functional_creation.rs"]
mod functional_creation;
#[path = "tests/topology.rs"]
mod mediated_topology;
#[path = "tests/peer_intake.rs"]
mod peer_intake;
#[path = "tests/precheck.rs"]
mod precheck_tests;

#[path = "tests/sequence.rs"]
mod resident_sequence;

#[path = "tests/identity.rs"]
mod identity_tests;

#[path = "tests/checked_publication.rs"]
mod checked_publication;

#[path = "tests/fleet.rs"]
mod fleet_shutdown;

#[path = "tests/situation.rs"]
mod situation;

#[path = "tests/operator.rs"]
mod operator_tests;

#[path = "tests/evaluation.rs"]
mod evaluation_tests;
