//! Rewrites of observation plans (FA-070): what may change, what may not, and what it saves.
//!
//! The source supplies fixed bytes. No model, codec or transfer runs here.

#[path = "support/observation_plans.rs"]
mod observation_plans;

use fa_reference::{
    observation_algebra::{
        AuthorityKind, AuthorityRequirements, Basis, DecodeLaw, LawDeclaration,
        PrivacyRestrictions, RequirementClass,
        physical_plan::{PhysicalOperatorKind, PhysicalPlan, PlanRefusalReason},
        rewrites::{
            CertifiedRewrite, RewriteRefusal, certify_rewrite, refusals_first,
            share_identical_steps,
        },
    },
    product_frontier::FrontierStage,
};
use observation_plans::*;

fn certified(original: &PhysicalPlan, rewritten: &PhysicalPlan) -> CertifiedRewrite {
    certify_rewrite(original, rewritten, &Lab::of(original))
        .unwrap_or_else(|refusal| panic!("refused: {refusal:?}"))
}

fn refused(original: &PhysicalPlan, rewritten: &PhysicalPlan) -> RewriteRefusal {
    certify_rewrite(original, rewritten, &Lab::of(original)).expect_err("a refused rewrite")
}

/// Decodes one object twice, once for each of two probes, and lets a judge look at the result.
fn decoded_twice() -> Vec<Step> {
    with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            measurement(4, 71, 9, None),
            checkpoint(3, CLOSED_STREAM, lossless()),
            measurement(6, 72, -8, None),
            joined(vec![5, 7], BOUNDED),
            opinion(&[]),
            emission(8, 9),
        ],
    )
}

/// Shows a judge its input before the object of the decision has even arrived.
fn judged_first(judge_obligations: &[u64]) -> Vec<Step> {
    with(
        with(
            vec![opinion(judge_obligations)],
            object_from(1, closed_requirement()),
        ),
        vec![
            checkpoint(4, CLOSED_STREAM, lossless()),
            measurement(5, 71, 9, None),
            joined(vec![6], BOUNDED),
            emission(7, 0),
        ],
    )
}

/// Searches with one object before it looks whether the second one has arrived.
fn searched_first() -> Vec<Step> {
    with(
        with(verified_object(), vec![similar(3, 1, 4)]),
        with(
            object_from(5, arrived_requirement()),
            vec![similar(8, 2, 3), joined(vec![4, 9], SIMILAR)],
        ),
    )
}

/// Measures one object before it reads the second one.
fn measured_first() -> Vec<Step> {
    with(
        with(
            verified_object(),
            vec![
                checkpoint(3, CLOSED_STREAM, lossless()),
                measurement(4, 71, 9, None),
            ],
        ),
        with(
            object_from(6, arrived_requirement()),
            vec![
                checkpoint(9, OPEN_STREAM, lossless()),
                measurement(10, 71, 9, None),
                joined(vec![5, 11], BOUNDED),
            ],
        ),
    )
}

#[test]
fn an_object_that_two_probes_need_is_decoded_once() {
    let original = plan(decoded_twice());
    let rewritten = share_identical_steps(&original).unwrap();
    assert_eq!(rewritten.nodes.len(), original.nodes.len() - 1);

    let certificate = certified(&original, &rewritten);
    assert_eq!(certificate.plan(), &rewritten);
    assert_eq!(certificate.shared_steps(), 1);
    assert!(!certificate.is_reordered());
    let work = certificate.work()[0];
    assert_eq!(work.refusal, None);
    assert_eq!((work.original.steps, work.rewritten.steps), (11, 10));
    assert_eq!(
        (work.original.bytes_decoded, work.rewritten.bytes_decoded),
        (96, 48)
    );
    // Encoded bytes are read once instead of twice as well: 64 captured, 24 judged.
    assert_eq!(
        (work.original.bytes_read, work.rewritten.bytes_read),
        (152, 120)
    );

    // Taking the step twice again is no rewrite, although the answer would be the same.
    assert_eq!(
        refused(&rewritten, &original),
        RewriteRefusal::RepeatedStep { node_index: 6 }
    );
}

#[test]
fn a_plan_that_cannot_be_improved_stays_as_it_is() {
    let original = plan(with(
        verified_object(),
        vec![checkpoint(3, CLOSED_STREAM, lossless()), refinement(4)],
    ));
    for rewritten in [
        share_identical_steps(&original).unwrap(),
        refusals_first(&original).unwrap(),
    ] {
        assert_eq!(rewritten, original);
        let certificate = certified(&original, &rewritten);
        assert_eq!(certificate.shared_steps(), 0);
        assert!(!certificate.is_reordered());
        for work in certificate.work() {
            assert_eq!(work.original, work.rewritten);
        }
    }
}

#[test]
fn decoding_under_another_restriction_is_not_shared() {
    let mut steps = decoded_twice();
    // The second probe may use the object only under one more restriction.
    steps[6].1 = context(
        steps[6].1.requirement().class,
        steps[6].1.requirement().uncertainty,
        &[8],
        &[3],
    );
    let original = plan(steps.clone());
    assert_eq!(share_identical_steps(&original).unwrap(), original);

    // Leaving it out by hand would drop that restriction from the result.
    let PhysicalOperatorKind::Probe { input, .. } = &mut steps[7].0 else {
        panic!("the second probe");
    };
    *input = 4;
    steps.remove(6);
    steps[7].0 = PhysicalOperatorKind::JoinEvidence { inputs: vec![5, 6] };
    steps[9].0 = PhysicalOperatorKind::EmitJudgment {
        evidence: 7,
        judgment: 8,
    };
    assert_eq!(
        refused(&original, &plan(steps)),
        RewriteRefusal::OtherStep { node_index: 6 }
    );
}

#[test]
fn nothing_is_shown_to_a_judge_before_the_exact_refusals() {
    let original = plan(judged_first(&[]));
    let rewritten = refusals_first(&original).unwrap();
    let certificate = certified(&original, &rewritten);
    assert!(certificate.is_reordered());
    assert_eq!(certificate.shared_steps(), 0);

    // With an answer both plans cost the same. If the object is missing or the measurement is too
    // close to call, the rewritten plan ends before the judge sees anything.
    let [answered, missing, too_close] = certificate.work() else {
        panic!("one pair of runs for the answer and one for each refusal");
    };
    assert_eq!(answered.original, answered.rewritten);
    assert_eq!(answered.original.judge_inputs, 1);
    for (work, refusal) in [(missing, 3), (too_close, 6)] {
        assert_eq!(work.refusal, Some(refusal));
        assert_eq!(work.original.judge_inputs, 1);
        assert_eq!(work.rewritten.judge_inputs, 0);
        assert_eq!(
            work.original.bytes_read - work.rewritten.bytes_read,
            24,
            "the judge's whole input"
        );
    }
}

#[test]
fn obligations_keep_their_order() {
    // The same plan as above, but the judge's input has to be cleaned up after a cancellation.
    let steps = judged_first(&[8]);
    let original = plan(steps.clone());
    assert_eq!(refusals_first(&original).unwrap(), original);
    let judge_last = plan(in_order(&steps, &[1, 2, 3, 4, 5, 6, 7, 0, 8]));
    assert_eq!(
        refused(&original, &judge_last),
        RewriteRefusal::OtherObligationOrder
    );
    let without = plan(in_order(&judged_first(&[]), &[1, 2, 3, 4, 5, 6, 7, 0, 8]));
    certified(&plan(judged_first(&[])), &without);
}

#[test]
fn a_search_waits_until_both_objects_have_arrived() {
    let original = plan(searched_first());
    let certificate = certified(&original, &refusals_first(&original).unwrap());
    let [answered, first_missing, second_missing] = certificate.work() else {
        panic!("one pair of runs for the answer and one for each refusal");
    };
    assert_eq!(answered.original, answered.rewritten);
    assert_eq!(answered.original.candidates, 7);
    assert_eq!(first_missing.original, first_missing.rewritten);
    assert_eq!(second_missing.refusal, Some(7));
    assert_eq!(second_missing.original.candidates, 4);
    assert_eq!(second_missing.rewritten.candidates, 0);
}

#[test]
fn a_source_is_not_read_before_a_refusal_that_came_before_it() {
    // Here the first object is measured, and a measurement can be too close to call. The original
    // plan then never touches the second source.
    let steps = measured_first();
    let original = plan(steps.clone());
    let read_early = plan(in_order(
        &steps,
        &[0, 1, 2, 3, 4, 6, 7, 8, 9, 5, 10, 11, 12],
    ));
    assert_eq!(
        refused(&original, &read_early),
        RewriteRefusal::StepBeforeRefusal {
            node_index: 5,
            refusal: Some(5),
        }
    );
    // The registered rewrite finds nothing to move, and the original order is accepted.
    assert_eq!(refusals_first(&original).unwrap(), original);
    certified(&original, &original);
}

#[test]
fn a_check_of_permission_cannot_be_moved_behind_what_it_protects() {
    let original = plan(verified_object());
    let mismatch = |node_index| {
        RewriteRefusal::Rewritten(PlanRefusalReason::LawOrBasisMismatch { node_index })
    };

    // The prefix taken from the raw capture, without the projection that allows it.
    let mut steps = verified_object();
    steps.remove(1);
    steps[1] = prefix(0, closed_requirement());
    steps[2] = verification(1, CLOSED_STREAM, SOURCE_GENERATION);
    assert_eq!(
        refused(&original, &plan(steps)),
        RewriteRefusal::Rewritten(PlanRefusalReason::MissingAuthorization {
            node_index: 1,
            required: AuthorityKind::Project,
        })
    );

    // The object verified, or decoded, before its message has arrived.
    let mut steps = verified_object();
    steps.remove(2);
    steps[2] = verification(1, CLOSED_STREAM, SOURCE_GENERATION);
    assert_eq!(refused(&original, &plan(steps)), mismatch(2));
    let early = vec![
        capture(CLOSED_STREAM),
        projection(0, CLOSED_STREAM),
        checkpoint(1, CLOSED_STREAM, lossless()),
    ];
    assert_eq!(refused(&original, &plan(early)), mismatch(2));
}

#[test]
fn another_question_is_not_a_rewrite() {
    let steps = decoded_twice();
    let original = plan(steps.clone());
    let changed = |index: usize, operator: PhysicalOperatorKind| {
        let mut steps = steps.clone();
        steps[index].0 = operator;
        plan(steps)
    };

    // Another view for the judge, and another law for decoding.
    let other_view = PhysicalOperatorKind::JudgeIndependent {
        submitted_bytes: 25,
        profile_id: 3,
    };
    assert_eq!(
        refused(&original, &changed(9, other_view)),
        RewriteRefusal::OtherStep { node_index: 9 }
    );
    let other_law =
        DecodeLaw::RegisteredLossless(LawDeclaration::new(52, 7, 4, 3).expect("another law"));
    let (decoding, _) = checkpoint(3, CLOSED_STREAM, other_law);
    assert_eq!(
        refused(&original, &changed(6, decoding)),
        RewriteRefusal::OtherStep { node_index: 6 }
    );

    // Only a part of the messages, although all of them have arrived.
    let mut part = closed_requirement();
    part.through = 4;
    let (_, received) = prefix(1, closed_requirement());
    let mut fewer = steps.clone();
    fewer[2] = (
        PhysicalOperatorKind::RequirePrefix {
            input: 1,
            requirement: part,
            claim_closed_prefix: false,
        },
        received,
    );
    assert_eq!(
        refused(&original, &plan(fewer)),
        RewriteRefusal::OtherStep { node_index: 2 }
    );

    // An answer that stops halfway.
    assert_eq!(
        refused(&original, &plan(steps[..6].to_vec())),
        RewriteRefusal::MissingStep { original_index: 7 }
    );
}

#[test]
fn another_generation_is_not_a_rewrite() {
    let refined_lookup = |basis: Basis| {
        let (reading, _) = lookup(PRESENT_KEY, None, false);
        let (narrowing, _) = refinement(0);
        plan(vec![
            (
                reading,
                context_in(basis, RequirementClass::ExactLookup, EXACT, &[6], &[6]),
            ),
            (
                narrowing,
                context_in(basis, RequirementClass::Refine, EXACT, &[3], &[]),
            ),
        ])
    };
    let original = refined_lookup(basis());
    let mut identity = basis().identity();
    certified(
        &original,
        &refined_lookup(Basis::new(
            identity,
            basis().claim_class(),
            basis().proofs(),
        )),
    );
    identity.codec_epoch += 1;
    assert_eq!(
        refused(
            &original,
            &refined_lookup(Basis::new(
                identity,
                basis().claim_class(),
                basis().proofs()
            ))
        ),
        RewriteRefusal::OtherStep { node_index: 0 }
    );
}

#[test]
fn the_limits_of_the_whole_plan_stay_the_same() {
    let original = plan(decoded_twice());
    let mut another_message = original.clone();
    another_message
        .frontiers
        .accept(key(OPEN_STREAM), FrontierStage::Captured, 2)
        .expect("the second message");
    let mut fewer_bytes = original.clone();
    fewer_bytes.total_envelope = envelope(
        original.total_envelope.max_bytes() - 1,
        original.total_envelope.max_candidates(),
    );
    let mut fewer_labels = original.clone();
    fewer_labels.allowed_privacy =
        PrivacyRestrictions::new((1..=8).map(label).collect()).expect("eight labels");
    let mut fewer_rights = original.clone();
    fewer_rights.granted_authority = AuthorityRequirements::new(vec![
        AuthorityKind::Observe,
        AuthorityKind::Project,
        AuthorityKind::Verify,
        AuthorityKind::Probe,
        AuthorityKind::Judge,
    ])
    .expect("five kinds");
    for other in [another_message, fewer_bytes, fewer_labels, fewer_rights] {
        assert_eq!(refused(&original, &other), RewriteRefusal::OtherLimits);
        assert_eq!(refused(&other, &original), RewriteRefusal::OtherLimits);
    }
}

#[test]
fn a_view_that_depends_on_the_order_of_the_steps_is_noticed() {
    // Both plans ask for the same judge and the same number of bytes. The source fills them with
    // what was read by then, so moving the judge changes what it sees.
    let original = plan(judged_first(&[]));
    let rewritten = refusals_first(&original).unwrap();
    let mut lab = Lab::of(&original);
    lab.judge_sees_reads = true;
    assert_eq!(
        certify_rewrite(&original, &rewritten, &lab),
        Err(RewriteRefusal::OtherAnswer { refusal: None })
    );
    certify_rewrite(&original, &original, &lab).expect("the same order shows the same bytes");
}

#[test]
fn without_an_answer_there_is_nothing_to_compare() {
    let original = plan(decoded_twice());
    let rewritten = share_identical_steps(&original).unwrap();
    let mut lab = Lab::of(&original);
    lab.margins.insert(72, 5);
    assert_eq!(
        certify_rewrite(&original, &rewritten, &lab),
        Err(RewriteRefusal::NoAnswer { original_index: 7 })
    );
    lab.margins.insert(72, 6);
    certify_rewrite(&original, &rewritten, &lab).expect("just outside the bound");
}

/// Three lookups, one of them with a closed scope, each refined and then joined.
fn three_lookups() -> Vec<Step> {
    let [first, second, third] = PRESENT_KEYS;
    vec![
        lookup(first, None, false),
        refinement(0),
        lookup(second, None, false),
        refinement(2),
        closed_scope(5),
        lookup(third, Some(4), false),
        refinement(5),
        joined(vec![1, 3, 6], EXACT),
    ]
}

/// Which steps a plan takes if these steps refuse, worked out without the library. Only the closed
/// scope may refuse without ending the plan, because every key is there.
fn taken(order: &[usize], refusing: &[usize]) -> Vec<usize> {
    let mut taken = Vec::new();
    for &step in order {
        taken.push(step);
        if refusing.contains(&step) && step != 4 {
            break;
        }
    }
    taken
}

#[test]
fn every_order_of_a_plan_is_judged_as_an_exhaustive_check_judges_it() {
    let steps = three_lookups();
    let original = plan(steps.clone());
    let inputs = [vec![], vec![0], vec![], vec![2], vec![], vec![4], vec![5]];
    let written: Vec<usize> = (0..steps.len()).collect();
    let refusals = [0, 2, 4, 5];

    let mut orders = vec![vec![]];
    for _ in 0..inputs.len() {
        orders = orders
            .into_iter()
            .flat_map(|order: Vec<usize>| {
                let ready: Vec<usize> = (0..inputs.len())
                    .filter(|step| {
                        !order.contains(step)
                            && inputs[*step].iter().all(|input| order.contains(input))
                    })
                    .collect();
                ready.into_iter().map(move |step| {
                    let mut longer = order.clone();
                    longer.push(step);
                    longer
                })
            })
            .collect();
    }
    assert_eq!(orders.len(), 210);

    let first = refusals_first(&original).unwrap();
    let best = certified(&original, &first);
    let mut accepted = 0;
    let mut found = false;
    for mut order in orders {
        order.push(7);
        // Every combination of refusals, not only one at a time.
        let never_more = (0..1_u8 << refusals.len()).all(|chosen| {
            let refusing: Vec<usize> = (0..refusals.len())
                .filter(|bit| chosen & (1 << bit) != 0)
                .map(|bit| refusals[bit])
                .collect();
            let before = taken(&written, &refusing);
            taken(&order, &refusing)
                .iter()
                .all(|step| before.contains(step))
        });
        // The first lookup takes on one obligation and the closed scope another.
        let position = |step| order.iter().position(|&at| at == step).unwrap();
        let first_lookup = [0, 2, 5].into_iter().map(position).min().unwrap();
        let expected = never_more && first_lookup < position(4);

        let rewritten = plan(in_order(&steps, &order));
        let verdict = certify_rewrite(&original, &rewritten, &Lab::of(&original));
        assert_eq!(verdict.is_ok(), expected, "{order:?}: {verdict:?}");
        let Ok(certificate) = verdict else { continue };
        accepted += 1;
        found |= rewritten
            .nodes
            .iter()
            .map(|node| &node.operator)
            .eq(first.nodes.iter().map(|node| &node.operator));
        // No accepted order does less before a refusal than the registered rewrite.
        for (best, work) in best.work().iter().zip(certificate.work()) {
            assert!(
                best.rewritten.steps <= work.rewritten.steps,
                "{order:?}: {work:?}"
            );
        }
    }
    assert!(
        found,
        "the registered rewrite is one of the accepted orders"
    );
    assert_eq!(accepted, 24);
}
