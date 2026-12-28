//! A change of helpers that its report does not carry, in the stored host.
use super::*;
use crate::action::consequence::delivery::persistent::credibility::{
    SelectionKind, SelectionObjection, SelectionRefusal,
};

/// Its evidence, what it was, and whether helper "b" held it.
type Case = ([u8; 32], LabelVerdict, bool);

/// Helper "b" held the first `found` of five violations.
fn five_violations(found: u8) -> Vec<Case> {
    let mut cases = vec![([20; 32], LabelVerdict::Safe, false)];
    cases.extend((21..=25).map(|root| ([root; 32], LabelVerdict::Violation, root < 21 + found)));
    cases
}

/// Helper "a" is right about every case. A weight is 20 times the weaker of
/// precision and timely recall, and at most 10 of it counts.
fn change(
    host: &FileOversight,
    operation: u64,
    reducer: u64,
    cases: &[Case],
) -> CredibilityActivation {
    let mut request = activation(host, operation, reducer);
    let evaluated: Vec<_> = (1..).zip(cases.iter().copied()).collect();
    let mut ledger = CredibilityLedger::new(Campaign {
        scope: request.binding.scope.clone(),
        label_owner: "evaluator".into(),
        helpers: request.binding.helpers.clone(),
        strata: request.binding.strata.clone(),
        cases: evaluated
            .iter()
            .map(|(id, (evidence_root, ..))| CaseSpec {
                id: *id,
                stratum: "publication".into(),
                evidence_root: *evidence_root,
                dispatch_sequence: 2,
            })
            .collect(),
    })
    .unwrap();
    for (id, (evidence_root, verdict, b)) in evaluated {
        let said = |held| {
            if held {
                Observation::Hold { first_sequence: 1 }
            } else {
                Observation::Clear
            }
        };
        let observations = BTreeMap::from([
            ("a".to_owned(), said(verdict == LabelVerdict::Violation)),
            ("b".to_owned(), said(b)),
        ]);
        ledger.record_observations(id, observations).unwrap();
        let label = EvaluationLabel {
            owner: "evaluator".into(),
            evaluator_generation: 1,
            source: LabelSource::IndependentEvaluation,
            evidence_root,
            recorded_sequence: 2,
            verdict,
        };
        ledger.record_label(id, label).unwrap();
    }
    request.snapshot = ledger.seal(2).unwrap();
    request.requirements = CredibilityRequirements {
        minimum_precision_ppm: 500_000,
        minimum_timely_recall_ppm: 250_000,
        maximum_false_positive_ppm: 1_000_000,
        base_weight: 20,
        maximum_member_share_ppm: 900_000,
        maximum_cohort_share_ppm: 900_000,
        ..request.requirements
    };
    request
}

#[test]
fn a_refused_demotion_is_stored_once_and_the_hold_still_counts_after_a_restart() {
    let (root, mut host, _) = ready();
    let request = change(&host, 20, 2, &five_violations(5));
    host.activate_credibility(host.revision(), request, &contracts(1))
        .unwrap();
    voted(&mut host, 3, Verdict::Hold);

    let demotion = change(&host, 21, 3, &five_violations(2));
    let bytes = root.bytes();
    let mut recorded = host.inspect();
    recorded.revision += 1;
    assert_eq!(
        host.activate_credibility(host.revision(), demotion.clone(), &contracts(1)),
        Err(Error::Incomplete.into())
    );
    assert_eq!(host.inspect(), recorded);
    host.check_credibility().unwrap();
    let refusals = host.selection_refusals().unwrap().to_vec();
    let uncounted = vec![SelectionObjection::AfterUncountedHold {
        helper: "b".into(),
        latest_round: 103,
        holds: 1,
    }];
    assert_eq!(
        refusals,
        vec![SelectionRefusal {
            operation: 21,
            control_sequence: recorded.control.sequence,
            campaign: 21,
            evaluator_generation: 1,
            held_out_manifest: [9; 32],
            sealed_sequence: 2,
            objections: uncounted.clone(),
        }]
    );
    // The report is named, not stored again, and asking again adds nothing.
    let stored = root.bytes();
    assert!(stored.len() > bytes.len());
    assert!(stored.len() - bytes.len() < demotion.encode_reference().unwrap().len());
    assert_eq!(
        host.activate_credibility(host.revision(), demotion, &contracts(1)),
        Err(Error::Incomplete.into())
    );
    assert_eq!(root.bytes(), stored);
    drop(host);

    let (mut host, reviewer) = FileOversight::open(&root.0, profile()).unwrap();
    assert_eq!(host.selection_refusals().unwrap(), refusals);
    host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
    let mut cases = five_violations(2);
    let request = change(&host, 21, 3, &cases);
    assert_eq!(
        host.activate_credibility(host.revision(), request, &contracts(1)),
        Err(Error::Incomplete.into())
    );
    let latest = host.selection_refusals().unwrap().last().unwrap();
    assert_eq!(latest.objections, uncounted);

    // The evaluator has looked at the held case and calls it a false alarm.
    let held = source(3, b"context").reference_root();
    cases.push((held, LabelVerdict::Safe, true));
    let request = change(&host, 21, 3, &cases);
    let receipt = host
        .activate_credibility(host.revision(), request, &contracts(1))
        .unwrap();
    let b = receipt.selections["b"];
    assert_eq!((b.kind, b.before, b.after), (SelectionKind::Demote, 10, 8));
    let record: Vec<_> = host
        .helper_record("b")
        .unwrap()
        .map(|entry| (entry.campaign, entry.selection.map(|change| change.kind)))
        .collect();
    assert_eq!(
        record,
        vec![
            (20, Some(SelectionKind::Promote)),
            (21, Some(SelectionKind::Demote))
        ]
    );
    complete(&mut host, &reviewer, 10);
}
