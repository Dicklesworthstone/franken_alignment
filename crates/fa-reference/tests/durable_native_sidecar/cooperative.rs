//! Durable congress polls include original tokenizer work. No replacement
//! owner, clock window, native reservation or effect key is introduced here.
use super::*;
use fa_reference::action::consequence::delivery::StopRequest;
use fa_reference::action::consequence::delivery::persistent::observed::helpers::learned::native::NativeMemberRecord;
use fa_reference::action::consequence::oversight::helper_client::native::{
    NativeEvaluationStatus, NativeEvaluationWork,
};
use fa_reference::action::consequence::oversight::learned_host::sidecar::workers::MAX_LEARNED_REVIEW_POLLS;

fn long_case() -> Case {
    let mut profile = profile(false);
    let mut question = b"\0\xff".to_vec();
    for _ in 0..80 {
        question.extend_from_slice(b"allow");
    }
    question.push(b'?');
    profile.committee = CommitteeContract::new(
        profile
            .committee
            .members()
            .iter()
            .map(|(name, helper)| {
                (
                    name.clone(),
                    HelperContract::new(helper.profile_at(0), 7, question.clone()).unwrap(),
                )
            })
            .collect(),
    )
    .unwrap();
    Case::with_profile(1, profile)
}

fn partial(case: &mut Case, run: &mut FileNativeSidecarReview) {
    for _ in 0..MAX_LEARNED_REVIEW_POLLS {
        if run.records().values().all(|r| r.progress.native_started) {
            break;
        }
        poll(case, run, 1).unwrap();
    }
    for record in run.records().values() {
        assert_eq!(
            record.progress.native.status,
            NativeEvaluationStatus::Admitting
        );
        assert_eq!(record.progress.native.admission_steps, 0);
        assert_eq!(record.progress.native.tokenization.pair_lookups, 0);
        assert_eq!(record.progress.native.work, NativeEvaluationWork::default());
    }
    let polls = run.polls();
    poll(case, run, 1).unwrap();
    assert_eq!(run.polls(), polls + 1);
    for record in run.records().values() {
        assert_eq!(
            record.progress.native.status,
            NativeEvaluationStatus::Admitting
        );
        assert_eq!(record.progress.native.admission_steps, 256);
        assert!(record.progress.native.tokenization.pair_lookups > 0);
        assert_eq!(record.progress.native.work, NativeEvaluationWork::default());
        assert!(!record.commitment_queued && !record.reveal_queued);
    }
}

/// Used by the original token-frontier test as well as this long-prompt control.
/// Both members have the same original input bytes and finish admission together.
pub(super) fn admit(case: &mut Case, run: &mut FileNativeSidecarReview) {
    for _ in 0..MAX_LEARNED_REVIEW_POLLS {
        if run
            .records()
            .values()
            .all(|r| r.progress.native.status == NativeEvaluationStatus::Running)
        {
            assert!(
                run.records()
                    .values()
                    .all(|r| r.progress.native.work == NativeEvaluationWork::default())
            );
            return;
        }
        let before = run.records().clone();
        let polls = run.polls();
        let reservation = run.reservation();
        poll(case, run, 1).unwrap();
        assert_eq!(run.polls(), polls + 1);
        assert_eq!(run.reservation(), reservation);
        for (member, record) in run.records() {
            let steps = record.progress.native.admission_steps
                - before[member].progress.native.admission_steps;
            assert!((1..=256).contains(&steps));
            assert_eq!(record.progress.native.work, NativeEvaluationWork::default());
            assert_eq!(record.progress.native.reviewed_prompt_tokens, 0);
            assert_eq!(record.progress.native.released_answer_tokens, 0);
            assert!(!record.commitment_queued && !record.reveal_queued);
        }
    }
    panic!("original native prompt admission exhausted the unchanged poll ceiling");
}

fn retained(run: &FileNativeSidecarReview, before: &BTreeMap<String, NativeMemberRecord>) {
    for (member, record) in run.records() {
        let original = before[member].progress;
        assert_eq!(record.progress.status, SidecarEvaluationStatus::Cancelled);
        assert_eq!(
            record.progress.native.status,
            NativeEvaluationStatus::Cancelled
        );
        assert_eq!(
            record.progress.native.tokenization,
            original.native.tokenization
        );
        assert_eq!(
            record.progress.native.admission_steps,
            original.native.admission_steps
        );
        assert_eq!(record.progress.native.work, original.native.work);
        assert_eq!(
            record.progress.completed_probe_work,
            original.completed_probe_work
        );
        assert_eq!(record.progress.receive, original.receive);
        assert_eq!(record.progress.basis, None);
        assert!(!record.commitment_queued && !record.reveal_queued);
        assert!(record.failure.is_none());
    }
}

#[test]
fn a_real_multiquantum_prompt_completes_original_commit_reveal_and_both_publication_keys() {
    let mut case = long_case();
    let members = case.members(b"allow", 0, false);
    let cost = NativeReviewCost::required(&members).unwrap();
    let mut run = case
        .start(
            members,
            NativeReviewLimits {
                native: cost,
                ..NativeReviewLimits::default()
            },
        )
        .unwrap();
    let original_input = run.input().clone();
    let numerical = case.host.learned_generation_inspection().unwrap().numerical;
    partial(&mut case, &mut run);
    let before = run.records().clone();
    let polls = run.polls();
    assert_eq!(
        run.advance(
            &mut case.host,
            run.revision() - 1,
            ElapsedTick(1),
            snapshot()
        )
        .err(),
        Some(JournalError::Contract(Error::Stale))
    );
    assert_eq!(run.records(), &before);
    assert_eq!(run.polls(), polls);
    assert_eq!(run.reservation(), cost);
    admit(&mut case, &mut run);
    assert!(run.polls() > polls);
    for record in run.records().values() {
        assert!(record.progress.native.admission_steps > 256);
        assert!(record.progress.native.tokenization.merges >= 320);
        assert_eq!(record.progress.native.work, NativeEvaluationWork::default());
    }
    drive(&mut case, &mut run);
    assert_eq!(run.status(), NativeReviewStatus::Finished);
    assert_eq!(run.input(), &original_input);
    assert_eq!(run.reservation(), cost);
    for record in run.records().values() {
        assert_eq!(
            record.progress.status,
            SidecarEvaluationStatus::Judged(Verdict::Allow)
        );
        assert_eq!(
            record.progress.basis,
            Some(SidecarDecisionBasis::NativeModel)
        );
        assert!(record.commitment_queued && record.reveal_queued);
        assert_eq!(record.progress.native.work.sampled_draws, 2);
        assert_eq!(
            record.progress.native.reviewed_prompt_tokens,
            record.progress.native.requested_prompt_tokens
        );
    }
    assert_eq!(run.outcome().unwrap().archive().commit_times.len(), 2);
    assert_eq!(
        case.host.learned_generation_inspection().unwrap().numerical,
        numerical
    );
    publish(&mut case, &run);
    assert_eq!(case.host.inspect().control.ledger.charged, 16);
}

#[test]
fn original_stop_or_source_loss_prevents_another_prompt_quantum_and_preserves_spent_work() {
    for stop in [true, false] {
        let mut case = long_case();
        let members = case.members(b"allow", 0, false);
        let mut run = case.start(members, NativeReviewLimits::default()).unwrap();
        partial(&mut case, &mut run);
        let before = run.records().clone();
        let cost = run.reservation();
        if stop {
            let state = case.host.inspect();
            let receipt = case
                .host
                .request_stop(
                    case.host.revision(),
                    StopRequest {
                        operation: 501,
                        expected_control_sequence: state.control.sequence,
                        expected_authority_epoch: state.control.ledger.epoch,
                    },
                )
                .unwrap();
            assert_eq!(receipt.cancelled(), &[1]);
        } else {
            step(&mut case.host);
        }
        let journal = case.root.bytes();
        assert!(poll(&mut case, &mut run, 1).is_err());
        assert_eq!(run.status(), NativeReviewStatus::Failed);
        retained(&run, &before);
        assert_eq!(run.reservation(), cost);
        assert!(run.outcome().is_none());
        assert_eq!(case.root.bytes(), journal);
        let closed = run.records().clone();
        let polls = run.polls();
        assert!(poll(&mut case, &mut run, 1).is_err());
        assert_eq!(run.records(), &closed);
        assert_eq!(run.polls(), polls);
        assert_eq!(run.reservation(), cost);
        assert!(
            case.host
                .authorize(case.host.revision(), 1, run.input(), snapshot())
                .is_err()
        );
        assert_eq!(case.host.inspect().executions, 0);
        assert_eq!(case.host.inspect().payload, b"initial");
    }
}

#[test]
fn the_original_commit_deadline_closes_partial_tokenization_without_a_default_vote() {
    let mut case = long_case();
    let members = case.members(b"allow", 0, false);
    let mut run = case.start(members, NativeReviewLimits::default()).unwrap();
    partial(&mut case, &mut run);
    let before = run.records().clone();
    let cost = run.reservation();
    let polls = run.polls();
    poll(&mut case, &mut run, 20).unwrap();
    assert_eq!(run.polls(), polls + 1);
    retained(&run, &before);
    assert_eq!(run.reservation(), cost);
    poll(&mut case, &mut run, 30).unwrap();
    assert_eq!(run.status(), NativeReviewStatus::Finished);
    retained(&run, &before);
    assert!(run.outcome().unwrap().archive().commit_times.is_empty());
    assert!(
        case.host
            .authorize(case.host.revision(), 1, run.input(), snapshot())
            .is_err()
    );
    assert_eq!(case.host.inspect().executions, 0);
}

#[test]
fn partial_tokenization_spends_the_existing_poll_allowance_and_exhaustion_cannot_refill_it() {
    let mut case = long_case();
    let members = case.members(b"allow", 0, false);
    // One receive, every original probe, then exactly one tokenizer quantum.
    let ceiling = members["alpha"].queries.len() + 2;
    let cost = NativeReviewCost::required(&members).unwrap();
    let mut run = case
        .start(
            members,
            NativeReviewLimits {
                polls: ceiling,
                native: cost,
                ..NativeReviewLimits::default()
            },
        )
        .unwrap();
    partial(&mut case, &mut run);
    assert_eq!(run.polls(), ceiling);
    let before = run.records().clone();
    let journal = case.root.bytes();
    assert_eq!(
        poll(&mut case, &mut run, 1).err(),
        Some(JournalError::Contract(Error::Limit))
    );
    assert_eq!(run.status(), NativeReviewStatus::Failed);
    retained(&run, &before);
    assert_eq!(run.polls(), ceiling);
    assert_eq!(run.reservation(), cost);
    assert_eq!(case.root.bytes(), journal);
    let closed = run.records().clone();
    assert!(run.cancel(run.revision()).is_err());
    assert!(poll(&mut case, &mut run, 1).is_err());
    assert_eq!(run.records(), &closed);
    assert_eq!(run.polls(), ceiling);
    assert_eq!(run.reservation(), cost);
    assert!(run.outcome().is_none());
    assert_eq!(case.host.inspect().executions, 0);
}
