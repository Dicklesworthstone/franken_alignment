//! Observation plans, their steps, and a source that supplies what they read.
#![allow(dead_code)] // Several test programs include this file.

use fa_reference::{
    full_input::{ActualHelperInput, ByteSpan, InputProfileBinding, PartKind, SubmittedPart},
    observation_algebra::{
        AuthorityKind, AuthorityRequirements, Basis, BasisIdentity, CancellationObligations,
        ClaimClass, DecodeLaw, DecodeRequirement, LawDeclaration, MAX_OPERATOR_BYTES,
        MAX_OPERATOR_CANDIDATES, MAX_OPERATOR_DECODED_BYTES, MAX_OPERATOR_FRONTIERS,
        MAX_OPERATOR_INPUTS, MAX_OPERATOR_OUTPUTS, MAX_OPERATOR_WITNESSES, ObjectDeclaration,
        Obligation, ObligationKind, ObservationRequirement, OperatorContext, PrivacyLabel,
        PrivacyRestrictions, ProjectionSpec, ProofStates, ReadWitness, RegisteredLaw,
        RegisteredLaws, RequirementClass, ResourceEnvelope, ScopedProof, UncertaintyClass,
        WitnessSet,
        physical_plan::{CaptureRoute, PhysicalOperatorKind, PhysicalPlan, PhysicalPlanNode},
        plan_run::PlanSource,
    },
    product_frontier::{
        FrontierRequirement, FrontierStage, ProductFrontiers, ProjectionKey, TrustedClosingMarker,
    },
    witness::{
        AdapterDomainInput, DomainClosure, DomainProjection, SnapshotEntry, WitnessSnapshot,
    },
};
use std::collections::BTreeMap;

/// This stream was received up to message 5 and closed there.
pub const CLOSED_STREAM: u64 = 17;
/// Only message 1 of this stream has arrived, and it is still open.
pub const OPEN_STREAM: u64 = 18;
/// This stream had one message and was closed after it.
pub const SHORT_STREAM: u64 = 19;
pub const SOURCE_GENERATION: u64 = 29;
pub const MARKER_GENERATION: u64 = 43;
pub const PRESENT_KEY: u64 = 61;
pub const PRESENT_KEYS: [u64; 3] = [PRESENT_KEY, 62, 63];
pub const PRESENT_VALUE: &[u8] = b"exact";
pub const PROFILE_BYTES: &[u8] = b"profile";
pub const EXACT: UncertaintyClass = UncertaintyClass::Exact;
pub const OPINION: UncertaintyClass = UncertaintyClass::Opaque { calibration_id: 77 };
pub const BOUNDED: UncertaintyClass = UncertaintyClass::Bounded { bound_id: 12 };
pub const SIMILAR: UncertaintyClass = UncertaintyClass::Approximate { profile_id: 9 };

pub type Step = (PhysicalOperatorKind, OperatorContext);

pub fn basis() -> Basis {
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

pub fn envelope(max_bytes: usize, max_candidates: usize) -> ResourceEnvelope {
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

pub fn label(id: u64) -> PrivacyLabel {
    PrivacyLabel {
        purpose_id: id,
        transform_id: id,
    }
}

pub fn context(
    class: RequirementClass,
    uncertainty: UncertaintyClass,
    labels: &[u64],
    obligations: &[u64],
) -> OperatorContext {
    context_in(basis(), class, uncertainty, labels, obligations)
}

pub fn context_in(
    basis: Basis,
    class: RequirementClass,
    uncertainty: UncertaintyClass,
    labels: &[u64],
    obligations: &[u64],
) -> OperatorContext {
    OperatorContext::new(
        ObservationRequirement {
            class,
            uncertainty,
            basis,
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

pub fn key(source: u64) -> ProjectionKey {
    ProjectionKey {
        source,
        branch: 19,
        projection: 31,
        source_epoch: SOURCE_GENERATION,
    }
}

pub fn closed_requirement() -> FrontierRequirement {
    FrontierRequirement {
        key: key(CLOSED_STREAM),
        stage: FrontierStage::Authenticated,
        through: 5,
        closure: Some(MARKER_GENERATION),
    }
}

/// Asks for the only message of the short stream, and for its end.
pub fn short_requirement() -> FrontierRequirement {
    FrontierRequirement {
        key: key(SHORT_STREAM),
        through: 1,
        ..closed_requirement()
    }
}

/// Asks for one message more than has arrived, and for the end after it.
pub fn open_requirement() -> FrontierRequirement {
    FrontierRequirement {
        key: key(OPEN_STREAM),
        stage: FrontierStage::Captured,
        through: 2,
        closure: Some(MARKER_GENERATION),
    }
}

/// Asks for the message that has arrived, and not for the end.
pub fn arrived_requirement() -> FrontierRequirement {
    FrontierRequirement {
        through: 1,
        closure: None,
        ..open_requirement()
    }
}

pub fn frontiers() -> ProductFrontiers {
    let mut frontiers = ProductFrontiers::new(3, 8).expect("bounded frontiers");
    for stage in [FrontierStage::Captured, FrontierStage::Authenticated] {
        for sequence in 1..=5 {
            frontiers
                .accept(key(CLOSED_STREAM), stage, sequence)
                .expect("next message");
        }
        frontiers
            .accept(key(SHORT_STREAM), stage, 1)
            .expect("only message");
    }
    for end in [
        marker(),
        TrustedClosingMarker {
            key: key(SHORT_STREAM),
            final_sequence: 1,
            ..marker()
        },
    ] {
        frontiers.record_close(end).expect("the end arrived");
    }
    frontiers
        .accept(key(OPEN_STREAM), FrontierStage::Captured, 1)
        .expect("first message");
    frontiers
}

pub fn marker() -> TrustedClosingMarker {
    TrustedClosingMarker {
        key: key(CLOSED_STREAM),
        final_sequence: 5,
        marker_generation: MARKER_GENERATION,
    }
}

pub fn snapshot() -> WitnessSnapshot {
    WitnessSnapshot::new(
        47,
        8,
        4,
        AdapterDomainInput::new(
            DomainProjection::new(53, 59, key(CLOSED_STREAM)),
            DomainClosure::Closed(marker()),
        ),
        PRESENT_KEYS
            .iter()
            .map(|&key| SnapshotEntry::new(key, 7, PRESENT_VALUE.to_vec()).expect("one entry"))
            .collect(),
    )
    .expect("closed snapshot")
}

/// Every law that the steps below use, and a second one for decoding.
pub fn laws() -> RegisteredLaws {
    RegisteredLaws::new(vec![
        RegisteredLaw::Verifies(
            LawDeclaration::new(41, SOURCE_GENERATION, 4, 3).expect("verifier law"),
        ),
        RegisteredLaw::Refines(LawDeclaration::new(61, 4, 4, 3).expect("refinement law")),
        RegisteredLaw::Decodes(lossless()),
        RegisteredLaw::Decodes(DecodeLaw::RegisteredLossless(
            LawDeclaration::new(52, 7, 4, 3).expect("another lossless law"),
        )),
        RegisteredLaw::Decodes(lossy()),
    ])
    .expect("a few laws")
}

/// A plan whose last step is the result.
pub fn plan(steps: Vec<Step>) -> PhysicalPlan {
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
        laws: laws(),
        frontiers: frontiers(),
        total_envelope: envelope(MAX_OPERATOR_BYTES, MAX_OPERATOR_CANDIDATES),
    }
}

// The steps that the plans are made of.

pub fn capture(source_id: u64) -> Step {
    (
        PhysicalOperatorKind::Tap {
            source_id,
            source_generation: SOURCE_GENERATION,
            bytes: 64,
            route: CaptureRoute::Local,
        },
        context(RequirementClass::Capture, EXACT, &[1], &[1]),
    )
}

/// The same steps, with every object sent by somebody else.
pub fn transferred(mut steps: Vec<Step>) -> Vec<Step> {
    for (operator, _) in &mut steps {
        if let PhysicalOperatorKind::Tap { route, .. } = operator {
            *route = CaptureRoute::Transfer;
        }
    }
    steps
}

pub fn projection(input: usize, source: u64) -> Step {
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

/// Says that the stream is closed if its end has arrived.
pub fn prefix(input: usize, requirement: FrontierRequirement) -> Step {
    (
        PhysicalOperatorKind::RequirePrefix {
            input,
            requirement,
            claim_closed_prefix: requirement.stage == FrontierStage::Authenticated
                && frontiers().ends_there(requirement),
        },
        context(RequirementClass::Prefix, EXACT, &[], &[2]),
    )
}

pub fn verification(input: usize, object_id: u64, generation: u64) -> Step {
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

pub fn checkpoint(input: usize, object_id: u64, law: DecodeLaw) -> Step {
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

pub fn lossless() -> DecodeLaw {
    DecodeLaw::RegisteredLossless(LawDeclaration::new(51, 7, 4, 3).expect("lossless law"))
}

pub fn lossy() -> DecodeLaw {
    DecodeLaw::Lossy {
        profile_id: 3,
        error_bound_id: 99,
    }
}

pub fn refinement(parent: usize) -> Step {
    (
        PhysicalOperatorKind::RefineWitness {
            parent,
            refined_bytes: 16,
            law: LawDeclaration::new(61, 4, 4, 3).expect("refinement law"),
        },
        context(RequirementClass::Refine, EXACT, &[3], &[]),
    )
}

pub fn measurement(
    input: usize,
    probe_id: u64,
    signed_margin: i64,
    fallback: Option<usize>,
) -> Step {
    (
        PhysicalOperatorKind::Probe {
            input,
            probe_id,
            bound_id: 12,
            signed_margin,
            error_bound: 5,
            fallback,
        },
        context(RequirementClass::Probe, BOUNDED, &[], &[4]),
    )
}

pub fn similar(input: usize, query_id: u64, candidates: usize) -> Step {
    (
        PhysicalOperatorKind::DiscoverSimilar {
            input,
            query_id,
            residual_profile_id: 9,
            candidates,
        },
        context(RequirementClass::ApproximateDiscovery, SIMILAR, &[], &[]),
    )
}

pub fn closed_scope(through: u64) -> Step {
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

pub fn lookup(key: u64, closed_scope: Option<usize>, require_absence_proof: bool) -> Step {
    (
        PhysicalOperatorKind::LookupExact {
            key,
            value_bytes: if PRESENT_KEYS.contains(&key) {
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

pub fn joined(inputs: Vec<usize>, uncertainty: UncertaintyClass) -> Step {
    (
        PhysicalOperatorKind::JoinEvidence { inputs },
        context(RequirementClass::JoinedEvidence, uncertainty, &[], &[7]),
    )
}

pub fn opinion(obligations: &[u64]) -> Step {
    (
        PhysicalOperatorKind::JudgeIndependent {
            submitted_bytes: 24,
            profile_id: 3,
        },
        context(
            RequirementClass::IndependentJudgment,
            OPINION,
            &[7],
            obligations,
        ),
    )
}

pub fn emission(evidence: usize, judgment: usize) -> Step {
    (
        PhysicalOperatorKind::EmitJudgment { evidence, judgment },
        context(RequirementClass::EmittedJudgment, OPINION, &[], &[9]),
    )
}

/// Capture, projection, received prefix and verification of one object, as steps `at` to `at + 3`.
pub fn object_from(at: usize, requirement: FrontierRequirement) -> Vec<Step> {
    let source = requirement.key.source;
    vec![
        capture(source),
        projection(at, source),
        prefix(at + 1, requirement),
        verification(at + 2, source, SOURCE_GENERATION),
    ]
}

pub fn verified_object() -> Vec<Step> {
    object_from(0, closed_requirement())
}

pub fn with(mut steps: Vec<Step>, more: Vec<Step>) -> Vec<Step> {
    steps.extend(more);
    steps
}

/// The same steps in another order. `order` lists the old positions.
pub fn in_order(steps: &[Step], order: &[usize]) -> Vec<Step> {
    let now = |old: usize| {
        order
            .iter()
            .position(|&step| step == old)
            .expect("the order has every step")
    };
    order
        .iter()
        .map(|&old| {
            let (mut operator, context) = steps[old].clone();
            match &mut operator {
                PhysicalOperatorKind::Tap { .. }
                | PhysicalOperatorKind::JudgeIndependent { .. }
                | PhysicalOperatorKind::AwaitClosedScope { .. } => {}
                PhysicalOperatorKind::AuthorizeProjection { input, .. }
                | PhysicalOperatorKind::RequirePrefix { input, .. }
                | PhysicalOperatorKind::VerifyObject { input, .. }
                | PhysicalOperatorKind::DiscoverSimilar { input, .. }
                | PhysicalOperatorKind::RefineWitness { parent: input, .. }
                | PhysicalOperatorKind::Decode { input, .. } => *input = now(*input),
                PhysicalOperatorKind::LookupExact { closed_scope, .. } => {
                    *closed_scope = closed_scope.map(now);
                }
                PhysicalOperatorKind::Probe {
                    input, fallback, ..
                } => {
                    *input = now(*input);
                    *fallback = fallback.map(now);
                }
                PhysicalOperatorKind::JoinEvidence { inputs } => {
                    for input in inputs {
                        *input = now(*input);
                    }
                }
                PhysicalOperatorKind::EmitJudgment { evidence, judgment } => {
                    *evidence = now(*evidence);
                    *judgment = now(*judgment);
                }
            }
            (operator, context)
        })
        .collect()
}

/// One request to the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    Capture(u64),
    Receive(u64),
    Object(u64),
    Snapshot,
    Similar(u64),
    Refinement(u64),
    Margin(u64),
    JudgeInput(u64),
}

/// Supplies as many bytes as a plan forecasts, and the margins that it expects.
#[derive(Clone, Debug, Default)]
pub struct Lab {
    pub captures: BTreeMap<(u64, u64), Vec<u8>>,
    pub sent: BTreeMap<(u64, u64), Vec<u8>>,
    pub objects: BTreeMap<u64, (Vec<u8>, Vec<u8>)>,
    pub refinements: BTreeMap<u64, usize>,
    pub margins: BTreeMap<u64, i64>,
    /// Shows the judge what was read by then, so that the view depends on the order of the steps.
    pub judge_sees_reads: bool,
    /// There is a judge only as long as nothing else has been read.
    pub judge_leaves: bool,
    pub reads: Vec<Read>,
}

impl Lab {
    pub fn of(plan: &PhysicalPlan) -> Self {
        let mut lab = Self::default();
        for node in &plan.nodes {
            match &node.operator {
                PhysicalOperatorKind::Tap {
                    source_id,
                    source_generation,
                    bytes,
                    route,
                } => {
                    let supplied = match route {
                        CaptureRoute::Local => &mut lab.captures,
                        CaptureRoute::Transfer => &mut lab.sent,
                    };
                    supplied.insert((*source_id, *source_generation), vec![7; *bytes]);
                }
                PhysicalOperatorKind::Decode {
                    object_id,
                    encoded_bytes,
                    decoded_bytes,
                    ..
                } => {
                    lab.objects.insert(
                        *object_id,
                        (vec![1; *encoded_bytes], vec![2; *decoded_bytes]),
                    );
                }
                PhysicalOperatorKind::RefineWitness {
                    refined_bytes, law, ..
                } => {
                    lab.refinements.insert(law.law_id, *refined_bytes);
                }
                PhysicalOperatorKind::Probe {
                    probe_id,
                    signed_margin,
                    ..
                } => {
                    lab.margins.insert(*probe_id, *signed_margin);
                }
                _ => {}
            }
        }
        lab
    }
}

impl PlanSource for Lab {
    fn capture(&mut self, source_id: u64, source_generation: u64) -> Option<Vec<u8>> {
        self.reads.push(Read::Capture(source_id));
        self.captures.get(&(source_id, source_generation)).cloned()
    }

    fn receive(&mut self, source_id: u64, source_generation: u64) -> Option<Vec<u8>> {
        self.reads.push(Read::Receive(source_id));
        self.sent.get(&(source_id, source_generation)).cloned()
    }

    fn object(&mut self, object_id: u64, _law: DecodeLaw) -> Option<(Vec<u8>, Vec<u8>)> {
        self.reads.push(Read::Object(object_id));
        self.objects.get(&object_id).cloned()
    }

    fn snapshot(&mut self) -> Option<WitnessSnapshot> {
        self.reads.push(Read::Snapshot);
        Some(snapshot())
    }

    fn similar(&mut self, query_id: u64, at_most: usize) -> Option<Vec<u64>> {
        self.reads.push(Read::Similar(query_id));
        Some((1_u64..).take(at_most).collect())
    }

    fn refinement(
        &mut self,
        _parent: &WitnessSet,
        law: LawDeclaration,
    ) -> Option<Vec<ReadWitness>> {
        self.reads.push(Read::Refinement(law.law_id));
        let bytes = *self.refinements.get(&law.law_id)?;
        Some(vec![ReadWitness::ExactValue {
            key: 1,
            version: 1,
            value: vec![3; bytes],
            role_id: 2,
        }])
    }

    fn margin(&mut self, probe_id: u64, _decoded: &[u8]) -> Option<i64> {
        self.reads.push(Read::Margin(probe_id));
        self.margins.get(&probe_id).copied()
    }

    fn judge_input(&mut self, profile_id: u64, bytes: usize) -> Option<ActualHelperInput> {
        if self.judge_leaves && !self.reads.is_empty() {
            return None;
        }
        let shown = if self.judge_sees_reads {
            u8::try_from(self.reads.len()).ok()?
        } else {
            b'?'
        };
        self.reads.push(Read::JudgeInput(profile_id));
        judge_input(profile_id, bytes, shown)
    }
}

/// A judge's input of the given size, counting its profile.
pub fn judge_input(profile_id: u64, bytes: usize, shown: u8) -> Option<ActualHelperInput> {
    let end = bytes.checked_sub(PROFILE_BYTES.len())?;
    ActualHelperInput::new(
        vec![shown; end],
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
    .ok()
}
