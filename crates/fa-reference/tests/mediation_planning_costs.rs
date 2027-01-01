//! What the sparse planner costs on the largest graphs that are admitted (FA-074), among them
//! one that was built to keep it busy. Each case has a process of its own, so its first plan is
//! the first one there.
//!
//! Work and memory are checked. The times belong to one machine and are only printed.
#[path = "support/declared_graph.rs"]
mod declared_graph;
#[path = "support/own_process.rs"]
mod own_process;

use declared_graph::declared;
use fa_reference::Error;
use fa_reference::action::consequence::mediation::planning::{
    CutPlan, CutPlanOutcome, CutPlanningLimits, EnforcerCost, MAX_PLANNING_BYTES,
    MAX_PLANNING_EDGE_VISITS,
};
use fa_reference::action::consequence::mediation::{
    AuthorityGraph, CutCheck, MAX_CHECK_EDGE_VISITS, MAX_CUT_NODES, MAX_EDGES, MAX_NODES,
};
use own_process::{Cost, for_each_case};

/// The nodes are 1 to `nodes`, the first one an actor and the last one a sink.
struct Drawing {
    nodes: u64,
    edges: Vec<(u64, u64)>,
    prices: Vec<(u64, u64)>,
}

/// Every gate on a way of its own, and all other channels lead to the first gate.
fn lanes() -> Drawing {
    let gates = 2..=MAX_CUT_NODES as u64 + 1;
    let last = MAX_NODES as u64;
    Drawing {
        nodes: last,
        edges: gates.clone().flat_map(|it| [(1, it), (it, last)]).collect(),
        prices: gates.map(|gate| (gate, 1)).collect(),
    }
}

const PHASES: u64 = 16;
const SIDE: u64 = 8;
const MIDDLE: u64 = 32;
/// What the planner needs for it, with as many channels as there may be.
const SEESAW_VISITS: usize = 4_551_290;
const SEESAW_BYTES: usize = 174_948;

/// A seesaw. Thirty-two gates in the middle let one unit through each. Sixteen pairs of outer
/// gates, each pair behind a longer way than the one before, send as much as the middle can
/// take, by turns from the left to the right and back. The planner finds the shortest ways
/// first, so every pair has to take back, unit by unit, what the pair before it has sent.
fn seesaw() -> Drawing {
    let chain = 3 * (PHASES - 1);
    let last = 2 + 2 * chain + 2 * SIDE + MIDDLE + 2 * PHASES;
    // How far from the actor, and how far from the sink.
    let entry = |far: u64| 1 + far;
    let exit = |far: u64| if far == 0 { last } else { 1 + chain + far };
    let left = |place: u64| 2 + 2 * chain + place;
    let right = |place: u64| left(SIDE) + place;
    let middle = |place: u64| right(SIDE) + place;
    let first_gate = |phase: u64| middle(MIDDLE) + phase;
    let second_gate = |phase: u64| first_gate(PHASES) + phase;

    let mut edges = Vec::new();
    for far in 0..chain {
        edges.extend([(entry(far), entry(far + 1)), (exit(far + 1), exit(far))]);
    }
    for place in 0..MIDDLE {
        let (from, turn) = (place / (MIDDLE / SIDE), place % (MIDDLE / SIDE));
        edges.push((left(from), middle(place)));
        edges.push((middle(place), right((from + turn) % SIDE)));
    }
    for phase in 0..PHASES {
        edges.push((entry(3 * phase), first_gate(phase)));
        edges.push((second_gate(phase), exit(3 * phase)));
        for place in 0..SIDE {
            let sides = (left(place), right(place));
            let (from, to) = if phase % 2 == 0 {
                sides
            } else {
                (sides.1, sides.0)
            };
            edges.extend([(first_gate(phase), from), (to, second_gate(phase))]);
        }
    }
    let middle = (0..MIDDLE).map(|place| (middle(place), 1));
    let outer = (0..2 * PHASES).map(|place| (first_gate(0) + place, MIDDLE));
    Drawing {
        nodes: last,
        edges,
        prices: middle.chain(outer).collect(),
    }
}

/// Adds channels between the first two nodes until there are as many as a graph may have.
fn full(mut drawing: Drawing) -> (AuthorityGraph, Vec<EnforcerCost>) {
    drawing.edges.resize(MAX_EDGES, (1, 2));
    declared(drawing.nodes, &drawing.edges, &drawing.prices)
}

fn measured(
    what: &str,
    graph: &AuthorityGraph,
    prices: &[EnforcerCost],
    limits: CutPlanningLimits,
) -> Result<CutPlan, Error> {
    let (plan, cost) = Cost::of(20, || graph.plan_minimum_cut(prices, limits));
    let work = plan.as_ref().map(|plan| plan.work).unwrap_or_default();
    println!(
        "{{\"schema\":\"fa.cut-planning-cost/1\",\"graph\":\"{what}\",\"refused\":{},\
         \"nodes\":{},\"edges\":{},\"ways\":{},\"edge_visits\":{},\"projection_bytes\":{},\
         \"working_bytes\":{},{}}}",
        plan.is_err(),
        graph.spec().nodes.len(),
        graph.spec().edges.len(),
        work.augmentations,
        work.edge_visits,
        work.projection_bytes,
        work.working_bytes,
        cost.json()
    );
    // The counted bytes, and less than a megabyte for everything that is not counted.
    if let Some(peak) = cost.peak_kib {
        let most = MAX_PLANNING_BYTES as u64 / 1_024 + 1_024;
        assert!(peak < most, "{what}: {peak} KiB");
    }
    plan
}

/// The independent checker agrees that these gates cover every way, at this price.
fn assert_covers(graph: &AuthorityGraph, plan: CutPlan, price: u64) {
    let CutPlanOutcome::Candidate(planned) = plan.outcome else {
        panic!("the gates cover every way");
    };
    assert_eq!(planned.total_cost, price);
    let check = graph.verify_cut(&planned.proposal, MAX_CHECK_EDGE_VISITS);
    assert!(matches!(check, Ok(CutCheck::Verified(_))), "{check:?}");
}

fn measure(case: usize) {
    let limits = CutPlanningLimits::default();
    let (graph, prices) = full(if case == 0 { lanes() } else { seesaw() });
    match case {
        0 => {
            let plan = measured("a way for every gate", &graph, &prices, limits).unwrap();
            assert_eq!(plan.work.augmentations, MAX_CUT_NODES);
            assert_covers(&graph, plan, MAX_CUT_NODES as u64);
        }
        1 => {
            let plan = measured("seesaw", &graph, &prices, limits).unwrap();
            let work = plan.work;
            assert_eq!(work.augmentations as u64, PHASES * MIDDLE);
            // More than half of what any plan may take.
            assert!(work.edge_visits > MAX_PLANNING_EDGE_VISITS / 2);
            assert_covers(&graph, plan, PHASES * MIDDLE);
        }
        // A refusal is measured before anything else here has planned this graph. What it needs
        // is written down for that, and checked afterwards.
        2 => {
            let short = CutPlanningLimits {
                edge_visits: SEESAW_VISITS - 1,
                ..limits
            };
            let refusal = measured("seesaw, one visit short", &graph, &prices, short);
            assert_eq!(refusal, Err(Error::Limit));
            let exact = CutPlanningLimits {
                edge_visits: SEESAW_VISITS,
                ..limits
            };
            let plan = graph.plan_minimum_cut(&prices, exact).unwrap();
            assert_eq!(plan.work.edge_visits, SEESAW_VISITS);
        }
        _ => {
            let short = CutPlanningLimits {
                memory_bytes: SEESAW_BYTES - 1,
                ..limits
            };
            let refusal = measured("seesaw, one byte short", &graph, &prices, short);
            assert_eq!(refusal, Err(Error::Limit));
            let exact = CutPlanningLimits {
                memory_bytes: SEESAW_BYTES,
                ..limits
            };
            let work = graph.plan_minimum_cut(&prices, exact).unwrap().work;
            assert_eq!(work.projection_bytes + work.working_bytes, SEESAW_BYTES);
        }
    }
}

#[test]
fn the_largest_graphs_have_a_plan_and_a_known_cost() {
    for_each_case(
        "the_largest_graphs_have_a_plan_and_a_known_cost",
        4,
        measure,
    );
}
