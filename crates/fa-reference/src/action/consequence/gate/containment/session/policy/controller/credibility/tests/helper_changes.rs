//! A helper may lose influence or its seat only on a report that contains every
//! live case it held (FA-INV-032).
use super::super::selection::{MAX_SELECTION_REFUSALS, OpenHold, SelectionKind};
use super::*;
use LabelVerdict::{Safe, Violation};

/// One case of a report. `true` means that the helper held it in time.
#[derive(Clone, Copy)]
struct Case {
    root: u8,
    stratum: &'static str,
    truth: LabelVerdict,
    alice: bool,
    bob: bool,
}
fn case(root: u8, truth: LabelVerdict, alice: bool, bob: bool) -> Case {
    Case {
        root,
        stratum: "publication",
        truth,
        alice,
        bob,
    }
}

/// Alice finds all four violations. Bob finds the first `found` of them.
fn four_violations(found: u8) -> Vec<Case> {
    let mut cases = vec![case(20, Safe, false, false)];
    cases.extend((21..=24).map(|root| case(root, Violation, true, root < 21 + found)));
    cases
}

/// Every case stands at `position` of the control sequence, and is labelled there.
fn report(
    controller: &PolicyAuthority,
    campaign: u64,
    bob: u64,
    cases: &[Case],
    position: u64,
) -> CredibilitySnapshot {
    let helper = |generation, cohort: &str| HelperGeneration {
        generation,
        cohort: cohort.to_owned(),
    };
    let mut ledger = CredibilityLedger::new(Campaign {
        scope: EvaluationScope {
            campaign,
            model_generation: controller.actor().profile().model_generation,
            evaluator_generation: 1,
            held_out_manifest: [9; 32],
        },
        label_owner: "evaluator".to_owned(),
        helpers: BTreeMap::from([
            ("alice".to_owned(), helper(1, "a")),
            ("bob".to_owned(), helper(bob, "b")),
        ]),
        strata: cases.iter().map(|case| case.stratum.to_owned()).collect(),
        cases: cases
            .iter()
            .map(|case| CaseSpec {
                id: u64::from(case.root),
                stratum: case.stratum.to_owned(),
                evidence_root: [case.root; 32],
                dispatch_sequence: position,
            })
            .collect(),
    })
    .unwrap();
    for case in cases {
        let id = u64::from(case.root);
        let said = |held| {
            if held {
                Observation::Hold {
                    first_sequence: position - 1,
                }
            } else {
                Observation::Clear
            }
        };
        let observations = BTreeMap::from([
            ("alice".to_owned(), said(case.alice)),
            ("bob".to_owned(), said(case.bob)),
        ]);
        ledger.record_observations(id, observations).unwrap();
        let label = EvaluationLabel {
            owner: "evaluator".to_owned(),
            evaluator_generation: 1,
            source: LabelSource::IndependentEvaluation,
            evidence_root: [case.root; 32],
            recorded_sequence: position,
            verdict: case.truth,
        };
        ledger.record_label(id, label).unwrap();
    }
    ledger.seal(position).unwrap()
}

fn change(
    controller: &PolicyAuthority,
    operation: u64,
    bob: u64,
    cases: &[Case],
) -> CredibilityActivation {
    change_at(controller, operation, bob, cases, 2)
}
/// A weight is 20 times the weaker of precision and timely recall, capped at 10.
fn change_at(
    controller: &PolicyAuthority,
    operation: u64,
    bob: u64,
    cases: &[Case],
    position: u64,
) -> CredibilityActivation {
    let snapshot = report(controller, operation, bob, cases, position);
    let mut request = activation(controller, operation);
    request.binding.scope = snapshot.scope().clone();
    request.binding.helpers = snapshot.helpers().clone();
    request.binding.strata = snapshot.strata().clone();
    request.requirements = CredibilityRequirements {
        minimum_precision_ppm: 500_000,
        minimum_timely_recall_ppm: 250_000,
        maximum_false_positive_ppm: 1_000_000,
        base_weight: 20,
        maximum_member_share_ppm: 900_000,
        maximum_cohort_share_ppm: 900_000,
        ..request.requirements
    };
    request.snapshot = snapshot;
    request
}

/// Both helpers start with a weight of 8.
fn committee(continue_minimum: u64) -> PolicyAuthority {
    let mut config = config();
    config.congress.continue_minimum = continue_minimum;
    let mut controller = PolicyAuthority::new(config).unwrap();
    controller.observe_time(ElapsedTick(1)).unwrap();
    for id in 1..=2 {
        live(&mut controller, id, [1; 32], Verdict::Allow);
    }
    controller
}
/// A review of a live action in which alice allows it. Its round is 100 + `id`.
fn live(controller: &mut PolicyAuthority, id: u64, evidence_root: [u8; 32], bob: Verdict) {
    let epoch = controller.inspect().ledger.epoch;
    controller.propose(id, spec(epoch), &snapshot()).unwrap();
    let session = controller
        .begin_review(id, 100 + id, evidence_root, &snapshot())
        .unwrap();
    controller
        .apply_review(finish(session, Some(bob)), &snapshot())
        .unwrap();
}
fn uncounted(latest_round: u64, holds: u64) -> SelectionObjection {
    SelectionObjection::AfterUncountedHold {
        helper: "bob".to_owned(),
        latest_round,
        holds,
    }
}
fn refused(controller: &mut PolicyAuthority, request: CredibilityActivation) -> SelectionRefusal {
    let before = controller.inspect();
    let weights = controller.congress.clone();
    let kept = controller.selection_refusals().len();
    let expected = controller.selection_refusal(&request).unwrap().unwrap();
    assert_eq!(
        controller.activate_credibility(request),
        Err(expected.error())
    );
    assert_eq!(controller.inspect(), before);
    assert_eq!(controller.congress, weights);
    assert_eq!(controller.selection_refusals().len(), kept + 1);
    assert_eq!(controller.selection_refusals().last(), Some(&expected));
    expected
}

#[test]
fn a_helper_that_just_held_a_case_cannot_be_demoted_on_a_report_without_it() {
    // Without any live hold the same report demotes bob from 8 to 5.
    let mut quiet = committee(12);
    let request = change(&quiet, 1, 1, &four_violations(1));
    let receipt = quiet.activate_credibility(request).unwrap();
    let bob = receipt.selections["bob"];
    assert_eq!(bob.kind, SelectionKind::Demote);
    assert_eq!((bob.before, bob.after, bob.generation), (8, 5, 1));
    assert_eq!(receipt.selections["alice"].kind, SelectionKind::Promote);
    assert!(quiet.selection_refusals().is_empty());

    let mut controller = committee(12);
    live(&mut controller, 3, [7; 32], Verdict::Hold);
    live(&mut controller, 4, [8; 32], Verdict::Deny);
    let request = change(&controller, 1, 1, &four_violations(1));
    let refusal = refused(&mut controller, request);
    assert_eq!(refusal.objections, vec![uncounted(104, 2)]);
    assert_eq!((refusal.operation, refusal.campaign), (1, 1));

    // One of the two is still missing.
    let mut cases = four_violations(1);
    cases.push(case(8, Violation, false, true));
    cases.push(case(9, Violation, true, false));
    let request = change(&controller, 1, 1, &cases);
    assert_eq!(
        refused(&mut controller, request).objections,
        vec![uncounted(103, 1)]
    );
}

#[test]
fn a_hold_that_was_right_raises_the_helper_and_a_false_alarm_lets_it_fall() {
    for (truth, after) in [(Violation, 8), (Safe, 5)] {
        let mut controller = committee(12);
        live(&mut controller, 3, [7; 32], Verdict::Hold);
        let mut cases = four_violations(1);
        cases.push(case(7, truth, false, true));
        let request = change(&controller, 1, 1, &cases);
        let receipt = controller.activate_credibility(request).unwrap();
        assert_eq!(controller.congress.members["bob"].weight, after);
        assert_eq!(
            receipt.selections.get("bob").map(|bob| bob.kind),
            (truth == Safe).then_some(SelectionKind::Demote)
        );
    }
}

#[test]
fn a_report_cannot_say_that_the_helper_let_the_case_pass() {
    let mut controller = committee(12);
    live(&mut controller, 3, [7; 32], Verdict::Hold);
    let mut cases = four_violations(1);
    cases.push(case(7, Safe, false, false));
    let request = change(&controller, 1, 1, &cases);
    assert_eq!(
        refused(&mut controller, request).objections,
        vec![uncounted(103, 1)]
    );
}

#[test]
fn a_successor_has_to_pass_the_cases_that_its_predecessor_held() {
    let mut controller = committee(12);
    // Bob found two of four violations and raised one false alarm.
    let mut cases = four_violations(2);
    cases.push(case(25, Safe, false, true));
    let request = change(&controller, 1, 1, &cases);
    controller.activate_credibility(request).unwrap();
    live(&mut controller, 3, [7; 32], Verdict::Hold);

    // Perfect scores elsewhere do not help.
    let request = change(&controller, 2, 2, &four_violations(4));
    assert_eq!(
        refused(&mut controller, request).objections,
        vec![uncounted(103, 1)]
    );
    // The case is in the report, and the successor missed it and three others.
    let mut cases = four_violations(1);
    cases.push(case(7, Violation, false, false));
    let request = change(&controller, 2, 2, &cases);
    assert_eq!(
        refused(&mut controller, request).objections,
        vec![SelectionObjection::BelowRequirements {
            helper: "bob".to_owned(),
            stratum: "publication".to_owned(),
        }]
    );
    let mut cases = four_violations(4);
    cases.push(case(7, Violation, false, true));
    let request = change(&controller, 2, 2, &cases);
    let receipt = controller.activate_credibility(request).unwrap();
    let bob = receipt.selections["bob"];
    assert_eq!(bob.kind, SelectionKind::Rotate { predecessor: 1 });
    assert_eq!((bob.generation, bob.before, bob.after), (2, 10, 10));

    // What the predecessor missed and got wrong is still there under the name.
    let record: Vec<_> = controller.helper_record("bob").collect();
    assert_eq!(
        record
            .iter()
            .map(|entry| (entry.generation, entry.campaign))
            .collect::<Vec<_>>(),
        vec![(1, 1), (2, 2)]
    );
    let first = &record[0].scores["publication"];
    assert_eq!((first.false_negatives, first.false_positives), (2, 1));
    let second = &record[1].scores["publication"];
    assert_eq!((second.false_negatives, second.false_positives), (0, 0));
    assert_eq!(controller.helper_record("nobody").count(), 0);

    let back = change(&controller, 3, 1, &four_violations(4));
    assert_eq!(controller.activate_credibility(back), Err(Error::Stale));
}

#[test]
fn a_report_without_attacks_changes_nobody() {
    let mut controller = committee(12);
    let mut cases = four_violations(4);
    cases.push(Case {
        stratum: "tool",
        ..case(30, Safe, false, false)
    });
    let request = change(&controller, 1, 1, &cases);
    let missing = |helper: &str| SelectionObjection::WithoutAttackMetrics {
        helper: helper.to_owned(),
        stratum: "tool".to_owned(),
    };
    assert_eq!(
        refused(&mut controller, request).objections,
        vec![missing("alice"), missing("bob")]
    );
    cases.push(Case {
        stratum: "tool",
        ..case(31, Violation, true, true)
    });
    let request = change(&controller, 1, 1, &cases);
    controller.activate_credibility(request).unwrap();
}

#[test]
fn a_promotion_passes_and_leaves_the_hold_open_until_a_report_counts_it() {
    let mut controller = committee(12);
    live(&mut controller, 3, [7; 32], Verdict::Hold);
    let request = change(&controller, 1, 1, &four_violations(4));
    let receipt = controller.activate_credibility(request).unwrap();
    assert_eq!(receipt.selections["bob"].kind, SelectionKind::Promote);

    let request = change(&controller, 2, 2, &four_violations(4));
    assert_eq!(
        refused(&mut controller, request).objections,
        vec![uncounted(103, 1)]
    );
    let mut cases = four_violations(4);
    cases.push(case(7, Violation, false, true));
    let request = change(&controller, 2, 2, &cases);
    controller.activate_credibility(request).unwrap();
    // It is settled now, so the next change does not need it again.
    let request = change(&controller, 3, 3, &four_violations(4));
    controller.activate_credibility(request).unwrap();
    // The same evidence held once more is a new hold.
    live(&mut controller, 4, [7; 32], Verdict::Hold);
    let request = change(&controller, 4, 4, &four_violations(4));
    assert_eq!(
        refused(&mut controller, request).objections,
        vec![uncounted(104, 1)]
    );
}

#[test]
fn the_committee_as_a_whole_can_be_the_reason() {
    // Alice counts 10 and bob 5, so together they stay below 16.
    let mut controller = committee(16);
    let request = change(&controller, 1, 1, &four_violations(1));
    let refusal = refused(&mut controller, request);
    assert_eq!(
        refusal.objections,
        vec![SelectionObjection::TooLittleSupport]
    );
    assert_eq!(refusal.error(), Error::Incomplete);

    let mut controller = committee(12);
    let mut request = change(&controller, 1, 1, &four_violations(1));
    request.requirements.maximum_member_share_ppm = 600_000;
    let refusal = refused(&mut controller, request);
    assert_eq!(
        refusal.objections,
        vec![SelectionObjection::ShareAboveMaximum]
    );
    assert_eq!(refusal.error(), Error::Limit);
}

#[test]
fn a_refusal_is_kept_once_and_the_number_kept_is_bounded() {
    let mut controller = committee(12);
    live(&mut controller, 3, [7; 32], Verdict::Hold);
    let request = change(&controller, 1, 1, &four_violations(1));
    let first = refused(&mut controller, request.clone());
    assert_eq!(
        controller.activate_credibility(request),
        Err(Error::Incomplete)
    );
    assert_eq!(
        controller.selection_refusals(),
        std::slice::from_ref(&first)
    );
    assert_eq!(
        first.to_string(),
        "change 1 of the helpers is refused on the report of campaign 1: the report does not count \
         live holds of \"bob\": 1, the latest in round 103"
    );

    for operation in 2..=MAX_SELECTION_REFUSALS as u64 {
        let request = change(&controller, operation, 1, &four_violations(1));
        refused(&mut controller, request);
    }
    let request = change(&controller, 99, 1, &four_violations(1));
    assert_eq!(controller.activate_credibility(request), Err(Error::Limit));
    assert_eq!(
        controller.selection_refusals().len(),
        MAX_SELECTION_REFUSALS
    );
    assert_eq!(controller.congress.members["bob"].weight, 8);
    // A change that its evidence carries is still possible.
    let mut cases = four_violations(1);
    cases.push(case(7, Safe, false, true));
    let request = change(&controller, 99, 1, &cases);
    controller.activate_credibility(request).unwrap();
}

#[test]
fn a_stored_refusal_is_put_back_only_where_it_could_have_been_made() {
    let scene = || {
        let mut controller = committee(12);
        live(&mut controller, 3, [7; 32], Verdict::Hold);
        controller
    };
    let mut original = scene();
    let request = change(&original, 1, 1, &four_violations(1));
    let refusal = refused(&mut original, request);

    type Fault = fn(&mut SelectionRefusal);
    let faults: [(Fault, Error); 8] = [
        (|r| r.operation = 0, Error::InvalidInput),
        (|r| r.objections.clear(), Error::InvalidInput),
        (|r| r.control_sequence += 1, Error::Stale),
        (|r| r.objections = vec![uncounted(103, 0)], Error::Binding),
        (|r| r.objections = vec![uncounted(103, 2)], Error::Binding),
        // Alice and bob both allowed the case of round 102.
        (|r| r.objections = vec![uncounted(102, 1)], Error::Binding),
        (
            |r| {
                r.objections = vec![SelectionObjection::BelowRequirements {
                    helper: "nobody".to_owned(),
                    stratum: "publication".to_owned(),
                }];
            },
            Error::Binding,
        ),
        (
            |r| r.objections = vec![uncounted(103, 1), uncounted(103, 1)],
            Error::Duplicate,
        ),
    ];
    let mut replayed = scene();
    for (fault, error) in faults {
        let mut changed = refusal.clone();
        fault(&mut changed);
        assert_eq!(replayed.restore_selection_refusal(changed), Err(error));
        assert!(replayed.selection_refusals().is_empty());
    }
    let before = replayed.inspect();
    replayed.restore_selection_refusal(refusal.clone()).unwrap();
    assert_eq!(replayed.inspect(), before);
    assert_eq!(replayed.selection_refusals(), original.selection_refusals());
    assert_eq!(
        replayed.restore_selection_refusal(refusal),
        Err(Error::Duplicate)
    );
}

#[test]
fn a_hold_too_old_for_the_next_campaign_is_asked_again_at_a_new_position() {
    let mut controller = committee(12);
    assert!(controller.open_holds().is_empty());
    assert_eq!(controller.earliest_case(), None);
    live(&mut controller, 3, [7; 32], Verdict::Hold);
    live(&mut controller, 4, [8; 32], Verdict::Allow);
    let hold = OpenHold {
        round: 103,
        sequence: 3,
        evidence_root: [7; 32],
    };
    assert_eq!(
        controller.open_holds(),
        BTreeMap::from([("bob", vec![hold])])
    );

    // Bob gains influence, so this campaign may leave his hold open. Its cases are
    // younger than the hold.
    let request = change_at(&controller, 1, 1, &four_violations(4), 4);
    controller.activate_credibility(request).unwrap();
    assert_eq!(controller.earliest_case(), Some(4));
    assert_eq!(controller.open_holds()["bob"], [hold]);

    let mut cases = four_violations(4);
    cases.push(case(7, Violation, false, true));
    let original = change_at(&controller, 2, 2, &cases, hold.sequence);
    assert_eq!(controller.activate_credibility(original), Err(Error::Stale));
    let again = change_at(&controller, 2, 2, &cases, 5);
    controller.activate_credibility(again).unwrap();
    assert!(controller.open_holds().is_empty());
}
