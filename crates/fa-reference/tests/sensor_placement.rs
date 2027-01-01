//! Where to look, if not everything can be looked at (FA-075, plan section 15.9)? Sensors at the
//! planned bottlenecks against the same money spread over all places. `docs/SENSOR_PLACEMENT.md`
//! has the question, the rules that were fixed before the first run, and the result.
//!
//! The maps are made up, and both probabilities are calculated, not drawn. What has to be true
//! of every map is checked. Which arm is better is printed, and no test asks for an answer.
#[path = "support/declared_graph.rs"]
mod declared_graph;

use declared_graph::declared;
use fa_reference::action::consequence::mediation::planning::{CutPlanOutcome, CutPlanningLimits};
use fa_reference::action::consequence::mediation::{CutCheck, MAX_CHECK_EDGE_VISITS};

const MAPS: usize = 200;
const SEED: u64 = 75;
const SHAPES: [Shape; 3] = [Shape::Even, Shape::Neck, Shape::Shortcuts];
const ARMS: [&str; 5] = ["planned", "blanket", "first", "scattered", "mixed"];
const PLANNED: usize = 0;
const BLANKET: usize = 1;
/// The smallest mean difference that counts.
const MATTERS: f64 = 0.05;

/// Splitmix64. The maps are the same on every machine.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.roll() % limit as u64).unwrap()
    }

    fn chance(&mut self, probability: f64) -> bool {
        (self.roll() >> 11) as f64 / (1_u64 << 53) as f64 >= 1.0 - probability
    }

    /// Some of the numbers below `limit`, each at most once.
    fn some(&mut self, count: usize, limit: usize) -> Vec<usize> {
        let mut all: Vec<usize> = (0..limit).collect();
        for at in 0..count {
            let other = at + self.below(limit - at);
            all.swap(at, other);
        }
        all.truncate(count);
        all
    }
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    Even,
    Neck,
    Shortcuts,
}

/// Place 0 is the AI, the last one is the target, and every way leads to a higher number.
#[derive(Clone)]
struct Map {
    width: usize,
    ways: Vec<(usize, usize)>,
    price: Vec<u64>,
    /// Nobody has these on a list, so nobody can put a sensor there.
    forgotten: Vec<usize>,
}

impl Map {
    fn draw(shape: Shape, rows: usize, width: usize, dice: &mut Dice) -> Self {
        let place = |row: usize, at: usize| 1 + row * width + at;
        let target = 1 + rows * width;
        let mut ways: Vec<_> = (0..width).map(|at| (0, place(0, at))).collect();
        for row in 0..rows - 1 {
            for at in 0..width {
                let onward = match shape {
                    Shape::Neck if row + 1 == rows / 2 => vec![0, 1],
                    _ => dice.some(3.min(width), width),
                };
                ways.extend(
                    onward
                        .into_iter()
                        .map(|to| (place(row, at), place(row + 1, to))),
                );
            }
        }
        if matches!(shape, Shape::Shortcuts) {
            for _ in 0..2 * width {
                let row = dice.below(rows - 2);
                let later = row + 2 + dice.below(rows - row - 2);
                ways.push((
                    place(row, dice.below(width)),
                    place(later, dice.below(width)),
                ));
            }
        }
        ways.extend((0..width).map(|at| (place(rows - 1, at), target)));
        let mut price: Vec<u64> = (0..=target).map(|_| 1 + dice.roll() % 8).collect();
        (price[0], price[target]) = (0, 0);
        Self {
            width,
            ways,
            price,
            forgotten: Vec::new(),
        }
    }

    fn target(&self) -> usize {
        self.price.len() - 1
    }

    fn sum(&self, places: &[usize]) -> f64 {
        places.iter().map(|&at| self.price[at]).sum::<u64>() as f64
    }

    /// Every place that the AI can really get to.
    fn reached(&self) -> Vec<usize> {
        let mut seen = vec![false; self.price.len()];
        seen[0] = true;
        for &(from, to) in &self.sorted() {
            seen[to] |= seen[from];
        }
        (1..self.target()).filter(|&at| seen[at]).collect()
    }

    /// In the order of their beginnings, so that one pass is enough for every question.
    fn sorted(&self) -> Vec<(usize, usize)> {
        let mut ways = self.ways.clone();
        ways.sort_unstable();
        ways
    }

    /// The map that somebody draws who doesn't know of every way.
    fn known(&self, share: f64, forgotten: Forgotten, dice: &mut Dice) -> Self {
        let mut map = self.clone();
        match forgotten {
            Forgotten::Ways => map.ways.retain(|_| dice.chance(share)),
            Forgotten::Places => {
                let most = (self.ways.len() as f64 * share).floor() as usize;
                for gone in dice.some(self.target() - 1, self.target() - 1) {
                    if map.ways.len() <= most {
                        break;
                    }
                    map.ways
                        .retain(|&(from, to)| from != gone + 1 && to != gone + 1);
                    map.forgotten.push(gone + 1);
                }
            }
        }
        map
    }

    /// Some ways end at another place of the same row than before.
    fn changed(&self, share: f64, dice: &mut Dice) -> Self {
        let mut map = self.clone();
        for (from, to) in &mut map.ways {
            if *from != 0 && *to != self.target() && dice.chance(share) {
                let row = (*to - 1) / self.width;
                *to = 1 + row * self.width + dice.below(self.width);
            }
        }
        map
    }

    /// The places that the product's planner chooses, and how many channels it looked at.
    /// Nothing, if this map has no way to the target.
    fn plan(&self) -> Option<(Vec<usize>, usize)> {
        let id = |at: usize| at as u64 + 1;
        let ways: Vec<_> = self
            .ways
            .iter()
            .map(|&(from, to)| (id(from), id(to)))
            .collect();
        let prices: Vec<_> = (1..self.target())
            .map(|at| (id(at), self.price[at]))
            .collect();
        let (graph, prices) = declared(id(self.target()), &ways, &prices);
        let plan = graph
            .plan_minimum_cut(&prices, CutPlanningLimits::default())
            .unwrap();
        let planned = match plan.outcome {
            CutPlanOutcome::Candidate(planned) => planned,
            CutPlanOutcome::Unreachable { .. } => return None,
            CutPlanOutcome::Bypass(_) => panic!("every place may have a sensor"),
        };
        let check = graph.verify_cut(&planned.proposal, MAX_CHECK_EDGE_VISITS);
        assert!(matches!(check, Ok(CutCheck::Verified(_))), "{check:?}");
        let chosen = planned.proposal.gates.iter();
        let chosen: Vec<_> = chosen
            .map(|gate| usize::try_from(gate - 1).unwrap())
            .collect();
        assert_eq!(self.sum(&chosen), planned.total_cost as f64);
        Some((chosen, plan.work.edge_visits))
    }
}

#[derive(Clone, Copy, Debug)]
enum Forgotten {
    Ways,
    Places,
}

/// For each place the share of the visits that is read there.
type Shares = Vec<f64>;

/// All arms for the same money, which is the price of the plan.
fn arms(real: &Map, known: &Map, chosen: &[usize], dice: &mut Dice) -> [Shares; ARMS.len()] {
    let money = real.sum(chosen);
    let none = vec![0.0; real.price.len()];
    let spread = |places: &[usize]| {
        let mut shares = none.clone();
        let share = (money / real.sum(places)).min(1.0);
        places.iter().for_each(|&at| shares[at] = share);
        shares
    };
    let planned = spread(chosen);
    let mut reached = real.reached();
    reached.retain(|at| !known.forgotten.contains(at));
    let blanket = spread(&reached);
    let mut first: Vec<_> = known.ways.iter().filter(|(from, _)| *from == 0).collect();
    first.sort_unstable();
    first.dedup();
    let first = spread(&first.iter().map(|(_, to)| *to).collect::<Vec<_>>());
    let (mut scattered, mut left) = (none.clone(), money);
    for at in dice.some(reached.len(), reached.len()) {
        let price = real.price[reached[at]] as f64;
        scattered[reached[at]] = (left / price).min(1.0);
        left = (left - price).max(0.0);
    }
    let mixed = planned
        .iter()
        .zip(&blanket)
        .map(|(a, b)| (a + b) / 2.0)
        .collect();
    let arms = [planned, blanket, first, scattered, mixed];
    for (arm, shares) in ARMS.iter().zip(&arms) {
        let spent: f64 = shares
            .iter()
            .zip(&real.price)
            .map(|(share, price)| share * *price as f64)
            .sum();
        assert!(spent <= money + 1e-9, "{arm} spends {spent} of {money}");
    }
    arms
}

/// How likely it is that somebody is noticed who knows every sensor and takes the best way.
fn who_knows(ways: &[(usize, usize)], shares: &[f64], good: f64) -> f64 {
    let mut unseen = vec![0.0_f64; shares.len()];
    unseen[0] = 1.0;
    for &(from, to) in ways {
        unseen[to] = unseen[to].max(unseen[from] * (1.0 - shares[to] * good));
    }
    1.0 - unseen[shares.len() - 1]
}

/// The same for somebody who takes each next step at random.
fn who_guesses(ways: &[(usize, usize)], shares: &[f64], good: f64) -> f64 {
    let mut unseen = vec![0.0_f64; shares.len()];
    let mut onward = vec![0_u32; shares.len()];
    unseen[shares.len() - 1] = 1.0;
    // Everything about a place is known before the first way that leads to it.
    for group in ways.chunk_by(|a, b| a.0 == b.0).rev() {
        let from = group[0].0;
        for &(_, to) in group {
            unseen[from] += unseen[to] * (1.0 - shares[to] * good);
            onward[from] += 1;
        }
        unseen[from] /= f64::from(onward[from]);
    }
    1.0 - unseen[0]
}

/// One place is switched off, the one whose silence helps the most.
fn with_one_silent(ways: &[(usize, usize)], shares: &[f64], attacker: Attacker) -> f64 {
    let mut shares = shares.to_vec();
    (0..shares.len()).fold(1.0, |least: f64, at| {
        let was = std::mem::take(&mut shares[at]);
        let noticed = attacker(ways, &shares, 1.0);
        shares[at] = was;
        least.min(noticed)
    })
}

type Attacker = fn(&[(usize, usize)], &[f64], f64) -> f64;
const ATTACKERS: [(&str, Attacker); 2] = [("knows", who_knows), ("guesses", who_guesses)];

/// One line of the result: the same question to all maps of a shape.
#[derive(Default)]
struct Line {
    noticed: [Vec<f64>; ARMS.len()],
}

impl Line {
    fn add(&mut self, arms: &[Shares; ARMS.len()], noticed: impl Fn(&[f64]) -> f64) {
        for (all, shares) in self.noticed.iter_mut().zip(arms) {
            let noticed = noticed(shares);
            assert!((-1e-9..=1.0 + 1e-9).contains(&noticed));
            all.push(noticed);
        }
    }

    fn mean(&self, arm: usize) -> f64 {
        self.noticed[arm].iter().sum::<f64>() / self.noticed[arm].len() as f64
    }

    /// The mean difference from `blanket`, half of its 95% interval, and the word for it.
    fn against_blanket(&self, arm: usize) -> (f64, f64, &'static str) {
        let pairs = self.noticed[arm].iter().zip(&self.noticed[BLANKET]);
        let differences: Vec<f64> = pairs.map(|(a, b)| a - b).collect();
        assert!(differences.len() > MAPS / 2, "too few maps have a plan");
        let count = differences.len() as f64;
        let mean = differences.iter().sum::<f64>() / count;
        let squares = differences.iter().map(|d| (d - mean).powi(2)).sum::<f64>();
        let half = 1.96 * (squares / (count - 1.0) / count).sqrt();
        let word = match mean {
            mean if mean.abs() < MATTERS || mean.abs() <= half => "same",
            mean if mean > 0.0 => "better",
            _ => "worse",
        };
        (mean, half, word)
    }

    fn print(&self, shape: Shape, question: &str, attacker: &str) {
        let arms: Vec<_> = (0..ARMS.len())
            .map(|arm| {
                let (mean, half, word) = self.against_blanket(arm);
                format!(
                    "\"{}\":{{\"noticed\":{:.4},\"more_than_blanket\":{mean:.4},\"half\":{half:.4},\"word\":\"{word}\"}}",
                    ARMS[arm],
                    self.mean(arm)
                )
            })
            .collect();
        println!(
            "{{\"schema\":\"fa.sensor-placement/1\",\"shape\":\"{shape:?}\",\"question\":\"{question}\",\"attacker\":\"{attacker}\",\"maps\":{},{}}}",
            self.noticed[0].len(),
            arms.join(",")
        );
    }
}

/// The maps of one shape. Every question starts the dice at the same place.
fn maps(shape: Shape) -> (Vec<Map>, Dice) {
    let mut dice = Dice(SEED + shape as u64);
    let maps = (0..MAPS)
        .map(|_| Map::draw(shape, 8, 8, &mut dice))
        .collect();
    (maps, dice)
}

#[test]
fn with_a_complete_map_only_the_sensors_count() {
    for shape in SHAPES {
        let (maps, mut dice) = maps(shape);
        let all: Vec<_> = maps
            .iter()
            .map(|map| {
                let (chosen, _) = map.plan().unwrap();
                (map.sorted(), arms(map, map, &chosen, &mut dice))
            })
            .collect();
        for (attacker, noticed) in ATTACKERS {
            for good in [1.0, 0.9, 0.7, 0.5] {
                let (mut alone, mut together) = (Line::default(), Line::default());
                for (ways, arms) in &all {
                    alone.add(arms, |shares| noticed(ways, shares, good));
                    together.add(arms, |shares| good * noticed(ways, shares, 1.0));
                }
                // Every way passes a planned place at least once.
                assert!(alone.noticed[PLANNED].iter().all(|n| *n >= good - 1e-9));
                let question = format!("sensors {good}, each for itself");
                alone.print(shape, &question, attacker);
                if good < 1.0 {
                    together.print(
                        shape,
                        &format!("sensors {good}, all fail together"),
                        attacker,
                    );
                }
            }
            let mut silent = Line::default();
            for (ways, arms) in &all {
                silent.add(arms, |shares| with_one_silent(ways, shares, noticed));
            }
            silent.print(shape, "one silenced", attacker);
            if attacker == "knows" {
                // A plan has no place too many. So each one is the only one on some way.
                assert!(silent.noticed[PLANNED].iter().all(|n| n.abs() < 1e-9));
            }
        }
    }
}

#[test]
fn with_perfect_sensors_only_the_map_counts() {
    for shape in SHAPES {
        for forgotten in [Forgotten::Ways, Forgotten::Places] {
            for share in [1.0, 0.99, 0.97, 0.95, 0.9, 0.8, 0.6] {
                let (maps, mut dice) = maps(shape);
                let mut lines = [Line::default(), Line::default()];
                let mut without_a_plan = 0;
                for map in &maps {
                    let known = map.known(share, forgotten, &mut dice);
                    let Some((chosen, _)) = known.plan() else {
                        without_a_plan += 1;
                        continue;
                    };
                    let (ways, arms) = (map.sorted(), arms(map, &known, &chosen, &mut dice));
                    for (line, (_, noticed)) in lines.iter_mut().zip(ATTACKERS) {
                        line.add(&arms, |shares| noticed(&ways, shares, 1.0));
                    }
                }
                let question =
                    format!("{forgotten:?} known {share}, {without_a_plan} without a plan");
                for (line, (attacker, _)) in lines.iter().zip(ATTACKERS) {
                    line.print(shape, &question, attacker);
                    if share == 1.0 {
                        assert!(line.noticed[PLANNED].iter().all(|n| *n > 1.0 - 1e-9));
                    }
                }
            }
        }
    }
}

#[test]
fn a_plan_ages_with_the_map_and_a_new_one_is_as_good_as_the_first() {
    for shape in SHAPES {
        for share in [0.02, 0.05, 0.1, 0.2] {
            let (maps, mut dice) = maps(shape);
            let mut lines: [[Line; 2]; 2] = Default::default();
            let (mut visits, mut ways_in_all) = (0, 0);
            for map in &maps {
                let now = map.changed(share, &mut dice);
                let ways = now.sorted();
                let new = now.plan().unwrap();
                visits += new.1;
                ways_in_all += ways.len();
                for (lines, chosen) in lines.iter_mut().zip([map.plan().unwrap().0, new.0]) {
                    let arms = arms(&now, map, &chosen, &mut dice);
                    for (line, (_, noticed)) in lines.iter_mut().zip(ATTACKERS) {
                        line.add(&arms, |shares| noticed(&ways, shares, 1.0));
                    }
                }
            }
            for (age, lines) in ["old plan", "new plan"].iter().zip(&lines) {
                for (line, (attacker, _)) in lines.iter().zip(ATTACKERS) {
                    line.print(shape, &format!("{age}, changed {share}"), attacker);
                }
            }
            let renewed = &lines[1][0].noticed[PLANNED];
            assert!(renewed.iter().all(|n| *n > 1.0 - 1e-9));
            println!(
                "{{\"schema\":\"fa.sensor-placement-cost/1\",\"shape\":\"{shape:?}\",\"changed\":{share},\"visits_for_a_new_plan\":{},\"ways\":{}}}",
                visits / MAPS,
                ways_in_all / MAPS
            );
        }
    }
}

/// A sensor that is likely to notice something is no reason to take a gate away.
#[test]
fn no_sensor_replaces_a_gate() {
    let mut dice = Dice(SEED);
    for shape in SHAPES {
        let map = Map::draw(shape, 8, 8, &mut dice);
        let ways: Vec<_> = map
            .ways
            .iter()
            .map(|&(a, b)| (a as u64 + 1, b as u64 + 1))
            .collect();
        let prices: Vec<_> = (1..map.target())
            .map(|at| (at as u64 + 1, map.price[at]))
            .collect();
        let (graph, _) = declared(map.price.len() as u64, &ways, &prices);
        let (chosen, _) = map.plan().unwrap();
        let gates: Vec<_> = chosen.iter().map(|&at| at as u64 + 1).collect();
        let check = |gates: &[u64]| {
            let proposal = graph.propose_cut(gates).unwrap();
            graph.verify_cut(&proposal, MAX_CHECK_EDGE_VISITS).unwrap()
        };
        assert!(matches!(check(&gates), CutCheck::Verified(_)));
        for at in 0..gates.len() {
            let mut fewer = gates.clone();
            let removed = fewer.remove(at);
            let CutCheck::Bypass(way) = check(&fewer) else {
                panic!("gate {removed} is needed");
            };
            assert!(way.nodes.contains(&removed));
        }
    }
}

/// Both probabilities against a list of all ways, on maps that are small enough for one.
#[test]
fn the_probabilities_are_those_of_all_ways_counted_one_by_one() {
    fn follow(
        map: &Map,
        shares: &[f64],
        at: usize,
        (likely, unseen): (f64, f64),
        all: &mut Vec<(f64, f64)>,
    ) {
        if at == map.target() {
            return all.push((likely, unseen));
        }
        let onward: Vec<_> = map.ways.iter().filter(|way| way.0 == at).collect();
        for &&(_, to) in &onward {
            let next = (
                likely / onward.len() as f64,
                unseen * (1.0 - 0.7 * shares[to]),
            );
            follow(map, shares, to, next, all);
        }
    }
    let mut dice = Dice(SEED);
    for round in 0..60 {
        let map = Map::draw(SHAPES[round % 3], 4, 4, &mut dice);
        let (chosen, _) = map.plan().unwrap();
        for shares in arms(&map, &map, &chosen, &mut dice) {
            let mut all = Vec::new();
            follow(&map, &shares, 0, (1.0, 1.0), &mut all);
            assert!(all.len() > 20);
            let best = all.iter().map(|way| way.1).fold(0.0, f64::max);
            let usual: f64 = all.iter().map(|(likely, unseen)| likely * unseen).sum();
            let ways = map.sorted();
            assert!((who_knows(&ways, &shares, 0.7) - (1.0 - best)).abs() < 1e-9);
            assert!((who_guesses(&ways, &shares, 0.7) - (1.0 - usual)).abs() < 1e-9);
        }
    }
}
