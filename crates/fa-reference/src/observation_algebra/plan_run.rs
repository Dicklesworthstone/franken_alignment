//! Carries out a physical observation plan with the operators of plan §14.7 (FA-070).
//!
//! The validator only reads a plan. A run takes its steps in their order, on whatever a
//! [`PlanSource`] supplies, and ends at the first step without an answer that the result
//! needs. Nothing after such a step is read. A run checks what the operators check. What a
//! plan may use is for the validator to decide beforehand.
//!
//! A run mints no permit, and its answer is evidence, not a decision about an action.

use crate::{
    Error, full_input::ActualHelperInput, product_frontier::ProductFrontiers,
    witness::WitnessSnapshot,
};

use super::{
    AuthorizedProjection, CapturedInput, CapturedObservation, ClosedScope, DecodeLaw,
    DecodedObject, EmittedJudgment, EncodedObject, ExactValue, IndependentJudgment, JoinedEvidence,
    Knowledge, LawDeclaration, Obligation, PrefixObservation, ProbeResult, ReadWitness,
    RefinedWitness, RegisteredLaws, SimilarCandidates, Transfer, VerifiedObject, WitnessSet,
    authorize_projection, await_closed_scope, decode, discover_similar, emit_judgment,
    join_evidence, judge_independent, lookup_exact,
    physical_plan::{
        CaptureRoute, MAX_PLAN_NODES, PhysicalOperatorKind, PhysicalPlan, PhysicalPlanNode,
        operator_dependencies,
    },
    probe, refine_witness, require_prefix, tap, verify_object, witness_bytes,
};

/// What a plan reads while it runs. `None` means that the source does not have it.
pub trait PlanSource {
    /// Reads the object where it is.
    fn capture(&mut self, source_id: u64, source_generation: u64) -> Option<Vec<u8>>;
    /// Gets the object from somebody else. A source without a transfer says `None`. It does not
    /// read the object locally instead, because then the run would not be what was planned.
    fn receive(&mut self, source_id: u64, source_generation: u64) -> Option<Vec<u8>>;
    /// The encoded object, and what the law decodes it to.
    fn object(&mut self, object_id: u64, law: DecodeLaw) -> Option<(Vec<u8>, Vec<u8>)>;
    fn snapshot(&mut self) -> Option<WitnessSnapshot>;
    fn similar(&mut self, query_id: u64, at_most: usize) -> Option<Vec<u64>>;
    fn refinement(&mut self, parent: &WitnessSet, law: LawDeclaration) -> Option<Vec<ReadWitness>>;
    /// What the probe measures on these decoded bytes.
    fn margin(&mut self, probe_id: u64, decoded: &[u8]) -> Option<i64>;
    /// Everything the judge is shown. `bytes` counts the view and the profile.
    fn judge_input(&mut self, profile_id: u64, bytes: usize) -> Option<ActualHelperInput>;
}

/// The result of one step, in the type that its operator returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanOutput {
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

/// Does the same to a transfer of any type.
macro_rules! each_output {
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

impl PlanOutput {
    /// Whether the step gave an answer. A proven absence is one.
    pub fn is_answered(&self) -> bool {
        each_output!(self, transfer => matches!(
            transfer.value(),
            Knowledge::Known { .. } | Knowledge::Absent { .. }
        ))
    }

    /// The step was stopped before it answered. What it already read stays recorded.
    fn cancelled(self) -> Self {
        match self {
            Self::Captured(transfer) => Self::Captured(transfer.cancel()),
            Self::Projected(transfer) => Self::Projected(transfer.cancel()),
            Self::Received(transfer) => Self::Received(transfer.cancel()),
            Self::Verified(transfer) => Self::Verified(transfer.cancel()),
            Self::Decoded(transfer) => Self::Decoded(transfer.cancel()),
            Self::Similar(transfer) => Self::Similar(transfer.cancel()),
            Self::Refined(transfer) => Self::Refined(transfer.cancel()),
            Self::Probed(transfer) => Self::Probed(transfer.cancel()),
            Self::Value(transfer) => Self::Value(transfer.cancel()),
            Self::Scope(transfer) => Self::Scope(transfer.cancel()),
            Self::Judged(transfer) => Self::Judged(transfer.cancel()),
            Self::Joined(transfer) => Self::Joined(transfer.cancel()),
            Self::Emitted(transfer) => Self::Emitted(transfer.cancel()),
        }
    }
}

/// What steps take from their source. A looked-up value counts, the snapshot around it does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanWork {
    pub steps: usize,
    pub bytes_read: usize,
    /// Read to refine witnesses, and not part of `bytes_read`.
    pub bytes_refined: usize,
    pub bytes_decoded: usize,
    pub candidates: usize,
    pub judge_inputs: usize,
}

impl PlanWork {
    /// A sum that is too large stays at the largest number.
    pub(super) fn plus(self, other: Self) -> Self {
        Self {
            steps: self.steps.saturating_add(other.steps),
            bytes_read: self.bytes_read.saturating_add(other.bytes_read),
            bytes_refined: self.bytes_refined.saturating_add(other.bytes_refined),
            bytes_decoded: self.bytes_decoded.saturating_add(other.bytes_decoded),
            candidates: self.candidates.saturating_add(other.candidates),
            judge_inputs: self.judge_inputs.saturating_add(other.judge_inputs),
        }
    }

    /// The largest number may stand for a sum that was too large, so it fits nowhere.
    pub(super) fn fits(self, limit: Self) -> bool {
        [
            (self.steps, limit.steps),
            (self.bytes_read, limit.bytes_read),
            (self.bytes_refined, limit.bytes_refined),
            (self.bytes_decoded, limit.bytes_decoded),
            (self.candidates, limit.candidates),
            (self.judge_inputs, limit.judge_inputs),
        ]
        .into_iter()
        .all(|(amount, limit)| amount <= limit && amount != usize::MAX)
    }
}

/// What each step may take at most. The run ends if one takes more.
pub(super) fn forecast(plan: &PhysicalPlan) -> Vec<PlanWork> {
    let step = PlanWork {
        steps: 1,
        ..PlanWork::default()
    };
    plan.nodes
        .iter()
        .map(|node| match &node.operator {
            PhysicalOperatorKind::Tap { bytes, .. } => PlanWork {
                bytes_read: *bytes,
                ..step
            },
            PhysicalOperatorKind::LookupExact { value_bytes, .. } => PlanWork {
                bytes_read: *value_bytes,
                ..step
            },
            PhysicalOperatorKind::DiscoverSimilar { candidates, .. } => PlanWork {
                candidates: *candidates,
                ..step
            },
            PhysicalOperatorKind::RefineWitness { refined_bytes, .. } => PlanWork {
                bytes_refined: *refined_bytes,
                ..step
            },
            PhysicalOperatorKind::Decode {
                encoded_bytes,
                decoded_bytes,
                ..
            } => PlanWork {
                bytes_read: *encoded_bytes,
                bytes_decoded: *decoded_bytes,
                ..step
            },
            PhysicalOperatorKind::JudgeIndependent {
                submitted_bytes, ..
            } => PlanWork {
                bytes_read: *submitted_bytes,
                judge_inputs: 1,
                ..step
            },
            PhysicalOperatorKind::AuthorizeProjection { .. }
            | PhysicalOperatorKind::RequirePrefix { .. }
            | PhysicalOperatorKind::VerifyObject { .. }
            | PhysicalOperatorKind::Probe { .. }
            | PhysicalOperatorKind::AwaitClosedScope { .. }
            | PhysicalOperatorKind::JoinEvidence { .. }
            | PhysicalOperatorKind::EmitJudgment { .. } => step,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanRunError {
    /// The plan is empty or too long, or its root is not one of its steps.
    NotAPlan,
    /// The step takes the result of an earlier step of another type.
    WrongInput {
        node_index: usize,
    },
    Operator {
        node_index: usize,
        error: Error,
    },
    /// The source does not have what the step reads.
    NotSupplied {
        node_index: usize,
    },
    /// The source supplied more than the plan declares, so its forecast is worthless.
    LargerThanPlanned {
        node_index: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanRun {
    outputs: Vec<Option<PlanOutput>>,
    /// The step whose result is the plan's, or the one that gave no answer.
    end: Result<usize, usize>,
    obligations: Vec<Obligation>,
    work: PlanWork,
}

impl PlanRun {
    /// The plan's result, unless a step that it needs gave no answer.
    pub fn answer(&self) -> Option<&PlanOutput> {
        self.end.ok().and_then(|index| self.output(index))
    }

    /// The step at which a run without a result ended.
    pub fn held_at(&self) -> Option<usize> {
        self.end.err()
    }

    /// `None` for a step that was not run.
    pub fn output(&self, node_index: usize) -> Option<&PlanOutput> {
        self.outputs.get(node_index)?.as_ref()
    }

    /// In the order in which the steps took them on.
    pub fn obligations(&self) -> &[Obligation] {
        &self.obligations
    }

    pub fn work(&self) -> PlanWork {
        self.work
    }
}

/// Carries out the plan on what the source supplies.
pub fn run_physical_plan(
    plan: &PhysicalPlan,
    source: &mut impl PlanSource,
) -> Result<PlanRun, PlanRunError> {
    run_with_silent_steps(plan, source, &[])
}

/// The steps in `silent` read what they always read, and then give no answer.
pub(super) fn run_with_silent_steps(
    plan: &PhysicalPlan,
    source: &mut impl PlanSource,
    silent: &[usize],
) -> Result<PlanRun, PlanRunError> {
    run_metered(
        plan,
        source,
        silent,
        &mut vec![PlanWork::default(); plan.nodes.len()],
    )
}

/// Writes down what each step took as it takes it, so that a run which fails leaves that behind.
/// `spent` has one entry for each step of the plan.
pub(super) fn run_metered(
    plan: &PhysicalPlan,
    source: &mut impl PlanSource,
    silent: &[usize],
    spent: &mut [PlanWork],
) -> Result<PlanRun, PlanRunError> {
    if plan.nodes.is_empty() || plan.nodes.len() > MAX_PLAN_NODES || plan.root >= plan.nodes.len() {
        return Err(PlanRunError::NotAPlan);
    }
    if let Some(node_index) = (0..plan.nodes.len()).find(|&index| {
        operator_dependencies(&plan.nodes[index].operator)
            .iter()
            .any(|&input| input >= index)
    }) {
        return Err(PlanRunError::WrongInput { node_index });
    }
    let needed = needed_steps(plan);
    let mut run = PlanRun {
        outputs: vec![None; plan.nodes.len()],
        end: Ok(plan.root),
        obligations: Vec::new(),
        work: PlanWork::default(),
    };
    // Where a step has nothing to work on, the step at which that began.
    let mut held: Vec<Option<usize>> = vec![None; plan.nodes.len()];
    for (index, node) in plan.nodes.iter().enumerate() {
        held[index] = required_inputs(&node.operator)
            .into_iter()
            .find_map(|input| held[input]);
        if held[index].is_none() {
            spent[index].steps = 1;
            let mut output = Step {
                index,
                done: &run.outputs,
                laws: &plan.laws,
                frontiers: &plan.frontiers,
                source: &mut *source,
                work: &mut spent[index],
            }
            .run(node)?;
            run.work = run.work.plus(spent[index]);
            for obligation in node.context.cancellation.entries() {
                if !run.obligations.contains(obligation) {
                    run.obligations.push(*obligation);
                }
            }
            if silent.contains(&index) {
                output = output.cancelled();
            }
            if !output.is_answered() {
                held[index] = Some(index);
            }
            run.outputs[index] = Some(output);
        }
        if needed[index]
            && let Some(at) = held[index]
        {
            run.end = Err(at);
            return Ok(run);
        }
    }
    if held[plan.root].is_some()
        && let PhysicalOperatorKind::Probe {
            fallback: Some(fallback),
            ..
        } = &plan.nodes[plan.root].operator
    {
        run.end = held[*fallback].map_or(Ok(*fallback), Err);
    }
    Ok(run)
}

/// The inputs without which a step has nothing to work on. A lookup finds a key that is
/// there without its closed scope, and a probe never waits for its fallback.
fn required_inputs(operator: &PhysicalOperatorKind) -> Vec<usize> {
    match operator {
        PhysicalOperatorKind::LookupExact { .. } => Vec::new(),
        PhysicalOperatorKind::Probe { input, .. } => vec![*input],
        other => operator_dependencies(other),
    }
}

/// The steps without whose answer there is no result. A plan that ends in a probe with a
/// fallback has two ways to a result, so it needs neither of them.
fn needed_steps(plan: &PhysicalPlan) -> Vec<bool> {
    let mut needed = vec![false; plan.nodes.len()];
    needed[plan.root] = !matches!(
        plan.nodes[plan.root].operator,
        PhysicalOperatorKind::Probe {
            fallback: Some(_),
            ..
        }
    );
    for index in (0..plan.nodes.len()).rev() {
        if needed[index] {
            for input in required_inputs(&plan.nodes[index].operator) {
                needed[input] = true;
            }
        }
    }
    needed
}

struct Step<'a, S> {
    index: usize,
    done: &'a [Option<PlanOutput>],
    laws: &'a RegisteredLaws,
    frontiers: &'a ProductFrontiers,
    source: &'a mut S,
    work: &'a mut PlanWork,
}

impl<'a, S: PlanSource> Step<'a, S> {
    fn wrong_input(&self) -> PlanRunError {
        PlanRunError::WrongInput {
            node_index: self.index,
        }
    }

    fn input(&self, index: usize) -> Result<&'a PlanOutput, PlanRunError> {
        let done = self.done;
        done[index].as_ref().ok_or(self.wrong_input())
    }

    fn supplied<T>(&self, value: Option<T>) -> Result<T, PlanRunError> {
        value.ok_or(PlanRunError::NotSupplied {
            node_index: self.index,
        })
    }

    fn within(&self, actual: usize, planned: usize) -> Result<(), PlanRunError> {
        if actual > planned {
            return Err(PlanRunError::LargerThanPlanned {
                node_index: self.index,
            });
        }
        Ok(())
    }

    fn operator<T>(&self, result: Result<T, Error>) -> Result<T, PlanRunError> {
        result.map_err(|error| PlanRunError::Operator {
            node_index: self.index,
            error,
        })
    }

    fn run(self, node: &PhysicalPlanNode) -> Result<PlanOutput, PlanRunError> {
        let context = node.context.clone();
        let basis = context.requirement().basis;
        Ok(match &node.operator {
            PhysicalOperatorKind::Tap {
                source_id,
                source_generation,
                bytes,
                route,
            } => {
                let (source_id, source_generation) = (*source_id, *source_generation);
                let captured = match route {
                    CaptureRoute::Local => self.source.capture(source_id, source_generation),
                    CaptureRoute::Transfer => self.source.receive(source_id, source_generation),
                };
                let captured = self.supplied(captured)?;
                self.work.bytes_read = captured.len();
                self.within(captured.len(), *bytes)?;
                let input = CapturedInput::new(source_id, source_generation, captured);
                PlanOutput::Captured(self.operator(tap(self.operator(input)?, context))?)
            }
            PhysicalOperatorKind::AuthorizeProjection { input, projection } => {
                let PlanOutput::Captured(input) = self.input(*input)? else {
                    return Err(self.wrong_input());
                };
                PlanOutput::Projected(self.operator(authorize_projection(
                    input,
                    *projection,
                    context,
                ))?)
            }
            PhysicalOperatorKind::RequirePrefix {
                input, requirement, ..
            } => {
                let PlanOutput::Projected(input) = self.input(*input)? else {
                    return Err(self.wrong_input());
                };
                PlanOutput::Received(self.operator(require_prefix(
                    input,
                    self.frontiers,
                    *requirement,
                    context,
                ))?)
            }
            PhysicalOperatorKind::VerifyObject {
                input,
                declaration,
                verifier_law,
            } => {
                let PlanOutput::Received(input) = self.input(*input)? else {
                    return Err(self.wrong_input());
                };
                PlanOutput::Verified(self.operator(verify_object(
                    self.laws,
                    input,
                    *declaration,
                    *verifier_law,
                    context,
                ))?)
            }
            PhysicalOperatorKind::LookupExact {
                key,
                value_bytes,
                closed_scope,
                ..
            } => {
                let snapshot = self.source.snapshot();
                let snapshot = self.supplied(snapshot)?;
                let scope = match closed_scope {
                    None => None,
                    Some(scope) => match self.input(*scope)? {
                        PlanOutput::Scope(scope) => Some(scope),
                        _ => return Err(self.wrong_input()),
                    },
                };
                let found = self.operator(lookup_exact(&snapshot, *key, scope, context))?;
                if let Knowledge::Known { value, .. } = found.value() {
                    self.work.bytes_read = value.value().len();
                    self.within(value.value().len(), *value_bytes)?;
                }
                PlanOutput::Value(found)
            }
            PhysicalOperatorKind::DiscoverSimilar {
                input,
                query_id,
                residual_profile_id,
                candidates,
            } => {
                let PlanOutput::Verified(input) = self.input(*input)? else {
                    return Err(self.wrong_input());
                };
                let found = self.source.similar(*query_id, *candidates);
                let found = self.supplied(found)?;
                self.work.candidates = found.len();
                self.within(found.len(), *candidates)?;
                PlanOutput::Similar(self.operator(discover_similar(
                    input,
                    *query_id,
                    *residual_profile_id,
                    found,
                    context,
                ))?)
            }
            PhysicalOperatorKind::RefineWitness {
                parent,
                refined_bytes,
                law,
            } => {
                let parent = self.input(*parent)?;
                let refined = each_output!(parent, parent => {
                    self.source.refinement(parent.witnesses(), *law)
                });
                let refined = self.supplied(refined)?;
                let bytes = self.operator(witness_bytes(&refined))?;
                self.work.bytes_refined = bytes;
                self.within(bytes, *refined_bytes)?;
                let refined = self.operator(WitnessSet::new(refined, context.resources()))?;
                let refined = each_output!(parent, parent => {
                    refine_witness(self.laws, parent, refined, *law, context)
                });
                PlanOutput::Refined(self.operator(refined)?)
            }
            PhysicalOperatorKind::Decode {
                input,
                object_id,
                encoded_bytes,
                decoded_bytes,
                requirement,
                law,
            } => {
                let PlanOutput::Verified(input) = self.input(*input)? else {
                    return Err(self.wrong_input());
                };
                let object = self.source.object(*object_id, *law);
                let (encoded, decoded) = self.supplied(object)?;
                self.work.bytes_read = encoded.len();
                self.work.bytes_decoded = decoded.len();
                self.within(encoded.len(), *encoded_bytes)?;
                self.within(decoded.len(), *decoded_bytes)?;
                let encoded = EncodedObject {
                    object_id: *object_id,
                    bytes: encoded,
                    profile_id: basis.profile_id(),
                    codec_epoch: basis.codec_epoch(),
                };
                PlanOutput::Decoded(self.operator(decode(
                    self.laws,
                    input,
                    encoded,
                    decoded,
                    *requirement,
                    *law,
                    context,
                ))?)
            }
            PhysicalOperatorKind::Probe {
                input,
                probe_id,
                bound_id,
                error_bound,
                ..
            } => {
                let PlanOutput::Decoded(input) = self.input(*input)? else {
                    return Err(self.wrong_input());
                };
                // Without the decoded value this step would not run.
                let margin = input
                    .value_as_known()
                    .and_then(|object| self.source.margin(*probe_id, object.bytes()));
                let margin = self.supplied(margin)?;
                PlanOutput::Probed(self.operator(probe(
                    input,
                    *probe_id,
                    margin,
                    *error_bound,
                    *bound_id,
                    context,
                ))?)
            }
            PhysicalOperatorKind::JudgeIndependent {
                submitted_bytes,
                profile_id,
            } => {
                let shown = self.source.judge_input(*profile_id, *submitted_bytes);
                let shown = self.supplied(shown)?;
                let bytes =
                    shown.submitted_bytes().len() + shown.input_profile().profile_bytes.len();
                self.work.bytes_read = bytes;
                self.work.judge_inputs = 1;
                self.within(bytes, *submitted_bytes)?;
                PlanOutput::Judged(self.operator(judge_independent(&shown, context))?)
            }
            PhysicalOperatorKind::AwaitClosedScope { requirement, .. } => {
                let snapshot = self.source.snapshot();
                let snapshot = self.supplied(snapshot)?;
                PlanOutput::Scope(self.operator(await_closed_scope(
                    &snapshot,
                    self.frontiers,
                    *requirement,
                    context,
                ))?)
            }
            PhysicalOperatorKind::JoinEvidence { inputs } => {
                let members = inputs
                    .iter()
                    .map(|&input| {
                        let member = self.input(input)?;
                        Ok(each_output!(member, transfer => transfer.without_value()))
                    })
                    .collect::<Result<Vec<_>, PlanRunError>>()?;
                PlanOutput::Joined(self.operator(join_evidence(&members, context))?)
            }
            PhysicalOperatorKind::EmitJudgment { evidence, judgment } => {
                let (PlanOutput::Joined(evidence), PlanOutput::Judged(judgment)) =
                    (self.input(*evidence)?, self.input(*judgment)?)
                else {
                    return Err(self.wrong_input());
                };
                PlanOutput::Emitted(self.operator(emit_judgment(evidence, judgment, context))?)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::PlanWork;

    #[test]
    fn a_sum_that_is_too_large_fits_nowhere() {
        let limit = PlanWork {
            bytes_read: usize::MAX,
            ..PlanWork::default()
        };
        let most = PlanWork {
            bytes_read: usize::MAX - 1,
            ..PlanWork::default()
        };
        let one = PlanWork {
            bytes_read: 1,
            ..PlanWork::default()
        };
        assert!(most.fits(limit));
        assert!(!most.plus(one).fits(limit));
        assert!(!most.plus(most).fits(limit));
        assert!(!one.fits(PlanWork::default()));
    }
}
