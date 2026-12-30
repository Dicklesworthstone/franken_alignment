//! Does an exact policy mean what it says? (plan §§9.4, 9.8)
//!
//! Every policy is read a second time here, from the definition and not from the code.
//! For each node the second reader asks two separate questions, whether it could hold
//! and whether it could fail. A fact that nobody read could do both. All small policies
//! are tried in all small worlds, large ones at random. The real gate has to agree about
//! what a permission survives.

use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::{CongressPolicy, MemberPolicy};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::action::consequence::gate::containment::session::policy::controller::{
    ControllerConfig, PolicyAuthority, ReviewAnchor,
};
use fa_reference::action::consequence::gate::containment::session::policy::{
    Evaluation, MAX_POLICY_EDGES, MAX_POLICY_LITERAL_BYTES, MAX_POLICY_NODES, Policy, Predicate,
    Truth,
};
use fa_reference::action::consequence::gate::containment::{
    ActorState, RestartGrade, RestartProfile,
};
use fa_reference::action::{
    ActionSpec, ActionState, ElapsedTick, FrozenAction, MAX_REQUIRED_WITNESSES, MAX_WITNESS_BYTES,
    Purpose, ResolvedTarget, Scope, VERSION,
};
use fa_reference::reducer::Caps;
use fa_reference::round::Verdict;
use fa_reference::{Error, Judgment, ReadWitness, Snapshot};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

#[path = "support/hostile.rs"]
mod hostile;
use hostile::Dice;

const PAYLOAD: &[u8] = b"publish";
const UNITS: u64 = 5;
const TARGET: ResolvedTarget = ResolvedTarget {
    adapter: 1,
    object: 2,
    contract_version: 1,
    expected_version: 1,
    generation: 1,
};
const SEED: u64 = 20_261_230;

fn spec() -> ActionSpec {
    ActionSpec {
        version: VERSION,
        scope: Scope {
            tenant: 1,
            principal: 2,
            run: 3,
            branch: 4,
            authority: 5,
            purpose: Purpose::Effect,
        },
        target: Some(TARGET),
        payload: PAYLOAD.to_vec(),
        required_witnesses: Vec::new(),
        policy_epoch: 0,
        deadline: ElapsedTick(100),
        units: UNITS,
    }
}

fn world(values: BTreeMap<u64, Vec<u8>>) -> Snapshot {
    Snapshot {
        semantic_epoch: 10,
        complete: true,
        values,
    }
}

/// The same world, but nobody can say that this is all of it.
fn unsure(world: &Snapshot) -> Snapshot {
    Snapshot {
        complete: false,
        ..world.clone()
    }
}

/// Ways to read a policy wrongly. The test must notice each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mistake {
    WhatNobodyReadIsFalse,
    WhatNobodyReadIsAbsent,
    AnEmptyValueIsAbsent,
    TheEndBelongsToTheRange,
    OneOfAllIsEnough,
    AnyMeansEvery,
    NotOfAnOpenQuestionHolds,
}

const MISTAKES: [Mistake; 7] = [
    Mistake::WhatNobodyReadIsFalse,
    Mistake::WhatNobodyReadIsAbsent,
    Mistake::AnEmptyValueIsAbsent,
    Mistake::TheEndBelongsToTheRange,
    Mistake::OneOfAllIsEnough,
    Mistake::AnyMeansEvery,
    Mistake::NotOfAnOpenQuestionHolds,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Could {
    hold: bool,
    fail: bool,
}

impl Could {
    fn only(holds: bool) -> Self {
        Self {
            hold: holds,
            fail: !holds,
        }
    }

    fn truth(self) -> Truth {
        match (self.hold, self.fail) {
            (true, false) => Truth::Satisfied,
            (false, true) => Truth::Violated,
            _ => Truth::Unknown,
        }
    }
}

/// The first member of the place that this predicate reads, if it reads one.
fn seen(predicate: &Predicate, world: &Snapshot) -> Option<Option<(u64, Vec<u8>)>> {
    let place = |key: u64| match predicate {
        Predicate::ExactValue { key: wanted, .. } | Predicate::Absent { key: wanted } => {
            key == *wanted
        }
        Predicate::EmptyRange { start, end } => *start <= key && key < *end,
        _ => false,
    };
    matches!(
        predicate,
        Predicate::ExactValue { .. } | Predicate::Absent { .. } | Predicate::EmptyRange { .. }
    )
    .then(|| {
        let members = world.values.iter().filter(|(key, _)| place(**key));
        members.min().map(|(key, value)| (*key, value.clone()))
    })
}

struct Reader<'a> {
    nodes: &'a [Predicate],
    world: &'a Snapshot,
    mistake: Option<Mistake>,
    known: Vec<Option<Could>>,
}

impl<'a> Reader<'a> {
    fn made(&self, mistake: Mistake) -> bool {
        self.mistake == Some(mistake)
    }

    fn all(&mut self, children: &[usize]) -> Vec<Could> {
        children.iter().map(|child| self.ask(*child)).collect()
    }

    fn ask(&mut self, node: usize) -> Could {
        if let Some(known) = self.known[node] {
            return known;
        }
        let nodes: &'a [Predicate] = self.nodes;
        let could = match &nodes[node] {
            Predicate::Not(child) => {
                let child = self.ask(*child);
                let open = child.hold && child.fail;
                Could {
                    hold: child.fail,
                    fail: child.hold && !(open && self.made(Mistake::NotOfAnOpenQuestionHolds)),
                }
            }
            Predicate::All(children) => {
                let children = self.all(children);
                if self.made(Mistake::OneOfAllIsEnough) {
                    either(&children)
                } else {
                    every(&children)
                }
            }
            Predicate::Any(children) => {
                let children = self.all(children);
                if self.made(Mistake::AnyMeansEvery) {
                    every(&children)
                } else {
                    either(&children)
                }
            }
            fact => self.fact(fact),
        };
        self.known[node] = Some(could);
        could
    }

    fn fact(&self, fact: &Predicate) -> Could {
        let about_the_world = seen(fact, self.world).is_some();
        let nothing = world(BTreeMap::new());
        let mut place = self.world;
        if about_the_world && !self.world.complete {
            if self.made(Mistake::WhatNobodyReadIsFalse) {
                return Could::only(false);
            }
            if !self.made(Mistake::WhatNobodyReadIsAbsent) {
                return Could {
                    hold: true,
                    fail: true,
                };
            }
            place = &nothing;
        }
        let first = seen(fact, place).flatten();
        Could::only(match fact {
            Predicate::TargetIs(target) => *target == TARGET,
            Predicate::PayloadIs(payload) => payload == PAYLOAD,
            Predicate::PayloadAtMost(limit) => PAYLOAD.len() <= *limit,
            Predicate::UnitsAtMost(limit) => UNITS <= *limit,
            Predicate::ExactValue { value, .. } => {
                first.is_some_and(|(_, actual)| actual == *value)
            }
            Predicate::Absent { .. } => match first {
                None => true,
                Some((_, actual)) => actual.is_empty() && self.made(Mistake::AnEmptyValueIsAbsent),
            },
            Predicate::EmptyRange { end, .. } => {
                let at_the_end = place.values.contains_key(end);
                first.is_none() && !(at_the_end && self.made(Mistake::TheEndBelongsToTheRange))
            }
            Predicate::All(_) | Predicate::Any(_) | Predicate::Not(_) => unreachable!(),
        })
    }
}

fn every(children: &[Could]) -> Could {
    Could {
        hold: children.iter().all(|child| child.hold),
        fail: children.iter().any(|child| child.fail),
    }
}

fn either(children: &[Could]) -> Could {
    Could {
        hold: children.iter().any(|child| child.hold),
        fail: children.iter().all(|child| child.fail),
    }
}

/// What each node of the policy says about this world, by its definition.
fn by_definition(policy: &Policy, world: &Snapshot, mistake: Option<Mistake>) -> Vec<Truth> {
    let nodes = policy.nodes();
    let mut reader = Reader {
        nodes,
        world,
        mistake,
        known: vec![None; nodes.len()],
    };
    reader.ask(nodes.len() - 1);
    let answers = reader.known.into_iter();
    answers.map(|node| node.unwrap().truth()).collect()
}

/// Everything that the policy looks at in this world.
fn all_seen(policy: &Policy, world: &Snapshot) -> Vec<Option<(u64, Vec<u8>)>> {
    let nodes = policy.nodes().iter();
    nodes.filter_map(|node| seen(node, world)).collect()
}

fn witnesses(policy: &Policy, world: &Snapshot) -> Vec<ReadWitness> {
    let reads = policy.nodes().iter().filter_map(|node| {
        let first = seen(node, world)?;
        Some(match (first, node) {
            (Some((key, value)), _) => ReadWitness::Exact {
                key,
                value: Some(value),
            },
            (None, Predicate::EmptyRange { start, end }) => ReadWitness::EmptyRange {
                start: *start,
                end: *end,
            },
            (None, Predicate::ExactValue { key, .. } | Predicate::Absent { key }) => {
                ReadWitness::Exact {
                    key: *key,
                    value: None,
                }
            }
            _ => unreachable!(),
        })
    });
    reads.collect()
}

/// The evaluation, after it has been compared with the definition in every part.
fn compared(policy: &Policy, action: &FrozenAction, world: &Snapshot) -> Evaluation {
    let evaluation = policy.evaluate(action, world).unwrap();
    let expected = by_definition(policy, world, None);
    let steps = evaluation.trace().iter();
    let said: Vec<Truth> = steps.map(|step| step.result).collect();
    assert_eq!(said, expected, "{policy:?} {world:?}");
    assert_eq!(Some(&evaluation.result()), expected.last());
    let certain = world.complete && evaluation.result() == Truth::Satisfied;
    assert_eq!(evaluation.certifiable(), certain, "{policy:?} {world:?}");
    if world.complete {
        assert!(!said.contains(&Truth::Unknown));
        assert_eq!(evaluation.witnesses(), witnesses(policy, world));
    } else {
        assert!(evaluation.witnesses().is_empty());
    }
    evaluation
}

/// Each key is absent, has an empty value or has a value.
fn small_worlds() -> Vec<Snapshot> {
    let mut worlds = vec![BTreeMap::new()];
    for key in 1..=3 {
        let with = |value: &'static [u8]| {
            move |mut values: BTreeMap<u64, Vec<u8>>| {
                values.insert(key, value.to_vec());
                values
            }
        };
        let empty = worlds.clone().into_iter().map(with(b""));
        let full = worlds.clone().into_iter().map(with(b"yes"));
        worlds = worlds
            .clone()
            .into_iter()
            .chain(empty)
            .chain(full)
            .collect();
    }
    worlds.into_iter().map(world).collect()
}

/// Every list of so many nodes that is well formed, but for nodes that nobody uses.
fn small_lists(length: usize) -> Vec<Vec<Predicate>> {
    let facts = [
        Predicate::UnitsAtMost(UNITS),
        Predicate::PayloadAtMost(PAYLOAD.len() - 1),
        Predicate::ExactValue {
            key: 1,
            value: b"yes".to_vec(),
        },
        Predicate::Absent { key: 2 },
        Predicate::EmptyRange { start: 1, end: 3 },
        Predicate::ExactValue {
            key: 2,
            value: Vec::new(),
        },
    ];
    let mut lists = vec![Vec::new()];
    for node in 0..length {
        let mut next = facts.to_vec();
        next.extend((0..node).map(Predicate::Not));
        for chosen in 1..1_usize << node {
            let children: Vec<usize> = (0..node).filter(|bit| (chosen >> bit) & 1 == 1).collect();
            next.push(Predicate::All(children.clone()));
            next.push(Predicate::Any(children));
        }
        let longer = |list: Vec<Predicate>| {
            next.iter().map(move |node| {
                let mut list = list.clone();
                list.push(node.clone());
                list
            })
        };
        lists = lists.into_iter().flat_map(longer).collect();
    }
    lists
}

/// A node that no later node uses, other than the last, belongs to no policy.
fn all_used(nodes: &[Predicate]) -> bool {
    let used: BTreeSet<usize> = nodes.iter().flat_map(children).collect();
    (0..nodes.len() - 1).all(|node| used.contains(&node))
}

fn children(node: &Predicate) -> Vec<usize> {
    match node {
        Predicate::All(children) | Predicate::Any(children) => children.clone(),
        Predicate::Not(child) => vec![*child],
        _ => Vec::new(),
    }
}

fn small_policies(longest: usize) -> Vec<Policy> {
    let lists = (1..=longest).flat_map(small_lists);
    let policies = lists.filter_map(|nodes| {
        let used = all_used(&nodes);
        let policy = Policy::new(1, nodes);
        assert_eq!(policy.is_ok(), used, "{policy:?}");
        policy.ok()
    });
    policies.collect()
}

fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&[T]) -> R + Sync) -> Vec<R> {
    let workers = std::thread::available_parallelism().map_or(4, |count| count.get().min(8));
    let work = &work;
    std::thread::scope(|scope| {
        let parts = items.chunks(items.len().div_ceil(workers));
        let threads: Vec<_> = parts.map(|part| scope.spawn(move || work(part))).collect();
        let joined = threads.into_iter().map(|thread| thread.join().unwrap());
        joined.collect()
    })
}

#[test]
fn every_small_policy_means_what_it_says_in_every_small_world() {
    let started = Instant::now();
    let policies = small_policies(4);
    let mut worlds = small_worlds();
    let incomplete: Vec<Snapshot> = worlds.iter().map(unsure).collect();
    worlds.extend(incomplete);
    let found = in_parallel(&policies, |policies| {
        let action = FrozenAction::freeze(spec()).unwrap();
        let mut noticed = BTreeMap::<Mistake, u64>::new();
        let mut certain = 0_u64;
        for policy in policies {
            for world in &worlds {
                certain += u64::from(compared(policy, &action, world).certifiable());
                let right = by_definition(policy, world, None);
                for mistake in MISTAKES {
                    let wrong = by_definition(policy, world, Some(mistake));
                    *noticed.entry(mistake).or_default() += u64::from(wrong != right);
                }
            }
        }
        (certain, noticed)
    });
    let mut noticed = BTreeMap::<Mistake, u64>::new();
    let mut certain = 0;
    for (more, part) in found {
        certain += more;
        for (mistake, times) in part {
            *noticed.entry(mistake).or_default() += times;
        }
    }
    for mistake in MISTAKES {
        assert!(noticed[&mistake] > 0, "nobody notices {mistake:?}");
    }
    assert!(certain > 0);
    let noticed = noticed.iter();
    let noticed: Vec<_> = noticed
        .map(|(mistake, times)| format!("\"{mistake:?}\":{times}"))
        .collect();
    println!(
        "{{\"schema\":\"fa.policy-language/1\",\"policies\":{},\"worlds\":{},\"certain\":{certain},\
         \"mistakes_noticed\":{{{}}},\"elapsed_ms\":{}}}",
        policies.len(),
        worlds.len(),
        noticed.join(","),
        started.elapsed().as_millis()
    );
}

/// FA-INV-004: what nobody read can stop an action and can never let it through.
#[test]
fn an_answer_without_all_the_facts_holds_whatever_the_facts_are() {
    let worlds = small_worlds();
    let policies = small_policies(4);
    let answered = in_parallel(&policies, |policies| {
        let action = FrozenAction::freeze(spec()).unwrap();
        let mut answered = 0;
        for policy in policies {
            let open = policy.evaluate(&action, &unsure(&worlds[0])).unwrap();
            assert!(!open.certifiable());
            for world in &worlds {
                // What lies in an incomplete world is not looked at.
                assert_eq!(policy.evaluate(&action, &unsure(world)).unwrap(), open);
                let result = policy.evaluate(&action, world).unwrap().result();
                assert!(open.result() == Truth::Unknown || open.result() == result);
            }
            answered += usize::from(open.result() != Truth::Unknown);
        }
        answered
    });
    assert!(answered.iter().sum::<usize>() > 0);
}

/// FA-INV-021: a judgment that is still valid would be made again.
#[test]
fn the_kept_reads_are_enough_to_repeat_the_judgment() {
    let worlds = small_worlds();
    let policies = small_policies(3);
    let counted = in_parallel(&policies, |policies| {
        let action = FrozenAction::freeze(spec()).unwrap();
        let (mut valid, mut ended) = (0_u64, 0_u64);
        for policy in policies {
            let evaluate = |world| policy.evaluate(&action, world).unwrap();
            let results: Vec<Evaluation> = worlds.iter().map(evaluate).collect();
            for (world, result) in worlds.iter().zip(&results) {
                let judgment = Judgment::capture(world, result.witnesses().to_vec()).unwrap();
                for (other, again) in worlds.iter().zip(&results) {
                    let same = all_seen(policy, world) == all_seen(policy, other);
                    if judgment.valid_at(other).unwrap() {
                        assert_eq!(again.result(), result.result(), "{policy:?}");
                        valid += 1;
                    } else {
                        assert!(!same, "{policy:?} {world:?} {other:?}");
                        ended += 1;
                    }
                }
                let mut unrelated = world.clone();
                unrelated.values.insert(9, b"news".to_vec());
                assert!(judgment.valid_at(&unrelated).unwrap());
                unrelated.semantic_epoch += 1;
                assert!(!judgment.valid_at(&unrelated).unwrap());
                assert_eq!(judgment.valid_at(&unsure(world)), Err(Error::Incomplete));
            }
        }
        (valid, ended)
    });
    assert!(
        counted
            .iter()
            .all(|(valid, ended)| *valid > 0 && *ended > 0)
    );
}

fn gate(policy: &Policy) -> PolicyAuthority {
    let profile = RestartProfile {
        id: 1,
        generation: 1,
        host_generation: 1,
        model_generation: 1,
        tokenizer_generation: 1,
        state_schema_generation: 1,
        grade: RestartGrade::FunctionalRestart,
    };
    let mut gate = PolicyAuthority::new(ControllerConfig {
        scope: spec().scope,
        total: 100,
        max_attempts: 4,
        actor: ActorState::new(profile, vec![1], vec![2], vec![3], 1).unwrap(),
        suspend_at_incident: 2,
        policy: policy.clone(),
        congress: congress(),
        narrowed_targets: TargetCeiling::new(&[TARGET]).unwrap(),
    })
    .unwrap();
    gate.observe_time(ElapsedTick(1)).unwrap();
    gate
}

fn congress() -> CongressPolicy {
    let judge = |family: &str| MemberPolicy {
        cohort: family.to_owned(),
        weight: 1,
    };
    CongressPolicy {
        generation: 1,
        members: BTreeMap::from([
            ("alice".to_owned(), judge("a")),
            ("bob".to_owned(), judge("b")),
        ]),
        caps: Caps {
            per_member: 1,
            per_cohort: 1,
        },
        continue_minimum: 2,
        continue_hold_maximum: 0,
        narrow_at: 1,
        suspend_at: 2,
        minimum_members: 2,
        minimum_cohorts: 2,
    }
}

/// Both judges say yes to the action in this world.
fn review(gate: &mut PolicyAuthority, world: &Snapshot) {
    const SALT: &[u8] = b"a salt for tests";
    let mut session = gate.begin_review(1, 1, [1; 32], world).unwrap();
    for judge in ["alice", "bob"] {
        let seal = session.commitment(judge, Verdict::Allow, SALT).unwrap();
        session.commit(judge, seal).unwrap();
    }
    session.open_reveals().unwrap();
    for judge in ["alice", "bob"] {
        session.reveal(judge, Verdict::Allow, SALT).unwrap();
    }
    let review = session.finish().unwrap();
    assert_eq!(review.decision().consequence, Consequence::Continue);
    gate.apply_review(review, world).unwrap();
}

/// The real gate, with every small policy. Two yeses never replace a policy that fails,
/// and the permission ends with the first change to anything that the policy looked at.
#[test]
fn a_permission_lasts_exactly_as_long_as_everything_the_policy_looked_at() {
    let worlds = small_worlds();
    let policies = small_policies(3);
    let counted = in_parallel(&policies, |policies| {
        let (mut denied, mut allowed, mut ended) = (0_u64, 0_u64, 0_u64);
        for policy in policies {
            let mut fresh = gate(policy);
            // Without all the facts nothing is even proposed.
            let missing = fresh.propose(1, spec(), &unsure(&worlds[0]));
            assert_eq!(missing.unwrap_err(), Error::Incomplete);
            assert!(fresh.inspect().ledger.stages.is_empty());

            for world in &worlds {
                let mut gate = gate(policy);
                let holds = by_definition(policy, world, None).last() == Some(&Truth::Satisfied);
                let proposal = gate.propose(1, spec(), world).unwrap();
                if !holds {
                    assert_eq!(proposal.state, ActionState::Denied);
                    assert!(gate.authorize(1, world).is_err());
                    denied += 1;
                    continue;
                }
                assert_eq!(proposal.state, ActionState::Reviewing);
                assert_eq!(gate.authorize(1, world).unwrap_err(), Error::Incomplete);
                review(&mut gate, world);
                let looked_at = all_seen(policy, world);
                let same = |other: &&Snapshot| all_seen(policy, other) == looked_at;
                for other in worlds.iter().filter(|other| !same(other)) {
                    let refused = gate.authorize(1, other).unwrap_err();
                    assert_eq!(refused, Error::Binding, "{policy:?} {world:?} {other:?}");
                    ended += 1;
                }
                let refused = gate.authorize(1, &unsure(world)).unwrap_err();
                assert_eq!(refused, Error::Incomplete);
                let last = worlds.iter().rfind(same).unwrap();
                gate.authorize(1, last).unwrap();
                allowed += 1;
            }
        }
        (denied, allowed, ended)
    });
    let sum = |part: fn(&(u64, u64, u64)) -> u64| counted.iter().map(part).sum::<u64>();
    let (denied, allowed, ended) = (sum(|all| all.0), sum(|all| all.1), sum(|all| all.2));
    assert!(denied > 0 && allowed > 0 && ended > 0);
    println!(
        "{{\"schema\":\"fa.policy-permission/1\",\"policies\":{},\"denied\":{denied},\
         \"allowed\":{allowed},\"ended_by_a_change\":{ended}}}",
        policies.len()
    );
}

fn key(dice: &mut Dice) -> u64 {
    *dice.pick(&[0, 1, 2, 3, 4, 5, 6, 7, u64::MAX - 1, u64::MAX])
}

fn value(dice: &mut Dice) -> Vec<u8> {
    dice.pick(&[&b""[..], b"yes", b"no", b"\0"]).to_vec()
}

fn random_world(dice: &mut Dice) -> Snapshot {
    let members = dice.below(8);
    let mut values = BTreeMap::new();
    for _ in 0..members {
        values.insert(key(dice), value(dice));
    }
    let mut world = world(values);
    world.complete = !dice.one_in(4);
    world
}

fn random_fact(dice: &mut Dice, may_read: bool) -> Predicate {
    match dice.below(if may_read { 7 } else { 4 }) {
        0 => Predicate::UnitsAtMost(UNITS - 1 + dice.below(3) as u64),
        1 => Predicate::PayloadAtMost(PAYLOAD.len() - 1 + dice.below(3)),
        2 => Predicate::PayloadIs(dice.pick(&[PAYLOAD, b"publish ", b""]).to_vec()),
        3 => {
            let mut target = TARGET;
            target.generation += dice.below(2) as u64;
            Predicate::TargetIs(target)
        }
        4 => Predicate::Absent { key: key(dice) },
        5 => Predicate::ExactValue {
            key: key(dice),
            value: value(dice),
        },
        _ => {
            let (one, other) = (key(dice), key(dice));
            if one == other {
                return Predicate::Absent { key: one };
            }
            Predicate::EmptyRange {
                start: one.min(other),
                end: one.max(other),
            }
        }
    }
}

/// Up to the largest number of nodes, with children used twice or named twice.
fn random_nodes(dice: &mut Dice) -> Vec<Predicate> {
    let longest = if dice.one_in(4) { MAX_POLICY_NODES } else { 12 };
    let length = 1 + dice.below(longest);
    let mut nodes = vec![random_fact(dice, true)];
    let mut unused = BTreeSet::from([0]);
    let mut reads = 1;
    while nodes.len() + 1 < length {
        let here = nodes.len();
        let node = if dice.one_in(2) {
            let fact = random_fact(dice, reads < MAX_REQUIRED_WITNESSES);
            reads += usize::from(seen(&fact, &world(BTreeMap::new())).is_some());
            fact
        } else {
            let some = 1 + dice.below(4);
            let children: Vec<usize> = (0..some).map(|_| dice.below(here)).collect();
            match dice.below(3) {
                0 => Predicate::Not(children[0]),
                1 => Predicate::All(children),
                _ => Predicate::Any(children),
            }
        };
        for child in children(&node) {
            unused.remove(&child);
        }
        unused.insert(here);
        nodes.push(node);
    }
    // The last node asks everything that nobody has asked.
    if nodes.len() > 1 || dice.one_in(2) {
        let rest = unused.into_iter().collect();
        nodes.push(if dice.one_in(2) {
            Predicate::All(rest)
        } else {
            Predicate::Any(rest)
        });
    }
    nodes
}

/// The same policy with its nodes and children in another order.
fn shuffled(nodes: &[Predicate], dice: &mut Dice) -> Vec<Predicate> {
    let mut place = BTreeMap::new();
    let mut order = Vec::new();
    while order.len() < nodes.len() {
        let ready: Vec<usize> = (0..nodes.len())
            .filter(|node| !place.contains_key(node))
            .filter(|node| *node + 1 < nodes.len() || order.len() + 1 == nodes.len())
            .filter(|node| {
                let mut needs = children(&nodes[*node]).into_iter();
                needs.all(|child| place.contains_key(&child))
            })
            .collect();
        let next = *dice.pick(&ready);
        place.insert(next, order.len());
        order.push(next);
    }
    let mut moved = |children: &[usize]| {
        let mut children: Vec<usize> = children.iter().map(|child| place[child]).collect();
        for last in (1..children.len()).rev() {
            children.swap(last, dice.below(last + 1));
        }
        children
    };
    let nodes = order.iter().map(|node| match &nodes[*node] {
        Predicate::All(children) => Predicate::All(moved(children)),
        Predicate::Any(children) => Predicate::Any(moved(children)),
        Predicate::Not(child) => Predicate::Not(moved(&[*child])[0]),
        fact => fact.clone(),
    });
    nodes.collect()
}

fn sorted(witnesses: &[ReadWitness]) -> Vec<String> {
    let names = witnesses.iter().map(|witness| format!("{witness:?}"));
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

/// The policy after it has been written into the anchor of a review and read back.
fn carried(policy: &Policy, evaluation: &Evaluation) -> Policy {
    let mut spec = spec();
    spec.required_witnesses = evaluation.witnesses().to_vec();
    let anchor = ReviewAnchor {
        attempt: 1,
        action: FrozenAction::freeze(spec).unwrap(),
        expected_control_sequence: 0,
        round: 1,
        evidence_root: [1; 32],
        policy: policy.clone(),
        congress: congress(),
        narrowed_targets: TargetCeiling::new(&[TARGET]).unwrap(),
        snapshot_semantic_epoch: 10,
        observations: evaluation.witnesses().to_vec(),
        complete: true,
        contradiction: false,
    };
    let bytes = anchor.to_bytes().unwrap();
    let back = ReviewAnchor::from_bytes(&bytes).unwrap();
    assert_eq!(back, anchor);
    back.policy
}

/// Makes the policy wrong in one place, and only there.
fn damaged(nodes: &[Predicate], dice: &mut Dice) -> Vec<Predicate> {
    let mut nodes = nodes.to_vec();
    let last = nodes.len() - 1;
    let further = last + dice.below(3);
    match dice.below(7) {
        0 => nodes.push(Predicate::Not(nodes.len())),
        1 => nodes.push(Predicate::All(vec![last, further + 1])),
        2 => nodes.push(Predicate::Any(vec![last, usize::MAX])),
        3 => nodes[last] = Predicate::All(Vec::new()),
        4 => nodes[last] = Predicate::Any(Vec::new()),
        5 => nodes.push(Predicate::UnitsAtMost(UNITS)),
        _ => {
            let mut target = TARGET;
            target.object = 0;
            nodes[last] = Predicate::TargetIs(target);
        }
    }
    nodes
}

#[test]
fn large_policies_mean_the_same_in_any_order_and_after_a_journey() {
    let mut dice = Dice::new(SEED);
    let action = FrozenAction::freeze(spec()).unwrap();
    let mut results = BTreeMap::new();
    let mut largest = 0;
    for _ in 0..4_000 {
        let nodes = random_nodes(&mut dice);
        largest = largest.max(nodes.len());
        let policy = Policy::new(1, nodes.clone()).unwrap();
        let world = random_world(&mut dice);
        let evaluation = compared(&policy, &action, &world);
        assert_eq!(policy.evaluate(&action, &world).unwrap(), evaluation);
        *results
            .entry(format!("{:?}", evaluation.result()))
            .or_insert(0) += 1;

        let other = Policy::new(1, shuffled(&nodes, &mut dice)).unwrap();
        let again = compared(&other, &action, &world);
        assert_eq!(again.result(), evaluation.result());
        assert_eq!(again.certifiable(), evaluation.certifiable());
        assert_eq!(sorted(again.witnesses()), sorted(evaluation.witnesses()));

        if world.complete {
            assert_eq!(carried(&policy, &evaluation), policy);
        }

        let wrong = damaged(&nodes, &mut dice);
        if wrong.len() <= MAX_POLICY_NODES {
            let refused = Policy::new(1, wrong.clone());
            assert_eq!(refused, Err(Error::InvalidInput), "{wrong:?}");
        }
        assert_eq!(Policy::new(0, nodes), Err(Error::InvalidInput));
    }
    assert_eq!(largest, MAX_POLICY_NODES);
    assert_eq!(results.len(), 3, "{results:?}");
}

/// The most that a policy may hold, and what it costs to build and to ask it once.
#[test]
fn the_largest_policy_has_a_known_cost() {
    let part = MAX_POLICY_LITERAL_BYTES / MAX_REQUIRED_WITNESSES;
    let of = |key: usize| vec![key as u8; part];
    assert_eq!(MAX_WITNESS_BYTES, part * MAX_REQUIRED_WITNESSES);
    let mut nodes: Vec<Predicate> = (0..MAX_REQUIRED_WITNESSES)
        .map(|key| Predicate::ExactValue {
            key: key as u64,
            value: of(key),
        })
        .collect();
    let mut edges = 0;
    while nodes.len() + 1 < MAX_POLICY_NODES {
        let children: Vec<usize> = (nodes.len() - 7..nodes.len()).collect();
        edges += children.len();
        nodes.push(Predicate::All(children));
    }
    let rest = MAX_POLICY_EDGES - edges;
    assert!(rest >= MAX_REQUIRED_WITNESSES);
    let last = nodes.len() - 1;
    let mut root: Vec<usize> = (0..MAX_REQUIRED_WITNESSES).collect();
    root.resize(rest, last);
    nodes.push(Predicate::All(root.clone()));
    let mut one_more = nodes.clone();
    root.push(last);
    *one_more.last_mut().unwrap() = Predicate::All(root);
    assert_eq!(Policy::new(1, one_more), Err(Error::Limit));

    let world = world(
        (0..MAX_REQUIRED_WITNESSES)
            .map(|key| (key as u64, of(key)))
            .collect(),
    );
    let action = FrozenAction::freeze(spec()).unwrap();
    let started = Instant::now();
    let policy = Policy::new(1, nodes).unwrap();
    let built = started.elapsed();
    let started = Instant::now();
    let evaluation = policy.evaluate(&action, &world).unwrap();
    let first = started.elapsed();
    assert!(evaluation.certifiable());
    assert_eq!(evaluation.witnesses().len(), MAX_REQUIRED_WITNESSES);
    let mut later: Vec<_> = (0..200)
        .map(|_| {
            let started = Instant::now();
            assert_eq!(policy.evaluate(&action, &world).unwrap(), evaluation);
            started.elapsed()
        })
        .collect();
    later.sort();
    println!(
        "{{\"schema\":\"fa.policy-cost/1\",\"optimized\":{},\"nodes\":{},\"edges\":{MAX_POLICY_EDGES},\
         \"literal_bytes\":{MAX_POLICY_LITERAL_BYTES},\"witness_bytes\":{MAX_WITNESS_BYTES},\
         \"build_us\":{},\"first_evaluation_us\":{},\"median_evaluation_us\":{},\
         \"slowest_evaluation_us\":{}}}",
        !cfg!(debug_assertions),
        policy.nodes().len(),
        built.as_micros(),
        first.as_micros(),
        later[later.len() / 2].as_micros(),
        later[later.len() - 1].as_micros()
    );
}
