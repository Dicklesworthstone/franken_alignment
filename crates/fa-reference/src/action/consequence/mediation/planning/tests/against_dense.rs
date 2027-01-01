//! The planners against the small dense solver of `perimeter::coverage::synthesis`,
//! which keeps a full table of capacities and shares no code with them.
//!
//! Of all the cheapest cuts there is exactly one that lies nearest to the actors, and
//! both solvers choose it. So their gates must be the same, not only their costs.

use super::*;
use crate::Graph;
use crate::perimeter::coverage::synthesis::{
    CutBudget, CutSynthesis, MAX_CUT_AUGMENTATIONS, MAX_CUT_RESIDUAL_CELLS, MAX_CUT_RESIDUAL_SCANS,
};
use crate::perimeter::coverage::{
    CoverageDeclaration, CoverageIdentity, CoverageProblem, SinkCoverage,
};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc as Shared;
use std::time::Instant;

struct Dice(u64);

impl Dice {
    /// SplitMix64, below the bound.
    fn below(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % bound as u64) as usize
    }
}

fn coverage(
    nodes: usize,
    edges: &[(usize, usize)],
    sources: BTreeSet<usize>,
    sinks: BTreeSet<usize>,
    candidates: BTreeSet<usize>,
) -> CoverageProblem {
    let identity = CoverageIdentity {
        scope: PerimeterScope {
            tenant: 1,
            principal: 2,
            purpose: 3,
        },
        projection: 4,
        semantic_epoch: 5,
        topology_generation: 6,
    };
    let declaration = CoverageDeclaration {
        identity,
        sources,
        sinks,
        candidates,
        complete: true,
    };
    CoverageProblem::new(Graph::new(nodes, edges).unwrap(), declaration).unwrap()
}

fn dense(problem: &CoverageProblem, costs: &BTreeMap<usize, u64>) -> CutSynthesis {
    let budget = CutBudget {
        residual_cells: MAX_CUT_RESIDUAL_CELLS,
        residual_scans: MAX_CUT_RESIDUAL_SCANS,
        augmentations: MAX_CUT_AUGMENTATIONS,
    };
    problem.minimum_cost_cut(costs, budget).unwrap()
}

/// The path uses declared edges, begins at an actor, ends at a sink and meets no gate.
fn assert_real_bypass(spec: &GraphSpec, path: &PathWitness) {
    let kind = |id: &u64| spec.nodes[ordinal(spec, *id)].kind;
    assert_eq!(kind(path.nodes.first().unwrap()), NodeKind::Actor);
    assert_eq!(kind(path.nodes.last().unwrap()), NodeKind::Sink);
    assert_eq!(path.nodes.len(), path.edges.len() + 1);
    for (ends, id) in path.nodes.windows(2).zip(&path.edges) {
        let edge = spec.edges.iter().find(|edge| edge.id == *id).unwrap();
        assert_eq!((edge.from, edge.to), (ends[0], ends[1]));
    }
    let gate = |id: &u64| spec.enforcers.iter().any(|gate| gate.node == *id);
    assert!(!path.nodes.iter().any(gate));
}

#[test]
fn random_graphs_get_the_same_gates_from_the_sparse_and_the_dense_solver() {
    let mut dice = Dice(20_261_232);
    let (mut cuts, mut bypasses, mut unreachable) = (0, 0, 0);
    let (mut several_gates, mut rerouted, mut look_alikes) = (0, 0, 0);
    for case in 0..3_000 {
        let count = if case % 300 == 0 {
            120
        } else {
            4 + dice.below(24)
        };
        let kinds: Vec<_> = (0..count)
            .map(|index| match index {
                0 => NodeKind::Actor,
                1 => NodeKind::Sink,
                _ => match dice.below(20) {
                    0 => NodeKind::Actor,
                    1 => NodeKind::Sink,
                    2 => NodeKind::Credential,
                    3..=6 => NodeKind::Process,
                    _ => NodeKind::Enforcer,
                },
            })
            .collect();
        let mut gates: Vec<usize> = (0..count)
            .filter(|index| kinds[*index] == NodeKind::Enforcer && dice.below(4) != 0)
            .collect();
        gates.truncate(MAX_CUT_NODES);
        let mut edges = Vec::new();
        for _ in 0..count + dice.below(2 * count) {
            let from = dice.below(count);
            let mut to = dice.below(count);
            // Most edges between two nodes that cannot be cut would be a bypass.
            let gate = |index| gates.binary_search(&index).is_ok();
            if !gates.is_empty() && !gate(from) && !gate(to) && dice.below(12) != 0 {
                to = gates[dice.below(gates.len())];
            }
            edges.push((from, to));
        }
        let id = |index: usize| 10 * index as u64 + 7;
        let nodes: Vec<_> = kinds.iter().enumerate().map(|(i, k)| (id(i), *k)).collect();
        let named: Vec<_> = edges.iter().map(|(a, b)| (id(*a), id(*b))).collect();
        let registered: Vec<_> = gates.iter().map(|index| id(*index)).collect();
        // An edge must exist, or the declared route would be missing.
        let graph = topology(&nodes, &named, &registered);
        let units: BTreeMap<_, _> = gates
            .iter()
            .map(|index| (*index, 1 + dice.below(9) as u64))
            .collect();
        let costs: Vec<_> = units.iter().map(|(i, u)| (id(*i), *u)).collect();
        let costs = prices(&costs);
        let plan = graph
            .plan_minimum_cut(&costs, CutPlanningLimits::default())
            .unwrap();
        assert_eq!(plan.work.projection_edges, edges.len());

        let kinds = &kinds;
        let of_kind = |kind| (0..count).filter(move |index| kinds[*index] == kind);
        let sources: BTreeSet<_> = of_kind(NodeKind::Actor).collect();
        let sinks: BTreeSet<_> = of_kind(NodeKind::Sink).collect();
        let candidates: BTreeSet<_> = gates.iter().copied().collect();
        let problem = coverage(count, &edges, sources.clone(), sinks.clone(), candidates);
        let lost: Vec<_> = problem
            .audit(&BTreeSet::new())
            .unwrap()
            .sinks()
            .iter()
            .filter(|(_, sink)| **sink == SinkCoverage::AlreadyUnreachable)
            .map(|(index, _)| id(*index))
            .collect();
        match plan.outcome {
            CutPlanOutcome::Unreachable { sinks } => {
                assert_eq!(sinks, lost);
                assert!(!lost.is_empty());
                unreachable += 1;
            }
            CutPlanOutcome::Bypass(path) => {
                assert!(lost.is_empty());
                assert_real_bypass(graph.spec(), &path);
                let answer = dense(&problem, &units);
                assert!(matches!(answer, CutSynthesis::Impossible { .. }));
                bypasses += 1;
            }
            CutPlanOutcome::Candidate(planned) => {
                assert!(lost.is_empty());
                let CutSynthesis::Planned(answer) = dense(&problem, &units) else {
                    panic!("only the sparse solver finds a cut");
                };
                assert_eq!(u128::from(planned.total_cost), answer.total_cost());
                let barriers: Vec<_> = answer.barriers().iter().map(|index| id(*index)).collect();
                assert_eq!(planned.proposal.gates, barriers);
                let check = graph.verify_cut(&planned.proposal, MAX_CHECK_EDGE_VISITS);
                assert!(matches!(check, Ok(CutCheck::Verified(_))));
                cuts += 1;
                several_gates += u64::from(barriers.len() > 1);
                rerouted += u64::from(plan.work.augmentations > barriers.len());

                // If every node that looks like an enforcer were one, the cut would
                // sometimes use one that nobody has registered.
                let every: BTreeSet<_> = of_kind(NodeKind::Enforcer).collect();
                let all_units = every.iter().map(|index| (*index, 1)).collect();
                let wrong = coverage(count, &edges, sources, sinks, every);
                if let CutSynthesis::Planned(wrong) = dense(&wrong, &all_units) {
                    let registered = wrong.barriers().iter().all(|i| units.contains_key(i));
                    look_alikes += u64::from(!registered);
                }
            }
        }
    }
    println!(
        "{{\"schema\":\"fa.sparse-cut-comparison/1\",\"graphs\":3000,\"cuts\":{cuts},\
         \"several_gates\":{several_gates},\"more_paths_than_gates\":{rerouted},\
         \"bypasses\":{bypasses},\"unreachable\":{unreachable},\
         \"look_alike_gates_would_change\":{look_alikes}}}"
    );
    assert!(cuts > 300 && several_gates > 100 && rerouted > 30);
    assert!(bypasses > 50 && unreachable > 100 && look_alikes > 5);
}

/// One edge from the actors, or from a gate, to every gate or sink that it reaches
/// without passing another gate. This small graph has the same cuts as the large one.
fn between_gates(spec: &GraphSpec) -> Vec<(usize, usize)> {
    let mut next = vec![Vec::new(); spec.nodes.len()];
    for edge in &spec.edges {
        next[ordinal(spec, edge.from)].push(ordinal(spec, edge.to));
    }
    let gates: BTreeMap<_, _> = spec
        .enforcers
        .iter()
        .enumerate()
        .map(|(index, gate)| (ordinal(spec, gate.node), index + 2))
        .collect();
    let actors = (0..spec.nodes.len()).filter(|i| spec.nodes[*i].kind == NodeKind::Actor);
    let mut starts = vec![(0, actors.collect::<Vec<_>>())];
    starts.extend(gates.iter().map(|(node, name)| (*name, vec![*node])));
    let mut short = BTreeSet::new();
    let mut seen = vec![0; spec.nodes.len()];
    for (round, (name, nodes)) in starts.into_iter().enumerate() {
        let mut queue = VecDeque::from(nodes);
        while let Some(node) = queue.pop_front() {
            for &to in &next[node] {
                if let Some(gate) = gates.get(&to) {
                    short.insert((name, *gate));
                } else if seen[to] != round + 1 {
                    seen[to] = round + 1;
                    if spec.nodes[to].kind == NodeKind::Sink {
                        short.insert((name, 1));
                    }
                    queue.push_back(to);
                }
            }
        }
    }
    short.into_iter().collect()
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    /// All gates one after the other: one path, and the longest there is.
    Line,
    /// Every gate on a way of its own: as many paths as gates.
    Lanes,
    /// Eight lanes through eight walls, with ways between neighbouring lanes, so that
    /// the best cut mixes the walls and earlier paths must give way.
    Walls,
    /// Four nodes, and all channels between the first two.
    Channels,
}

/// A graph of about this size, far beyond what `AuthorityGraph::new` admits.
fn large(shape: Shape, size: usize, dice: &mut Dice) -> (AuthorityGraph, Vec<EnforcerCost>) {
    let mut edges = Vec::new();
    let mut gates: Vec<u64> = Vec::new();
    let (first, last) = (1, size as u64);
    match shape {
        Shape::Line => {
            edges.extend((first..last).map(|id| (id, id + 1)));
            gates.extend((1..=64).map(|gate| gate * (size as u64 / 65)));
        }
        Shape::Lanes => {
            let length = (last - 2) / 64;
            for lane in 0..64 {
                let start = 2 + lane * length;
                edges.push((first, start));
                edges.extend((start..start + length - 1).map(|id| (id, id + 1)));
                edges.push((start + length - 1, last));
                gates.push(start + dice.below(length as usize) as u64);
            }
        }
        Shape::Walls => {
            let length = (last - 2) / 64;
            for block in 0..64 {
                let start = 2 + block * length;
                let gate = start + length - 1;
                gates.push(gate);
                if block < 8 {
                    edges.push((first, start));
                }
                edges.extend((start..gate).map(|id| (id, id + 1)));
                // The next wall in the same lane, or the end.
                let after = if block < 56 { start + 8 * length } else { last };
                edges.push((gate, after));
                for _ in 0..length / 4 {
                    let inside = |dice: &mut Dice| start + dice.below(length as usize - 1) as u64;
                    edges.push((inside(dice), inside(dice)));
                }
                if block % 8 != 7 && dice.below(2) == 0 {
                    let side = start + length + dice.below(length as usize - 1) as u64;
                    edges.push((gate - 1, side));
                }
            }
        }
        Shape::Channels => {
            edges.resize(size, (1, 2));
            edges.extend([(2, 3), (3, 4)]);
            gates.extend([2, 3]);
        }
    }
    let count = if matches!(shape, Shape::Channels) {
        4
    } else {
        last
    };
    let nodes: Vec<_> = (1..=count)
        .map(|id| {
            let kind = if id == 1 {
                NodeKind::Actor
            } else if id == count {
                NodeKind::Sink
            } else if gates.binary_search(&id).is_ok() {
                NodeKind::Enforcer
            } else {
                NodeKind::Process
            };
            (id, kind)
        })
        .collect();
    let units = gates
        .iter()
        .map(|gate| (*gate, 1 + dice.below(1 << 50) as u64));
    let units: Vec<_> = units.collect();
    // Already in the order that the admission would give it.
    let spec = declaration(&nodes, &edges, &gates);
    (AuthorityGraph(Shared::new(spec)), prices(&units))
}

const WITHOUT_LIMITS: CutPlanningLimits = CutPlanningLimits {
    residual_arcs: usize::MAX,
    edge_visits: usize::MAX,
    memory_bytes: usize::MAX,
};

/// The lists have exactly the length that was counted before they were made.
fn assert_counted(graph: &AuthorityGraph, costs: &[EnforcerCost]) -> Layout {
    let spec = graph.spec();
    let start = graph.start(costs, WITHOUT_LIMITS).unwrap();
    let layout = start.layout;
    let rows = project(spec).unwrap();
    let bytes = rows.ends.capacity() * size_of::<u32>() + rows.items.capacity() * size_of::<Step>();
    assert_eq!(bytes, layout.projection_bytes);
    let residual = Residual::of(spec, &start.units, start.infinity)
        .unwrap()
        .rows;
    let ends = residual.ends.capacity() * size_of::<u32>();
    let bytes = ends + size_of_val(residual.items.as_slice());
    assert_eq!(residual.items.capacity(), residual.items.len());
    assert_eq!(bytes, layout.residual_bytes);
    let mut search = Search::new(2 * spec.nodes.len() + 2).unwrap();
    for vertex in 0..2 * spec.nodes.len() + 2 {
        search.root(vertex);
        search.root(vertex);
    }
    let marks = filled(spec.nodes.len(), false).unwrap().capacity();
    let units = start.units.capacity() * size_of::<u64>();
    let lists = (search.by.capacity() + search.found.capacity()) * size_of::<u32>();
    assert_eq!(lists + marks + units, layout.search_bytes);
    layout
}

#[test]
fn large_graphs_get_the_same_gates_as_the_small_graph_between_their_gates() {
    let mut dice = Dice(20_261_233);
    for shape in [Shape::Line, Shape::Lanes, Shape::Walls, Shape::Channels] {
        for size in [1_000, 10_000, 100_000] {
            let (graph, costs) = large(shape, size, &mut dice);
            // The first plan for this graph, before anything else has read it.
            let begun = Instant::now();
            let plan = graph.plan_within(&costs, WITHOUT_LIMITS).unwrap();
            let cold = begun.elapsed();
            let begun = Instant::now();
            assert_eq!(graph.plan_within(&costs, WITHOUT_LIMITS).unwrap(), plan);
            let warm = begun.elapsed();
            let layout = assert_counted(&graph, &costs);
            let work = plan.work;
            assert_eq!(work.projection_bytes, layout.projection_bytes);
            assert_eq!(work.projection_bytes + work.working_bytes, layout.bytes());

            // One byte or one visit less is a refusal, and so are the public limits.
            let exact = CutPlanningLimits {
                residual_arcs: work.residual_arcs,
                edge_visits: work.edge_visits,
                memory_bytes: layout.bytes(),
            };
            let short = CutPlanningLimits {
                memory_bytes: layout.bytes() - 1,
                ..exact
            };
            assert_eq!(graph.plan_within(&costs, short), Err(Error::Limit));
            let public = CutPlanningLimits::default();
            if size > 1_000 {
                assert_eq!(graph.plan_minimum_cut(&costs, public), Err(Error::Limit));
            } else {
                assert_eq!(graph.plan_within(&costs, exact).unwrap(), plan);
                let short = CutPlanningLimits {
                    edge_visits: work.edge_visits - 1,
                    ..exact
                };
                assert_eq!(graph.plan_within(&costs, short), Err(Error::Limit));
                let mut run = graph.begin_within(&costs, exact).unwrap();
                while run.advance(997).unwrap().status != CutPlanningStatus::Ready {}
                assert_eq!(run.finish().unwrap(), plan);
            }

            let CutPlanOutcome::Candidate(planned) = plan.outcome else {
                panic!("the gates cover every way");
            };
            let gates = graph.spec().enforcers.len();
            let units = costs.iter().enumerate();
            let units = units.map(|(index, cost)| (index + 2, cost.units)).collect();
            let small = coverage(
                gates + 2,
                &between_gates(graph.spec()),
                BTreeSet::from([0]),
                BTreeSet::from([1]),
                (2..gates + 2).collect(),
            );
            let CutSynthesis::Planned(answer) = dense(&small, &units) else {
                panic!("the small graph has no cut");
            };
            assert_eq!(u128::from(planned.total_cost), answer.total_cost());
            let barriers = answer.barriers().iter();
            let barriers: Vec<_> = barriers.map(|index| costs[index - 2].node).collect();
            assert_eq!(planned.proposal.gates, barriers);

            let vertices = work.residual_vertices as u128;
            println!(
                "{{\"schema\":\"fa.sparse-cut/1\",\"shape\":\"{shape:?}\",\"nodes\":{},\
                 \"edges\":{},\"gates_in_the_cut\":{},\"paths\":{},\"edge_visits\":{},\
                 \"projection_bytes\":{},\"working_bytes\":{},\"dense_table_bytes\":{},\
                 \"optimized\":{},\"first_ms\":{:.1},\"again_ms\":{:.1}}}",
                work.projection_nodes,
                work.projection_edges,
                barriers.len(),
                work.augmentations,
                work.edge_visits,
                work.projection_bytes,
                work.working_bytes,
                vertices * vertices * size_of::<u128>() as u128,
                !cfg!(debug_assertions),
                cold.as_secs_f64() * 1e3,
                warm.as_secs_f64() * 1e3,
            );
        }
    }
}

#[test]
fn sizes_that_cannot_be_counted_are_refused_and_nothing_is_allocated_for_them() {
    let known = Layout::new(3, 5, 2, 1).unwrap();
    assert_eq!(known.arcs, 2 * (3 + 5 + 2));
    assert_eq!(known.projection_bytes, 5 * 4 + 5 * 8);
    assert_eq!(known.search_bytes, 2 * 8 * 4 + 3 + 8);
    assert_eq!(known.residual_bytes, 10 * 4 + 20 * 16);
    let positions = u32::MAX as usize;
    assert!(Layout::new(positions / 4 - 2, positions / 4 - 2, 2, 64).is_some());
    assert!(Layout::new(positions / 4 + 2, positions / 4 + 2, 2, 64).is_none());
    assert!(Layout::new(usize::MAX, usize::MAX, usize::MAX, usize::MAX).is_none());
}
