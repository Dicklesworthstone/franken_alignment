//! Real BPE admission inside the original disclosure/native owner. Synthetic
//! model weights exercise custody and scheduling, not detector calibration.
use super::*;
use fa_reference::action::consequence::oversight::helper_client::native::{
    NativeEvaluationStatus, NativeEvaluationWork,
};
use fa_reference::action::consequence::oversight::helper_workers::wire::WorkerInput;

fn question(last: u8) -> Vec<u8> {
    let mut bytes = b"\0\xff".to_vec();
    for _ in 0..80 {
        bytes.extend_from_slice(b"allow");
    }
    bytes.push(last);
    bytes
}

fn quiet(worker: &mut SidecarNativeEvaluator, input: &WorkerInput) {
    assert_eq!(
        worker.begin_cooperative(input).unwrap().status,
        SidecarEvaluationStatus::Probing
    );
    let progress = worker.advance(worker.progress().revision).unwrap();
    assert_eq!(progress.status, SidecarEvaluationStatus::NativeRunning);
    assert_eq!(progress.native.status, NativeEvaluationStatus::Admitting);
    assert_eq!(progress.completed_probes, progress.declared_probes);
    assert_eq!(progress.completed_probe_work, progress.reserved_probes);
    assert_eq!(progress.native.admission_steps, 0);
    assert_eq!(progress.native.tokenization.pair_lookups, 0);
    assert_eq!(progress.native.work, NativeEvaluationWork::default());
    assert_eq!(progress.basis, None);
}

#[test]
fn cooperative_admission_preserves_binary_question_and_the_original_complete_native_result() {
    for (last, verdict) in [(b'?', Verdict::Allow), (b'!', Verdict::Deny)] {
        let question = question(last);
        let mut setup = Setup::new(&question);
        let (_round, ports) = setup.workers(10);
        let port = &ports["reviewer"];
        let packet = input(port);
        assert!(packet.actual_input().submitted_bytes().ends_with(&question));
        let queries = vec![query(0, 10.0)];
        let mut whole = evaluator(&setup, port, queries.clone(), budget(), b"allow", false);
        let mut worker = evaluator(&setup, port, queries, budget(), b"allow", false);
        assert_eq!(whole.evaluate(&packet), Ok(verdict));
        assert_eq!(whole.progress().native.admission_steps, 0);
        quiet(&mut worker, &packet);
        assert_eq!(
            worker.progress().native.tokenization.input_bytes,
            packet.actual_input().submitted_bytes().len()
        );

        let admitted = worker.progress();
        assert!(worker.begin(&packet).is_err());
        assert!(worker.begin_cooperative(&packet).is_err());
        assert_eq!(worker.progress(), admitted);
        for _ in 0..8192 {
            let before = worker.progress();
            if before.native.status == NativeEvaluationStatus::Running {
                break;
            }
            assert_eq!(before.native.status, NativeEvaluationStatus::Admitting);
            assert_eq!(
                worker.advance(before.revision + 1),
                Err(SidecarEvaluationError::Contract(Error::Stale))
            );
            assert_eq!(worker.progress(), before);
            let next = worker.advance(before.revision).unwrap();
            let steps = next.native.admission_steps - before.native.admission_steps;
            assert!((1..=256).contains(&steps));
            if next.native.status == NativeEvaluationStatus::Admitting {
                assert_eq!(steps, 256);
            }
            assert_eq!(next.native.work, NativeEvaluationWork::default());
            assert_eq!(next.native.reviewed_prompt_tokens, 0);
            assert_eq!(next.native.released_answer_tokens, 0);
            assert_eq!(next.native.finish, None);
            assert!(
                next.native.tokenization.pair_lookups
                    <= before.native.tokenization.pair_lookups + 512
            );
            assert!(
                next.native.tokenization.heap_pops <= before.native.tokenization.heap_pops + 256
            );
        }
        let admitted = worker.progress();
        assert_eq!(admitted.native.status, NativeEvaluationStatus::Running);
        assert!(admitted.native.admission_steps > 256);
        assert!(admitted.native.tokenization.merges >= 320);
        assert_eq!(admitted.native.work, NativeEvaluationWork::default());
        for _ in 0..4098 {
            let before = worker.progress();
            if matches!(before.status, SidecarEvaluationStatus::Judged(_)) {
                break;
            }
            let next = worker.advance(before.revision).unwrap();
            assert_eq!(next.native.work.position, before.native.work.position + 1);
            assert_eq!(next.native.admission_steps, admitted.native.admission_steps);
            assert_eq!(next.native.tokenization, admitted.native.tokenization);
        }
        let result = worker.progress();
        assert_eq!(result.status, SidecarEvaluationStatus::Judged(verdict));
        assert_eq!(result.basis, Some(SidecarDecisionBasis::NativeModel));
        assert_eq!(result.receive, whole.progress().receive);
        assert_eq!(
            result.completed_probe_work,
            whole.progress().completed_probe_work
        );
        let mut original_work = result.native;
        original_work.admission_steps = 0;
        assert_eq!(original_work, whole.progress().native);
        assert_eq!(worker.advance(result.revision).unwrap(), result);
    }
}

#[test]
fn cancelling_real_partial_prompt_admission_preserves_work_and_cannot_restart_either_mode() {
    let mut setup = Setup::new(&question(b'?'));
    let (_round, ports) = setup.workers(10);
    let port = &ports["reviewer"];
    let packet = input(port);
    let mut worker = evaluator(
        &setup,
        port,
        vec![query(0, 10.0)],
        budget(),
        b"allow",
        false,
    );
    quiet(&mut worker, &packet);
    worker.advance(worker.progress().revision).unwrap();
    let partial = worker.progress();
    assert_eq!(partial.native.status, NativeEvaluationStatus::Admitting);
    assert_eq!(partial.native.admission_steps, 256);
    assert!(partial.native.tokenization.pair_lookups > 0);
    assert_eq!(partial.native.work, NativeEvaluationWork::default());
    assert!(worker.cancel());
    let cancelled = worker.progress();
    assert_eq!(cancelled.status, SidecarEvaluationStatus::Cancelled);
    assert_eq!(cancelled.native.status, NativeEvaluationStatus::Cancelled);
    assert_eq!(cancelled.native.tokenization, partial.native.tokenization);
    assert_eq!(
        cancelled.native.admission_steps,
        partial.native.admission_steps
    );
    assert_eq!(cancelled.native.work, partial.native.work);
    assert_eq!(cancelled.completed_probe_work, partial.completed_probe_work);
    assert_eq!(cancelled.receive, partial.receive);
    assert_eq!(cancelled.basis, None);
    assert!(!worker.cancel());
    assert!(worker.advance(cancelled.revision).is_err());
    assert!(worker.begin_cooperative(&packet).is_err());
    assert!(worker.begin(&packet).is_err());
    assert_eq!(worker.progress(), cancelled);
    assert_eq!(setup.endpoint.execution_count(), 0);
}

#[test]
fn nonquiet_disclosure_never_begins_cooperative_prompt_admission() {
    let mut setup = refined();
    let (_round, ports) = setup.workers(11);
    let port = &ports["reviewer"];
    for (queries, verdict, basis) in [
        (
            vec![query(0, 0.0)],
            Verdict::Abstain,
            SidecarDecisionBasis::NumericalUncertainty,
        ),
        (
            vec![query(0, 0.0), query(1, 0.5)],
            Verdict::Hold,
            SidecarDecisionBasis::NumericalAlarm,
        ),
    ] {
        let mut worker = evaluator(&setup, port, queries, budget(), b"allow", false);
        worker.begin_cooperative(&input(port)).unwrap();
        for _ in 0..worker.progress().declared_probes {
            worker.advance(worker.progress().revision).unwrap();
        }
        let result = worker.progress();
        assert_eq!(result.status, SidecarEvaluationStatus::Judged(verdict));
        assert_eq!(result.basis, Some(basis));
        assert!(!result.native_started);
        assert_eq!(result.native.admission_steps, 0);
        assert_eq!(result.native.tokenization.input_bytes, 0);
        assert_eq!(result.native.work, NativeEvaluationWork::default());
    }
}
