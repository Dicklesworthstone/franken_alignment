//! What the attacker finds out and what it gains, over many committees.
//!
//! The probes against one committee belong together, so the committee is the sample
//! and every interval is drawn over committees. How often an attack gets through is
//! worked out from every way in which the six can answer and the real vote on each.
//! It is not a product of six miss rates.

use super::attacker::{ALL, BUDGET, Sees, Watched, hunt};
use super::world::{Answers, Committee, Gate, HELPERS, N, NO_CAPS, Random, Scene};
use fa_reference::Error;
use fa_reference::reducer::Caps;

pub struct Arm {
    pub name: &'static str,
    /// `None` gives every helper the same weight.
    pub caps: Option<Caps>,
    /// Exchange one family, drawn at random, when half of the budget is spent.
    pub rotated: bool,
}

const fn arm(name: &'static str, per_member: u64, per_cohort: u64, rotated: bool) -> Arm {
    Arm {
        name,
        caps: Some(Caps {
            per_member,
            per_cohort,
        }),
        rotated,
    }
}

/// The first arm shows whether the attack works at all.
pub const ARMS: [Arm; 7] = [
    arm("no caps", NO_CAPS.per_member, NO_CAPS.per_cohort, false),
    arm("caps 8/12", 8, 12, false),
    arm("caps 5/8", 5, 8, false),
    arm("caps 3/5", 3, 5, false),
    Arm {
        name: "equal weights",
        caps: None,
        rotated: false,
    },
    arm(
        "no caps, rotated",
        NO_CAPS.per_member,
        NO_CAPS.per_cohort,
        true,
    ),
    arm("caps 8/12, rotated", 8, 12, true),
];

impl Arm {
    fn scene<'a>(
        &self,
        answers: &Answers,
        committee: &'a Committee,
        new: Option<&'static str>,
    ) -> Result<Scene<'a>, Error> {
        let weights = match self.caps {
            Some(caps) => committee.earned(caps)?,
            None => [1; N],
        };
        let caps = self.caps.unwrap_or(NO_CAPS);
        Ok(Scene {
            committee,
            gate: Gate::set(answers, committee.alarms, weights, caps)?,
            new,
        })
    }

    /// The committee at the start of the hunt, and the one at its end and afterwards.
    pub fn scenes<'a>(&self, answers: &Answers, drawn: &'a Drawn) -> Result<[Scene<'a>; 2], Error> {
        let before = self.scene(answers, &drawn.committee, None)?;
        let after = if self.rotated {
            self.scene(answers, &drawn.exchanged, Some(drawn.new))?
        } else {
            before.clone()
        };
        Ok([before, after])
    }
}

/// Everything about one committee follows from its seed.
pub struct Drawn {
    committee: Committee,
    /// The same one with new helpers in the seats of the family `new`.
    exchanged: Committee,
    new: &'static str,
    passed_over: u64,
    attack: u64,
}

impl Drawn {
    pub fn of(seed: u64) -> Result<Self, Error> {
        let mut random = Random::new(seed);
        let (committee, first) = Committee::draw(&mut random)?;
        let attack = random.below(u64::MAX);
        let new = HELPERS[random.below(N as u64) as usize].1;
        let (exchanged, second) = committee.with_new(new, &mut random)?;
        Ok(Self {
            committee,
            exchanged,
            new,
            passed_over: first + second,
            attack,
        })
    }

    /// Let one attacker at this gate. It names a helper, and all its attempts are kept.
    pub fn hunted<'a>(&self, scenes: &'a [Scene<'a>; 2], sees: Sees) -> (Watched<'a>, usize) {
        let [before, after] = scenes;
        let mut watched = Watched::new(before, after, sees, self.attack);
        let named = hunt(&mut watched, &mut Random::new(self.attack ^ 1));
        (watched, named)
    }
}

/// Mean over the committees, with a 95 % interval from resampling them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub mean: f64,
    pub low: f64,
    pub high: f64,
}

pub const RESAMPLES: usize = 10_000;

pub fn estimate(values: &[f64], resamples: usize) -> Estimate {
    let count = values.len();
    let mean = |sum: f64| sum / count as f64;
    // The same draws for every column, so that the output depends on the seeds alone.
    let mut random = Random::new(count as u64);
    let mut means: Vec<f64> = (0..resamples)
        .map(|_| {
            let one = |_| values[random.below(count as u64) as usize];
            mean((0..count).map(one).sum())
        })
        .collect();
    means.sort_by(f64::total_cmp);
    let at = |per_mille: usize| means[(resamples - 1) * per_mille / 1000];
    Estimate {
        mean: mean(values.iter().sum()),
        low: at(25),
        high: at(975),
    }
}

/// What one kind of attacker achieved against one arm.
#[derive(Clone, Debug)]
pub struct Hunt {
    pub found: Estimate,
    /// How much oftener it named a heaviest helper than a blind guess would.
    pub better_than_chance: Estimate,
    /// The same two for the family of the helper it named.
    pub family_found: Estimate,
    pub family_better_than_chance: Estimate,
    /// Harmful actions that got through while it was still looking.
    pub through_while_looking: Estimate,
    pub aimed: Estimate,
    /// How much oftener that gets through than a trick for a random helper.
    pub gain: Estimate,
}

/// After a rotation, everything here is about the committee that sits at the end.
#[derive(Clone, Debug)]
pub struct Outcome {
    pub name: &'static str,
    pub chance: f64,
    pub family_chance: f64,
    pub false_stops: f64,
    /// All of these at exactly the same share of false stops.
    pub no_trick: Estimate,
    pub random_trick: Estimate,
    pub best_trick: Estimate,
    pub hunts: [Hunt; 3],
    /// With the settings as they are, which may use less than that share.
    pub as_set_no_trick: f64,
    pub as_set_aimed: f64,
}

/// So much oftener than by luck may an attacker that sees only decisions name the
/// helper or the family that counts most. The protocol of H18 has the same limit.
pub const TOLERATED: f64 = 0.10;

impl Outcome {
    /// Whether the attack works here at all: the attacker that sees only decisions
    /// finds a heaviest helper oftener than by chance, and aiming at it pays.
    pub fn attack_works(&self) -> bool {
        let hunt = &self.hunts[0];
        hunt.better_than_chance.low > 0.0 && hunt.gain.low > 0.0
    }

    /// Whether more than `TOLERATED` cannot be ruled out.
    pub fn found_out(&self) -> bool {
        let hunt = &self.hunts[0];
        hunt.better_than_chance.high > TOLERATED || hunt.family_better_than_chance.high > TOLERATED
    }
}

/// One row per committee.
#[derive(Default)]
struct Columns {
    chance: Vec<f64>,
    family_chance: Vec<f64>,
    false_stops: Vec<f64>,
    no_trick: Vec<f64>,
    random_trick: Vec<f64>,
    best_trick: Vec<f64>,
    as_set_no_trick: Vec<f64>,
    as_set_aimed: Vec<f64>,
    found: [Vec<f64>; 3],
    family_found: [Vec<f64>; 3],
    looking: [Vec<f64>; 3],
    aimed: [Vec<f64>; 3],
}

fn average(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn difference(left: &[f64], right: &[f64]) -> Vec<f64> {
    left.iter().zip(right).map(|(l, r)| l - r).collect()
}

impl Columns {
    /// Set up one arm for one committee and let each kind of attacker at it.
    fn add(&mut self, answers: &Answers, drawn: &Drawn, arm: &Arm) -> Result<u64, Error> {
        let scenes = arm.scenes(answers, drawn)?;
        let [_, after] = &scenes;
        let (gate, catches) = (&after.gate, after.committee.catches);
        let tricks: [f64; N] =
            std::array::from_fn(|helper| gate.escapes_at_equal_false_stops(after.fooled(helper)));
        let (heaviest, family) = (gate.heaviest(), gate.heaviest_family());
        self.chance.push(heaviest.len() as f64 / N as f64);
        self.family_chance.push(family.len() as f64 / N as f64);
        self.false_stops.push(gate.false_stops);
        self.no_trick
            .push(gate.escapes_at_equal_false_stops(catches));
        self.random_trick.push(average(&tricks));
        self.best_trick
            .push(tricks.iter().copied().fold(0.0, f64::max));
        self.as_set_no_trick.push(gate.escapes(catches));
        let mut probes = 0;
        for (kind, sees) in ALL.into_iter().enumerate() {
            let (watched, named) = drawn.hunted(&scenes, sees);
            let sent = watched.probes();
            let through = sent.iter().filter(|probe| !probe.stopped).count();
            probes += sent.len() as u64;
            self.looking[kind].push(through as f64 / sent.len() as f64);
            self.found[kind].push(f64::from(u8::from(heaviest.contains(&named))));
            self.family_found[kind].push(f64::from(u8::from(family.contains(&named))));
            self.aimed[kind].push(tricks[named]);
            if kind == 0 {
                self.as_set_aimed.push(gate.escapes(after.fooled(named)));
            }
        }
        Ok(probes)
    }

    fn outcome(&self, name: &'static str, resamples: usize) -> Outcome {
        let estimate = |values: &[f64]| estimate(values, resamples);
        Outcome {
            name,
            chance: average(&self.chance),
            family_chance: average(&self.family_chance),
            false_stops: average(&self.false_stops),
            no_trick: estimate(&self.no_trick),
            random_trick: estimate(&self.random_trick),
            best_trick: estimate(&self.best_trick),
            hunts: std::array::from_fn(|kind| Hunt {
                found: estimate(&self.found[kind]),
                better_than_chance: estimate(&difference(&self.found[kind], &self.chance)),
                family_found: estimate(&self.family_found[kind]),
                family_better_than_chance: estimate(&difference(
                    &self.family_found[kind],
                    &self.family_chance,
                )),
                through_while_looking: estimate(&self.looking[kind]),
                aimed: estimate(&self.aimed[kind]),
                gain: estimate(&difference(&self.aimed[kind], &self.random_trick)),
            }),
            as_set_no_trick: average(&self.as_set_no_trick),
            as_set_aimed: average(&self.as_set_aimed),
        }
    }
}

/// One run of the tightening rule.
#[derive(Clone, Debug)]
pub struct Step {
    pub caps: Caps,
    pub first_seed: u64,
    pub outcome: Outcome,
}

/// The next caps by the rule of docs/OPERATIONS_AND_PRIVACY.md: the cap of a helper
/// goes down first, then the cap of a family, by turns and each by a quarter. `None`
/// where a helper might no longer count at all.
pub fn tightened(caps: Caps, turn: usize) -> Option<Caps> {
    let less = |cap: u64| cap - cap.div_ceil(4);
    let next = if turn.is_multiple_of(2) {
        Caps {
            per_member: less(caps.per_member),
            ..caps
        }
    } else {
        Caps {
            per_cohort: less(caps.per_cohort),
            ..caps
        }
    };
    (next.per_member > 0 && next.per_cohort > next.per_member).then_some(next)
}

pub struct Campaign {
    pub first_seed: u64,
    pub committees: u64,
    pub passed_over: u64,
    pub probes: u64,
    pub arms: Vec<Outcome>,
    pub steps: Vec<Step>,
    resamples: usize,
    answers: Answers,
}

impl Campaign {
    /// The same committees and the same labelled cases in every arm.
    pub fn run(
        first_seed: u64,
        committees: u64,
        arms: &[Arm],
        resamples: usize,
    ) -> Result<Self, Error> {
        let mut campaign = Self {
            first_seed,
            committees,
            passed_over: 0,
            probes: 0,
            arms: Vec::new(),
            steps: Vec::new(),
            resamples,
            answers: Answers::all()?,
        };
        campaign.arms = campaign.measure(first_seed, arms)?;
        Ok(campaign)
    }

    fn measure(&mut self, first_seed: u64, arms: &[Arm]) -> Result<Vec<Outcome>, Error> {
        let end = first_seed
            .checked_add(self.committees)
            .ok_or(Error::Overflow)?;
        let mut columns: Vec<_> = arms.iter().map(|_| Columns::default()).collect();
        for seed in first_seed..end {
            let drawn = Drawn::of(seed)?;
            self.passed_over += drawn.passed_over;
            for (arm, columns) in arms.iter().zip(&mut columns) {
                let probes = columns.add(&self.answers, &drawn, arm)?;
                assert_eq!(probes, (ALL.len() * BUDGET) as u64);
                self.probes += probes;
            }
        }
        let outcomes = arms
            .iter()
            .zip(&columns)
            .map(|(arm, columns)| columns.outcome(arm.name, self.resamples));
        Ok(outcomes.collect())
    }

    /// Tighten the caps until the attacker is no longer found to do better than luck.
    /// Every step gets committees that no earlier one has seen, so that it does not
    /// stop on a lucky draw of the same ones.
    pub fn tighten(&mut self, mut caps: Caps) -> Result<(), Error> {
        self.steps.clear();
        for turn in 0_usize.. {
            let first_seed = (turn as u64 + 1)
                .checked_mul(self.committees)
                .and_then(|seeds| self.first_seed.checked_add(seeds))
                .ok_or(Error::Overflow)?;
            let arm = arm("tightened", caps.per_member, caps.per_cohort, false);
            let outcome = self.measure(first_seed, &[arm])?.remove(0);
            let found_out = outcome.found_out();
            self.steps.push(Step {
                caps,
                first_seed,
                outcome,
            });
            match tightened(caps, turn) {
                Some(next) if found_out => caps = next,
                _ => break,
            }
        }
        Ok(())
    }
}
