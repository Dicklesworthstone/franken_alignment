//! Rewrites of observation plans (FA-070): what may change, what may not, and what it saves.
//!
//! The source supplies fixed bytes. No model, codec or transfer runs here.

#[path = "support/observation_plans.rs"]
mod observation_plans;

use fa_reference::{
    observation_algebra::{
        AuthorityKind, AuthorityRequirements, Basis, BasisIdentity, ClaimClass, DecodeLaw,
        LawDeclaration, Obligation, PrivacyRestrictions, RegisteredLaw, RegisteredLaws,
        RequirementClass,
        physical_plan::{PhysicalOperatorKind, PhysicalPlan, PlanRefusalReason},
        plan_run::{PlanRunError, run_physical_plan},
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
            object_from(5, short_requirement()),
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
            object_from(6, short_requirement()),
            vec![
                checkpoint(9, SHORT_STREAM, lossless()),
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

/// A condition can be tested as early as its own permission allows, and no earlier.
#[test]
fn a_condition_moves_ahead_of_a_permission_only_if_it_does_not_need_it() {
    let (reading, _) = lookup(PRESENT_KEY, None, false);
    let nothing_owed = context(RequirementClass::ExactLookup, EXACT, &[6], &[]);
    let steps = with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            (reading, nothing_owed),
            measurement(4, 71, 9, Some(5)),
        ],
    );
    let original = plan(steps.clone());
    // The lookup reads something else, with a permission of its own.
    certified(&original, &plan(in_order(&steps, &[0, 5, 1, 2, 3, 4, 6])));

    // The prefix looks at the object itself, which the projection allows.
    let mut early = steps.clone();
    early[1] = prefix(0, closed_requirement());
    early[2] = projection(1, CLOSED_STREAM);
    assert_eq!(
        refused(&original, &plan(early)),
        RewriteRefusal::Rewritten(PlanRefusalReason::MissingAuthorization {
            node_index: 1,
            required: AuthorityKind::Project,
        })
    );

    // A projection that forgets its restriction is in order as a plan, but it is another one.
    let mut open = steps;
    open[1].1 = context(RequirementClass::Projection, EXACT, &[], &[]);
    let open = plan(open);
    certified(&open, &open);
    assert_eq!(
        refused(&original, &open),
        RewriteRefusal::OtherStep { node_index: 1 }
    );
}

/// What has to be cleaned up if the plan ends after its first step, its second one and so on.
fn owed_after_each_step(plan: &PhysicalPlan) -> Vec<Vec<Obligation>> {
    let stopped = (1..=plan.nodes.len()).map(|steps| PhysicalPlan {
        nodes: plan.nodes[..steps].to_vec(),
        root: steps - 1,
        ..plan.clone()
    });
    stopped
        .map(|stopped| {
            let run = run_physical_plan(&stopped, &mut Lab::of(plan)).expect("the steps so far");
            run.obligations().to_vec()
        })
        .collect()
}

#[test]
fn a_plan_that_is_cut_off_after_a_step_owes_the_beginning_of_the_same_list() {
    let reordered = [judged_first(&[]), searched_first()].map(plan);
    let shared = plan(decoded_twice());
    let pairs = [
        (&reordered[0], refusals_first(&reordered[0]).unwrap()),
        (&reordered[1], refusals_first(&reordered[1]).unwrap()),
        (&shared, share_identical_steps(&shared).unwrap()),
    ];
    for (original, rewritten) in &pairs {
        certified(original, rewritten);
        let [old, new] = [*original, rewritten].map(owed_after_each_step);
        let whole = old.last().unwrap();
        assert!(!whole.is_empty());
        assert_eq!(new.last().unwrap(), whole);
        for owed in old.iter().chain(&new) {
            assert!(whole.starts_with(owed), "{owed:?} {whole:?}");
        }
    }

    // If the judge's input has to be cleaned up as well, moving the judge changes the list.
    let steps = judged_first(&[8]);
    let whole = owed_after_each_step(&plan(steps.clone())).pop().unwrap();
    let judge_last = plan(in_order(&steps, &[1, 2, 3, 4, 5, 6, 7, 0, 8]));
    let owed = owed_after_each_step(&judge_last);
    assert!(owed.iter().any(|owed| !whole.starts_with(owed)));
}

#[test]
fn a_plan_that_cannot_run_is_not_compared() {
    let original = plan(judged_first(&[]));
    let rewritten = refusals_first(&original).unwrap();
    certified(&original, &rewritten);

    // The original itself is no valid plan.
    let mut wrong = judged_first(&[]);
    wrong[2] = prefix(1, closed_requirement());
    wrong[3] = projection(2, CLOSED_STREAM);
    assert_eq!(
        refused(&plan(wrong), &rewritten),
        RewriteRefusal::Original(PlanRefusalReason::MissingAuthorization {
            node_index: 2,
            required: AuthorityKind::Project,
        })
    );

    // The source lacks something that both plans need.
    let mut lab = Lab::of(&original);
    lab.margins.clear();
    assert_eq!(
        certify_rewrite(&original, &rewritten, &lab),
        Err(RewriteRefusal::OriginalRun(PlanRunError::NotSupplied {
            node_index: 6
        }))
    );

    // There is no judge any more when the rewritten plan asks for one.
    let mut lab = Lab::of(&original);
    lab.judge_leaves = true;
    let judge =
        |step: &PhysicalOperatorKind| matches!(step, PhysicalOperatorKind::JudgeIndependent { .. });
    let node_index = rewritten
        .nodes
        .iter()
        .position(|step| judge(&step.operator));
    assert_eq!(
        certify_rewrite(&original, &rewritten, &lab),
        Err(RewriteRefusal::RewrittenRun(PlanRunError::NotSupplied {
            node_index: node_index.unwrap()
        }))
    );
    certify_rewrite(&original, &original, &lab).expect("the judge is still there");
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
        refused(&original, &plan(fewer.clone())),
        RewriteRefusal::Rewritten(PlanRefusalReason::PrematurePrefixClosure {
            node_index: 3,
            requirement: part,
        })
    );
    let received = |steps: &[Step]| plan(steps[..3].to_vec());
    assert_eq!(
        refused(&received(&steps), &received(&fewer)),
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

/// What a number in the evidence means depends on the codec, the tokenizer and the model that it
/// comes from. Each of these, and everything else that names the question, stays as it is.
#[test]
fn nothing_that_names_the_question_may_change() {
    let asked = |basis: Basis| {
        let (reading, _) = lookup(PRESENT_KEY, None, false);
        let context = context_in(basis, RequirementClass::ExactLookup, EXACT, &[6], &[6]);
        plan(vec![(reading, context)])
    };
    let (identity, proofs) = (basis().identity(), basis().proofs());
    let original = asked(basis());
    let same = Basis::new(identity, ClaimClass::BoundedModel, proofs);
    certified(&original, &asked(same));
    let fields: [fn(&mut BasisIdentity) -> &mut u64; 9] = [
        |it| &mut it.subject_id,
        |it| &mut it.question_id,
        |it| &mut it.profile_id,
        |it| &mut it.semantic_generation,
        |it| &mut it.policy_epoch,
        |it| &mut it.model_epoch,
        |it| &mut it.tokenizer_epoch,
        |it| &mut it.codec_epoch,
        |it| &mut it.control_seq,
    ];
    let mut others: Vec<Basis> = fields
        .iter()
        .map(|field| {
            let mut identity = identity;
            *field(&mut identity) += 1;
            Basis::new(identity, ClaimClass::BoundedModel, proofs)
        })
        .collect();
    others.push(Basis::new(identity, ClaimClass::Invariant, proofs));
    for other in others {
        assert_eq!(
            refused(&original, &asked(other)),
            RewriteRefusal::OtherStep { node_index: 0 },
            "{other:?}"
        );
    }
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
    // Neither plan uses a law for refinement.
    let mut fewer_laws = original.clone();
    fewer_laws.laws = RegisteredLaws::new(vec![
        RegisteredLaw::Verifies(
            LawDeclaration::new(41, SOURCE_GENERATION, 4, 3).expect("verifier law"),
        ),
        RegisteredLaw::Decodes(lossless()),
    ])
    .expect("two laws");
    for other in [
        another_message,
        fewer_bytes,
        fewer_labels,
        fewer_rights,
        fewer_laws,
    ] {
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
