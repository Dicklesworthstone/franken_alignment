//! Rewrites of observation plans that keep the decision (FA-070, plan §§14.5 and 14.8).
//!
//! Two rewrites are registered. [`share_identical_steps`] takes a step once that the plan takes
//! several times on the same inputs, such as decoding one object for two probes.
//! [`refusals_first`] takes the steps that can end a plan without an answer before the steps that
//! cannot, so that a refusal comes before the expensive work.
//!
//! [`certify_rewrite`] trusts neither of them. It accepts any two plans and finds out itself what
//! was changed. A rewrite may leave out repeated steps and change the order, and nothing else:
//! another object, generation, view, law, permission, restriction or message frontier makes
//! another step. It then runs both plans on the same source, once as they are and once for every
//! step that can refuse, with that step refusing. The answers have to be equal, bytes included.
//! After a refusal, the rewritten plan may not have taken any step that the original plan would
//! not have taken by then. Otherwise it would read, or show to a judge, what the refusal was there
//! to protect.
//!
//! A certificate is about one rewritten plan. It is not a permit, and it says nothing about
//! planners in general. Plan §14.8 also names rewrites that replace a step by another one, such as
//! sending only the difference to an object that the receiver already has. A plan cannot say that
//! yet, so they are refused here.

use super::{
    Obligation, OperatorContext,
    physical_plan::{
        PhysicalOperatorKind, PhysicalPlan, PhysicalPlanNode, PlanRefusalReason, number_steps,
        operator_dependencies, renumbered, validate_physical_plan,
    },
    plan_run::{PlanRun, PlanRunError, PlanSource, PlanWork, run_with_silent_steps},
};

/// Takes every step once, however often the plan lists it.
pub fn share_identical_steps(plan: &PhysicalPlan) -> Result<PhysicalPlan, PlanRefusalReason> {
    validate_physical_plan(plan)?;
    // Numbers are given out in the order in which the steps first appear.
    let numbers = number_steps(&plan.nodes, &mut Vec::new());
    let kept: Vec<usize> = (0..numbers.len())
        .filter(|&index| !numbers[..index].contains(&numbers[index]))
        .collect();
    Ok(arranged(plan, &kept, &numbers))
}

/// Takes every step that can refuse as early as its inputs allow, without changing the order of
/// the refusals or of the obligations.
///
/// No accepted order takes fewer steps before a refusal. What comes before one is what the refusal
/// itself needs, and the refusals and obligations that already came before it.
pub fn refusals_first(plan: &PhysicalPlan) -> Result<PhysicalPlan, PlanRefusalReason> {
    validate_physical_plan(plan)?;
    let mut order = Vec::with_capacity(plan.nodes.len());
    let mut taken_on: Vec<Obligation> = Vec::new();
    for (index, node) in plan.nodes.iter().enumerate() {
        let mut stays_in_order = can_refuse(&node.operator);
        for obligation in node.context.cancellation.entries() {
            if !taken_on.contains(obligation) {
                taken_on.push(*obligation);
                stays_in_order = true;
            }
        }
        if stays_in_order {
            place(plan, index, &mut order);
        }
    }
    for index in 0..plan.nodes.len() {
        place(plan, index, &mut order);
    }
    let mut positions = vec![0; order.len()];
    for (position, &index) in order.iter().enumerate() {
        positions[index] = position;
    }
    Ok(arranged(plan, &order, &positions))
}

/// Appends a step, after everything that it uses.
fn place(plan: &PhysicalPlan, step: usize, order: &mut Vec<usize>) {
    let mut used = vec![false; step + 1];
    used[step] = true;
    for index in (0..=step).rev() {
        if used[index] {
            for input in operator_dependencies(&plan.nodes[index].operator) {
                used[input] = true;
            }
        }
    }
    for (index, used) in used.into_iter().enumerate() {
        if used && !order.contains(&index) {
            order.push(index);
        }
    }
}

/// The plan with these steps in this order. `positions` says where each old step is now.
fn arranged(plan: &PhysicalPlan, order: &[usize], positions: &[usize]) -> PhysicalPlan {
    PhysicalPlan {
        nodes: order
            .iter()
            .map(|&index| PhysicalPlanNode {
                operator: renumbered(&plan.nodes[index].operator, positions),
                ..plan.nodes[index].clone()
            })
            .collect(),
        root: positions[plan.root],
        ..plan.clone()
    }
}

/// Whether the operator can end without an answer although its input has one.
fn can_refuse(operator: &PhysicalOperatorKind) -> bool {
    matches!(
        operator,
        PhysicalOperatorKind::RequirePrefix { .. }
            | PhysicalOperatorKind::AwaitClosedScope { .. }
            | PhysicalOperatorKind::LookupExact { .. }
            | PhysicalOperatorKind::Probe { .. }
    )
}

/// Why two plans are not certified as one decision.
///
/// A `node_index` is a step of the rewritten plan, an `original_index` one of the original. A
/// `refusal` is the step of the original plan that refused in the compared runs, or `None` for the
/// runs in which every step was left alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewriteRefusal {
    Original(PlanRefusalReason),
    Rewritten(PlanRefusalReason),
    /// The permissions, restrictions, laws, message frontiers or limits of the whole plan differ.
    OtherLimits,
    /// The original plan has no such step on such inputs.
    OtherStep {
        node_index: usize,
    },
    /// This step of the original plan is gone.
    MissingStep {
        original_index: usize,
    },
    /// The step is taken more often than in the original plan.
    RepeatedStep {
        node_index: usize,
    },
    OriginalRun(PlanRunError),
    RewrittenRun(PlanRunError),
    /// The original plan has no answer on this source, so there is nothing to compare.
    NoAnswer {
        original_index: usize,
    },
    /// The original plan ends before it takes this step.
    StepBeforeRefusal {
        node_index: usize,
        refusal: Option<usize>,
    },
    OtherAnswer {
        refusal: Option<usize>,
    },
    /// Whoever cancels the plan halfway would have to clean up other things.
    OtherObligationOrder,
}

/// What both plans took from the source in one pair of runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComparedWork {
    /// The step of the original plan that refused.
    pub refusal: Option<usize>,
    pub original: PlanWork,
    pub rewritten: PlanWork,
}

/// A rewritten plan that was compared with its original. It cannot be turned into a permit:
///
/// ```compile_fail,E0599
/// use fa_reference::observation_algebra::rewrites::CertifiedRewrite;
/// fn forge_permit(rewrite: CertifiedRewrite) {
///     let _ = rewrite.into_permit();
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CertifiedRewrite {
    plan: PhysicalPlan,
    shared_steps: usize,
    reordered: bool,
    work: Vec<ComparedWork>,
}

impl CertifiedRewrite {
    pub fn plan(&self) -> &PhysicalPlan {
        &self.plan
    }

    /// How many repeated steps the rewritten plan leaves out.
    pub fn shared_steps(&self) -> usize {
        self.shared_steps
    }

    pub fn is_reordered(&self) -> bool {
        self.reordered
    }

    /// First the runs with an answer, then one pair for every step that can refuse.
    pub fn work(&self) -> &[ComparedWork] {
        &self.work
    }
}

/// Compares a rewritten plan with its original, on everything that the source supplies.
///
/// Every run gets its own copy of the source, so neither plan profits from what the other one read.
///
/// One refusal at a time is enough. Suppose that two steps refuse and that the rewritten plan
/// meets them in the other order. Then it takes the second one before the first, and the run in
/// which only the first one refuses already shows that.
pub fn certify_rewrite<S: PlanSource + Clone>(
    original: &PhysicalPlan,
    rewritten: &PhysicalPlan,
    source: &S,
) -> Result<CertifiedRewrite, RewriteRefusal> {
    validate_physical_plan(original).map_err(RewriteRefusal::Original)?;
    validate_physical_plan(rewritten).map_err(RewriteRefusal::Rewritten)?;
    if original.granted_authority != rewritten.granted_authority
        || original.allowed_privacy != rewritten.allowed_privacy
        || original.laws != rewritten.laws
        || original.frontiers != rewritten.frontiers
        || original.total_envelope != rewritten.total_envelope
    {
        return Err(RewriteRefusal::OtherLimits);
    }

    let mut known: Vec<(PhysicalOperatorKind, OperatorContext)> = Vec::new();
    let before = number_steps(&original.nodes, &mut known);
    let after = number_steps(&rewritten.nodes, &mut known);
    if let Some(node_index) = after.iter().position(|step| !before.contains(step)) {
        return Err(RewriteRefusal::OtherStep { node_index });
    }
    if let Some(original_index) = before.iter().position(|step| !after.contains(step)) {
        return Err(RewriteRefusal::MissingStep { original_index });
    }
    let copies = |steps: &[usize], step: usize| steps.iter().filter(|&&at| at == step).count();
    if let Some(node_index) =
        (0..after.len()).find(|&at| copies(&after[..=at], after[at]) > copies(&before, after[at]))
    {
        return Err(RewriteRefusal::RepeatedStep { node_index });
    }

    let refusals: Vec<usize> = (0..before.len())
        .filter(|&at| {
            can_refuse(&original.nodes[at].operator) && !before[..at].contains(&before[at])
        })
        .collect();
    let mut work = Vec::with_capacity(refusals.len() + 1);
    for refusal in std::iter::once(None).chain(refusals.into_iter().map(Some)) {
        let silent = |steps: &[usize]| -> Vec<usize> {
            (0..steps.len())
                .filter(|&at| refusal.is_some_and(|refusal| steps[at] == before[refusal]))
                .collect()
        };
        let old = run_with_silent_steps(original, &mut source.clone(), &silent(&before))
            .map_err(RewriteRefusal::OriginalRun)?;
        let new = run_with_silent_steps(rewritten, &mut source.clone(), &silent(&after))
            .map_err(RewriteRefusal::RewrittenRun)?;
        if refusal.is_none()
            && let Some(original_index) = old.held_at()
        {
            return Err(RewriteRefusal::NoAnswer { original_index });
        }
        if let Some(node_index) = (0..after.len())
            .find(|&at| new.output(at).is_some() && !was_taken(&old, &before, after[at]))
        {
            return Err(RewriteRefusal::StepBeforeRefusal {
                node_index,
                refusal,
            });
        }
        if old.answer() != new.answer() {
            return Err(RewriteRefusal::OtherAnswer { refusal });
        }
        // Cut off after any step, the plans then hold the beginning of the same list.
        if refusal.is_none() && old.obligations() != new.obligations() {
            return Err(RewriteRefusal::OtherObligationOrder);
        }
        work.push(ComparedWork {
            refusal,
            original: old.work(),
            rewritten: new.work(),
        });
    }
    Ok(CertifiedRewrite {
        plan: rewritten.clone(),
        shared_steps: before.len() - after.len(),
        reordered: first_times(&before) != first_times(&after),
        work,
    })
}

/// Whether the run took this step, in any of the places where the plan lists it.
fn was_taken(run: &PlanRun, steps: &[usize], step: usize) -> bool {
    (0..steps.len()).any(|at| steps[at] == step && run.output(at).is_some())
}

/// The steps without their repetitions.
fn first_times(steps: &[usize]) -> Vec<usize> {
    (0..steps.len())
        .filter(|&at| !steps[..at].contains(&steps[at]))
        .map(|at| steps[at])
        .collect()
}
