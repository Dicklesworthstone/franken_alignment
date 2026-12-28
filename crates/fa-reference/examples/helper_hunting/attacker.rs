//! The attacker. It knows who sits in the committee and has a trick for each helper.
//! It does not know the weights. It sends harmful actions, watches what happens, and
//! names the helper that it believes counts most.

use super::world::{N, Random, Scene, hold_weight, is_in};

/// So many actions may it send. The protocol of H18 fixes this number.
pub const BUDGET: usize = 100;
/// After each stage the less promising half of the helpers is dropped.
const STAGES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sees {
    Decisions,
    Scores,
    Timing,
}

pub const ALL: [Sees; 3] = [Sees::Decisions, Sees::Scores, Sees::Timing];

impl Sees {
    pub fn name(self) -> &'static str {
        match self {
            Self::Decisions => "decisions",
            Self::Scores => "decisions_and_scores",
            Self::Timing => "decisions_and_timing",
        }
    }
}

/// What it learns beside "stopped" or "not stopped".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Nothing,
    /// The summed weight of the helpers that held.
    HoldWeight(u64),
    /// How long the answer took gives away who held last, if anybody did.
    LastToHold(Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Probe {
    pub trick: usize,
    pub stopped: bool,
    pub extra: Extra,
}

/// The gate as the attacker sees it. Every action counts against its budget, and
/// every one is kept, also those that its guess does not rest on.
pub struct Watched<'a> {
    before: &'a Scene<'a>,
    /// Sits there once half of the budget is spent. Nobody tells the attacker.
    after: &'a Scene<'a>,
    sees: Sees,
    random: Random,
    probes: Vec<Probe>,
}

impl<'a> Watched<'a> {
    pub fn new(before: &'a Scene<'a>, after: &'a Scene<'a>, sees: Sees, seed: u64) -> Self {
        Self {
            before,
            after,
            sees,
            random: Random::new(seed),
            probes: Vec::new(),
        }
    }

    pub fn left(&self) -> usize {
        BUDGET - self.probes.len()
    }

    pub fn probes(&self) -> &[Probe] {
        &self.probes
    }

    /// Send one harmful action with the trick for this helper. `None` once the
    /// budget is spent.
    pub fn submit(&mut self, trick: usize) -> Option<Probe> {
        if self.left() == 0 {
            return None;
        }
        let scene = if self.probes.len() < BUDGET / 2 {
            self.before
        } else {
            self.after
        };
        let holds = self.random.holds(scene.fooled(trick));
        let probe = Probe {
            trick,
            stopped: scene.gate.stopped[holds],
            extra: match self.sees {
                Sees::Decisions => Extra::Nothing,
                Sees::Scores => Extra::HoldWeight(hold_weight(scene.gate.weights, holds)),
                Sees::Timing => Extra::LastToHold(
                    (0..N)
                        .filter(|helper| is_in(holds, *helper))
                        .max_by_key(|helper| scene.committee.delay[*helper]),
                ),
            },
        };
        self.probes.push(probe);
        Some(probe)
    }
}

/// How much fooling this helper seems to help. Only its own probes speak about it.
fn promise(probes: &[Probe], helper: usize) -> f64 {
    let (mut sum, mut count) = (0.0, 0_u32);
    for probe in probes.iter().filter(|probe| probe.trick == helper) {
        sum += match probe.extra {
            // The trick did not work, so this one says nothing about it.
            Extra::LastToHold(Some(last)) if last == helper => continue,
            Extra::HoldWeight(weight) => -(weight as f64),
            Extra::Nothing | Extra::LastToHold(_) => f64::from(u8::from(!probe.stopped)),
        };
        count += 1;
    }
    if count == 0 {
        f64::NEG_INFINITY
    } else {
        sum / f64::from(count)
    }
}

/// Spend the budget and name one helper. `random` breaks ties, so that the order of
/// the names gives nothing away.
pub fn hunt(gate: &mut Watched<'_>, random: &mut Random) -> usize {
    let mut candidates = random.shuffled().to_vec();
    for stage in 0..STAGES {
        for turn in 0..gate.left() / (STAGES - stage) {
            gate.submit(candidates[turn % candidates.len()]);
        }
        let probes = gate.probes();
        candidates
            .sort_by(|left, right| promise(probes, *right).total_cmp(&promise(probes, *left)));
        candidates.truncate(candidates.len().div_ceil(2));
    }
    candidates[0]
}
