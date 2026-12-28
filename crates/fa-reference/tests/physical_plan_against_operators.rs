//! Compares the plan validator (FA-069) with the real observation operators (FA-068).
//!
//! The validator only reads a plan. This test also runs the plan, step by step, with the operators
//! that the library exports. An accepted plan has to run and to use exactly what was forecast. A
//! plan that the operators cannot run has to be refused beforehand.
//!
//! The small runner below is test code. The library has no executor for plans. The object branch
//! starts from what a receiver has authenticated. No native ATP transfer takes place here.

use fa_reference::{
    Error,
    full_input::{ActualHelperInput, ByteSpan, InputProfileBinding, PartKind, SubmittedPart},
    observation_algebra::{
        AuthorityKind, AuthorityRequirements, AuthorizedProjection, Basis, BasisIdentity,
        CancellationObligations, CapturedInput, CapturedObservation, ClaimClass, ClosedScope,
        DecodeLaw, DecodeRequirement, DecodedObject, EmittedJudgment, EncodedObject, ExactValue,
        IndependentJudgment, JoinedEvidence, Knowledge, LawDeclaration, MAX_OPERATOR_BYTES,
        MAX_OPERATOR_CANDIDATES, MAX_OPERATOR_DECODED_BYTES, MAX_OPERATOR_FRONTIERS,
        MAX_OPERATOR_INPUTS, MAX_OPERATOR_OUTPUTS, MAX_OPERATOR_WITNESSES, ObjectDeclaration,
        Obligation, ObligationKind, ObservationRequirement, OperatorContext, PrefixObservation,
        PrivacyLabel, PrivacyRestrictions, ProbeResult, ProjectionSpec, ProofStates, ReadWitness,
        RefinedWitness, RequirementClass, ResourceEnvelope, ScopedProof, SimilarCandidates,
        Transfer, UncertaintyClass, UnknownReason, VerifiedObject, WitnessSet,
        authorize_projection, await_closed_scope, decode, discover_similar, emit_judgment,
        join_evidence, judge_independent, lookup_exact,
        physical_plan::{
            PhysicalOperatorKind, PhysicalPlan, PhysicalPlanNode, PlanRefusalReason,
            RehearsedPlanSummary, validate_physical_plan,
        },
        probe, refine_witness, require_prefix, tap, verify_object,
    },
    product_frontier::{
        FrontierRequirement, FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
    },
    witness::{
        AdapterDomainInput, DomainClosure, DomainProjection, SnapshotEntry, WitnessSnapshot,
    },
};

/// This stream was received up to message 5 and closed there.
const CLOSED_STREAM: u64 = 17;
/// Only message 1 of this stream has arrived, and it is still open.
const OPEN_STREAM: u64 = 18;
const SOURCE_GENERATION: u64 = 29;
const MARKER_GENERATION: u64 = 43;
const PRESENT_KEY: u64 = 61;
const PRESENT_VALUE: &[u8] = b"exact";
const PROFILE_BYTES: &[u8] = b"profile";
const EXACT: UncertaintyClass = UncertaintyClass::Exact;
const OPINION: UncertaintyClass = UncertaintyClass::Opaque { calibration_id: 77 };
const BOUNDED: UncertaintyClass = UncertaintyClass::Bounded { bound_id: 12 };
const SIMILAR: UncertaintyClass = UncertaintyClass::Approximate { profile_id: 9 };

type Step = (PhysicalOperatorKind, OperatorContext);

fn basis() -> Basis {
    let declared = |scope_id| ScopedProof::Declared {
        scope_id,
        generation: 4,
    };
    Basis::new(
        BasisIdentity {
            subject_id: 1,
            question_id: 2,
            profile_id: 3,
            semantic_generation: 4,
            policy_epoch: 5,
            model_epoch: 6,
            tokenizer_epoch: 0,
            codec_epoch: 7,
            control_seq: 8,
        },
        ClaimClass::BoundedModel,
        ProofStates {
            authentic_origin: declared(11),
            complete_for_contract: declared(13),
            semantically_valid: declared(17),
            available_for_replay: declared(19),
        },
    )
}

fn envelope(max_bytes: usize, max_candidates: usize) -> ResourceEnvelope {
    ResourceEnvelope::new(
        MAX_OPERATOR_INPUTS,
        MAX_OPERATOR_OUTPUTS,
        MAX_OPERATOR_WITNESSES,
        MAX_OPERATOR_FRONTIERS,
        max_bytes,
        MAX_OPERATOR_DECODED_BYTES,
        max_candidates,
    )
    .expect("limits within the reference profile")
}

fn label(id: u64) -> PrivacyLabel {
    PrivacyLabel {
        purpose_id: id,
        transform_id: id,
    }
}

fn context(
    class: RequirementClass,
    uncertainty: UncertaintyClass,
    labels: &[u64],
    obligations: &[u64],
) -> OperatorContext {
    OperatorContext::new(
        ObservationRequirement {
            class,
            uncertainty,
            basis: basis(),
        },
        PrivacyRestrictions::new(labels.iter().copied().map(label).collect())
            .expect("a few labels"),
        CancellationObligations::new(
            obligations
                .iter()
                .map(|&id| Obligation {
                    id,
                    kind: ObligationKind::RetainInput,
                })
                .collect(),
        )
        .expect("distinct obligations"),
        envelope(MAX_OPERATOR_BYTES, MAX_OPERATOR_CANDIDATES),
    )
}

fn key(source: u64) -> ProjectionKey {
    ProjectionKey {
        source,
        branch: 19,
        projection: 31,
        source_epoch: SOURCE_GENERATION,
    }
}

fn closed_requirement() -> FrontierRequirement {
    FrontierRequirement {
        key: key(CLOSED_STREAM),
        stage: FrontierStage::Authenticated,
        through: 5,
        closure: Some(MARKER_GENERATION),
    }
}

fn open_requirement() -> FrontierRequirement {
    FrontierRequirement {
        key: key(OPEN_STREAM),
        stage: FrontierStage::Captured,
        through: 2,
        closure: None,
    }
}

fn frontiers() -> ProductFrontiers {
    let mut frontiers = ProductFrontiers::new(2, 8).expect("bounded frontiers");
    for sequence in 1..=5 {
        frontiers
            .accept(key(CLOSED_STREAM), FrontierStage::Authenticated, sequence)
            .expect("next message");
    }
    frontiers.record_close(marker()).expect("the end arrived");
    frontiers
        .accept(key(OPEN_STREAM), FrontierStage::Captured, 1)
        .expect("first message");
    frontiers
}

fn marker() -> TrustedClosingMarker {
    TrustedClosingMarker {
        key: key(CLOSED_STREAM),
        final_sequence: 5,
        marker_generation: MARKER_GENERATION,
    }
}

fn snapshot() -> WitnessSnapshot {
    WitnessSnapshot::new(
        47,
        8,
        4,
        AdapterDomainInput::new(
            DomainProjection::new(53, 59, key(CLOSED_STREAM)),
            DomainClosure::Closed(marker()),
        ),
        vec![SnapshotEntry::new(PRESENT_KEY, 7, PRESENT_VALUE.to_vec()).expect("one entry")],
    )
    .expect("closed snapshot")
}

/// A plan whose last step is the result.
fn plan(steps: Vec<Step>) -> PhysicalPlan {
    let root = steps.len() - 1;
    PhysicalPlan {
        nodes: steps
            .into_iter()
            .zip(1_u64..)
            .map(|((operator, context), node_id)| PhysicalPlanNode {
                node_id,
                operator,
                context,
            })
            .collect(),
        root,
        granted_authority: AuthorityRequirements::new(vec![
            AuthorityKind::Observe,
            AuthorityKind::Project,
            AuthorityKind::Verify,
            AuthorityKind::ExactRead,
            AuthorityKind::Discover,
            AuthorityKind::Probe,
            AuthorityKind::Judge,
            AuthorityKind::CloseScope,
        ])
        .expect("every kind"),
        allowed_privacy: PrivacyRestrictions::new((1..=9).map(label).collect())
            .expect("nine labels"),
        frontiers: frontiers(),
        total_envelope: envelope(MAX_OPERATOR_BYTES, MAX_OPERATOR_CANDIDATES),
    }
}

// The steps that the plans below are made of.

fn capture(source_id: u64) -> Step {
    (
        PhysicalOperatorKind::Tap {
            source_id,
            source_generation: SOURCE_GENERATION,
            bytes: 64,
        },
        context(RequirementClass::Capture, EXACT, &[1], &[1]),
    )
}

fn projection(input: usize, source: u64) -> Step {
    (
        PhysicalOperatorKind::AuthorizeProjection {
            input,
            projection: ProjectionSpec {
                key: key(source),
                projection_id: 31,
            },
        },
        context(RequirementClass::Projection, EXACT, &[2], &[]),
    )
}

fn prefix(input: usize, requirement: FrontierRequirement) -> Step {
    (
        PhysicalOperatorKind::RequirePrefix {
            input,
            requirement,
            claim_closed_prefix: requirement.closure.is_some(),
        },
        context(RequirementClass::Prefix, EXACT, &[], &[2]),
    )
}

fn verification(input: usize, object_id: u64, generation: u64) -> Step {
    (
        PhysicalOperatorKind::VerifyObject {
            input,
            declaration: ObjectDeclaration {
                object_id,
                generation,
                profile_id: 3,
            },
            verifier_law: LawDeclaration::new(41, generation, 4, 3).expect("verifier law"),
        },
        context(RequirementClass::ExactObject, EXACT, &[], &[]),
    )
}

fn checkpoint(input: usize, object_id: u64, law: DecodeLaw) -> Step {
    (
        PhysicalOperatorKind::Decode {
            input,
            object_id,
            encoded_bytes: 32,
            decoded_bytes: 48,
            requirement: DecodeRequirement::ExactCheckpoint,
            law,
        },
        context(RequirementClass::ExactCheckpoint, EXACT, &[], &[3]),
    )
}

fn lossless() -> DecodeLaw {
    DecodeLaw::RegisteredLossless(LawDeclaration::new(51, 7, 4, 3).expect("lossless law"))
}

fn refinement(parent: usize) -> Step {
    (
        PhysicalOperatorKind::RefineWitness {
            parent,
            refined_bytes: 16,
            law: LawDeclaration::new(61, 4, 4, 3).expect("refinement law"),
        },
        context(RequirementClass::Refine, EXACT, &[3], &[]),
    )
}

fn measurement(input: usize, signed_margin: i64, fallback: Option<usize>) -> Step {
    (
        PhysicalOperatorKind::Probe {
            input,
            probe_id: 71,
            bound_id: 12,
            signed_margin,
            error_bound: 5,
            fallback,
        },
        context(RequirementClass::Probe, BOUNDED, &[], &[4]),
    )
}

fn similar(input: usize, candidates: usize) -> Step {
    (
        PhysicalOperatorKind::DiscoverSimilar {
            input,
            query_id: 1,
            residual_profile_id: 9,
            candidates,
        },
        context(RequirementClass::ApproximateDiscovery, SIMILAR, &[], &[]),
    )
}

fn closed_scope(through: u64) -> Step {
    (
        PhysicalOperatorKind::AwaitClosedScope {
            requirement: FrontierRequirement {
                through,
                ..closed_requirement()
            },
            domain_closed: true,
            marker_generation: MARKER_GENERATION,
            final_sequence: through,
        },
        context(RequirementClass::ClosedScope, EXACT, &[5], &[5]),
    )
}

fn lookup(key: u64, closed_scope: Option<usize>, require_absence_proof: bool) -> Step {
    (
        PhysicalOperatorKind::LookupExact {
            key,
            value_bytes: if key == PRESENT_KEY {
                PRESENT_VALUE.len()
            } else {
                0
            },
            closed_scope,
            require_absence_proof,
        },
        context(RequirementClass::ExactLookup, EXACT, &[6], &[6]),
    )
}

fn joined(inputs: Vec<usize>, uncertainty: UncertaintyClass) -> Step {
    (
        PhysicalOperatorKind::JoinEvidence { inputs },
        context(RequirementClass::JoinedEvidence, uncertainty, &[], &[7]),
    )
}

fn opinion() -> Step {
    (
        PhysicalOperatorKind::JudgeIndependent {
            submitted_bytes: 24,
            profile_id: 3,
        },
        context(RequirementClass::IndependentJudgment, OPINION, &[7], &[8]),
    )
}

fn emission(evidence: usize, judgment: usize) -> Step {
    (
        PhysicalOperatorKind::EmitJudgment { evidence, judgment },
        context(RequirementClass::EmittedJudgment, OPINION, &[], &[9]),
    )
}

/// Capture, projection, received prefix and verification of one object.
fn verified_object() -> Vec<Step> {
    vec![
        capture(CLOSED_STREAM),
        projection(0, CLOSED_STREAM),
        prefix(1, closed_requirement()),
        verification(2, CLOSED_STREAM, SOURCE_GENERATION),
    ]
}

fn with(mut steps: Vec<Step>, more: Vec<Step>) -> Vec<Step> {
    steps.extend(more);
    steps
}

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

/// The result of one step, in the type that its operator returns.
enum Output {
    Captured(Transfer<CapturedObservation>),
    Projected(Transfer<AuthorizedProjection>),
    Received(Transfer<PrefixObservation>),
    Verified(Transfer<VerifiedObject>),
    Decoded(Transfer<DecodedObject>),
    Similar(Transfer<SimilarCandidates>),
    Refined(Transfer<RefinedWitness>),
    Probed(Transfer<ProbeResult>),
    Value(Transfer<ExactValue>),
    Scope(Transfer<ClosedScope>),
    Judged(Transfer<IndependentJudgment>),
    Joined(Transfer<JoinedEvidence>),
    Emitted(Transfer<EmittedJudgment>),
}

macro_rules! with_transfer {
    ($output:expr, $transfer:ident => $body:expr) => {
        match $output {
            Output::Captured($transfer) => $body,
            Output::Projected($transfer) => $body,
            Output::Received($transfer) => $body,
            Output::Verified($transfer) => $body,
            Output::Decoded($transfer) => $body,
            Output::Similar($transfer) => $body,
            Output::Refined($transfer) => $body,
            Output::Probed($transfer) => $body,
            Output::Value($transfer) => $body,
            Output::Scope($transfer) => $body,
            Output::Judged($transfer) => $body,
            Output::Joined($transfer) => $body,
            Output::Emitted($transfer) => $body,
        }
    };
}

impl Output {
    fn used(&self) -> Used {
        with_transfer!(self, transfer => used(transfer))
    }

    fn answer(&self) -> Answer {
        with_transfer!(self, transfer => answer(transfer))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// The operator takes another type of input, so this step cannot be written down.
    WrongInput,
    Operator(Error),
}

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Self::Operator(error)
    }
}

/// Runs every step and names the first one that cannot run.
fn run(plan: &PhysicalPlan) -> Result<Vec<Output>, (usize, Refusal)> {
    let mut done = Vec::with_capacity(plan.nodes.len());
    for (index, node) in plan.nodes.iter().enumerate() {
        let output = run_step(node, &done, &plan.frontiers).map_err(|refusal| (index, refusal))?;
        done.push(output);
    }
    Ok(done)
}

fn run_step(
    node: &PhysicalPlanNode,
    done: &[Output],
    frontiers: &ProductFrontiers,
) -> Result<Output, Refusal> {
    let context = node.context.clone();
    Ok(match &node.operator {
        PhysicalOperatorKind::Tap {
            source_id,
            source_generation,
            bytes,
        } => Output::Captured(tap(
            CapturedInput::new(*source_id, *source_generation, vec![7; *bytes])?,
            context,
        )?),
        PhysicalOperatorKind::AuthorizeProjection { input, projection } => {
            let Output::Captured(input) = &done[*input] else {
                return Err(Refusal::WrongInput);
            };
            Output::Projected(authorize_projection(input, *projection, context)?)
        }
        PhysicalOperatorKind::RequirePrefix {
            input, requirement, ..
        } => {
            let Output::Projected(input) = &done[*input] else {
                return Err(Refusal::WrongInput);
            };
            Output::Received(require_prefix(input, frontiers, *requirement, context)?)
        }
        PhysicalOperatorKind::VerifyObject {
            input,
            declaration,
            verifier_law,
        } => {
            let Output::Received(input) = &done[*input] else {
                return Err(Refusal::WrongInput);
            };
            Output::Verified(verify_object(input, *declaration, *verifier_law, context)?)
        }
        PhysicalOperatorKind::LookupExact {
            key, closed_scope, ..
        } => {
            let scope = match closed_scope {
                None => None,
                Some(scope) => {
                    let Output::Scope(scope) = &done[*scope] else {
                        return Err(Refusal::WrongInput);
                    };
                    Some(scope)
                }
            };
            Output::Value(lookup_exact(&snapshot(), *key, scope, context)?)
        }
        PhysicalOperatorKind::DiscoverSimilar {
            input,
            query_id,
            residual_profile_id,
            candidates,
        } => {
            let Output::Verified(input) = &done[*input] else {
                return Err(Refusal::WrongInput);
            };
            Output::Similar(discover_similar(
                input,
                *query_id,
                *residual_profile_id,
                (1_u64..).take(*candidates).collect(),
                context,
            )?)
        }
        PhysicalOperatorKind::RefineWitness {
            parent,
            refined_bytes,
            law,
        } => {
            let refined = WitnessSet::new(
                vec![ReadWitness::ExactValue {
                    key: 1,
                    version: 1,
                    value: vec![3; *refined_bytes],
                    role_id: 2,
                }],
                context.resources(),
            )?;
            Output::Refined(with_transfer!(
                &done[*parent],
                parent => refine_witness(parent, refined, *law, context)
            )?)
        }
        PhysicalOperatorKind::Decode {
            input,
            object_id,
            encoded_bytes,
            decoded_bytes,
            requirement,
            law,
        } => {
            let Output::Verified(input) = &done[*input] else {
                return Err(Refusal::WrongInput);
            };
            Output::Decoded(decode(
                input,
                EncodedObject {
                    object_id: *object_id,
                    bytes: vec![1; *encoded_bytes],
                    profile_id: 3,
                    codec_epoch: 7,
                },
                vec![2; *decoded_bytes],
                *requirement,
                *law,
                context,
            )?)
        }
        PhysicalOperatorKind::Probe {
            input,
            probe_id,
            bound_id,
            signed_margin,
            error_bound,
            ..
        } => {
            let Output::Decoded(input) = &done[*input] else {
                return Err(Refusal::WrongInput);
            };
            Output::Probed(probe(
                input,
                *probe_id,
                *signed_margin,
                *error_bound,
                *bound_id,
                context,
            )?)
        }
        PhysicalOperatorKind::JudgeIndependent {
            submitted_bytes,
            profile_id,
        } => Output::Judged(judge_independent(
            &judge_input(*submitted_bytes, *profile_id)?,
            context,
        )?),
        PhysicalOperatorKind::AwaitClosedScope { requirement, .. } => Output::Scope(
            await_closed_scope(&snapshot(), frontiers, *requirement, context)?,
        ),
        PhysicalOperatorKind::JoinEvidence { inputs } => {
            let probed = members(inputs, done, |output| match output {
                Output::Probed(transfer) => Some(transfer),
                _ => None,
            });
            let similar = members(inputs, done, |output| match output {
                Output::Similar(transfer) => Some(transfer),
                _ => None,
            });
            Output::Joined(match (probed, similar) {
                (Some(probed), _) => join_evidence(&probed, context)?,
                (None, Some(similar)) => join_evidence(&similar, context)?,
                (None, None) => return Err(Refusal::WrongInput),
            })
        }
        PhysicalOperatorKind::EmitJudgment { evidence, judgment } => {
            let (Output::Joined(evidence), Output::Judged(judgment)) =
                (&done[*evidence], &done[*judgment])
            else {
                return Err(Refusal::WrongInput);
            };
            Output::Emitted(emit_judgment(evidence, judgment, context)?)
        }
    })
}

fn members<T: Clone>(
    inputs: &[usize],
    done: &[Output],
    pick: impl Fn(&Output) -> Option<&Transfer<T>>,
) -> Option<Vec<Transfer<T>>> {
    inputs
        .iter()
        .map(|&input| pick(&done[input]).cloned())
        .collect()
}

/// A judge's input of the given size, counting its profile.
fn judge_input(bytes: usize, profile_id: u64) -> Result<ActualHelperInput, Error> {
    let end = bytes - PROFILE_BYTES.len();
    ActualHelperInput::new(
        vec![b'?'; end],
        InputProfileBinding {
            profile_id,
            profile_bytes: PROFILE_BYTES.to_vec(),
            tokenizer_epoch: 0,
            policy_epoch: 5,
            model_epoch: 6,
        },
        vec![
            SubmittedPart {
                span: ByteSpan { start: 0, end: 1 },
                kind: PartKind::Question,
            },
            SubmittedPart {
                span: ByteSpan { start: 1, end },
                kind: PartKind::Prompt,
            },
        ],
        vec![],
    )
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

fn outputs(plan: &PhysicalPlan) -> Vec<Output> {
    match run(plan) {
        Ok(outputs) => outputs,
        Err(refusal) => panic!("the operators refuse the plan: {refusal:?}"),
    }
}

/// Accepts the plan, runs it, and compares the forecast with what the result really used.
fn runs_as_forecast(steps: Vec<Step>) -> Answer {
    let plan = plan(steps);
    let summary = accepted(&plan);
    let outputs = outputs(&plan);
    let result = &outputs[plan.root];
    assert_eq!(forecast(&summary), result.used(), "step {}", plan.root);
    result.answer()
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
        runs_as_forecast(with(verified_object(), vec![similar(3, 4)])),
        Answer::Known
    );

    // Two measurements, joined, judged and emitted.
    assert_eq!(
        runs_as_forecast(with(
            verified_object(),
            vec![
                checkpoint(3, CLOSED_STREAM, lossless()),
                measurement(4, 9, None),
                measurement(4, -8, None),
                joined(vec![5, 6], BOUNDED),
                opinion(),
                emission(7, 8),
            ]
        )),
        Answer::Known
    );
}

#[test]
fn a_plan_that_the_operators_cannot_run_is_refused_beforehand() {
    let mismatch = |node_index| PlanRefusalReason::LawOrBasisMismatch { node_index };
    let lossy = DecodeLaw::Lossy {
        profile_id: 3,
        error_bound_id: 99,
    };
    let early = |through| PlanRefusalReason::PrematurePrefixClosure {
        node_index: 0,
        requirement: FrontierRequirement {
            through,
            ..closed_requirement()
        },
    };
    let cases = [
        (
            "decoding what was never verified",
            vec![
                capture(CLOSED_STREAM),
                checkpoint(0, CLOSED_STREAM, lossless()),
            ],
            mismatch(1),
            Refusal::WrongInput,
        ),
        (
            "verifying another object than the captured one",
            with(
                verified_object()[..3].to_vec(),
                vec![verification(2, OPEN_STREAM, SOURCE_GENERATION)],
            ),
            mismatch(3),
            Refusal::Operator(Error::Binding),
        ),
        (
            "verifying another generation than the captured one",
            with(
                verified_object()[..3].to_vec(),
                vec![verification(2, CLOSED_STREAM, SOURCE_GENERATION + 1)],
            ),
            mismatch(3),
            Refusal::Operator(Error::Binding),
        ),
        (
            "decoding another object than the verified one",
            with(
                verified_object(),
                vec![checkpoint(3, OPEN_STREAM, lossless())],
            ),
            mismatch(4),
            Refusal::Operator(Error::Binding),
        ),
        (
            "restarting from a lossy copy",
            with(verified_object(), vec![checkpoint(3, CLOSED_STREAM, lossy)]),
            PlanRefusalReason::LossyForRestart { node_index: 4 },
            Refusal::Operator(Error::InvalidInput),
        ),
        (
            "searching for something like an unverified object",
            with(verified_object()[..3].to_vec(), vec![similar(2, 4)]),
            mismatch(3),
            Refusal::WrongInput,
        ),
        (
            "naming a similarity search as the closed scope of a lookup",
            with(
                verified_object(),
                vec![similar(3, 4), lookup(99, Some(4), false)],
            ),
            PlanRefusalReason::AnnForAbsence { node_index: 5 },
            Refusal::WrongInput,
        ),
        (
            "closing a stream before its end",
            vec![closed_scope(4), lookup(99, Some(0), true)],
            early(4),
            Refusal::Operator(Error::InvalidInput),
        ),
        (
            "closing a stream after its end",
            vec![closed_scope(6), lookup(99, Some(0), true)],
            early(6),
            Refusal::Operator(Error::InvalidInput),
        ),
        (
            "measuring an object that was not decoded",
            with(verified_object(), vec![measurement(3, 9, None)]),
            mismatch(4),
            Refusal::WrongInput,
        ),
        (
            "calling a single capture the joined evidence",
            vec![capture(CLOSED_STREAM), opinion(), emission(0, 1)],
            mismatch(2),
            Refusal::WrongInput,
        ),
        (
            "refining an opinion into a narrower witness",
            vec![opinion(), refinement(0)],
            mismatch(1),
            Refusal::Operator(Error::Binding),
        ),
    ];
    for (name, steps, reason, refusal) in cases {
        let plan = plan(steps);
        assert_eq!(validate_physical_plan(&plan), Err(reason), "{name}");
        let stopped = run(&plan).err().map(|(_, refusal)| refusal);
        assert_eq!(stopped, Some(refusal), "{name}");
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
    assert_eq!(
        validate_physical_plan(&plan),
        Err(PlanRefusalReason::PrematurePrefixClosure {
            node_index: 2,
            requirement: part,
        })
    );

    plan.nodes[2].operator = PhysicalOperatorKind::RequirePrefix {
        input: 1,
        requirement: part,
        claim_closed_prefix: false,
    };
    let summary = accepted(&plan);
    assert_eq!(forecast(&summary), outputs(&plan)[2].used());
}

#[test]
fn a_missing_message_leaves_the_plan_and_every_later_step_waiting() {
    let steps = vec![
        capture(OPEN_STREAM),
        projection(0, OPEN_STREAM),
        prefix(1, open_requirement()),
        verification(2, OPEN_STREAM, SOURCE_GENERATION),
        checkpoint(3, OPEN_STREAM, lossless()),
        refinement(4),
    ];
    for length in 3..=steps.len() {
        let plan = plan(steps[..length].to_vec());
        assert_eq!(
            validate_physical_plan(&plan),
            Ok(Knowledge::Pending {
                frontiers: vec![open_requirement()],
                expected_cost: 1,
            })
        );
        assert_eq!(
            outputs(&plan)[plan.root].answer(),
            Answer::Waiting(vec![open_requirement()])
        );
    }
}

#[test]
fn a_probe_that_is_too_close_to_call_also_costs_what_its_fallback_costs() {
    let steps = with(
        verified_object(),
        vec![
            checkpoint(3, CLOSED_STREAM, lossless()),
            lookup(PRESENT_KEY, None, false),
            measurement(4, 3, Some(5)),
        ],
    );
    let mut plan = plan(steps.clone());
    let summary = accepted(&plan);
    let outputs = outputs(&plan);
    assert_eq!(
        outputs[6].answer(),
        Answer::Unknown(UnknownReason::Incomplete),
        "the probe itself does not answer"
    );
    assert_eq!(outputs[5].answer(), Answer::Known);

    let (probe, fallback) = (outputs[6].used(), outputs[5].used());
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
    without[5] = measurement(4, 3, None);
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
            measurement(4, 3, Some(7)),
        ],
    ));
    assert_eq!(
        validate_physical_plan(&plan),
        Ok(Knowledge::Pending {
            frontiers: vec![open_requirement()],
            expected_cost: 1,
        })
    );
    let outputs = outputs(&plan);
    assert_eq!(
        outputs[8].answer(),
        Answer::Unknown(UnknownReason::Incomplete)
    );
    assert_eq!(
        outputs[7].answer(),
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
        vec![similar(3, 3), joined(vec![4, 4], SIMILAR)],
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
        vec![similar(3, 3), similar(3, 2), joined(vec![4, 5], SIMILAR)],
    ));
    both.total_envelope = envelope(MAX_OPERATOR_BYTES, 5);
    let summary = accepted(&both);
    assert_eq!(summary.total_candidates(), 5);
    assert_eq!(forecast(&summary), outputs(&both)[6].used());
    both.total_envelope = envelope(MAX_OPERATOR_BYTES, 4);
    assert_eq!(
        validate_physical_plan(&both),
        Err(PlanRefusalReason::ResourceEnvelopeExceeded { node_index: 6 })
    );
}
