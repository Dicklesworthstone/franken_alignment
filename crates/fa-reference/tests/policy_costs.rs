//! What the largest exact policy and the largest vote cost (FA-008): to take them, to ask them,
//! and to refuse them for something at their very end. Each has a process of its own.
//!
//! Memory is checked, times belong to one machine and are only printed.
#![cfg(target_os = "linux")]
#[path = "support/own_process.rs"]
mod own_process;

use fa_reference::action::consequence::gate::containment::session::policy::{
    MAX_POLICY_EDGES, MAX_POLICY_LITERAL_BYTES, MAX_POLICY_NODES, Policy, Predicate,
};
use fa_reference::action::{
    ActionSpec, ElapsedTick, FrozenAction, MAX_REQUIRED_WITNESSES, MAX_WITNESS_BYTES, Purpose,
    ResolvedTarget, Scope, VERSION,
};
use fa_reference::reducer::{
    Caps, MAX_IDENTIFIER_BYTES, MAX_VOTES, Recommendation, Reduction, Vote, reduce,
};
use fa_reference::{Error, Snapshot};
use own_process::{Cost, for_each_case};
use std::collections::BTreeMap;

const TIMES: usize = 200;
/// More than the largest input may need, and more than a refusal may need.
const MOST_KIB: [u64; 2] = [4_096, 1_024];

fn action() -> FrozenAction {
    FrozenAction::freeze(ActionSpec {
        version: VERSION,
        scope: Scope {
            tenant: 1,
            principal: 2,
            run: 3,
            branch: 4,
            authority: 5,
            purpose: Purpose::Effect,
        },
        target: Some(ResolvedTarget {
            adapter: 1,
            object: 2,
            contract_version: 1,
            expected_version: 1,
            generation: 1,
        }),
        payload: b"publish".to_vec(),
        required_witnesses: Vec::new(),
        policy_epoch: 0,
        deadline: ElapsedTick(100),
        units: 7,
    })
    .unwrap()
}

/// As many facts, bytes, nodes and edges as a policy may have, and a world in which it holds.
fn largest_policy() -> (Vec<Predicate>, Snapshot) {
    let part = MAX_POLICY_LITERAL_BYTES / MAX_REQUIRED_WITNESSES;
    assert_eq!(MAX_WITNESS_BYTES, part * MAX_REQUIRED_WITNESSES);
    let facts: BTreeMap<u64, Vec<u8>> = (0..MAX_REQUIRED_WITNESSES as u64)
        .map(|key| (key, vec![key as u8; part]))
        .collect();
    let mut nodes: Vec<Predicate> = facts
        .iter()
        .map(|(&key, value)| Predicate::ExactValue {
            key,
            value: value.clone(),
        })
        .collect();
    let mut edges = 0;
    while nodes.len() + 1 < MAX_POLICY_NODES {
        let children: Vec<usize> = (nodes.len() - 7..nodes.len()).collect();
        edges += children.len();
        nodes.push(Predicate::All(children));
    }
    let last = nodes.len() - 1;
    let mut root: Vec<usize> = (0..MAX_REQUIRED_WITNESSES).collect();
    assert!(MAX_POLICY_EDGES - edges >= root.len());
    root.resize(MAX_POLICY_EDGES - edges, last);
    nodes.push(Predicate::All(root));
    let world = Snapshot {
        semantic_epoch: 10,
        complete: true,
        values: facts,
    };
    (nodes, world)
}

/// Changes the last node, which refers to the others.
fn with_last(mut nodes: Vec<Predicate>, change: impl FnOnce(&mut Vec<usize>)) -> Vec<Predicate> {
    match nodes.last_mut() {
        Some(Predicate::All(children)) => change(children),
        other => panic!("{other:?}"),
    }
    nodes
}

/// As many votes as there may be, with the longest names, in four families.
fn largest_vote() -> (Vec<Vote>, BTreeMap<String, u64>) {
    let name = |number: usize| format!("{number:0>MAX_IDENTIFIER_BYTES$}");
    let votes = (0..MAX_VOTES).map(|number| Vote::Empirical {
        member: name(number),
        cohort: name(number % 4),
        recommendation: if number % 8 < 4 {
            Recommendation::Permit
        } else {
            Recommendation::Hold
        },
    });
    let weights = (0..MAX_VOTES).map(|number| (name(number), 3));
    (votes.collect(), weights.collect())
}

fn count(votes: &[Vote], weights: &BTreeMap<String, u64>) -> Result<Reduction, Error> {
    let caps = Caps {
        per_member: 3,
        per_cohort: 64,
    };
    reduce(votes, weights, caps, false)
}

/// Measures it and refuses to let it need too much memory.
fn measured<T>(what: &str, refused: bool, work: impl FnMut() -> T) -> T {
    let (given, cost) = Cost::of(TIMES, work);
    println!(
        "{{\"schema\":\"fa.policy-cost/2\",\"what\":\"{what}\",\"refused\":{refused},{}}}",
        cost.json()
    );
    let (peak, most) = (cost.peak_kib.unwrap(), MOST_KIB[usize::from(refused)]);
    assert!(peak < most, "{what}: {peak} KiB");
    given
}

/// A policy takes its nodes, so every time needs its own copy, made before anything is measured.
fn taken(what: &str, refused: bool, nodes: &[Predicate]) -> Result<Policy, Error> {
    let mut copies = vec![nodes.to_vec(); TIMES + 1];
    measured(what, refused, || Policy::new(1, copies.pop().unwrap()))
}

fn measure(case: usize) {
    let (nodes, world) = largest_policy();
    match case {
        0 => assert!(taken("take the largest policy", false, &nodes).is_ok()),
        1 => {
            let policy = Policy::new(1, nodes).unwrap();
            let action = action();
            let answer = measured("ask the largest policy", false, || {
                policy.evaluate(&action, &world).unwrap()
            });
            assert!(answer.certifiable());
            assert_eq!(answer.witnesses().len(), MAX_REQUIRED_WITNESSES);
        }
        2 => {
            let nodes = with_last(nodes, |children| children.push(*children.last().unwrap()));
            let answer = taken("one edge too many", true, &nodes);
            assert_eq!(answer, Err(Error::Limit));
        }
        3 => {
            let nodes = with_last(nodes, |children| *children.last_mut().unwrap() = usize::MAX);
            let answer = taken("the last edge leads nowhere", true, &nodes);
            assert_eq!(answer, Err(Error::InvalidInput));
        }
        4 => {
            let (votes, weights) = largest_vote();
            let tally = measured("count the most votes", false, || count(&votes, &weights));
            let tally = tally.unwrap();
            assert_eq!((tally.permit_weight, tally.hold_weight), (128, 128));
        }
        5 => {
            let (mut votes, weights) = largest_vote();
            votes[MAX_VOTES - 1] = votes[0].clone();
            let tally = measured("the last vote is a second one", true, || {
                count(&votes, &weights)
            });
            assert_eq!(tally, Err(Error::Duplicate));
        }
        _ => {
            let (mut votes, weights) = largest_vote();
            votes.push(votes[0].clone());
            let tally = measured("one vote too many", true, || count(&votes, &weights));
            assert_eq!(tally, Err(Error::Limit));
        }
    }
}

#[test]
fn the_largest_policy_and_the_largest_vote_have_a_known_cost() {
    for_each_case(
        "the_largest_policy_and_the_largest_vote_have_a_known_cost",
        7,
        measure,
    );
}
