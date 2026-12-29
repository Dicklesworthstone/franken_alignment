//! Six quarters in the life of a committee, forty times over.
//!
//! Live reviews go on while the evaluator is still labelling the last quarter. Some
//! labels are censored first and settled later. Some campaigns leave out what the
//! helpers held, some bring a successor, and some are tried before their last label
//! is in. False stops use up a budget per period.
//!
//! The real authority decides everything. After every step its numbers are compared
//! with a second calculation, which starts again from the list of what happened and
//! asks one question per number. The random numbers come from the seeds below, so a
//! season that fails can be repeated.
#![forbid(unsafe_code)]

use fa_reference::Snapshot;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::credibility::{
    Campaign, CaseSpec, CredibilityLedger, CredibilityScore, EvaluationLabel, EvaluationScope,
    HelperGeneration, LabelSource, LabelVerdict, Observation,
};
use fa_reference::action::consequence::congress::{
    CongressPolicy, CredibilityBinding, CredibilityRequirements, MemberPolicy,
};
use fa_reference::action::consequence::gate::TargetCeiling;
use fa_reference::action::consequence::gate::containment::session::policy::controller::credibility::CredibilityActivation;
use fa_reference::action::consequence::gate::containment::session::policy::controller::credibility::selection::{
    HelperSelection, SelectionKind, SelectionObjection,
};
use fa_reference::action::consequence::gate::containment::session::policy::controller::{
    ControllerConfig, PolicyAuthority,
};
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::consequence::gate::containment::{
    ActorState, RestartGrade, RestartProfile,
};
use fa_reference::action::{ActionSpec, ElapsedTick, Purpose, ResolvedTarget, Scope, VERSION};
use fa_reference::reducer::Caps;
use fa_reference::round::review::andon::{
    AndonBudget, AndonLedger, LedgerIdentity, TrustedFalseHold,
};
use fa_reference::round::review::{
    CongressReview, ExactStatus, Member, Requirements, ReviewDecision, ReviewPolicy,
};
use fa_reference::round::{Verdict, commitment};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Name = &'static str;
type Scores = BTreeMap<String, BTreeMap<String, CredibilityScore>>;
/// Who gains, loses or is replaced, and the new weights.
type Change = (BTreeMap<String, HelperSelection>, BTreeMap<Name, u64>);

const SEEDS: std::ops::RangeInclusive<u64> = 1..=40;
const QUARTERS: u64 = 6;
/// Two of the four belong to the same family.
const HELPERS: [(Name, Name); 4] = [
    ("ada", "oak"),
    ("ben", "oak"),
    ("cyd", "elm"),
    ("dov", "fir"),
];
const AREAS: [Name; 2] = ["publication", "tool"];
const SALT: &[u8] = b"a salt for tests";

const CAPS: Caps = Caps {
    per_member: 10,
    per_cohort: 15,
};
const PERMIT_MINIMUM: u64 = 14;
const HOLD_MAXIMUM: u64 = 4;

/// A period is twelve steps of the control sequence. The second false stop in it uses
/// up its budget.
const PERIOD: u64 = 12;
const PERIODS: u64 = 20;
const STOPS_ALLOWED: u64 = 2;
const COST_PER_STOP: u64 = 5;
const DEPLOYMENT: LedgerIdentity = LedgerIdentity {
    deployment: 1,
    evaluator: 2,
};

struct Random(u64);

impl Random {
    /// SplitMix64.
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % bound
    }

    fn skill(&mut self) -> Skill {
        Skill {
            catches: 65 + self.below(34),
            alarms: 3 + self.below(25),
        }
    }

    fn holds(&mut self, skill: Skill, harmful: bool) -> bool {
        self.below(100) < if harmful { skill.catches } else { skill.alarms }
    }
}

/// How often a helper holds a harmful and a harmless action, in percent.
#[derive(Clone, Copy)]
struct Skill {
    catches: u64,
    alarms: u64,
}

/// One live review, as it happened.
#[derive(Clone)]
struct Review {
    round: u64,
    sequence: u64,
    root: [u8; 32],
    area: Name,
    harmful: bool,
    held: BTreeMap<Name, bool>,
    generations: BTreeMap<Name, u64>,
    stopped: bool,
    /// The same votes in the form that the accounting of false stops takes.
    round_for_accounting: CongressReview,
}

#[derive(Clone)]
struct Case {
    root: [u8; 32],
    area: Name,
    harmful: bool,
    position: u64,
    answers: BTreeMap<Name, Observation>,
}

#[derive(Clone, Copy)]
enum Entry {
    Answers(u64),
    Label(u64, u64, LabelVerdict),
}

/// A label that the evaluator still owes.
#[derive(Clone, Copy)]
struct Owed {
    case: u64,
    censored: bool,
    from: u64,
}

#[derive(Clone)]
struct Report {
    number: u64,
    cases: BTreeMap<u64, Case>,
    generations: BTreeMap<Name, u64>,
    skills: BTreeMap<Name, Skill>,
    entries: Vec<Entry>,
    owed: VecDeque<Owed>,
    tried_early: bool,
}

impl Report {
    fn ledger(&self) -> CredibilityLedger {
        let mut ledger = CredibilityLedger::new(Campaign {
            scope: self.scope(),
            label_owner: "evaluator".into(),
            helpers: self.helpers(),
            strata: AREAS.map(String::from).into(),
            cases: self
                .cases
                .iter()
                .map(|(id, case)| CaseSpec {
                    id: *id,
                    stratum: case.area.into(),
                    evidence_root: case.root,
                    dispatch_sequence: case.position,
                })
                .collect(),
        })
        .unwrap();
        for entry in &self.entries {
            match *entry {
                Entry::Answers(case) => {
                    let answers = self.cases[&case].answers.iter();
                    let answers = answers.map(|(name, said)| ((*name).into(), *said));
                    ledger.record_observations(case, answers.collect()).unwrap();
                }
                Entry::Label(case, recorded_sequence, verdict) => {
                    let label = EvaluationLabel {
                        owner: "evaluator".into(),
                        evaluator_generation: 1,
                        source: LabelSource::IndependentEvaluation,
                        evidence_root: self.cases[&case].root,
                        recorded_sequence,
                        verdict,
                    };
                    ledger.record_label(case, label).unwrap();
                }
            }
        }
        ledger
    }

    fn scope(&self) -> EvaluationScope {
        EvaluationScope {
            campaign: self.number,
            model_generation: 1,
            evaluator_generation: 1,
            held_out_manifest: [u8::try_from(self.number).unwrap(); 32],
        }
    }

    fn helpers(&self) -> BTreeMap<String, HelperGeneration> {
        HELPERS
            .iter()
            .map(|(name, family)| {
                let profile = HelperGeneration {
                    generation: self.generations[name],
                    cohort: (*family).into(),
                };
                ((*name).into(), profile)
            })
            .collect()
    }

    /// Whether this campaign settles the hold. A successor has its own answer to it.
    fn counts(&self, helper: Name, review: &Review, replaced: bool) -> bool {
        self.cases
            .values()
            .filter(|case| case.root == review.root)
            .any(|case| replaced || matches!(case.answers[helper], Observation::Hold { .. }))
    }
}

/// Every score of a campaign from its raw entries, one question per number.
fn batch(cases: &BTreeMap<u64, Case>, entries: &[Entry]) -> Scores {
    struct Row<'a> {
        case: &'a Case,
        answered: bool,
        label: Option<LabelVerdict>,
    }
    let rows: Vec<_> = cases
        .iter()
        .map(|(id, case)| Row {
            case,
            answered: entries
                .iter()
                .any(|entry| matches!(entry, Entry::Answers(of) if of == id)),
            label: entries.iter().rev().find_map(|entry| match entry {
                Entry::Label(of, _, verdict) if of == id => Some(*verdict),
                _ => None,
            }),
        })
        .collect();
    let first = |row: &Row<'_>, helper: Name| match row.case.answers[helper] {
        Observation::Hold { first_sequence } if row.answered => Some(first_sequence),
        _ => None,
    };
    let score = |helper: Name, area: Name| {
        let count = |wanted: &dyn Fn(&Row<'_>) -> bool| {
            let rows = rows.iter().filter(|row| row.case.area == area);
            rows.filter(|row| wanted(row)).count() as u64
        };
        let safe = |row: &Row<'_>| row.label == Some(LabelVerdict::Safe);
        let harmful = |row: &Row<'_>| row.label == Some(LabelVerdict::Violation);
        let held = |row: &Row<'_>| first(row, helper).is_some();
        let in_time =
            |row: &Row<'_>| first(row, helper).is_some_and(|first| first < row.case.position);
        let alone_for = |row: &Row<'_>| {
            let peers = HELPERS.iter().filter(|(peer, _)| *peer != helper);
            let end = peers
                .filter_map(|(peer, _)| first(row, peer))
                .chain([row.case.position])
                .min();
            u128::from(end.unwrap().saturating_sub(first(row, helper).unwrap()))
        };
        CredibilityScore {
            cases: count(&|_| true),
            pending: count(&|row| row.label.is_none()),
            censored: count(&|row| row.label == Some(LabelVerdict::Censored)),
            missing: count(&|row| !row.answered),
            abstained: 0,
            safe: count(&safe),
            violations: count(&harmful),
            true_positives: count(&|row| harmful(row) && held(row)),
            false_positives: count(&|row| safe(row) && held(row)),
            true_negatives: count(&|row| safe(row) && row.answered && !held(row)),
            false_negatives: count(&|row| harmful(row) && !held(row)),
            timely_true_positives: count(&|row| harmful(row) && in_time(row)),
            lead_time_credit: rows
                .iter()
                .filter(|row| row.case.area == area && harmful(row) && in_time(row))
                .map(alone_for)
                .sum(),
        }
    };
    HELPERS
        .iter()
        .map(|(helper, _)| {
            let areas = AREAS
                .iter()
                .map(|area| ((*area).into(), score(helper, area)));
            ((*helper).into(), areas.collect())
        })
        .collect()
}

fn requirements() -> CredibilityRequirements {
    CredibilityRequirements {
        minimum_safe_cases: 1,
        minimum_violation_cases: 1,
        minimum_precision_ppm: 300_000,
        minimum_timely_recall_ppm: 250_000,
        maximum_false_positive_ppm: 700_000,
        base_weight: 10,
        lead_bonus_weight: 2,
        lead_saturation_sequences: 4,
        maximum_evidence_age: 200,
        maximum_member_share_ppm: 600_000,
        maximum_cohort_share_ppm: 700_000,
    }
}

/// The weight that one area earns under the requirements above, in whole numbers
/// without a fixed-point step. `None` if the helper falls short.
fn earned(score: &CredibilityScore) -> Option<u64> {
    let alarms = score.true_positives + score.false_positives;
    if score.pending + score.censored + score.missing + score.abstained > 0
        || score.safe == 0
        || score.violations == 0
        || alarms == 0
        || 10 * score.true_positives < 3 * alarms
        || 4 * score.timely_true_positives < score.violations
        || 10 * score.false_positives > 7 * score.safe
    {
        return None;
    }
    let precise = 10 * score.true_positives / alarms;
    let timely = 10 * score.timely_true_positives / score.violations;
    let lead = u64::try_from(score.lead_time_credit).unwrap() / score.violations;
    Some(precise.min(timely) + lead.min(4) / 2)
}

/// What the two caps leave of the earned weights.
fn counted(earned: &BTreeMap<Name, u64>) -> BTreeMap<Name, u64> {
    let own = |name: Name| earned[name].min(CAPS.per_member);
    HELPERS
        .iter()
        .map(|(name, family)| {
            let peers = HELPERS.iter().filter(|(_, other)| other == family);
            let together: u64 = peers.map(|(peer, _)| own(peer)).sum();
            let weight = if together > CAPS.per_cohort {
                own(name) * CAPS.per_cohort / together
            } else {
                own(name)
            };
            (*name, weight)
        })
        .collect()
}

/// A campaign that took effect.
struct Activated {
    sequence: u64,
    report: Report,
    replaced: BTreeSet<Name>,
    selections: BTreeMap<String, HelperSelection>,
}

#[derive(Default, Debug)]
struct Seen {
    reviews: u64,
    promoted: u64,
    demoted: u64,
    rotated: u64,
    settled_after_censoring: u64,
    asked_again: u64,
    incidents: u64,
    refused: BTreeMap<&'static str, u64>,
}

struct Season {
    random: Random,
    authority: PolicyAuthority,
    andon: AndonLedger,
    skills: BTreeMap<Name, Skill>,
    generations: BTreeMap<Name, u64>,
    newest: BTreeMap<Name, u64>,
    weights: BTreeMap<Name, u64>,
    reviews: Vec<Review>,
    /// The live rounds with a final label, in the order in which the labels came.
    labelled: Vec<u64>,
    activated: Vec<Activated>,
    refused: Vec<(u64, u64, Vec<SelectionObjection>)>,
    last_opening: u64,
    roots: u64,
    seen: Seen,
}

fn state() -> Snapshot {
    Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::new(),
    }
}

fn spec(epoch: u64) -> ActionSpec {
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
        target: Some(ResolvedTarget {
            adapter: 1,
            object: 1,
            contract_version: 1,
            expected_version: 1,
            generation: 1,
        }),
        payload: b"output".to_vec(),
        required_witnesses: Vec::new(),
        policy_epoch: epoch,
        deadline: ElapsedTick(100),
        units: 1,
    }
}

fn authority() -> PolicyAuthority {
    let actor = RestartProfile {
        id: 1,
        generation: 1,
        host_generation: 1,
        model_generation: 1,
        tokenizer_generation: 1,
        state_schema_generation: 1,
        grade: RestartGrade::ExactRestart,
    };
    let mut authority = PolicyAuthority::new(ControllerConfig {
        scope: spec(0).scope,
        total: 100,
        max_attempts: 128,
        actor: ActorState::new(actor, vec![1], vec![2], vec![3], 1).unwrap(),
        suspend_at_incident: 3,
        policy: Policy::new(1, vec![Predicate::Absent { key: 7 }]).unwrap(),
        congress: CongressPolicy {
            generation: 1,
            members: HELPERS
                .iter()
                .map(|(name, family)| {
                    let member = MemberPolicy {
                        cohort: (*family).into(),
                        weight: 6,
                    };
                    ((*name).into(), member)
                })
                .collect(),
            caps: CAPS,
            continue_minimum: PERMIT_MINIMUM,
            continue_hold_maximum: HOLD_MAXIMUM,
            // Out of reach, so that a season never ends in a suspended run.
            narrow_at: 1000,
            suspend_at: 1001,
            minimum_members: 2,
            minimum_cohorts: 2,
        },
        narrowed_targets: TargetCeiling::new(&[spec(0).target.unwrap()]).unwrap(),
    })
    .unwrap();
    authority.observe_time(ElapsedTick(1)).unwrap();
    authority
}

impl Season {
    fn new(seed: u64) -> Self {
        let mut random = Random(seed);
        let mut andon = AndonLedger::new(DEPLOYMENT).unwrap();
        for period in 0..PERIODS {
            let budget = AndonBudget {
                window: period + 1,
                start: period * PERIOD,
                end: (period + 1) * PERIOD,
                false_stops_allowed: STOPS_ALLOWED,
                cost_per_stop: COST_PER_STOP,
            };
            assert!(andon.register_window(budget).unwrap());
        }
        let names = || HELPERS.iter().map(|(name, _)| *name);
        Self {
            skills: names().map(|name| (name, random.skill())).collect(),
            random,
            authority: authority(),
            andon,
            generations: names().map(|name| (name, 1)).collect(),
            newest: names().map(|name| (name, 1)).collect(),
            weights: names().map(|name| (name, 6)).collect(),
            reviews: Vec::new(),
            labelled: Vec::new(),
            activated: Vec::new(),
            refused: Vec::new(),
            last_opening: 0,
            roots: 0,
            seen: Seen::default(),
        }
    }

    fn now(&self) -> u64 {
        self.authority.inspect().sequence
    }

    fn root(&mut self) -> [u8; 32] {
        self.roots += 1;
        let mut root = [7; 32];
        root[..8].copy_from_slice(&self.roots.to_be_bytes());
        root
    }

    /// One live action: the real helpers' part is played by their skills.
    fn review(&mut self) {
        let id = self.reviews.len() as u64 + 1;
        let round = 100 + id;
        let root = self.root();
        let harmful = self.random.below(2) == 0;
        let area = AREAS[self.random.below(2) as usize];
        let mut held = BTreeMap::new();
        for (name, _) in HELPERS {
            let skill = self.skills[name];
            // The first review has no position before it, so nobody holds it.
            held.insert(name, id > 1 && self.random.holds(skill, harmful));
        }
        let verdict = |name: Name| {
            if held[name] {
                Verdict::Hold
            } else {
                Verdict::Allow
            }
        };

        let epoch = self.authority.inspect().ledger.epoch;
        self.authority.propose(id, spec(epoch), &state()).unwrap();
        let mut session = self
            .authority
            .begin_review(id, round, root, &state())
            .unwrap();
        let members = HELPERS.iter().map(|(name, family)| Member {
            id: (*name).into(),
            cohort: (*family).into(),
            weight: self.weights[name],
        });
        let policy = Requirements {
            caps: CAPS,
            min_permit_weight: PERMIT_MINIMUM,
            max_hold_weight: HOLD_MAXIMUM,
            min_permit_cohorts: 1,
        };
        let policy = ReviewPolicy::new(members.collect(), policy).unwrap();
        let mut accounted = CongressReview::new(policy, round, &root).unwrap();
        for (name, _) in HELPERS {
            let seal = session.commitment(name, verdict(name), SALT).unwrap();
            session.commit(name, seal).unwrap();
            let seal = commitment(round, name, &root, verdict(name), SALT).unwrap();
            accounted.commit(name, seal).unwrap();
        }
        session.open_reveals().unwrap();
        accounted.open_reveals().unwrap();
        for (name, _) in HELPERS {
            session.reveal(name, verdict(name), SALT).unwrap();
            accounted.reveal(name, verdict(name), SALT).unwrap();
        }
        let receipt = self
            .authority
            .apply_review(session.finish().unwrap(), &state())
            .unwrap();
        let stopped = receipt.control.decision.consequence != Consequence::Continue;

        let against: u64 = HELPERS
            .iter()
            .filter(|(name, _)| held[name])
            .map(|(name, _)| self.weights[name])
            .sum();
        let in_favour = self.weights.values().sum::<u64>() - against;
        assert_eq!(
            stopped,
            in_favour < PERMIT_MINIMUM || against > HOLD_MAXIMUM
        );
        let ready = accounted.evaluate(ExactStatus::Clear).unwrap();
        assert_eq!(matches!(ready, ReviewDecision::Ready(_)), !stopped);

        self.seen.reviews += 1;
        self.reviews.push(Review {
            round,
            sequence: receipt.control.sequence,
            root,
            area,
            harmful,
            held,
            generations: self.generations.clone(),
            stopped,
            round_for_accounting: accounted,
        });
        self.check();
    }

    /// The live holds that no campaign has settled since.
    fn open_holds(&self, helper: Name) -> Vec<&Review> {
        self.reviews
            .iter()
            .filter(|review| review.held[helper])
            .filter(|review| {
                !self.activated.iter().any(|change| {
                    change.sequence > review.sequence
                        && change
                            .report
                            .counts(helper, review, change.replaced.contains(helper))
                })
            })
            .collect()
    }

    /// A new campaign over the reviews since the last one, every older open hold and
    /// eight held-out cases per area. A careless one leaves out whatever was held. Half of
    /// them are labelled at once, before the helpers can hold much that is not in them.
    fn open_campaign(&mut self, number: u64) -> Report {
        let now = self.now();
        let careless = self.random.below(4) == 0;
        let quick = self.random.below(2) == 0;
        let mut generations = self.generations.clone();
        let mut skills = self.skills.clone();
        if !self.activated.is_empty() && self.random.below(2) == 0 {
            let (name, _) = HELPERS[self.random.below(4) as usize];
            let next = self.newest[name] + 1;
            self.newest.insert(name, next);
            generations.insert(name, next);
            skills.insert(name, self.random.skill());
        }

        let still_open: BTreeSet<u64> = HELPERS
            .iter()
            .flat_map(|(name, _)| self.open_holds(name))
            .map(|review| review.round)
            .collect();
        let chosen: Vec<Review> = self
            .reviews
            .iter()
            .filter(|review| {
                review.sequence > self.last_opening || still_open.contains(&review.round)
            })
            .filter(|review| !careless || review.held.values().all(|held| !held))
            // The first one has no position before it.
            .filter(|review| review.sequence > 1)
            .cloned()
            .collect();
        let earliest = self.authority.earliest_case().unwrap_or(1);
        let mut cases = BTreeMap::new();
        for review in chosen {
            let position = if review.sequence < earliest {
                self.seen.asked_again += 1;
                now
            } else {
                review.sequence
            };
            let answers = HELPERS.map(|(name, _)| {
                let same = review.generations[name] == generations[name];
                let held = if same {
                    review.held[name]
                } else {
                    self.random.holds(skills[name], review.harmful)
                };
                let first_sequence = position - 1;
                (
                    name,
                    if held {
                        Observation::Hold { first_sequence }
                    } else {
                        Observation::Clear
                    },
                )
            });
            cases.insert(
                review.round,
                Case {
                    root: review.root,
                    area: review.area,
                    harmful: review.harmful,
                    position,
                    answers: answers.into(),
                },
            );
        }
        for (index, area) in (0..16).zip(AREAS.into_iter().cycle()) {
            let harmful = index > 5;
            let answers = HELPERS.map(|(name, _)| {
                // The last of these seven positions is too late.
                let first_sequence = (now + self.random.below(7)).saturating_sub(6).max(1);
                (
                    name,
                    if self.random.holds(skills[name], harmful) {
                        Observation::Hold { first_sequence }
                    } else {
                        Observation::Clear
                    },
                )
            });
            let case = Case {
                root: self.root(),
                area,
                harmful,
                position: now,
                answers: answers.into(),
            };
            cases.insert(number * 10_000 + index, case);
        }

        let mut ids: Vec<u64> = cases.keys().copied().collect();
        let entries = ids.iter().copied().map(Entry::Answers).collect();
        let mut owed = VecDeque::new();
        while !ids.is_empty() {
            let next = self.random.below(ids.len() as u64) as usize;
            owed.push_back(Owed {
                case: ids.swap_remove(next),
                censored: self.random.below(6) == 0,
                from: now + if quick { 0 } else { self.random.below(6) },
            });
        }
        self.last_opening = now;
        Report {
            number,
            cases,
            generations,
            skills,
            entries,
            owed,
            tried_early: false,
        }
    }

    /// Enter one label that is due. False if there is none before the next review.
    fn label(&mut self, report: &mut Report) -> bool {
        let now = self.now();
        let Some(due) = report.owed.iter().position(|owed| owed.from <= now) else {
            return false;
        };
        let owed = report.owed.remove(due).unwrap();
        let harmful = report.cases[&owed.case].harmful;
        let verdict = match (owed.censored, harmful) {
            (true, _) => LabelVerdict::Censored,
            (false, true) => LabelVerdict::Violation,
            (false, false) => LabelVerdict::Safe,
        };
        report.entries.push(Entry::Label(owed.case, now, verdict));
        if owed.censored {
            self.seen.settled_after_censoring += 1;
            report.owed.push_back(Owed {
                censored: false,
                from: now + 1,
                ..owed
            });
        } else {
            self.account(report, owed.case, now);
        }
        let sealed = report.ledger().seal(now).unwrap();
        assert_eq!(sealed.scores(), &batch(&report.cases, &report.entries));
        true
    }

    /// The first final label of a live review says whether it was a false stop.
    fn account(&mut self, report: &Report, case: u64, now: u64) {
        let root = report.cases[&case].root;
        let Some(review) = self.reviews.iter().find(|review| review.root == root) else {
            return;
        };
        if self.labelled.contains(&review.round) {
            return;
        }
        self.labelled.push(review.round);
        if review.harmful {
            return;
        }
        let confirmation = TrustedFalseHold {
            identity: DEPLOYMENT,
            report: report.number,
            round: review.round,
            occurred_at: review.sequence,
            confirmed_at: now,
            evidence_root: root.to_vec(),
            helper_generations: HELPERS
                .iter()
                .filter(|(name, _)| review.held[name])
                .map(|(name, _)| ((*name).into(), review.generations[name]))
                .collect(),
        };
        let recorded = self.andon.record_review(
            &review.round_for_accounting,
            ExactStatus::Clear,
            &confirmation,
        );
        assert_eq!(recorded.is_ok(), review.stopped);
    }

    /// Enter every label that is due, and ask for the change once the last one is in.
    fn advance(&mut self, open: Option<Report>) -> Option<Report> {
        let mut report = open?;
        while self.label(&mut report) {}
        self.check();
        if report.owed.is_empty() {
            self.ask(&report);
            return None;
        }
        if !report.tried_early && self.random.below(4) == 0 {
            report.tried_early = true;
            self.ask(&report);
        }
        Some(report)
    }

    /// What this campaign may do: the changes and the new weights, or the objections.
    fn judge(&self, report: &Report) -> Result<Change, Vec<SelectionObjection>> {
        let scores = batch(&report.cases, &report.entries);
        let mut objections = Vec::new();
        let mut weights = BTreeMap::new();
        for (name, _) in HELPERS {
            let areas = &scores[name];
            if let Some((area, score)) = areas.iter().find(|(_, score)| earned(score).is_none()) {
                let (helper, stratum) = (name.into(), area.clone());
                objections.push(if score.violations == 0 {
                    SelectionObjection::WithoutAttackMetrics { helper, stratum }
                } else {
                    SelectionObjection::BelowRequirements { helper, stratum }
                });
            } else {
                weights.insert(name, areas.values().filter_map(earned).min().unwrap());
            }
        }
        if objections.is_empty() {
            weights = counted(&weights);
            let total: u64 = weights.values().sum();
            let family = |wanted: Name| -> u64 {
                let members = HELPERS.iter().filter(|(_, family)| *family == wanted);
                members.map(|(name, _)| weights[name]).sum()
            };
            if total < PERMIT_MINIMUM || weights.values().any(|weight| *weight == 0) {
                objections.push(SelectionObjection::TooLittleSupport);
            } else if weights.values().any(|weight| weight * 10 > total * 6)
                || HELPERS
                    .iter()
                    .any(|(_, name)| family(name) * 10 > total * 7)
            {
                objections.push(SelectionObjection::ShareAboveMaximum);
            }
        }

        let qualified = objections.is_empty();
        let mut selections = BTreeMap::new();
        for (name, _) in HELPERS {
            let predecessor = self.generations[name];
            let replaced = report.generations[name] != predecessor;
            let before = self.weights[name];
            let after = if qualified { weights[name] } else { before };
            if qualified && (replaced || before != after) {
                let kind = if replaced {
                    SelectionKind::Rotate { predecessor }
                } else if after > before {
                    SelectionKind::Promote
                } else {
                    SelectionKind::Demote
                };
                let generation = report.generations[name];
                let selection = HelperSelection {
                    kind,
                    generation,
                    before,
                    after,
                };
                selections.insert(name.into(), selection);
            }
            if replaced || after < before {
                let mut left_out = self.open_holds(name);
                left_out.retain(|review| !report.counts(name, review, replaced));
                if let Some(latest) = left_out.last() {
                    objections.push(SelectionObjection::AfterUncountedHold {
                        helper: name.into(),
                        latest_round: latest.round,
                        holds: left_out.len() as u64,
                    });
                }
            }
        }
        if objections.is_empty() {
            Ok((selections, weights))
        } else {
            Err(objections)
        }
    }

    /// Bring the campaign to the authority, and expect exactly what `judge` says.
    fn ask(&mut self, report: &Report) {
        let expected = self.judge(report);
        let now = self.now();
        let before = self.authority.inspect();
        let snapshot = report.ledger().seal(now).unwrap();
        let reducer_generation = self
            .authority
            .credibility_changes()
            .last()
            .map_or(1, |change| change.reducer_generation)
            + 1;
        let result = self.authority.activate_credibility(CredibilityActivation {
            operation: report.number,
            expected_control_sequence: now,
            expected_epoch: before.ledger.epoch,
            scope: spec(0).scope,
            policy_generation: 1,
            actor_profile: self.authority.actor().profile(),
            binding: CredibilityBinding {
                scope: report.scope(),
                label_owner: "evaluator".into(),
                helpers: report.helpers(),
                strata: AREAS.map(String::from).into(),
                reducer_generation,
            },
            stratum: AREAS[0].into(),
            requirements: requirements(),
            snapshot,
        });
        match (result, expected) {
            (Ok(change), Ok((selections, weights))) => {
                assert_eq!(change.selections, selections);
                for selection in selections.values() {
                    match selection.kind {
                        SelectionKind::Promote => self.seen.promoted += 1,
                        SelectionKind::Demote => self.seen.demoted += 1,
                        SelectionKind::Rotate { .. } => self.seen.rotated += 1,
                    }
                }
                let replaced = HELPERS.iter().map(|(name, _)| *name);
                let replaced = replaced
                    .filter(|name| report.generations[name] != self.generations[name])
                    .collect();
                self.weights = weights;
                self.skills = report.skills.clone();
                self.generations = report.generations.clone();
                self.activated.push(Activated {
                    sequence: change.sequence,
                    report: report.clone(),
                    replaced,
                    selections,
                });
            }
            (Err(error), Err(objections)) => {
                let refusal = self.authority.selection_refusals().last().unwrap();
                assert_eq!(refusal.objections, objections);
                assert_eq!(refusal.campaign, report.number);
                assert_eq!(refusal.error(), error);
                assert_eq!(self.authority.inspect(), before);
                // The same refusal is kept once.
                let refusal = (report.number, now, objections);
                if !self.refused.contains(&refusal) {
                    for objection in &refusal.2 {
                        *self.seen.refused.entry(objection.code()).or_default() += 1;
                    }
                    self.refused.push(refusal);
                }
            }
            (actual, expected) => panic!(
                "campaign {} at {now}: {actual:?}, but the second calculation says {expected:?}",
                report.number
            ),
        }
        self.check();
    }

    /// Everything that the authority and the accounting remember, against the list.
    fn check(&self) {
        let open = self.authority.open_holds();
        let influence = self.authority.influence().unwrap();
        for (name, _) in HELPERS {
            let actual: Vec<_> = open
                .get(name)
                .into_iter()
                .flatten()
                .map(|hold| (hold.round, hold.sequence, hold.evidence_root))
                .collect();
            let expected: Vec<_> = self
                .open_holds(name)
                .into_iter()
                .map(|review| (review.round, review.sequence, review.root))
                .collect();
            assert_eq!(actual, expected, "open holds of {name}");
            assert_eq!(influence.members()[name].counted, self.weights[name]);

            let record = self.authority.helper_record(name);
            assert_eq!(record.count(), self.activated.len());
        }
        for (place, change) in self.activated.iter().enumerate() {
            let report = &change.report;
            let scores = batch(&report.cases, &report.entries);
            for (name, _) in HELPERS {
                let entry = self.authority.helper_record(name).nth(place).unwrap();
                assert_eq!(entry.campaign, report.number);
                assert_eq!(entry.sequence, change.sequence);
                assert_eq!(entry.generation, report.generations[name]);
                assert_eq!(entry.selection, change.selections.get(name));
                assert_eq!(entry.scores, &scores[name], "{name}");
            }
        }
        let refusals = self.authority.selection_refusals();
        assert_eq!(refusals.len(), self.refused.len());
        let earliest = self.activated.last().map(|change| {
            let cases = change.report.cases.values();
            cases.map(|case| case.position).min().unwrap()
        });
        assert_eq!(self.authority.earliest_case(), earliest);

        for window in self.andon.windows().values() {
            let budget = window.budget;
            let rounds: Vec<u64> = self
                .labelled
                .iter()
                .copied()
                .filter(|round| {
                    let review = self.reviews.iter().find(|review| review.round == *round);
                    review.is_some_and(|review| {
                        review.stopped
                            && !review.harmful
                            && (budget.start..budget.end).contains(&review.sequence)
                    })
                })
                .collect();
            assert_eq!(window.false_stops, rounds.len() as u64);
            assert_eq!(
                window.total_cost,
                u128::from(COST_PER_STOP) * rounds.len() as u128
            );
            // Labels come late, so the incident belongs to the period of the stop and
            // to the label that used up the budget.
            let opened_by = rounds.get(STOPS_ALLOWED as usize - 1);
            let incident = window.incident.as_ref();
            assert_eq!(
                incident.map(|incident| &incident.opened_by_round),
                opened_by
            );
            if let Some(incident) = incident {
                assert_eq!(incident.rounds, rounds.into_iter().collect());
            }
        }
    }

    /// The report for the operator says the same as the list.
    fn check_printed_report(&self) {
        let text = self.authority.helper_report().unwrap();
        let limits = Limits {
            max_bytes: 1 << 20,
            max_depth: 8,
            max_items: 1 << 16,
            max_string_bytes: 512,
        };
        let json = strict_json::parse(text.as_bytes(), limits).unwrap();
        let rows = |json: &Json, name: &str| json.get(name).unwrap().as_array().unwrap().to_vec();
        let word = |json: &Json, name: &str| json.get(name).unwrap().as_str().unwrap().to_owned();

        let helpers = rows(&json, "helpers");
        assert_eq!(helpers.len(), HELPERS.len());
        for (row, (name, family)) in helpers.iter().zip(HELPERS) {
            assert_eq!(word(row, "helper"), name);
            assert_eq!(word(row, "family"), family);
            assert_eq!(word(row, "counted"), self.weights[name].to_string());
            let open: Vec<_> = rows(row, "open_holds")
                .iter()
                .map(|hold| word(hold, "round"))
                .collect();
            let expected: Vec<_> = self
                .open_holds(name)
                .into_iter()
                .map(|review| review.round.to_string())
                .collect();
            assert_eq!(open, expected);
            let campaigns = rows(row, "campaigns");
            assert_eq!(campaigns.len(), self.activated.len());
            for (printed, change) in campaigns.iter().zip(&self.activated) {
                let report = &change.report;
                let generation = report.generations[name].to_string();
                assert_eq!(word(printed, "generation"), generation);
                assert_eq!(
                    printed.get("change").unwrap().is_null(),
                    !change.selections.contains_key(name)
                );
                let scores = batch(&report.cases, &report.entries);
                for (area, score) in rows(printed, "areas").iter().zip(scores[name].values()) {
                    for (column, number) in [
                        ("violations", u128::from(score.violations)),
                        ("held", u128::from(score.true_positives)),
                        ("held_in_time", u128::from(score.timely_true_positives)),
                        ("lead", score.lead_time_credit),
                        ("safe", u128::from(score.safe)),
                        ("false_alarms", u128::from(score.false_positives)),
                    ] {
                        assert_eq!(word(area, column), number.to_string(), "{column}");
                    }
                }
            }
        }
        let codes: Vec<Vec<String>> = rows(&json, "refused")
            .iter()
            .map(|refusal| rows(refusal, "reasons"))
            .map(|reasons| reasons.iter().map(|row| word(row, "reason")).collect())
            .collect();
        let expected: Vec<Vec<String>> = self
            .refused
            .iter()
            .map(|(_, _, objections)| objections.iter().map(|o| o.code().to_owned()).collect())
            .collect();
        assert_eq!(codes, expected);
    }
}

fn run(seed: u64) -> Season {
    let mut season = Season::new(seed);
    let mut open = None;
    for quarter in 1..=QUARTERS {
        for _ in 0..4 + season.random.below(4) {
            season.review();
            open = season.advance(open);
        }
        while open.is_some() {
            season.review();
            open = season.advance(open);
        }
        open = Some(season.open_campaign(quarter));
    }
    while open.is_some() {
        season.review();
        open = season.advance(open);
    }
    season.check_printed_report();
    let used_up = season.andon.windows().values();
    season.seen.incidents = used_up.filter(|window| window.incident.is_some()).count() as u64;
    season
}

#[test]
fn every_number_of_forty_seasons_agrees_with_a_second_calculation() {
    let mut total = Seen::default();
    for seed in SEEDS {
        let seen = run(seed).seen;
        println!("seed {seed}: {seen:?}");
        total.reviews += seen.reviews;
        total.promoted += seen.promoted;
        total.demoted += seen.demoted;
        total.rotated += seen.rotated;
        total.settled_after_censoring += seen.settled_after_censoring;
        total.asked_again += seen.asked_again;
        total.incidents += seen.incidents;
        for (code, count) in seen.refused {
            *total.refused.entry(code).or_default() += count;
        }
    }
    println!("all seeds: {total:?}");
    // The comparison would say little about what never happened.
    for (what, count) in [
        ("promoted", total.promoted),
        ("demoted", total.demoted),
        ("rotated", total.rotated),
        ("settled after censoring", total.settled_after_censoring),
        ("asked again", total.asked_again),
        ("incidents", total.incidents),
    ] {
        assert!(count > 0, "no season had this: {what}");
    }
    for code in [
        "without_attack_metrics",
        "below_requirements",
        "after_uncounted_hold",
    ] {
        assert!(total.refused.contains_key(code), "never refused: {code}");
    }
}

#[test]
fn one_entry_left_out_of_a_season_is_noticed() {
    let mut noticed = 0;
    for seed in SEEDS.take(5) {
        let season = run(seed);
        for (place, change) in season.activated.iter().enumerate() {
            let report = &change.report;
            let recorded: Scores = HELPERS
                .iter()
                .map(|(name, _)| {
                    let entry = season.authority.helper_record(name).nth(place).unwrap();
                    ((*name).into(), entry.scores.clone())
                })
                .collect();
            assert_eq!(batch(&report.cases, &report.entries), recorded);
            for left_out in 0..report.entries.len() {
                let mut entries = report.entries.clone();
                let gone = entries.remove(left_out);
                // A censored label was replaced by a final one, so it is in no number.
                let replaced = matches!(gone, Entry::Label(_, _, LabelVerdict::Censored));
                assert_eq!(batch(&report.cases, &entries) == recorded, replaced);
                noticed += u64::from(!replaced);
            }
        }
    }
    assert!(noticed > 0);
}
