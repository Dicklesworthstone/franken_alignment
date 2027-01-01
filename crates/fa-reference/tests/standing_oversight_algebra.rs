//! The laws of the support algebra (FA-076, plan section 15.8), and the findings about a real
//! authority graph. `standing_oversight_incremental.rs` holds the engine against the algebra.

#[path = "support/hostile.rs"]
mod hostile;
#[path = "support/mediation.rs"]
mod mediation;

use fa_reference::action::consequence::mediation::{
    AuthorityGraph, CutCheck, Enforcer, MAX_CHECK_EDGE_VISITS, Node, NodeKind,
};
use fa_reference::observation_algebra::{
    Basis, BasisIdentity, ClaimClass, Knowledge, ProofStates, ScopedProof,
};
use fa_reference::product_frontier::ProjectionKey;
use fa_reference::standing_oversight::route::{RouteMonitor, RouteState};
use fa_reference::standing_oversight::{
    AntichainOverflowMode, BaseFact, BaseFactKind, IncrementalOversightEngine,
    MAX_RETAINED_SUPPORTS, MAX_SNAPSHOT_FACTS, SemanticGenerationVector, SignedFactDelta,
    StandingOversightError, StandingQueryFamily, SupportAntichain, SupportPath, SupportPrecision,
};
use hostile::Dice;
use std::collections::{BTreeMap, BTreeSet};

const COARSE: AntichainOverflowMode = AntichainOverflowMode::ConservativeCoarsen;
const STRICT: AntichainOverflowMode = AntichainOverflowMode::FailClosed;

fn support(present: &[u64], absent: &[u64]) -> SupportPath {
    let set = |ids: &[u64]| ids.iter().copied().collect();
    SupportPath::new(set(present), set(absent)).unwrap()
}

#[test]
fn what_has_to_be_absent_is_part_of_a_support() {
    let free = support(&[1], &[]);
    let one = support(&[1], &[10]);
    let other = support(&[1], &[20]);
    let both = support(&[1], &[10, 20]);
    let mut supports = SupportAntichain::new(2).unwrap();
    for (added, shown) in [
        (&both, vec![both.clone()]),
        (&one, vec![one.clone()]),
        // The same fact under another condition is a reason of its own.
        (&other, vec![one.clone(), other.clone()]),
        (&free, vec![free.clone()]),
    ] {
        supports.apply_delta(added.clone(), 1, STRICT).unwrap();
        assert_eq!(supports.paths(), shown);
    }
    assert_eq!(supports.total_weight(), Ok(4));

    // A withdrawal names the whole support, with what had to be absent.
    let before = supports.clone();
    assert_eq!(
        supports.apply_delta(support(&[1], &[30]), -1, STRICT),
        Err(StandingOversightError::LostRetractionOrNegativeWeight)
    );
    assert_eq!(supports, before);
    for (withdrawn, shown) in [
        (&free, vec![one.clone(), other.clone()]),
        (&one, vec![other.clone()]),
        (&other, vec![both.clone()]),
        (&both, vec![]),
    ] {
        supports.apply_delta(withdrawn.clone(), -1, STRICT).unwrap();
        assert_eq!(supports.paths(), shown);
    }

    // More facts with fewer conditions: neither of the two is the more general one.
    for each in [support(&[1, 2], &[]), one] {
        supports.apply_delta(each, 1, STRICT).unwrap();
    }
    assert_eq!(supports.paths().len(), 2);
}

#[test]
fn a_shortened_list_never_hides_that_a_support_is_left() {
    let all: Vec<_> = (1..=5)
        .map(|fact| support(&[fact, 100], &[fact + 10]))
        .collect();
    let precision = |left: usize| match left {
        0..=2 => SupportPrecision::ExactMinimalAntichain,
        _ => SupportPrecision::CoarsenedConservative {
            retained_union_atoms: left + 1,
        },
    };
    // Withdrawn from the front, where they are shown, and from the back, where they are not.
    for from_the_front in [true, false] {
        let mut supports = SupportAntichain::new(2).unwrap();
        for (before, each) in all.iter().enumerate() {
            supports.apply_delta(each.clone(), 1, COARSE).unwrap();
            assert_eq!(supports.precision(), precision(before + 1));
        }
        let coarse = supports.clone();
        for (each, weight) in [(&all[0], 1), (&all[0], -1)] {
            let refused = supports.apply_delta(each.clone(), weight, STRICT);
            let width = if weight > 0 { 5 } else { 4 };
            assert_eq!(
                refused,
                Err(StandingOversightError::AntichainWidthExceeded {
                    width,
                    max_width: 2
                })
            );
            assert_eq!(supports, coarse);
        }
        let mut left = all.clone();
        while !left.is_empty() {
            let at = if from_the_front { 0 } else { left.len() - 1 };
            supports.apply_delta(left.remove(at), -1, COARSE).unwrap();
            assert_eq!(supports.paths(), &left[..left.len().min(2)]);
            assert_eq!(supports.total_weight(), Ok(left.len() as i64));
            assert_eq!(supports.precision(), precision(left.len()));
            assert_eq!(supports.is_supported(), !left.is_empty());
        }
    }
}

#[test]
fn a_finding_keeps_at_most_512_supports_and_gives_back_their_room() {
    let mut supports = SupportAntichain::new(1).unwrap();
    // The first is more general than all the others, so that the list itself stays short.
    supports.apply_delta(support(&[1], &[]), 1, STRICT).unwrap();
    let special = |fact: u64| support(&[1, fact], &[]);
    let last = MAX_RETAINED_SUPPORTS as u64;
    for fact in 2..=last {
        supports.apply_delta(special(fact), 1, STRICT).unwrap();
    }
    let full = supports.clone();
    for mode in [STRICT, COARSE] {
        assert_eq!(
            supports.apply_delta(special(last + 1), 1, mode),
            Err(StandingOversightError::SupportLimitExceeded)
        );
        assert_eq!(supports, full);
    }
    supports.apply_delta(special(last), 1, STRICT).unwrap();
    supports.apply_delta(special(last), -2, STRICT).unwrap();
    supports.apply_delta(special(last + 1), 1, STRICT).unwrap();
    assert_eq!(supports.total_weight(), Ok(last as i64));
}

/// A support as six bits: which of four facts have to be there, which of two must not.
fn from_bits(bits: u8) -> SupportPath {
    let chosen = |range: std::ops::Range<u64>| -> Vec<u64> {
        range.filter(|bit| bits & (1 << bit) != 0).collect()
    };
    support(&chosen(0..4), &chosen(4..6))
}

/// A support is redundant if another one asks for a part of the same and nothing else.
fn by_definition(weights: &BTreeMap<u8, i64>) -> Vec<SupportPath> {
    let minimal = weights
        .keys()
        .filter(|it| !weights.keys().any(|by| by != *it && **it & by == *by));
    let mut minimal: Vec<_> = minimal.map(|bits| from_bits(*bits)).collect();
    minimal.sort();
    minimal
}

#[test]
fn every_history_ends_where_its_supports_say_and_not_where_it_came_from() {
    let mut dice = Dice::new(20_270_101);
    let (mut lost, mut too_wide, mut coarse, mut exact) = (0, 0, 0, 0);
    for history in 0..400 {
        let mode = [STRICT, COARSE][history % 2];
        let width = 1 + dice.below(4);
        let mut supports = SupportAntichain::new(width).unwrap();
        let mut weights = BTreeMap::<u8, i64>::new();
        for _ in 0..40 {
            // One bit of the first four at least: a support needs a fact.
            let bits = dice.below(64) as u8 | 1 << dice.below(4);
            let weight = *dice.pick(&[-2, -1, 1, 2, 3]);
            let next = weights.get(&bits).unwrap_or(&0) + weight;
            let mut changed = weights.clone();
            changed.insert(bits, next);
            changed.retain(|_, weight| *weight != 0);
            let before = supports.clone();
            let result = supports.apply_delta(from_bits(bits), weight, mode);
            let shown = (next >= 0).then(|| by_definition(&changed));
            let expected = match &shown {
                None => Err(StandingOversightError::LostRetractionOrNegativeWeight),
                Some(all) if all.len() > width && mode == STRICT => {
                    Err(StandingOversightError::AntichainWidthExceeded {
                        width: all.len(),
                        max_width: width,
                    })
                }
                Some(_) => Ok(()),
            };
            assert_eq!(result, expected);
            if result.is_err() {
                assert_eq!(supports, before);
                lost += usize::from(shown.is_none());
                too_wide += usize::from(shown.is_some());
                continue;
            }
            weights = changed;
            let all = shown.unwrap();
            assert_eq!(supports.paths(), &all[..all.len().min(width)]);
            assert_eq!(supports.total_weight(), Ok(weights.values().sum()));
            if all.len() > width {
                let facts: BTreeSet<_> = all.iter().flat_map(|it| &it.positive_atoms).collect();
                assert_eq!(
                    supports.precision(),
                    SupportPrecision::CoarsenedConservative {
                        retained_union_atoms: facts.len()
                    }
                );
                coarse += 1;
            } else {
                assert_eq!(
                    supports.precision(),
                    SupportPrecision::ExactMinimalAntichain
                );
                exact += 1;
            }
            if mode == COARSE {
                let mut there_and_back = supports.clone();
                let detour = from_bits(1 << dice.below(4));
                for weight in [5, -5] {
                    there_and_back
                        .apply_delta(detour.clone(), weight, mode)
                        .unwrap();
                }
                assert_eq!(there_and_back, supports);
            }
        }
        if mode == COARSE {
            // The same supports once more, each in one step and in another order.
            let mut left: Vec<_> = weights.into_iter().collect();
            let mut again = SupportAntichain::new(width).unwrap();
            while !left.is_empty() {
                let (bits, weight) = left.swap_remove(dice.below(left.len()));
                again.apply_delta(from_bits(bits), weight, mode).unwrap();
            }
            assert_eq!(again, supports);
        }
    }
    println!("lost {lost}, too wide {too_wide}, coarse {coarse}, exact {exact}");
    assert!([lost, too_wide, coarse, exact].iter().all(|it| *it > 500));
}

const ACTORS: [u64; 2] = [1, 2];
const GATES: [u64; 2] = [7, 8];
const SINKS: [u64; 2] = [9, 10];
/// Facts about gates are numbered from here, and edges below it.
const AT_A_GATE: u64 = 1_000;

fn rules() -> SemanticGenerationVector {
    SemanticGenerationVector {
        model_generation: 1,
        codec_generation: 1,
        monitor_generation: 1,
        policy_generation: 1,
        calibration_generation: 1,
    }
}

fn projection() -> ProjectionKey {
    ProjectionKey {
        source: 1,
        branch: 1,
        projection: 1,
        source_epoch: 1,
    }
}

fn basis() -> Basis {
    let declared = ScopedProof::Declared {
        scope_id: 1,
        generation: 1,
    };
    Basis::new(
        BasisIdentity {
            subject_id: 1,
            question_id: 2,
            profile_id: 3,
            semantic_generation: 1,
            policy_epoch: 1,
            model_epoch: 1,
            tokenizer_epoch: 1,
            codec_epoch: 1,
            control_seq: 1,
        },
        ClaimClass::BoundedModel,
        ProofStates {
            authentic_origin: declared,
            complete_for_contract: declared,
            semantically_valid: declared,
            available_for_replay: declared,
        },
    )
}

/// Two entries, four processes, two gates and two exits.
fn graph(edges: &BTreeMap<u64, (u64, u64)>) -> AuthorityGraph {
    let mut spec = mediation::spec(1);
    let kind = |id| match id {
        1 | 2 => NodeKind::Actor,
        7 | 8 => NodeKind::Enforcer,
        9 | 10 => NodeKind::Sink,
        _ => NodeKind::Process,
    };
    spec.nodes = (1..=10).map(|id| Node { id, kind: kind(id) }).collect();
    spec.edges = edges
        .iter()
        .map(|(id, (from, to))| mediation::edge(*id, *from, *to))
        .collect();
    let gate = spec.enforcers[0];
    spec.enforcers = GATES.map(|node| Enforcer { node, ..gate }).to_vec();
    AuthorityGraph::new(spec).unwrap()
}

/// Every edge of the graph, and a gate on every edge into one of the enforcers.
fn facts(graph: &AuthorityGraph) -> BTreeMap<u64, BaseFact> {
    let mut all = BTreeMap::new();
    for edge in &graph.spec().edges {
        let (from, to) = (edge.from, edge.to);
        let mut add = |fact_id, kind| all.insert(fact_id, BaseFact { fact_id, kind });
        add(edge.id, BaseFactKind::AuthorityEdge { from, to });
        if GATES.contains(&to) {
            add(
                AT_A_GATE + edge.id,
                BaseFactKind::QualifiedGate { from, to },
            );
        }
    }
    all
}

fn changes(old: &BTreeMap<u64, BaseFact>, new: &BTreeMap<u64, BaseFact>) -> Vec<SignedFactDelta> {
    let missing = |from: &BTreeMap<u64, BaseFact>, there: &BTreeMap<u64, BaseFact>, weight| {
        let gone = from.iter().filter(|(id, fact)| there.get(id) != Some(fact));
        gone.map(|(_, fact)| SignedFactDelta {
            fact: *fact,
            weight,
        })
        .collect::<Vec<_>>()
    };
    [missing(old, new, -1), missing(new, old, 1)].concat()
}

#[test]
fn findings_about_an_authority_graph_agree_with_the_checker_of_its_cuts() {
    let query = StandingQueryFamily::UngatedSinkReachability;
    let mut engine = IncrementalOversightEngine::new(
        basis(),
        query,
        rules(),
        projection(),
        MAX_SNAPSHOT_FACTS,
        STRICT,
    )
    .unwrap();
    let mut routes = BTreeMap::new();
    for from in ACTORS {
        for to in SINKS {
            let route = RouteMonitor::new(projection(), from, to, rules()).unwrap();
            routes.insert((from, to), route);
        }
    }
    let mut dice = Dice::new(76);
    let mut edges = BTreeMap::<u64, (u64, u64)>::new();
    let mut known = BTreeMap::new();
    let (mut verified, mut bypassed, mut cut_off, mut short) = (0, 0, 0, 0);
    for sequence in 1..=600 {
        for _ in 0..1 + dice.below(3) {
            let id = 1 + dice.below(24) as u64;
            if edges.len() > 1 && dice.one_in(4) {
                edges.pop_first();
            } else {
                let mut from = 1 + dice.below(10) as u64;
                let to = 1 + dice.below(10) as u64;
                // Most ways out lead through a gate, or hardly any cut would hold.
                if SINKS.contains(&to) && !dice.one_in(6) {
                    from = *dice.pick(&GATES);
                }
                edges.insert(id, (from, to));
            }
        }
        let graph = graph(&edges);
        let now = facts(&graph);
        let deltas = changes(&known, &now);
        known = now;

        let receipt = engine
            .apply_delta_and_close_frontier(rules(), &deltas, sequence, true, true)
            .unwrap();
        let Knowledge::Known { value, .. } = receipt else {
            panic!("the cut is closed");
        };
        let mut two_steps = BTreeMap::<(u64, u64), i64>::new();
        for (from, middle) in edges.values() {
            for (next, to) in edges.values() {
                let gated = GATES.contains(middle) || GATES.contains(to);
                if middle == next && from != to && !gated {
                    *two_steps.entry((*from, *to)).or_default() += 1;
                }
            }
        }
        let found = value.findings.iter();
        let found: BTreeMap<_, _> = found
            .map(|(key, it)| ((key.subject, key.target), it.total_support_weight))
            .collect();
        assert_eq!(found, two_steps);

        let mut open = BTreeSet::new();
        let mut reached = BTreeSet::new();
        for ((from, to), route) in &mut routes {
            let seen = route
                .observe_cut(sequence, rules(), &deltas, true, true)
                .unwrap();
            let Knowledge::Known { value, .. } = seen else {
                panic!("the cut is closed");
            };
            match value.state {
                RouteState::Ungated { .. } => {
                    reached.insert(*to);
                    open.insert((*from, *to));
                }
                RouteState::Gated { .. } => {
                    reached.insert(*to);
                }
                RouteState::Disconnected => {}
            }
        }
        let proposal = graph.propose_cut(&GATES).unwrap();
        match graph.verify_cut(&proposal, MAX_CHECK_EDGE_VISITS).unwrap() {
            CutCheck::Unreachable { sinks } => {
                let apart = SINKS.into_iter().filter(|sink| !reached.contains(sink));
                assert_eq!(sinks, apart.collect::<Vec<_>>());
                cut_off += 1;
            }
            CutCheck::Bypass(path) => {
                let ends = (path.nodes[0], *path.nodes.last().unwrap());
                assert!(open.contains(&ends), "{path:?}");
                bypassed += 1;
            }
            CutCheck::Verified(_) => {
                assert_eq!(reached.len(), SINKS.len());
                assert!(open.is_empty(), "{open:?}");
                let to_an_exit =
                    |(from, to): &(u64, u64)| ACTORS.contains(from) && SINKS.contains(to);
                assert!(!found.keys().any(to_an_exit));
                verified += 1;
            }
        }
        short += usize::from(!found.is_empty());
    }
    println!("verified {verified}, bypassed {bypassed}, cut off {cut_off}, two steps {short}");
    assert!(
        [verified, bypassed, cut_off, short]
            .iter()
            .all(|it| *it > 10)
    );
}
