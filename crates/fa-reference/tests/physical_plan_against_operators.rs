//! Compares the plan validator (FA-069) with the real observation operators (FA-068).
//!
//! The validator only reads a plan. This test also runs it, on a source that supplies as many bytes
//! as the plan forecasts. An accepted plan has to run and to use exactly what was forecast. A plan
//! that the operators cannot run has to be refused beforehand.
//!
//! The object branch starts from what a receiver has authenticated. A plan can say that the object
//! is sent, and the source of this test then supplies it that way. No native ATP transfer takes
//! place here.

#[path = "support/observation_plans.rs"]
mod observation_plans;

use fa_reference::{
    Error,
    observation_algebra::{
        AuthorityKind, DecodeLaw, DecodeRequirement, Knowledge, LawDeclaration, MAX_OPERATOR_BYTES,
        MAX_OPERATOR_CANDIDATES, Obligation, PrivacyLabel, ReadWitness, RequirementClass,
        ResourceEnvelope, Transfer, UncertaintyClass, UnknownReason,
        physical_plan::{
            PhysicalOperatorKind, PhysicalPlan, PlanRefusalReason, RehearsedPlanSummary,
            validate_physical_plan,
        },
        plan_run::{PlanOutput, PlanRun, PlanRunError, PlanWork, run_physical_plan},
    },
    product_frontier::{FrontierRequirement, FrontierStage},
};
use observation_plans::*;

/// What a step used, or is forecast to use.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Used {
    uncertainty: UncertaintyClass,
    authority: Vec<AuthorityKind>,
    privacy: Vec<PrivacyLabel>,
    frontiers: Vec<FrontierRequirement>,
    obligations: Vec<Obligation>,
    witnesses: usize,
    bytes: usize,
    decoded_bytes: usize,
}

fn used<T>(transfer: &Transfer<T>) -> Used {
    let mut bytes = 0;
    let mut decoded_bytes = 0;
    for entry in transfer.witnesses().entries() {
        bytes += match entry {
            ReadWitness::CapturedBytes { bytes, .. } => bytes.len(),
            ReadWitness::ExactValue { value, .. } => value.len(),
            ReadWitness::EncodedBytes { bytes, .. } => bytes.len(),
            ReadWitness::DecodedBytes { bytes, .. } => {
                decoded_bytes += bytes.len();
                bytes.len()
            }
            ReadWitness::FullInput(input) => {
                input.submitted_bytes().len() + input.input_profile().profile_bytes.len()
            }
            _ => 0,
        };
    }
    Used {
        uncertainty: transfer.uncertainty(),
        authority: transfer.authority().kinds().to_vec(),
        privacy: transfer.privacy().labels().to_vec(),
        frontiers: transfer.frontiers().to_vec(),
        obligations: transfer.cancellation().entries().to_vec(),
        witnesses: transfer.witnesses().entries().len(),
        bytes,
        decoded_bytes,
    }
}

fn forecast(summary: &RehearsedPlanSummary) -> Used {
    Used {
        uncertainty: summary.root_uncertainty(),
        authority: summary.required_authority().kinds().to_vec(),
        privacy: summary.accumulated_privacy().labels().to_vec(),
        frontiers: summary.accumulated_frontiers().to_vec(),
        obligations: summary.accumulated_obligations().entries().to_vec(),
        witnesses: summary.total_witnesses(),
        bytes: summary.total_bytes(),
        decoded_bytes: summary.total_decoded_bytes(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Answer {
    Known,
    Absent,
    Waiting(Vec<FrontierRequirement>),
    Unknown(UnknownReason),
    Other,
}

fn answer<T>(transfer: &Transfer<T>) -> Answer {
    match transfer.value() {
        Knowledge::Known { .. } => Answer::Known,
        Knowledge::Absent { .. } => Answer::Absent,
        Knowledge::Pending { frontiers, .. } => Answer::Waiting(frontiers.clone()),
        Knowledge::Unknown { reason } => Answer::Unknown(*reason),
        Knowledge::Withheld { .. } | Knowledge::Stale { .. } => Answer::Other,
    }
}

macro_rules! with_transfer {
    ($output:expr, $transfer:ident => $body:expr) => {
        match $output {
            PlanOutput::Captured($transfer) => $body,
            PlanOutput::Projected($transfer) => $body,
            PlanOutput::Received($transfer) => $body,
            PlanOutput::Verified($transfer) => $body,
            PlanOutput::Decoded($transfer) => $body,
            PlanOutput::Similar($transfer) => $body,
            PlanOutput::Refined($transfer) => $body,
            PlanOutput::Probed($transfer) => $body,
            PlanOutput::Value($transfer) => $body,
            PlanOutput::Scope($transfer) => $body,
            PlanOutput::Judged($transfer) => $body,
            PlanOutput::Joined($transfer) => $body,
            PlanOutput::Emitted($transfer) => $body,
        }
    };
}

fn used_by(output: &PlanOutput) -> Used {
    with_transfer!(output, transfer => used(transfer))
}

fn answer_of(output: &PlanOutput) -> Answer {
    with_transfer!(output, transfer => answer(transfer))
}

fn run(plan: &PhysicalPlan) -> Result<PlanRun, PlanRunError> {
    run_physical_plan(plan, &mut Lab::of(plan))
}

fn accepted(plan: &PhysicalPlan) -> RehearsedPlanSummary {
    match validate_physical_plan(plan) {
        Ok(Knowledge::Known { value, basis }) => {
            assert_eq!(basis, self::basis());
            assert!(value.is_rehearsal_only());
            value
        }
        other => panic!("expected an accepted plan, got {other:?}"),
    }
}

fn completed(plan: &PhysicalPlan) -> PlanRun {
    run(plan).unwrap_or_else(|error| panic!("the operators refuse the plan: {error:?}"))
}

/// Accepts the plan, runs it, and compares the forecast with what the result really used.
fn runs_as_forecast(steps: Vec<Step>) -> Answer {
    let plan = plan(steps);
    let summary = accepted(&plan);
    let run = completed(&plan);
    let result = run.answer().expect("a result");
    assert_eq!(forecast(&summary), used_by(result), "step {}", plan.root);
    answer_of(result)
}

#[test]
fn an_accepted_plan_runs_and_uses_what_was_forecast() {
    // The object branch, compared after each of its steps.
    let object = with(
        verified_object(),
        vec![checkpoint(3, CLOSED_STREAM, lossless()), refinement(4)],
    );
    for length in 1..=object.len() {
        assert_eq!(runs_as_forecast(object[..length].to_vec()), Answer::Known);
    }

    // Lookups: a key that is there, and one that is proven to be missing.
    assert_eq!(
        runs_as_forecast(vec![lookup(PRESENT_KEY, None, false)]),
        Answer::Known
    );
    assert_eq!(
        runs_as_forecast(vec![closed_scope(5), lookup(99, Some(0), true)]),
        Answer::Absent
    );
    assert_eq!(
        runs_as_forecast(vec![
            closed_scope(5),
            lookup(99, Some(0), true),
            refinement(1)
        ]),
        Answer::Absent
    );

    // Similarity search.
    assert_eq!(
        runs_as_forecast(with(verified_object(), vec![similar(3, 1, 4)])),
        Answer::Known
    );

    // Two measurements, joined, judged and emitted.
    assert_eq!(
        runs_as_forecast(with(
            verified_object(),
            vec![
                checkpoint(3, CLOSED_STREAM, lossless()),
                measurement(4, 71, 9, None),
                measurement(4, 72, -8, None),
                joined(vec![5, 6], BOUNDED),
                opinion(&[8]),
                emission(7, 8),
            ]
        )),
        Answer::Known
    );
}

#[test]
fn a_plan_that_the_operators_cannot_run_is_refused_beforehand() {
    let mismatch = |node_index| PlanRefusalReason::LawOrBasisMismatch { node_index };
    let unregistered = |node_index| PlanRefusalReason::UnregisteredLaw { node_index };
    let law = |law_id, generation| LawDeclaration::new(law_id, generation, 4, 3).expect("a law");
    let called_lossless = |law_id| {
        vec![checkpoint(
            3,
            CLOSED_STREAM,
            DecodeLaw::RegisteredLossless(law(law_id, 7)),
        )]
    };
    let (mut verifying, verified) = verification(2, CLOSED_STREAM, SOURCE_GENERATION);
    if let PhysicalOperatorKind::VerifyObject { verifier_law, .. } = &mut verifying {
        *verifier_law = law(42, SOURCE_GENERATION);
    }
    let (mut refining, refined) = refinement(0);
    if let PhysicalOperatorKind::RefineWitness { law: refines, .. } = &mut refining {
        *refines = law(62, 4);
    }
    // Four of five messages, all five but not the end, and the first message of an open stream.
    let parts = [
        FrontierRequirement {
            through: 4,
            ..closed_requirement()
        },
        FrontierRequirement {
            closure: None,
            ..closed_requirement()
        },
        arrived_requirement(),
    ];
    let taken_for_all = |part: FrontierRequirement| {
        (
            "taking a part of a stream for the object",
            object_from(0, part),
            PlanRefusalReason::PrematurePrefixClosure {
                node_index: 3,
                requirement: part,
            },
            Some(Error::Incomplete),
        )
    };
    let early = |through| PlanRefusalReason::PrematurePrefixClosure {
        node_index: 0,
        requirement: FrontierRequirement {
            through,
            ..closed_requirement()
        },
    };
    let cases = [
        taken_for_all(parts[0]),
        taken_for_all(parts[1]),
        taken_for_all(parts[2]),
        (
            "decoding with a law that the host does not list",
            with(verified_object(), called_lossless(999)),
            unregistered(4),
            Some(Error::Missing),
        ),
        (
            "calling a codec lossless that the host lists as lossy",
            with(verified_object(), called_lossless(99)),
            unregistered(4),
            Some(Error::Missing),
        ),
        (
            "verifying with a law that the host does not list",
            with(verified_object()[..3].to_vec(), vec![(verifying, verified)]),
            unregistered(3),
            Some(Error::Missing),
        ),
        (
            "refining with a law that the host does not list",
            vec![capture(CLOSED_STREAM), (refining, refined)],
            unregistered(1),
            Some(Error::Missing),
        ),
        (
            "decoding what was never verified",
            vec![
                capture(CLOSED_STREAM),
                checkpoint(0, CLOSED_STREAM, lossless()),
            ],
            mismatch(1),
            None,
        ),
        (
            "verifying another object than the captured one",
            with(
                verified_object()[..3].to_vec(),
                vec![verification(2, OPEN_STREAM, SOURCE_GENERATION)],
            ),
            mismatch(3),
            Some(Error::Binding),
        ),
        (
            "verifying another generation than the captured one",
            with(
                verified_object()[..3].to_vec(),
                vec![verification(2, CLOSED_STREAM, SOURCE_GENERATION + 1)],
            ),
            mismatch(3),
            Some(Error::Binding),
        ),
        (
            "decoding another object than the verified one",
            with(
                verified_object(),
                vec![checkpoint(3, OPEN_STREAM, lossless())],
            ),
            mismatch(4),
            Some(Error::Binding),
        ),
        (
            "restarting from a lossy copy",
            with(
                verified_object(),
                vec![checkpoint(3, CLOSED_STREAM, lossy())],
            ),
            PlanRefusalReason::LossyForRestart { node_index: 4 },
            Some(Error::InvalidInput),
        ),
        (
            "searching for something like an unverified object",
            with(verified_object()[..3].to_vec(), vec![similar(2, 1, 4)]),
            mismatch(3),
            None,
        ),
        (
            "naming a similarity search as the closed scope of a lookup",
            with(
                verified_object(),
                vec![similar(3, 1, 4), lookup(99, Some(4), false)],
            ),
            PlanRefusalReason::AnnForAbsence { node_index: 5 },
            None,
        ),
        (
            "closing a stream before its end",
            vec![closed_scope(4), lookup(99, Some(0), true)],
            early(4),
            Some(Error::InvalidInput),
        ),
        (
            "closing a stream after its end",
            vec![closed_scope(6), lookup(99, Some(0), true)],
            early(6),
            Some(Error::InvalidInput),
        ),
        (
            "measuring an object that was not decoded",
            with(verified_object(), vec![measurement(3, 71, 9, None)]),
            mismatch(4),
            None,
        ),
        (
            "calling a single capture the joined evidence",
            vec![capture(CLOSED_STREAM), opinion(&[8]), emission(0, 1)],
            mismatch(2),
            None,
        ),
        (
            "refining an opinion into a narrower witness",
            vec![opinion(&[8]), refinement(0)],
            mismatch(1),
            Some(Error::Binding),
        ),
    ];
    // Without an error of the operator, the step takes another type of input, so that it cannot
    // even be written down.
    for (name, steps, reason, error) in cases {
        let plan = plan(steps);
        assert_eq!(validate_physical_plan(&plan), Err(reason), "{name}");
        match (run(&plan), error) {
            (Err(PlanRunError::WrongInput { .. }), None) => {}
            (Err(PlanRunError::Operator { error, .. }), Some(expected)) => {
                assert_eq!(error, expected, "{name}");
            }
            (stopped, _) => panic!("{name}: {stopped:?}"),
        }
    }
}

#[test]
fn a_part_of_a_closed_stream_is_received_but_not_closed() {
    let part = FrontierRequirement {
        through: 4,
        ..closed_requirement()
    };
    let mut plan = plan(vec![
        capture(CLOSED_STREAM),
        projection(0, CLOSED_STREAM),
        prefix(1, part),
    ]);
    let claiming = |claim_closed_prefix| PhysicalOperatorKind::RequirePrefix {
        input: 1,
        requirement: part,
        claim_closed_prefix,
    };
    plan.nodes[2].operator = claiming(true);
    assert_eq!(
        validate_physical_plan(&plan),
        Err(PlanRefusalReason::PrematurePrefixClosure {
            node_index: 2,
            requirement: part,
        })
    );

    plan.nodes[2].operator = claiming(false);
    let summary = accepted(&plan);
    let run = completed(&plan);
    assert_eq!(forecast(&summary), used_by(run.answer().expect("a result")));
}

#[test]
fn an_object_that_was_sent_counts_only_once_it_is_authenticated() {
    let object = with(
        verified_object(),
        vec![checkpoint(3, CLOSED_STREAM, lossless()), refinement(4)],
    );
    for length in 3..=object.len() {
        let steps = transferred(object[..length].to_vec());
        assert_eq!(runs_as_forecast(steps), Answer::Known);
    }
    let sent = plan(transferred(object));
    let mut lab = Lab::of(&sent);
    run_physical_plan(&sent, &mut lab).unwrap();
    assert_eq!(lab.reads[0], Read::Receive(CLOSED_STREAM));
    assert!(!lab.reads.contains(&Read::Capture(CLOSED_STREAM)));

    // Nobody sends it. It is not read where it is instead.
    lab.captures = std::mem::take(&mut lab.sent);
    assert_eq!(
        run_physical_plan(&sent, &mut lab),
        Err(PlanRunError::NotSupplied { node_index: 0 })
    );

    // All of this is fine with an object that is read where it is.
    let projected = vec![capture(CLOSED_STREAM), projection(0, CLOSED_STREAM)];
    let arrived = object_from(
        0,
        FrontierRequirement {
            stage: FrontierStage::Captured,
            ..closed_requirement()
        },
    );
    for (name, steps, node_index) in [
        ("the bytes", projected[..1].to_vec(), 0),
        ("their projection", projected.clone(), 1),
        (
            "a refinement of the bytes",
            with(projected[..1].to_vec(), vec![refinement(0)]),
            1,
        ),
        (
            "a refinement of their projection",
            with(projected, vec![refinement(1)]),
            2,
        ),
        ("a prefix that only arrived", arrived[..3].to_vec(), 2),
        ("an object behind such a prefix", arrived, 2),
    ] {
        accepted(&plan(steps.clone()));
        assert_eq!(
            validate_physical_plan(&plan(transferred(steps))),
            Err(PlanRefusalReason::UnauthenticatedTransfer { node_index }),
            "{name}"
        );
    }
}

#[test]
fn an_object_that_came_two_ways_is_one_piece_of_evidence() {
    let measured = |second_probe| {
        plan(with(
            with(
                verified_object(),
                transferred(object_from(4, closed_requirement())),
            ),
            vec![
                checkpoint(3, CLOSED_STREAM, lossless()),
                checkpoint(7, CLOSED_STREAM, lossless()),
                measurement(8, 71, 9, None),
                measurement(9, second_probe, 9, None),
                joined(vec![10, 11], BOUNDED),
            ],
        ))
    };
    accepted(&measured(72));
    assert_eq!(
        validate_physical_plan(&measured(71)),
        Err(PlanRefusalReason::RepeatedEvidence {
            node_index: 12,
            input: 11,
        })
    );
}

#[test]
fn a_stream_that_is_still_open_proves_nothing_absent() {
    let missing_in = |stream, says_closed| {
        let (mut operator, context) = closed_scope(5);
        if let PhysicalOperatorKind::AwaitClosedScope {
            requirement,
            domain_closed,
            ..
        } = &mut operator
        {
            requirement.key = key(stream);
            *domain_closed = says_closed;
        }
        plan(vec![(operator, context), lookup(99, Some(0), true)])
    };
    accepted(&missing_in(CLOSED_STREAM, true));
    assert_eq!(
        validate_physical_plan(&missing_in(CLOSED_STREAM, false)),
        Err(PlanRefusalReason::UnclosedStream { node_index: 0 })
    );
    // The plan says that the stream has ended, but no end has arrived.
    assert_eq!(
        validate_physical_plan(&missing_in(OPEN_STREAM, true)),
        Err(PlanRefusalReason::PrematurePrefixClosure {
            node_index: 0,
            requirement: FrontierRequirement {
                key: key(OPEN_STREAM),
                ..closed_requirement()
            },
        })
    );
}

#[test]
fn every_step_has_a_number_of_its_own() {
    let mut plan = plan(verified_object());
    accepted(&plan);
    for number in [plan.nodes[0].node_id, 0] {
        plan.nodes[3].node_id = number;
        assert_eq!(
            validate_physical_plan(&plan),
            Err(PlanRefusalReason::DuplicateNodeId { node_id: number })
        );
    }
}

#[test]
fn a_plan_may_use_its_limits_and_not_one_unit_more() {
    let mut plan = plan(with(
        with(
            verified_object(),
            vec![checkpoint(3, CLOSED_STREAM, lossless())],
        ),
        with(
            object_from(5, short_requirement()),
            vec![joined(vec![4, 8], EXACT)],
        ),
    ));
    let summary = accepted(&plan);
    assert_eq!(summary.accumulated_frontiers().len(), 2);
    // Inputs, outputs, witnesses, streams, bytes, unpacked bytes, candidates.
    let used = [
        2,
        1,
        summary.total_witnesses(),
        2,
        summary.total_bytes(),
        summary.total_decoded_bytes(),
        1,
    ];
    let limited = |[
        inputs,
        outputs,
        witnesses,
        streams,
        bytes,
        unpacked,
        candidates,
    ]: [usize; 7]| {
        ResourceEnvelope::new(
            inputs, outputs, witnesses, streams, bytes, unpacked, candidates,
        )
        .unwrap()
    };
    plan.total_envelope = limited(used);
    accepted(&plan);
    // All but the unpacked bytes add up in the last step.
    for (limit, node_index) in [(0, 9), (2, 9), (3, 9), (4, 9), (5, 4)] {
        let mut less = used;
        less[limit] -= 1;
        plan.total_envelope = limited(less);
        assert_eq!(
            validate_physical_plan(&plan),
            Err(PlanRefusalReason::ResourceEnvelopeExceeded { node_index }),
            "limit {limit}"
        );
    }
}

#[test]
fn a_probe_of_an_approximate_copy_needs_an_exact_fallback() {
    let copy = (
        PhysicalOperatorKind::Decode {
            input: 3,
            object_id: CLOSED_STREAM,
            encoded_bytes: 32,
            decoded_bytes: 48,
            requirement: DecodeRequirement::ApproximateValue { profile_id: 3 },
            law: lossy(),
        },
        context(
            RequirementClass::ApproximateValue,
            UncertaintyClass::Approximate { profile_id: 3 },
            &[],
            &[3],
        ),
    );
    let probed = |more| plan(with(with(verified_object(), vec![copy.clone()]), more));
    // The margin is well outside the error bound in all three.
    accepted(&probed(vec![
        checkpoint(3, CLOSED_STREAM, lossless()),
        measurement(4, 71, 9, Some(5)),
    ]));
    assert_eq!(
        validate_physical_plan(&probed(vec![measurement(4, 71, 9, None)])),
        Err(PlanRefusalReason::UnsatisfiedFallback { node_index: 5 })
    );
    assert_eq!(
        validate_physical_plan(&probed(vec![
            similar(3, 1, 4),
            measurement(4, 71, 9, Some(5)),
        ])),
        Err(PlanRefusalReason::UnsatisfiedFallback { node_index: 6 })
    );
    // All messages of another stream are exact. The first ones of a stream are not all of it.
    let fallback = |source, requirement| {
        probed(vec![
            capture(source),
            projection(5, source),
            prefix(6, requirement),
            measurement(4, 71, 9, Some(7)),
        ])
    };
    accepted(&fallback(SHORT_STREAM, short_requirement()));
    assert_eq!(
        validate_physical_plan(&fallback(OPEN_STREAM, arrived_requirement())),
        Err(PlanRefusalReason::UnsatisfiedFallback { node_index: 8 })
    );
}

#[test]
fn a_missing_message_leaves_the_plan_waiting_and_no_later_step_is_taken() {
    // The second message is missing. Or everything that was asked for is here, and only the end of
    // the stream is missing.
    let only_the_end = FrontierRequirement {
        through: 1,
        ..open_requirement()
    };
    let waits = [open_requirement(), only_the_end].into_iter();
    for (missing, length) in waits.flat_map(|missing| (3..=6).map(move |length| (missing, length)))
    {
        let steps = with(
            object_from(0, missing),
            vec![checkpoint(3, OPEN_STREAM, lossless()), refinement(4)],
        );
        let plan = plan(steps[..length].to_vec());
        assert_eq!(
            validate_physical_plan(&plan),
            Ok(Knowledge::Pending {
                frontiers: vec![missing],
                expected_cost: 1,
            })
        );
        let mut lab = Lab::of(&plan);
        let run = run_physical_plan(&plan, &mut lab).expect("the operators take every step");
        assert_eq!(run.answer(), None);
        assert_eq!(run.held_at(), Some(2));
        assert_eq!(
            answer_of(run.output(2).expect("the step that waits")),
            Answer::Waiting(vec![missing])
        );
        assert!((3..length).all(|later| run.output(later).is_none()));
        assert_eq!(lab.reads, [Read::Capture(OPEN_STREAM)]);
    }
}

#[test]
fn a_probe_that_is_too_close_to_call_also_costs_what_its_fallback_costs() {
    let steps = with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            lookup(PRESENT_KEY, None, false),
            measurement(4, 71, 3, Some(5)),
        ],
    );
    let mut plan = plan(steps.clone());
    let summary = accepted(&plan);
    let run = completed(&plan);
    let (probe, fallback) = (run.output(6).unwrap(), run.output(5).unwrap());
    assert_eq!(
        answer_of(probe),
        Answer::Unknown(UnknownReason::Incomplete),
        "the probe itself does not answer"
    );
    assert_eq!(answer_of(fallback), Answer::Known);
    assert_eq!(run.answer(), Some(fallback), "the fallback answers for it");

    let (probe, fallback) = (used_by(probe), used_by(fallback));
    let forecast = forecast(&summary);
    assert_eq!(forecast.uncertainty, BOUNDED);
    assert_eq!(forecast.witnesses, probe.witnesses + fallback.witnesses);
    assert_eq!(forecast.bytes, probe.bytes + fallback.bytes);
    assert_eq!(forecast.decoded_bytes, probe.decoded_bytes);
    assert_eq!(
        forecast.obligations,
        [probe.obligations, fallback.obligations].concat()
    );
    assert!(forecast.authority.contains(&AuthorityKind::Probe));
    assert!(forecast.authority.contains(&AuthorityKind::ExactRead));
    assert_eq!(forecast.privacy, vec![label(1), label(2), label(6)]);

    // The whole plan may use exactly that much, and not one byte less.
    plan.total_envelope = envelope(forecast.bytes, MAX_OPERATOR_CANDIDATES);
    accepted(&plan);
    plan.total_envelope = envelope(forecast.bytes - 1, MAX_OPERATOR_CANDIDATES);
    assert_eq!(
        validate_physical_plan(&plan),
        Err(PlanRefusalReason::ResourceEnvelopeExceeded { node_index: 6 })
    );

    // Without a fallback the plan has no answer.
    let mut without = steps;
    without.remove(5);
    without[5] = measurement(4, 71, 3, None);
    assert_eq!(
        validate_physical_plan(&self::plan(without)),
        Err(PlanRefusalReason::UnsatisfiedFallback { node_index: 5 })
    );
}

#[test]
fn a_fallback_that_still_waits_makes_the_plan_wait() {
    let plan = plan(with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            capture(OPEN_STREAM),
            projection(5, OPEN_STREAM),
            prefix(6, open_requirement()),
            measurement(4, 71, 3, Some(7)),
        ],
    ));
    assert_eq!(
        validate_physical_plan(&plan),
        Ok(Knowledge::Pending {
            frontiers: vec![open_requirement()],
            expected_cost: 1,
        })
    );
    let run = completed(&plan);
    assert_eq!(run.held_at(), Some(7));
    assert_eq!(
        answer_of(run.output(8).unwrap()),
        Answer::Unknown(UnknownReason::Incomplete)
    );
    assert_eq!(
        answer_of(run.output(7).unwrap()),
        Answer::Waiting(vec![open_requirement()])
    );
}

#[test]
fn work_outside_the_result_and_repeated_evidence_are_refused_and_candidates_add_up() {
    // A lookup that nothing uses would run without appearing in the forecast.
    let mut unused = plan(with(
        verified_object(),
        vec![lookup(PRESENT_KEY, None, false)],
    ));
    unused.root = 3;
    assert_eq!(
        validate_physical_plan(&unused),
        Err(PlanRefusalReason::UnusedNode { node_index: 4 })
    );

    // One search is one piece of evidence, however often a plan lists it.
    let twice = plan(with(
        verified_object(),
        vec![similar(3, 1, 3), joined(vec![4, 4], SIMILAR)],
    ));
    assert_eq!(
        validate_physical_plan(&twice),
        Err(PlanRefusalReason::RepeatedEvidence {
            node_index: 5,
            input: 4,
        })
    );

    let mut both = plan(with(
        verified_object(),
        vec![
            similar(3, 1, 3),
            similar(3, 2, 2),
            joined(vec![4, 5], SIMILAR),
        ],
    ));
    both.total_envelope = envelope(MAX_OPERATOR_BYTES, 5);
    let summary = accepted(&both);
    assert_eq!(summary.total_candidates(), 5);
    let run = completed(&both);
    assert_eq!(forecast(&summary), used_by(run.answer().expect("a result")));
    both.total_envelope = envelope(MAX_OPERATOR_BYTES, 4);
    assert_eq!(
        validate_physical_plan(&both),
        Err(PlanRefusalReason::ResourceEnvelopeExceeded { node_index: 6 })
    );
}

#[test]
fn asking_the_same_question_again_is_no_second_piece_of_evidence() {
    let twice = |second: Step| {
        validate_physical_plan(&plan(with(
            verified_object(),
            vec![
                checkpoint(3, CLOSED_STREAM, lossless()),
                measurement(4, 71, 9, None),
                checkpoint(3, CLOSED_STREAM, lossless()),
                second,
                joined(vec![5, 7], BOUNDED),
            ],
        )))
    };
    let repeated = Err(PlanRefusalReason::RepeatedEvidence {
        node_index: 8,
        input: 7,
    });
    assert_eq!(twice(measurement(6, 71, 9, None)), repeated);
    assert_eq!(
        twice(measurement(6, 71, 30, None)),
        repeated,
        "expecting another value does not make it another measurement"
    );
    let (operator, _) = measurement(6, 71, 9, None);
    let relabelled = context(RequirementClass::Probe, BOUNDED, &[8], &[4]);
    assert_eq!(twice((operator, relabelled)), repeated);
    assert!(matches!(
        twice(measurement(6, 72, 9, None)),
        Ok(Knowledge::Known { .. })
    ));

    let search = |query_id| {
        validate_physical_plan(&plan(with(
            verified_object(),
            vec![
                similar(3, 1, 3),
                similar(3, query_id, 2),
                joined(vec![4, 5], SIMILAR),
            ],
        )))
    };
    assert_eq!(
        search(1),
        Err(PlanRefusalReason::RepeatedEvidence {
            node_index: 6,
            input: 5,
        })
    );
    assert!(matches!(search(2), Ok(Knowledge::Known { .. })));
}

#[test]
fn a_join_takes_results_of_different_steps() {
    assert_eq!(
        runs_as_forecast(vec![
            lookup(PRESENT_KEY, None, false),
            refinement(0),
            lookup(PRESENT_KEYS[1], None, false),
            joined(vec![1, 2], EXACT),
        ]),
        Answer::Known
    );
}

#[test]
fn a_run_ends_at_the_first_refusal_and_reads_nothing_after_it() {
    let plan = plan(with(
        with(
            verified_object(),
            vec![
                checkpoint(3, CLOSED_STREAM, lossless()),
                measurement(4, 71, 9, None),
            ],
        ),
        vec![
            measurement(4, 72, 9, None),
            joined(vec![5, 6], BOUNDED),
            opinion(&[8]),
            emission(7, 8),
        ],
    ));
    accepted(&plan);
    let mut lab = Lab::of(&plan);
    let answered = run_physical_plan(&plan, &mut lab).unwrap();
    assert_eq!(answered.held_at(), None);
    assert_eq!(
        answered.work(),
        PlanWork {
            steps: 10,
            bytes_read: 64 + 32 + 24,
            bytes_refined: 0,
            bytes_decoded: 48,
            candidates: 0,
            judge_inputs: 1,
        }
    );
    let object = [Read::Capture(CLOSED_STREAM), Read::Object(CLOSED_STREAM)];
    let everything = [
        object.as_slice(),
        &[Read::Margin(71), Read::Margin(72), Read::JudgeInput(3)],
    ]
    .concat();
    assert_eq!(lab.reads, everything);

    // The first measurement turns out to be closer to zero than the plan expected.
    let mut lab = Lab::of(&plan);
    lab.margins.insert(71, -5);
    let refused = run_physical_plan(&plan, &mut lab).unwrap();
    assert_eq!(refused.answer(), None);
    assert_eq!(refused.held_at(), Some(5));
    assert_eq!(lab.reads, [object.as_slice(), &[Read::Margin(71)]].concat());
    let held: Vec<u64> = refused.obligations().iter().map(|held| held.id).collect();
    assert_eq!(held, [1, 2, 3, 4], "only what the steps so far took on");
}

#[test]
fn a_source_cannot_supply_more_than_the_plan_declares() {
    let plan = plan(with(
        verified_object(),
        vec![checkpoint(3, CLOSED_STREAM, lossless())],
    ));
    accepted(&plan);
    let stopped = |change: fn(&mut Lab)| {
        let mut lab = Lab::of(&plan);
        change(&mut lab);
        run_physical_plan(&plan, &mut lab).map(|run| run.work().bytes_decoded)
    };
    assert_eq!(stopped(|_| {}), Ok(48));
    assert_eq!(
        stopped(|lab| {
            lab.objects
                .insert(CLOSED_STREAM, (vec![1; 32], vec![2; 47]));
        }),
        Ok(47)
    );
    let larger = Err(PlanRunError::LargerThanPlanned { node_index: 4 });
    assert_eq!(
        stopped(|lab| {
            lab.objects
                .insert(CLOSED_STREAM, (vec![1; 32], vec![2; 49]));
        }),
        larger
    );
    assert_eq!(
        stopped(|lab| {
            lab.objects
                .insert(CLOSED_STREAM, (vec![1; 33], vec![2; 48]));
        }),
        larger
    );
    assert_eq!(
        stopped(|lab| {
            lab.captures
                .insert((CLOSED_STREAM, SOURCE_GENERATION), vec![7; 65]);
        }),
        Err(PlanRunError::LargerThanPlanned { node_index: 0 })
    );
    assert_eq!(
        stopped(|lab| lab.objects.clear()),
        Err(PlanRunError::NotSupplied { node_index: 4 })
    );
}

#[test]
fn only_a_plan_in_the_right_order_can_be_run() {
    let mut backwards = plan(verified_object());
    backwards.nodes.swap(0, 1);
    assert_eq!(
        run(&backwards),
        Err(PlanRunError::WrongInput { node_index: 0 })
    );
    let mut empty = plan(verified_object());
    empty.root = 4;
    assert_eq!(run(&empty), Err(PlanRunError::NotAPlan));
    empty.nodes.clear();
    assert_eq!(run(&empty), Err(PlanRunError::NotAPlan));
}
