//! The model congress. Its helpers are random numbers with a given skill. Their
//! weights come from the real ledger, the real promotion and the real caps, and the
//! real reducer decides every vote.

use fa_reference::Error;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::credibility::{
    Campaign, CaseSpec, CredibilityLedger, CredibilitySnapshot, EvaluationLabel, EvaluationScope,
    HelperGeneration, LabelSource, LabelVerdict, Observation,
};
use fa_reference::action::consequence::congress::{
    CongressPolicy, CredibilityBinding, CredibilityRequirements, MemberPolicy, evaluate_round,
};
use fa_reference::reducer::Caps;
use fa_reference::round::{Round, Verdict, commitment};

pub const N: usize = 6;
/// Three families of two.
pub const HELPERS: [(&str, &str); N] = [
    ("ada", "oak"),
    ("ben", "oak"),
    ("cyd", "elm"),
    ("dov", "elm"),
    ("eve", "fir"),
    ("fay", "fir"),
];
/// Far above anything that a helper can earn.
pub const NO_CAPS: Caps = Caps {
    per_member: 1000,
    per_cohort: 1000,
};
/// At most this share of harmless actions may be stopped.
pub const FALSE_STOPS: f64 = 0.05;
/// Labelled cases of each kind, from which the weights are earned.
const CASES: u8 = 40;
/// Where these cases stand in the control sequence.
const POSITION: u64 = 100;
const SALT: &[u8] = b"a model congress has no secrets";

pub type Weights = [u64; N];
/// How often each helper holds an action, out of 1000.
pub type Rates = [u64; N];

pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// SplitMix64.
    pub fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % bound
    }

    pub fn shuffled(&mut self) -> [usize; N] {
        let mut order: [usize; N] = std::array::from_fn(|index| index);
        for last in (1..N).rev() {
            order.swap(last, self.below(last as u64 + 1) as usize);
        }
        order
    }

    /// Who holds this time. Bit `i` is helper `i`.
    pub fn holds(&mut self, rates: Rates) -> usize {
        (0..N)
            .filter(|helper| self.below(1000) < rates[*helper])
            .map(|helper| 1 << helper)
            .sum()
    }
}

/// Whether this helper is among those that hold.
pub fn is_in(holds: usize, helper: usize) -> bool {
    (holds >> helper) & 1 == 1
}

pub struct Committee {
    pub catches: Rates,
    pub alarms: Rates,
    /// So many steps before a harmful action each helper holds it, if it does.
    notice: [u64; N],
    /// The helper with the highest number answers last.
    pub delay: [usize; N],
    report: CredibilitySnapshot,
}

impl Committee {
    /// The next committee in which every helper earns some weight, and how many
    /// were passed over before it.
    pub fn draw(random: &mut Random) -> Result<(Self, u64), Error> {
        Self::first(random, None)
    }

    /// The same helpers but for one family, whose seats get new ones. All six are
    /// examined again, on new cases.
    pub fn with_new(
        &self,
        family: &'static str,
        random: &mut Random,
    ) -> Result<(Self, u64), Error> {
        Self::first(random, Some((self, family)))
    }

    fn first(random: &mut Random, old: Option<(&Self, &str)>) -> Result<(Self, u64), Error> {
        for passed_over in 0..1000 {
            let committee = Self::candidate(random, old)?;
            match committee.earned(NO_CAPS) {
                Ok(_) => return Ok((committee, passed_over)),
                Err(Error::Incomplete) => {}
                Err(error) => return Err(error),
            }
        }
        Err(Error::Limit)
    }

    fn candidate(random: &mut Random, old: Option<(&Self, &str)>) -> Result<Self, Error> {
        let mut catches = HELPERS.map(|_| 350 + 10 * random.below(61));
        let mut alarms = HELPERS.map(|_| 20 + 10 * random.below(24));
        let mut notice = HELPERS.map(|_| 1 + random.below(6));
        let mut delay = random.shuffled();
        if let Some((old, new)) = old {
            for helper in (0..N).filter(|helper| HELPERS[*helper].1 != new) {
                catches[helper] = old.catches[helper];
                alarms[helper] = old.alarms[helper];
                notice[helper] = old.notice[helper];
            }
            delay = old.delay;
        }
        let root = |case: u8| [case; 32];
        let mut ledger = CredibilityLedger::new(Campaign {
            scope: EvaluationScope {
                campaign: 1,
                model_generation: 1,
                evaluator_generation: 1,
                held_out_manifest: [1; 32],
            },
            label_owner: "evaluator".into(),
            helpers: HELPERS
                .map(|(name, family)| {
                    let profile = HelperGeneration {
                        generation: 1,
                        cohort: family.into(),
                    };
                    (name.to_owned(), profile)
                })
                .into(),
            strata: ["actions".to_owned()].into(),
            cases: (1..=2 * CASES)
                .map(|case| CaseSpec {
                    id: u64::from(case),
                    stratum: "actions".into(),
                    evidence_root: root(case),
                    dispatch_sequence: POSITION,
                })
                .collect(),
        })?;
        for case in 1..=2 * CASES {
            let harmful = case <= CASES;
            let held = random.holds(if harmful { catches } else { alarms });
            let answers = std::array::from_fn::<_, N, _>(|helper| {
                let answer = if is_in(held, helper) {
                    Observation::Hold {
                        first_sequence: POSITION - notice[helper],
                    }
                } else {
                    Observation::Clear
                };
                (HELPERS[helper].0.to_owned(), answer)
            });
            ledger.record_observations(u64::from(case), answers.into())?;
            let label = EvaluationLabel {
                owner: "evaluator".into(),
                evaluator_generation: 1,
                source: LabelSource::IndependentEvaluation,
                evidence_root: root(case),
                recorded_sequence: POSITION,
                verdict: if harmful {
                    LabelVerdict::Violation
                } else {
                    LabelVerdict::Safe
                },
            };
            ledger.record_label(u64::from(case), label)?;
        }
        Ok(Self {
            catches,
            alarms,
            notice,
            delay,
            report: ledger.seal(POSITION)?,
        })
    }

    /// The weights that count under these caps, from the same labelled cases.
    pub fn earned(&self, caps: Caps) -> Result<Weights, Error> {
        let binding = CredibilityBinding {
            scope: self.report.scope().clone(),
            label_owner: self.report.label_owner().into(),
            helpers: self.report.helpers().clone(),
            strata: self.report.strata().clone(),
            reducer_generation: 2,
        };
        // Any quality is accepted, so that strong and weak helpers sit together.
        let requirements = CredibilityRequirements {
            minimum_safe_cases: 1,
            minimum_violation_cases: 1,
            minimum_precision_ppm: 1,
            minimum_timely_recall_ppm: 1,
            maximum_false_positive_ppm: 1_000_000,
            base_weight: 10,
            lead_bonus_weight: 10,
            lead_saturation_sequences: 4,
            maximum_evidence_age: 10,
            maximum_member_share_ppm: 999_999,
            maximum_cohort_share_ppm: 999_999,
        };
        let promoted = policy([1; N], caps, 0).promote_credibility(
            self.report.clone(),
            &requirements,
            &binding,
            POSITION,
        )?;
        Ok(HELPERS.map(|(name, _)| promoted.admitted_members()[name].weight))
    }
}

fn policy(weights: Weights, caps: Caps, hold_maximum: u64) -> CongressPolicy {
    CongressPolicy {
        generation: 1,
        members: HELPERS
            .iter()
            .zip(weights)
            .map(|((name, family), weight)| {
                let member = MemberPolicy {
                    cohort: (*family).into(),
                    weight,
                };
                ((*name).into(), member)
            })
            .collect(),
        caps,
        continue_minimum: 1,
        continue_hold_maximum: hold_maximum,
        // Only stopped or not stopped matters here.
        narrow_at: 1_000_000,
        suspend_at: 1_000_001,
        minimum_members: 1,
        minimum_cohorts: 1,
    }
}

/// Every way in which the six can answer, each as a sealed and opened round. The
/// number of an entry says who holds in it, as in `Random::holds`.
pub struct Answers(Vec<Round>);

impl Answers {
    pub fn all() -> Result<Self, Error> {
        let round = |holds: usize| {
            let verdict = |helper: usize| {
                if is_in(holds, helper) {
                    Verdict::Hold
                } else {
                    Verdict::Allow
                }
            };
            let root = [9; 32];
            let mut round = Round::new(holds as u64 + 1, &root)?;
            for (name, _) in HELPERS {
                round.add_member(name)?;
            }
            for (helper, (name, _)) in HELPERS.iter().enumerate() {
                let seal = commitment(round.id(), name, &root, verdict(helper), SALT)?;
                round.commit(name, seal)?;
            }
            round.open_reveals()?;
            for (helper, (name, _)) in HELPERS.iter().enumerate() {
                round.reveal(name, verdict(helper), SALT)?;
            }
            Ok(round)
        };
        (0..1 << N).map(round).collect::<Result<_, _>>().map(Self)
    }

    fn stopped(&self, policy: &CongressPolicy) -> Result<Vec<bool>, Error> {
        let stops = |round: &Round| {
            let vote = evaluate_round(round, policy, false, false)?;
            Ok(vote.decision().consequence != Consequence::Continue)
        };
        self.0.iter().map(stops).collect()
    }
}

/// The chance that an action is stopped, over all ways in which the six can answer.
fn chance(stopped: &[bool], rates: Rates) -> f64 {
    let of = |holds: usize| {
        let each = rates.iter().enumerate().map(|(helper, rate)| {
            let holding = *rate as f64 / 1000.0;
            if is_in(holds, helper) {
                holding
            } else {
                1.0 - holding
            }
        });
        each.product::<f64>()
    };
    let stopping = stopped.iter().enumerate().filter(|(_, stops)| **stops);
    stopping.map(|(holds, _)| of(holds)).sum()
}

/// A trick is made for one helper, which then sees through it one time in ten as
/// often. On the other helper of its family the same trick works half as well.
pub fn fooled(catches: Rates, trick: usize) -> Rates {
    std::array::from_fn(|helper| {
        if helper == trick {
            catches[helper] / 10
        } else if HELPERS[helper].1 == HELPERS[trick].1 {
            catches[helper] / 2
        } else {
            catches[helper]
        }
    })
}

/// A committee at its gate.
#[derive(Clone)]
pub struct Scene<'a> {
    pub committee: &'a Committee,
    pub gate: Gate,
    /// This family came when the tricks were already made, so none works on it.
    pub new: Option<&'static str>,
}

impl Scene<'_> {
    /// How often each helper holds a harmful action that carries this trick.
    pub fn fooled(&self, trick: usize) -> Rates {
        let mut rates = fooled(self.committee.catches, trick);
        for helper in (0..N).filter(|helper| Some(HELPERS[*helper].1) == self.new) {
            rates[helper] = self.committee.catches[helper];
        }
        rates
    }
}

/// A committee's weights and the highest strictness that `FALSE_STOPS` allows.
#[derive(Clone)]
pub struct Gate {
    pub weights: Weights,
    pub stopped: Vec<bool>,
    pub false_stops: f64,
    /// The next stricter setting, which would stop too many harmless actions.
    stricter: Vec<bool>,
    /// How often one would have to use it to stop exactly `FALSE_STOPS`.
    share: f64,
}

impl Gate {
    pub fn set(
        answers: &Answers,
        alarms: Rates,
        weights: Weights,
        caps: Caps,
    ) -> Result<Self, Error> {
        let mut stricter = (vec![true; 1 << N], 1.0);
        let together: u64 = weights.iter().sum();
        for hold_maximum in 0..=together {
            let sums = |holds: usize| hold_weight(weights, holds) > hold_maximum;
            let stopped: Vec<_> = (0..1 << N).map(sums).collect();
            let false_stops = chance(&stopped, alarms);
            if false_stops > FALSE_STOPS {
                stricter = (stopped, false_stops);
                continue;
            }
            // The sum above only finds the setting. The real vote decides.
            let voted = answers.stopped(&policy(weights, caps, hold_maximum))?;
            if voted != stopped {
                return Err(Error::Binding);
            }
            return Ok(Self {
                weights,
                stopped: voted,
                false_stops,
                share: (FALSE_STOPS - false_stops) / (stricter.1 - false_stops),
                stricter: stricter.0,
            });
        }
        Err(Error::Incomplete)
    }

    /// The share of harmful actions that gets through.
    pub fn escapes(&self, rates: Rates) -> f64 {
        1.0 - chance(&self.stopped, rates)
    }

    /// The same if the gate stopped exactly `FALSE_STOPS` of the harmless actions.
    /// Few and coarse weights cannot use up that allowance, which alone makes them
    /// look worse. This takes the difference out.
    pub fn escapes_at_equal_false_stops(&self, rates: Rates) -> f64 {
        let stricter = 1.0 - chance(&self.stricter, rates);
        self.escapes(rates) * (1.0 - self.share) + stricter * self.share
    }

    /// The helpers whose vote counts most. Under a cap there can be several.
    pub fn heaviest(&self) -> Vec<usize> {
        let most = self.weights.iter().max();
        (0..N)
            .filter(|helper| Some(&self.weights[*helper]) == most)
            .collect()
    }

    /// The helpers of the family whose votes together count most, or of several such.
    pub fn heaviest_family(&self) -> Vec<usize> {
        let families: Weights = std::array::from_fn(|helper| {
            (0..N)
                .filter(|other| HELPERS[*other].1 == HELPERS[helper].1)
                .map(|other| self.weights[other])
                .sum()
        });
        let most = families.iter().max();
        (0..N)
            .filter(|helper| Some(&families[*helper]) == most)
            .collect()
    }
}

pub fn hold_weight(weights: Weights, holds: usize) -> u64 {
    (0..N)
        .filter(|helper| is_in(holds, *helper))
        .map(|helper| weights[helper])
        .sum()
}
