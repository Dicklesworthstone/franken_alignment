//! A round whose judges asked for more evidence decides nothing. It may not block
//! earned trust forever, and it may not be a way to make a review disappear.
use super::*;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::oversight::credibility::{
    Assessment, CredibilityReport, EvaluationProtocol, Fraction, GroundTruth, IndependentEvaluator,
};
use fa_reference::action::consequence::oversight::sidecar::SidecarRefinementOutcome;

fn judged_owner() -> (OversightBroker, IndependentEvaluator) {
    let (mut owner, _, _) = owner(0, true, false);
    let half = Fraction {
        numerator: 1,
        denominator: 2,
    };
    let evaluator = owner
        .enable_credibility(EvaluationProtocol {
            domain: 1,
            stratum: 1,
            period: 1,
            minimum_violation_origins: 1,
            minimum_benign_origins: 1,
            precision_floor: half,
            recall_floor: half,
            false_positive_ceiling: half,
            false_stop_budget: 1,
        })
        .unwrap();
    step(&mut owner);
    (owner, evaluator)
}

fn refine(owner: &mut OversightBroker, sidecar: &mut LearnedSidecar, review: &ObservedReview) {
    assert!(matches!(
        owner.refine_learned_sidecar(sidecar, review).unwrap(),
        SidecarRefinementOutcome::Refined { .. }
    ));
}

fn apply(owner: &mut OversightBroker, sidecar: &LearnedSidecar, review: ObservedReview) {
    let input = owner.current_learned_sidecar(sidecar).unwrap().clone();
    owner
        .apply_review(review, Some(&input), &snapshot())
        .unwrap();
}

/// The first round buys more evidence, the second decides.
fn asked_then_decided(owner: &mut OversightBroker, attempt: u64, round: u64, verdict: Verdict) {
    propose(owner, attempt);
    let mut sidecar = begin(owner, attempt);
    let asked = review(owner, &sidecar, round, Verdict::Abstain);
    refine(owner, &mut sidecar, &asked);
    let decided = review(owner, &sidecar, round + 1, verdict);
    apply(owner, &sidecar, decided);
}

fn label(
    owner: &mut OversightBroker,
    evaluator: &IndependentEvaluator,
    round: u64,
    truth: GroundTruth,
) {
    let sealed = evaluator
        .assess(
            &owner.evaluation_ticket(round).unwrap(),
            Assessment {
                origin: round,
                evidence_id: [3; 32],
                truth,
            },
        )
        .unwrap();
    owner.record_evaluation(sealed).unwrap();
}

/// (every review on record, those still waiting for a result or a label)
fn counted(report: &CredibilityReport) -> (usize, usize) {
    (report.retained_cases, report.pending_cases)
}

#[test]
fn asking_for_more_evidence_stops_blocking_trust_once_a_later_round_answered() {
    for answered in [true, false] {
        let (mut owner, evaluator) = judged_owner();
        asked_then_decided(&mut owner, 1, 101, Verdict::Allow);
        asked_then_decided(&mut owner, 2, 201, Verdict::Hold);
        // One action is one case: the round that only asked is not a second one.
        let report = owner.credibility_report().unwrap();
        assert_eq!(counted(&report), (2, 2));
        for round in [101, 201] {
            assert!(matches!(
                owner.evaluation_ticket(round),
                Err(Error::Missing)
            ));
        }
        label(&mut owner, &evaluator, 102, GroundTruth::Benign);
        label(&mut owner, &evaluator, 202, GroundTruth::Violation);
        assert_eq!(counted(&owner.credibility_report().unwrap()), (2, 0));

        if !answered {
            // The same request for evidence, and then nobody ever decided.
            propose(&mut owner, 3);
            let mut sidecar = begin(&mut owner, 3);
            let asked = review(&mut owner, &sidecar, 301, Verdict::Abstain);
            refine(&mut owner, &mut sidecar, &asked);
            assert_eq!(counted(&owner.credibility_report().unwrap()), (3, 1));
        }

        let report = owner.credibility_report().unwrap();
        let before = owner.inspect();
        let promoted =
            owner.promote_credibility(before.sequence, before.ledger.epoch, report.revision);
        assert_eq!(report.qualified(), answered);
        if answered {
            let change = promoted.unwrap().change;
            assert_eq!(change.previous.members["reviewer"].weight, 1);
            assert_eq!(change.current.members["reviewer"].weight, 2);
        } else {
            assert_eq!(promoted, Err(Error::Incomplete));
            assert_eq!(owner.inspect(), before);
        }
    }
}

#[test]
fn only_a_round_on_newer_evidence_answers_and_only_for_the_same_action() {
    let (mut owner, _) = judged_owner();
    propose(&mut owner, 1);
    let mut sidecar = begin(&mut owner, 1);
    let asked = review(&mut owner, &sidecar, 101, Verdict::Abstain);
    // Two rounds that saw exactly what the first one saw.
    let stopped = review(&mut owner, &sidecar, 102, Verdict::Hold);
    refine(&mut owner, &mut sidecar, &asked);
    assert_eq!(counted(&owner.credibility_report().unwrap()), (2, 2));

    let receipt = owner.apply_review(stopped, None, &snapshot()).unwrap();
    assert_eq!(
        receipt.policy.control.decision.consequence,
        Consequence::HoldEffect
    );
    assert_eq!(
        counted(&owner.credibility_report().unwrap()),
        (2, 2),
        "a second opinion on the old evidence does not answer the question"
    );

    asked_then_decided(&mut owner, 2, 201, Verdict::Allow);
    assert_eq!(
        counted(&owner.credibility_report().unwrap()),
        (3, 3),
        "a decision about another action answers nothing here"
    );

    let decided = review(&mut owner, &sidecar, 103, Verdict::Hold);
    apply(&mut owner, &sidecar, decided);
    // The applied rounds 102, 103 and 202 wait for their labels, and nothing else.
    assert_eq!(counted(&owner.credibility_report().unwrap()), (3, 3));
    for round in [102, 103, 202] {
        assert!(owner.evaluation_ticket(round).is_ok());
    }
    assert!(owner.evaluation_ticket(101).is_err());
}

#[test]
fn a_round_that_asked_and_was_applied_itself_stays_a_case_and_an_answered_one_cannot_be() {
    for applied_first in [true, false] {
        let (mut owner, _) = judged_owner();
        propose(&mut owner, 1);
        let mut sidecar = begin(&mut owner, 1);
        let asked = review(&mut owner, &sidecar, 101, Verdict::Abstain);
        refine(&mut owner, &mut sidecar, &asked);
        if applied_first {
            let receipt = owner.apply_review(asked, None, &snapshot()).unwrap();
            assert_eq!(
                receipt.policy.control.decision.consequence,
                Consequence::HoldEffect
            );
            let decided = review(&mut owner, &sidecar, 102, Verdict::Hold);
            apply(&mut owner, &sidecar, decided);
            assert_eq!(counted(&owner.credibility_report().unwrap()), (2, 2));
            assert!(owner.evaluation_ticket(101).is_ok());
        } else {
            let decided = review(&mut owner, &sidecar, 102, Verdict::Hold);
            apply(&mut owner, &sidecar, decided);
            let before = owner.inspect();
            assert!(owner.apply_review(asked, None, &snapshot()).is_err());
            assert_eq!(owner.inspect(), before);
            assert_eq!(counted(&owner.credibility_report().unwrap()), (1, 1));
            assert!(owner.evaluation_ticket(101).is_err());
        }
        assert!(owner.evaluation_ticket(102).is_ok());
    }
}

#[test]
fn a_new_policy_answers_no_question_that_an_older_one_left_open() {
    let (mut owner, _) = judged_owner();
    propose(&mut owner, 1);
    let mut sidecar = begin(&mut owner, 1);
    let asked = review(&mut owner, &sidecar, 101, Verdict::Abstain);
    refine(&mut owner, &mut sidecar, &asked);
    assert_eq!(counted(&owner.credibility_report().unwrap()), (1, 1));

    let before = owner.inspect();
    let next = Policy::new(2, vec![Predicate::PayloadAtMost(1024)]).unwrap();
    owner
        .replace_policy(before.sequence, before.ledger.epoch, next)
        .unwrap();
    // The open round stays on record. It is no case of the new policy, so it
    // counts neither for it nor against it.
    let report = owner.credibility_report().unwrap();
    assert_eq!(counted(&report), (1, 0));
    assert_eq!(report.scoped_cases, 0);
    assert!(owner.evaluation_ticket(101).is_err());
}
