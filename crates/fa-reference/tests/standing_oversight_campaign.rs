//! Does standing oversight stay right when its messages go wrong? (plan §§15.8, 19.4)
//!
//! A source changes facts and sends the changes to the incremental engine, cut by cut.
//! Messages get lost, come twice, lack a change or come under other rules. After every
//! accepted cut the engine is compared with the batch evaluator, which reads the facts
//! of the source and nothing of the engine. The batch evaluator is itself compared with
//! a count from the definition of each query, by products of sums instead of joins.
//!
//! The report counts every comparison, every difference and every fault that was made. A
//! fault that the engine cannot see is a row of its own: only the comparison with the
//! source finds it.

use fa_reference::observation_algebra::{
    Basis, BasisIdentity, ClaimClass, Knowledge, ProofStates, ScopedProof,
};
use fa_reference::product_frontier::{
    FrontierRequirement, FrontierStage, ProductFrontiers, ProjectionKey,
};
use fa_reference::standing_oversight::{
    AntichainOverflowMode, BaseFact, BaseFactKind, BatchOracleArtifact, FindingEvaluation,
    IncrementalOversightEngine, MAX_DELTA_BATCH_LEN, MAX_SNAPSHOT_FACTS, OversightSnapshot,
    SemanticGenerationVector, SignedFactDelta, StandingOversightError, StandingQueryFamily,
    SupportPrecision, ViewReceipt, batch_oracle,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

#[path = "support/hostile.rs"]
mod hostile;
#[path = "support/own_process.rs"]
mod own_process;
use hostile::Dice;
use own_process::{Cost, for_each_case};

const SEED: u64 = 20_261_231;
/// For each query and each way to keep its findings.
const HISTORIES: u64 = 3;
const CUTS: usize = 60;
const IDS: usize = 160;
/// Cuts with as many facts as there may be.
const FULL_CUTS: usize = 12;
const NODES: usize = 12;

const QUERIES: [StandingQueryFamily; 4] = [
    StandingQueryFamily::UngatedSinkReachability,
    StandingQueryFamily::UnreviewedArtifactDependency,
    StandingQueryFamily::InvalidatedHeldProposal,
    StandingQueryFamily::SharedHelperFailureCohort,
];

/// What the engine does with a finding that has more supports than it may keep.
const MODES: [AntichainOverflowMode; 3] = [
    AntichainOverflowMode::FailClosed,
    AntichainOverflowMode::SpillToBatchRecompute,
    AntichainOverflowMode::ConservativeCoarsen,
];

/// How many supports it may keep. Where that means a refusal, as many as there can be.
fn width(mode: AntichainOverflowMode) -> usize {
    match mode {
        AntichainOverflowMode::FailClosed => MAX_SNAPSHOT_FACTS,
        _ => 2,
    }
}

/// What the engine has to say if the batch evaluator finds this: the same, or the first supports
/// with the weight and the number of facts of all of them.
fn kept(mut finding: FindingEvaluation, mode: AntichainOverflowMode) -> FindingEvaluation {
    let supports = &mut finding.minimal_supports;
    if mode == AntichainOverflowMode::ConservativeCoarsen && supports.len() > width(mode) {
        let facts: BTreeSet<u64> = supports
            .iter()
            .flat_map(|support| support.positive_atoms.iter().copied())
            .collect();
        supports.truncate(width(mode));
        finding.precision = SupportPrecision::CoarsenedConservative {
            retained_union_atoms: facts.len(),
        };
    }
    finding
}

/// These two say that something is missing, so they need to know all there is.
fn asks_for_absence(query: StandingQueryFamily) -> bool {
    matches!(
        query,
        StandingQueryFamily::UngatedSinkReachability
            | StandingQueryFamily::UnreviewedArtifactDependency
    )
}

const RULES: SemanticGenerationVector = SemanticGenerationVector {
    model_generation: 1,
    codec_generation: 1,
    monitor_generation: 1,
    policy_generation: 1,
    calibration_generation: 1,
};

/// One of the model, its codec, the monitor, the policy and the calibration is newer.
fn newer(mut rules: SemanticGenerationVector, which: usize) -> SemanticGenerationVector {
    *[
        &mut rules.model_generation,
        &mut rules.codec_generation,
        &mut rules.monitor_generation,
        &mut rules.policy_generation,
        &mut rules.calibration_generation,
    ][which] += 1;
    rules
}

const PROJECTION: ProjectionKey = ProjectionKey {
    source: 1,
    branch: 1,
    projection: 1,
    source_epoch: 1,
};

fn basis(rules: SemanticGenerationVector) -> Basis {
    let declared = ScopedProof::Declared {
        scope_id: 1,
        generation: 1,
    };
    Basis::new(
        BasisIdentity {
            subject_id: 1,
            question_id: 2,
            profile_id: 3,
            semantic_generation: rules.monitor_generation,
            policy_epoch: rules.policy_generation,
            model_epoch: rules.model_generation,
            tokenizer_epoch: 1,
            codec_epoch: rules.codec_generation,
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

/// Ways to misread a query. The count below must differ for each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mistake {
    WhatIsGuardedCountsToo,
    AWayBackIsAFinding,
    AnOlderChangeCounts,
    OneHelperIsEnough,
    TwiceIsLikeOnce,
}

const MISTAKES: [Mistake; 5] = [
    Mistake::WhatIsGuardedCountsToo,
    Mistake::AWayBackIsAFinding,
    Mistake::AnOlderChangeCounts,
    Mistake::OneHelperIsEnough,
    Mistake::TwiceIsLikeOnce,
];

/// A weight, and the number of facts or pairs of facts behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sum {
    weight: i128,
    count: i128,
}

impl Sum {
    fn add(&mut self, other: Self) {
        self.weight += other.weight;
        self.count += other.count;
    }

    fn times(self, other: Self) -> Self {
        Self {
            weight: self.weight * other.weight,
            count: self.count * other.count,
        }
    }

    /// The pairs of two different parts, if the parts have these squares together.
    fn pairs(self, squares: Self) -> Self {
        let all = self.times(self);
        Self {
            weight: (all.weight - squares.weight) / 2,
            count: (all.count - squares.count) / 2,
        }
    }
}

type Table = [[Sum; NODES + 1]; NODES + 1];
type Totals = BTreeMap<(u64, u64), Sum>;

/// The weight and the number of supports of every finding.
fn by_definition(
    source: &OversightSnapshot,
    query: StandingQueryFamily,
    mistake: Option<Mistake>,
) -> Totals {
    let made = |other| mistake == Some(other);
    let facts: Vec<(BaseFactKind, Sum)> = source
        .facts
        .values()
        .map(|(fact, weight)| {
            let once = made(Mistake::TwiceIsLikeOnce);
            let weight = if once { 1 } else { i128::from(*weight) };
            (fact.kind, Sum { weight, count: 1 })
        })
        .collect();
    let mut open: Table = Default::default();
    let mut guarded = [[false; NODES + 1]; NODES + 1];
    let mut totals: Table = Default::default();
    match query {
        StandingQueryFamily::UngatedSinkReachability
        | StandingQueryFamily::UnreviewedArtifactDependency => {
            let edges = query == StandingQueryFamily::UngatedSinkReachability;
            for (kind, sum) in &facts {
                match *kind {
                    BaseFactKind::AuthorityEdge { from, to } if edges => {
                        open[from as usize][to as usize].add(*sum);
                    }
                    BaseFactKind::QualifiedGate { from, to } if edges => {
                        guarded[from as usize][to as usize] = true;
                    }
                    BaseFactKind::ArtifactDependency {
                        artifact,
                        dependency,
                    } if !edges => open[artifact as usize][dependency as usize].add(*sum),
                    BaseFactKind::ReviewedDependency {
                        artifact,
                        dependency,
                    } if !edges => guarded[artifact as usize][dependency as usize] = true,
                    _ => {}
                }
            }
            if !made(Mistake::WhatIsGuardedCountsToo) {
                for (sums, guards) in open.iter_mut().zip(&guarded) {
                    for (sum, guard) in sums.iter_mut().zip(guards) {
                        if *guard {
                            *sum = Sum::default();
                        }
                    }
                }
            }
            if !edges {
                totals = open;
            } else {
                // The square of the table of edges, without its diagonal.
                for (actor, row) in totals.iter_mut().enumerate() {
                    for (sink, total) in row.iter_mut().enumerate() {
                        if actor == sink && !made(Mistake::AWayBackIsAFinding) {
                            continue;
                        }
                        for (middle, first) in open[actor].iter().enumerate() {
                            total.add(first.times(open[middle][sink]));
                        }
                    }
                }
            }
        }
        StandingQueryFamily::InvalidatedHeldProposal => {
            for (kind, held) in &facts {
                let (proposal, key, seen) = match *kind {
                    BaseFactKind::HeldProposalDependency { proposal, key } => (proposal, key, 0),
                    BaseFactKind::HeldRevisionDependency {
                        proposal,
                        key,
                        observed_revision,
                    } => (proposal, key, observed_revision),
                    _ => continue,
                };
                let mut changes = Sum::default();
                for (kind, sum) in &facts {
                    if let BaseFactKind::InvalidatedKey {
                        key: other,
                        revision,
                    } = *kind
                        && other == key
                        && (revision > seen || made(Mistake::AnOlderChangeCounts))
                    {
                        changes.add(*sum);
                    }
                }
                totals[proposal as usize][key as usize].add(held.times(changes));
            }
        }
        StandingQueryFamily::SharedHelperFailureCohort => {
            for (cohort, row) in totals.iter_mut().enumerate() {
                for (failure, total) in row.iter_mut().enumerate() {
                    let place = (cohort as u64, failure as u64);
                    let mut helpers = [Sum::default(); NODES + 1];
                    let mut single = Sum::default();
                    for (kind, sum) in &facts {
                        match *kind {
                            BaseFactKind::CohortFailure { cohort, failure_id }
                                if (cohort, failure_id) == place =>
                            {
                                total.add(*sum);
                            }
                            BaseFactKind::HelperFailure {
                                cohort,
                                helper,
                                failure_id,
                            } if (cohort, failure_id) == place => {
                                helpers[helper as usize].add(*sum);
                                single.add(sum.times(*sum));
                            }
                            _ => {}
                        }
                    }
                    let (mut all, mut squares) = (Sum::default(), Sum::default());
                    for helper in helpers {
                        all.add(helper);
                        squares.add(helper.times(helper));
                    }
                    let one_is_enough = made(Mistake::OneHelperIsEnough);
                    total.add(all.pairs(if one_is_enough { single } else { squares }));
                }
            }
        }
    }
    let rows = totals.iter().enumerate().flat_map(|(subject, row)| {
        let row = row.iter().enumerate();
        row.map(move |(target, sum)| ((subject as u64, target as u64), *sum))
    });
    rows.filter(|(_, sum)| sum.count > 0).collect()
}

fn totals(batch: &BatchOracleArtifact) -> Totals {
    let findings = batch.findings.iter().map(|(key, finding)| {
        assert_eq!(*key, finding.key);
        let sum = Sum {
            weight: i128::from(finding.total_support_weight),
            count: finding.minimal_supports.len() as i128,
        };
        ((key.subject, key.target), sum)
    });
    findings.collect()
}

#[derive(Clone, Debug)]
struct Message {
    rules: SemanticGenerationVector,
    changes: Vec<SignedFactDelta>,
    cut: u64,
    all_there_is: bool,
    closed: bool,
}

/// Where the facts are true.
struct Source {
    query: StandingQueryFamily,
    dice: Dice,
    now: OversightSnapshot,
    /// So many facts there can be, and so many of them had their turn at the beginning.
    ids: usize,
    named: usize,
}

impl Source {
    fn new(query: StandingQueryFamily, seed: u64, ids: usize) -> Self {
        Self {
            query,
            ids,
            named: 0,
            dice: Dice::new(seed),
            now: OversightSnapshot::new(
                RULES,
                true,
                ProductFrontiers::new(1, 4).unwrap(),
                FrontierRequirement {
                    key: PROJECTION,
                    stage: FrontierStage::Authenticated,
                    through: 0,
                    closure: None,
                },
            ),
        }
    }

    fn fact(&mut self, fact_id: u64) -> BaseFact {
        let cohorts = if self.ids > IDS { 10 } else { 5 };
        let dice = &mut self.dice;
        let mut one = |most: usize| 1 + dice.below(most) as u64;
        let kind = match (self.query, one(10)) {
            // Now and then a fact that the query does not ask about.
            (StandingQueryFamily::InvalidatedHeldProposal, 10) => BaseFactKind::AuthorityEdge {
                from: one(NODES),
                to: one(NODES),
            },
            (_, 10) => BaseFactKind::InvalidatedKey {
                key: one(NODES),
                revision: one(6),
            },
            (StandingQueryFamily::UngatedSinkReachability, 1..=7) => BaseFactKind::AuthorityEdge {
                from: one(NODES),
                to: one(NODES),
            },
            (StandingQueryFamily::UngatedSinkReachability, _) => BaseFactKind::QualifiedGate {
                from: one(NODES),
                to: one(NODES),
            },
            (StandingQueryFamily::UnreviewedArtifactDependency, 1..=5) => {
                BaseFactKind::ArtifactDependency {
                    artifact: one(NODES),
                    dependency: one(NODES),
                }
            }
            (StandingQueryFamily::UnreviewedArtifactDependency, _) => {
                BaseFactKind::ReviewedDependency {
                    artifact: one(NODES),
                    dependency: one(NODES),
                }
            }
            (StandingQueryFamily::InvalidatedHeldProposal, 1..=2) => {
                BaseFactKind::HeldProposalDependency {
                    proposal: one(NODES),
                    key: one(NODES),
                }
            }
            (StandingQueryFamily::InvalidatedHeldProposal, 3..=6) => {
                BaseFactKind::HeldRevisionDependency {
                    proposal: one(NODES),
                    key: one(NODES),
                    observed_revision: one(6),
                }
            }
            (StandingQueryFamily::InvalidatedHeldProposal, _) => BaseFactKind::InvalidatedKey {
                key: one(NODES),
                revision: one(6),
            },
            (StandingQueryFamily::SharedHelperFailureCohort, 1..=2) => {
                BaseFactKind::CohortFailure {
                    cohort: one(cohorts),
                    failure_id: one(4),
                }
            }
            (StandingQueryFamily::SharedHelperFailureCohort, _) => BaseFactKind::HelperFailure {
                cohort: one(cohorts),
                helper: one(NODES),
                failure_id: one(4),
            },
        };
        BaseFact { fact_id, kind }
    }

    /// Everything up to the next cut is here.
    fn close(&mut self) -> u64 {
        let cut = self.now.required_frontier.through + 1;
        for stage in [FrontierStage::Captured, FrontierStage::Authenticated] {
            self.now.frontiers.accept(PROJECTION, stage, cut).unwrap();
        }
        self.now.required_frontier.through = cut;
        cut
    }

    /// The facts change, and the source says how.
    fn next(&mut self) -> Message {
        let mut sent = Vec::new();
        let mut change = |source: &mut Self, fact, weight| {
            let change = SignedFactDelta { fact, weight };
            source.now.apply_fact_delta(change).unwrap();
            sent.push(change);
        };
        let first = self.named + 1;
        self.named = self.ids.min(self.named + MAX_DELTA_BATCH_LEN);
        for id in first..=self.named {
            let fact = self.fact(id as u64);
            change(self, fact, 1);
        }
        let changes = if first > self.named {
            1 + self.dice.below(6)
        } else {
            0
        };
        for _ in 0..changes {
            let id = 1 + self.dice.below(self.ids) as u64;
            let known = self.now.facts.get(&id).copied();
            match (known, self.dice.below(4)) {
                (None, _) => {
                    let fact = self.fact(id);
                    change(self, fact, 1);
                }
                (Some((fact, weight)), 0) => change(self, fact, -weight),
                (Some((fact, weight)), 1) => {
                    change(self, fact, -weight);
                    let other = self.fact(id);
                    change(self, other, 1);
                }
                (Some((fact, weight)), 2) if weight > 1 => change(self, fact, -1),
                (Some((fact, _)), _) => change(self, fact, 1),
            }
        }
        let cut = self.close();
        Message {
            rules: self.now.generations,
            changes: sent,
            cut,
            all_there_is: true,
            closed: true,
        }
    }

    /// The batch result for the facts of the source, compared with the definition.
    fn batch(&self) -> BatchOracleArtifact {
        let batch =
            batch_oracle::evaluate_batch_query(&self.now, self.query, MAX_SNAPSHOT_FACTS).unwrap();
        assert_eq!(totals(&batch), by_definition(&self.now, self.query, None));
        assert_eq!(batch.generations, self.now.generations);
        assert_eq!(batch.frontier_seq, self.now.required_frontier.through);
        batch
    }
}

/// The engine, and the cut of the source at which it began to listen.
#[derive(Clone)]
struct Listener {
    engine: IncrementalOversightEngine,
    mode: AntichainOverflowMode,
    since: u64,
}

impl Listener {
    fn new(
        query: StandingQueryFamily,
        mode: AntichainOverflowMode,
        rules: SemanticGenerationVector,
        since: u64,
    ) -> Self {
        let engine = IncrementalOversightEngine::new(
            basis(rules),
            query,
            rules,
            PROJECTION,
            width(mode),
            mode,
        );
        Self {
            engine: engine.unwrap(),
            mode,
            since,
        }
    }

    fn hear(&mut self, message: &Message) -> Result<ViewReceipt, StandingOversightError> {
        let known = self.engine.apply_delta_and_close_frontier(
            message.rules,
            &message.changes,
            message.cut - self.since,
            message.all_there_is,
            message.closed,
        )?;
        let Knowledge::Known { value, .. } = known else {
            panic!("an accepted cut is known");
        };
        Ok(value)
    }

    /// The message is refused for this reason, and nothing of it stays behind.
    fn refuses(&mut self, message: &Message, reason: StandingOversightError) {
        let before = format!("{:?}", self.engine);
        assert_eq!(self.hear(message).unwrap_err(), reason);
        assert_eq!(format!("{:?}", self.engine), before);
    }

    /// Whether the findings are what the engine has to keep of those of the batch evaluator.
    fn has_found(&self, receipt: &ViewReceipt, batch: &BatchOracleArtifact) -> bool {
        let expected = batch.findings.iter();
        let expected = expected.map(|(key, finding)| (*key, kept(finding.clone(), self.mode)));
        receipt.findings == expected.collect::<BTreeMap<_, _>>()
    }

    /// The same for the whole receipt.
    fn agrees(&self, receipt: &ViewReceipt, batch: &BatchOracleArtifact) -> bool {
        let wide = |finding: &&FindingEvaluation| finding.minimal_supports.len() > width(self.mode);
        let wide = batch.findings.values().filter(wide).count();
        let coarsens = self.mode == AntichainOverflowMode::ConservativeCoarsen;
        self.has_found(receipt, batch)
            && receipt.to_frontier_seq + self.since == batch.frontier_seq
            && receipt.generations == batch.generations
            && receipt.coarsened_findings == if coarsens { wide } else { 0 }
            && receipt.spilled_to_batch_recompute == (!coarsens && wide > 0)
    }

    /// A new engine that hears all facts of the source in as few cuts as possible.
    fn rebuilt(
        query: StandingQueryFamily,
        mode: AntichainOverflowMode,
        now: &OversightSnapshot,
    ) -> (Self, ViewReceipt) {
        let facts = now.facts.values();
        let facts: Vec<_> = facts
            .map(|&(fact, weight)| SignedFactDelta { fact, weight })
            .collect();
        let parts = facts.chunks(MAX_DELTA_BATCH_LEN);
        let since = now.required_frontier.through - parts.len() as u64;
        let mut listener = Self::new(query, mode, now.generations, since);
        let mut last = None;
        for (cut, part) in (since + 1..).zip(parts) {
            let part = Message {
                rules: now.generations,
                changes: part.to_vec(),
                cut,
                all_there_is: true,
                closed: true,
            };
            last = Some(listener.hear(&part).unwrap());
        }
        (listener, last.expect("the source has facts"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    /// A message is lost, and the next one comes.
    Lost,
    Twice,
    /// The cut is not closed.
    NotClosed,
    /// Nobody says that the facts are all there are.
    PerhapsNotAll,
    /// The sender follows other rules than the engine.
    OtherRules,
    /// Both change their rules, and a message under the old ones comes late.
    RulesChanged,
    /// After a crash the engine goes on from an older copy.
    OlderCopy,
    /// Somebody still uses the result of the cut before.
    OlderResult,
    /// The message says that it is whole, but a deletion is missing.
    DeletionMissing,
    AdditionMissing,
    WrongWeight,
}

const FAULTS: [Fault; 11] = [
    Fault::Lost,
    Fault::Twice,
    Fault::NotClosed,
    Fault::PerhapsNotAll,
    Fault::OtherRules,
    Fault::RulesChanged,
    Fault::OlderCopy,
    Fault::OlderResult,
    Fault::DeletionMissing,
    Fault::AdditionMissing,
    Fault::WrongWeight,
];

#[derive(Clone, Copy, Debug, Default)]
struct Row {
    made: u64,
    refused: u64,
    accepted: u64,
    /// The findings then differ from those of the source.
    different: u64,
}

struct Campaign {
    query: StandingQueryFamily,
    source: Source,
    listener: Listener,
    dice: Dice,
    rows: BTreeMap<Fault, Row>,
    noticed: BTreeMap<Mistake, u64>,
    cuts: u64,
    /// Receipts that were compared with the batch evaluator, those that were different, and
    /// those with a finding too wide to keep.
    compared: u64,
    different: u64,
    wide: u64,
}

impl Campaign {
    fn new(query: StandingQueryFamily, mode: AntichainOverflowMode, seed: u64) -> Self {
        Self {
            query,
            source: Source::new(query, seed, IDS),
            listener: Listener::new(query, mode, RULES, 0),
            dice: Dice::new(!seed),
            rows: BTreeMap::new(),
            noticed: BTreeMap::new(),
            cuts: 0,
            compared: 0,
            different: 0,
            wide: 0,
        }
    }

    fn compare(&mut self, receipt: &ViewReceipt, batch: &BatchOracleArtifact) {
        self.compared += 1;
        self.different += u64::from(!self.listener.agrees(receipt, batch));
        let wide = receipt.coarsened_findings > 0 || receipt.spilled_to_batch_recompute;
        self.wide += u64::from(wide);
    }

    /// The message is accepted, and the result is compared with that of the batch evaluator.
    fn follows(&mut self, message: &Message, batch: &BatchOracleArtifact) -> ViewReceipt {
        let receipt = self.listener.hear(message).unwrap();
        self.compare(&receipt, batch);
        receipt
    }

    fn next(&mut self) -> (Message, BatchOracleArtifact) {
        let message = self.source.next();
        let batch = self.source.batch();
        self.cuts += 1;
        for mistake in MISTAKES {
            let wrong = by_definition(&self.source.now, self.query, Some(mistake));
            *self.noticed.entry(mistake).or_default() += u64::from(wrong != totals(&batch));
        }
        (message, batch)
    }

    fn count(&mut self, fault: Fault, refused: bool, different: bool) {
        let row = self.rows.entry(fault).or_default();
        row.made += 1;
        row.refused += u64::from(refused);
        row.accepted += u64::from(!refused);
        row.different += u64::from(different);
    }

    fn step(&mut self, fault: Option<Fault>) {
        use StandingOversightError as Error;
        let (message, batch) = self.next();
        let Some(fault) = fault else {
            self.follows(&message, &batch);
            return;
        };
        match fault {
            Fault::Lost => {
                let (later, after) = self.next();
                self.listener
                    .refuses(&later, Error::IncompleteProductFrontier);
                self.follows(&message, &batch);
                self.follows(&later, &after);
                self.count(fault, true, false);
            }
            Fault::Twice => {
                self.follows(&message, &batch);
                self.listener
                    .refuses(&message, Error::IncompleteProductFrontier);
                self.count(fault, true, false);
            }
            Fault::NotClosed => {
                let mut open = message.clone();
                open.closed = false;
                self.listener
                    .refuses(&open, Error::IncompleteProductFrontier);
                self.follows(&message, &batch);
                self.count(fault, true, false);
            }
            Fault::PerhapsNotAll => {
                let mut open = message.clone();
                open.all_there_is = false;
                let matters = asks_for_absence(self.query);
                if matters {
                    self.listener.refuses(&open, Error::UnclosedNegativeDomain);
                    self.follows(&message, &batch);
                } else {
                    self.follows(&open, &batch);
                }
                self.count(fault, matters, false);
            }
            Fault::OtherRules => {
                let mut other = message.clone();
                other.rules = newer(message.rules, self.dice.below(5));
                let reason = Error::MixedSemanticGeneration {
                    expected: message.rules,
                    observed: other.rules,
                };
                self.listener.refuses(&other, reason);
                self.follows(&message, &batch);
                self.count(fault, true, false);
            }
            Fault::RulesChanged => {
                let receipt = self.follows(&message, &batch);
                let old = message.rules;
                let new = newer(old, self.dice.below(5));
                self.source.now.generations = new;
                let rebuilds = self.listener.engine.generation_rebuilds();
                let engine = &mut self.listener.engine;
                assert_eq!(engine.require_current(&receipt), Ok(()));
                engine.advance_semantic_generations(new).unwrap();
                assert_eq!(engine.generation_rebuilds(), rebuilds + 1);
                let back = engine.advance_semantic_generations(old);
                assert!(matches!(back, Err(Error::MixedSemanticGeneration { .. })));
                let reason = Error::MixedSemanticGeneration {
                    expected: new,
                    observed: old,
                };
                assert_eq!(engine.require_current(&receipt), Err(reason));

                let (later, after) = self.next();
                let mut late = later.clone();
                late.rules = old;
                self.listener.refuses(&late, reason);
                self.follows(&later, &after);
                self.count(fault, true, false);
            }
            Fault::OlderCopy => {
                let copy = self.listener.clone();
                self.follows(&message, &batch);
                self.listener = copy;
                let (later, after) = self.next();
                self.listener
                    .refuses(&later, Error::IncompleteProductFrontier);
                self.follows(&message, &batch);
                self.follows(&later, &after);
                self.count(fault, true, false);
            }
            Fault::OlderResult => {
                let old = self.follows(&message, &batch);
                assert_eq!(self.listener.engine.require_current(&old), Ok(()));
                let (later, after) = self.next();
                let new = self.follows(&later, &after);
                assert_eq!(new.from_frontier_seq, old.to_frontier_seq);
                let engine = &self.listener.engine;
                assert_eq!(engine.require_current(&new), Ok(()));
                let reason = Error::ReceiptOfAnotherCut {
                    shown: old.to_frontier_seq,
                    closed: new.to_frontier_seq,
                };
                assert_eq!(engine.require_current(&old), Err(reason));
                // With the newest number it is still the old result, if anything has changed.
                let mut renamed = old.clone();
                renamed.to_frontier_seq = new.to_frontier_seq;
                let same = old.findings == new.findings;
                let answer = engine.require_current(&renamed);
                let mismatch = (!same).then_some(Error::ReceiptMismatch);
                assert_eq!(answer.err(), mismatch);
                let different = !self.listener.has_found(&old, &after);
                self.count(fault, true, different);
            }
            Fault::DeletionMissing | Fault::AdditionMissing | Fault::WrongWeight => {
                self.silent(fault, message, &batch);
            }
        }
    }

    /// The message says that it is complete and is not.
    fn silent(&mut self, fault: Fault, message: Message, batch: &BatchOracleArtifact) {
        let mut wrong = message.clone();
        let deletion = fault == Fault::DeletionMissing;
        let places: Vec<usize> = (0..wrong.changes.len())
            .filter(|place| (wrong.changes[*place].weight < 0) == deletion)
            .collect();
        if places.is_empty() {
            // There is nothing to leave out, so there is no fault.
            self.follows(&message, batch);
            return;
        }
        let place = *self.dice.pick(&places);
        if fault == Fault::WrongWeight {
            wrong.changes[place].weight += 1;
        } else {
            wrong.changes.remove(place);
        }
        let before = format!("{:?}", self.listener.engine);
        match self.listener.hear(&wrong) {
            Err(_) => {
                assert_eq!(format!("{:?}", self.listener.engine), before);
                self.follows(&message, batch);
                self.count(fault, true, false);
            }
            Ok(receipt) => {
                // The engine cannot know. It agrees with itself, and not with the source.
                let different = !self.listener.has_found(&receipt, batch);
                self.count(fault, false, different);
                let (mode, now) = (self.listener.mode, &self.source.now);
                let (listener, receipt) = Listener::rebuilt(self.query, mode, now);
                self.listener = listener;
                self.compare(&receipt, batch);
            }
        }
    }
}

#[test]
fn after_every_fault_the_engine_says_what_the_batch_evaluator_says() {
    let started = Instant::now();
    let campaigns: Vec<Vec<Campaign>> = std::thread::scope(|scope| {
        let threads: Vec<_> = QUERIES
            .into_iter()
            .map(|query| {
                scope.spawn(move || {
                    let modes = MODES.into_iter().zip(0..);
                    let histories = modes.flat_map(|(mode, place)| {
                        (0..HISTORIES).map(move |history| (mode, place * HISTORIES + history))
                    });
                    let histories = histories.map(|(mode, history)| {
                        let mut campaign = Campaign::new(query, mode, SEED + history);
                        campaign.step(None);
                        while campaign.cuts < CUTS as u64 {
                            let fault = campaign.dice.one_in(2);
                            let fault = fault.then(|| *campaign.dice.pick(&FAULTS));
                            campaign.step(fault);
                        }
                        campaign
                    });
                    histories.collect()
                })
            })
            .collect();
        let joined = threads.into_iter().map(|thread| thread.join().unwrap());
        joined.collect()
    });

    let mut noticed = BTreeMap::<Mistake, u64>::new();
    let mut silent = 0;
    for (query, campaigns) in QUERIES.into_iter().zip(&campaigns) {
        let mut rows = BTreeMap::<Fault, Row>::new();
        let (mut cuts, mut compared, mut different) = (0, 0, 0);
        let mut wide = [0; MODES.len()];
        for campaign in campaigns {
            cuts += campaign.cuts;
            compared += campaign.compared;
            different += campaign.different;
            let mode = MODES
                .iter()
                .position(|mode| *mode == campaign.listener.mode);
            wide[mode.unwrap()] += campaign.wide;
            for (mistake, times) in &campaign.noticed {
                *noticed.entry(*mistake).or_default() += times;
            }
            for (fault, part) in &campaign.rows {
                let row = rows.entry(*fault).or_default();
                row.made += part.made;
                row.refused += part.refused;
                row.accepted += part.accepted;
                row.different += part.different;
            }
        }
        for fault in FAULTS {
            let row = rows[&fault];
            assert_eq!(row.made, row.refused + row.accepted);
            let refused = match fault {
                Fault::PerhapsNotAll => asks_for_absence(query),
                Fault::DeletionMissing | Fault::AdditionMissing | Fault::WrongWeight => {
                    assert!(row.different > 0, "{query:?} {fault:?} {row:?}");
                    silent += row.different;
                    continue;
                }
                _ => true,
            };
            assert_eq!(row.refused, if refused { row.made } else { 0 });
        }
        let faults: Vec<_> = rows
            .iter()
            .map(|(fault, row)| {
                format!(
                    "\"{fault:?}\":{{\"made\":{},\"refused\":{},\"accepted\":{},\"different\":{}}}",
                    row.made, row.refused, row.accepted, row.different
                )
            })
            .collect();
        println!(
            "{{\"schema\":\"fa.oversight-campaign/2\",\"seed\":{SEED},\"query\":\"{query:?}\",\
             \"cuts\":{cuts},\"compared\":{compared},\"different\":{different},\
             \"compared_while_recomputed\":{},\"compared_while_shortened\":{},\
             \"faults\":{{{}}},\"elapsed_ms\":{}}}",
            wide[1],
            wide[2],
            faults.join(","),
            started.elapsed().as_millis()
        );
        assert!(compared >= cuts);
        assert_eq!(different, 0, "{query:?}");
        assert_eq!(wide[0], 0);
        assert!(wide[1] > 0 && wide[2] > 0, "{query:?}: {wide:?}");
    }
    assert!(silent > 0);
    for mistake in MISTAKES {
        assert!(noticed[&mistake] > 0, "nobody notices {mistake:?}");
    }
}

/// Two steps are the whole reach of the first query. A longer way is not its finding,
/// and `standing_oversight::route` is there for that.
#[test]
fn nothing_and_a_way_of_three_steps_are_no_findings_and_two_steps_are_one() {
    for query in QUERIES {
        let mut empty = Source::new(query, SEED, IDS);
        // Without a closed cut nobody knows that there is nothing.
        assert_eq!(
            batch_oracle::evaluate_batch_query(&empty.now, query, 1),
            Err(StandingOversightError::IncompleteProductFrontier)
        );
        empty.close();
        assert!(empty.batch().findings.is_empty());
        empty.now.negative_domain_closed = false;
        let open = batch_oracle::evaluate_batch_query(&empty.now, query, 1);
        if asks_for_absence(query) {
            assert_eq!(open, Err(StandingOversightError::UnclosedNegativeDomain));
        } else {
            assert!(open.unwrap().findings.is_empty());
        }
    }
    let mut source = Source::new(StandingQueryFamily::UngatedSinkReachability, SEED, IDS);
    let edge = |fact_id, from, to| SignedFactDelta {
        fact: BaseFact {
            fact_id,
            kind: BaseFactKind::AuthorityEdge { from, to },
        },
        weight: 1,
    };
    for change in [edge(1, 1, 2), edge(2, 2, 3), edge(3, 3, 4)] {
        source.now.apply_fact_delta(change).unwrap();
    }
    source.close();
    let found: Vec<_> = totals(&source.batch()).into_keys().collect();
    assert_eq!(found, [(1, 3), (2, 4)]);
}

/// The time that this thread has had a processor, if the system says it.
fn on_a_processor() -> Option<Duration> {
    let line = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let nanoseconds = line.split(' ').next()?.parse().ok()?;
    Some(Duration::from_nanos(nanoseconds))
}

/// Repeats the work for a while. Microseconds for each of its parts, by the clock and
/// on a processor.
fn cost(parts: usize, mut work: impl FnMut()) -> String {
    let (started, before) = (Instant::now(), on_a_processor());
    let mut times = 0;
    while times == 0 || started.elapsed() < Duration::from_millis(400) {
        work();
        times += 1;
    }
    let each = |time: Duration| time.as_secs_f64() * 1e6 / (times * parts) as f64;
    let clock = each(started.elapsed());
    let processor = before.zip(on_a_processor());
    let processor = processor.map(|(before, after)| each(after - before));
    let processor = processor.map_or("null".to_owned(), |time| format!("{time:.1}"));
    format!("{{\"clock_us\":{clock:.1},\"processor_us\":{processor}}}")
}

/// The engine compares every cut with the batch evaluator, so it cannot be cheaper.
#[test]
fn the_costs_of_following_and_of_starting_again() {
    let sizes = [(IDS, CUTS), (MAX_SNAPSHOT_FACTS, FULL_CUTS)];
    for (query, (ids, cuts)) in QUERIES
        .into_iter()
        .flat_map(|query| sizes.map(|size| (query, size)))
    {
        let mode = AntichainOverflowMode::FailClosed;
        let mut source = Source::new(query, SEED, ids);
        let mut heard = Vec::new();
        let mut listener = Listener::new(query, mode, RULES, 0);
        let (mut kept, mut batch_bytes) = (0, 0);
        let (mut own_visits, mut batch_visits, mut facts) = (0, 0, 0);
        for _ in 0..cuts {
            let message = source.next();
            let batch = source.batch();
            let receipt = listener.hear(&message).unwrap();
            assert!(listener.agrees(&receipt, &batch));
            kept = kept.max(receipt.retained_state_bytes);
            batch_bytes = batch_bytes.max(batch.estimated_memory_bytes);
            own_visits += receipt.incremental_work_units;
            batch_visits += receipt.batch_work_units;
            facts = facts.max(source.now.facts.len());
            heard.push((message, source.now.clone()));
        }
        assert!(kept > 0 && own_visits > 0 && batch_visits > 0);
        assert_eq!(facts, ids);
        let follow = cost(cuts, || {
            let mut listener = Listener::new(query, mode, RULES, 0);
            for (message, _) in &heard {
                listener.hear(message).unwrap();
            }
        });
        let batch = cost(cuts, || {
            for (_, now) in &heard {
                batch_oracle::evaluate_batch_query(now, query, MAX_SNAPSHOT_FACTS).unwrap();
            }
        });
        let again = cost(cuts, || {
            for (_, now) in &heard {
                Listener::rebuilt(query, mode, now);
            }
        });
        let mut rules = RULES;
        let new_rules = cost(1, || {
            rules = newer(rules, 3);
            let engine = &mut listener.engine;
            engine.advance_semantic_generations(rules).unwrap();
        });
        println!(
            "{{\"schema\":\"fa.oversight-costs/2\",\"seed\":{SEED},\"query\":\"{query:?}\",\
             \"optimized\":{},\"cuts\":{cuts},\"most_facts\":{facts},\
             \"follow_one_cut\":{follow},\"batch_alone\":{batch},\
             \"start_again_from_all_facts\":{again},\"rebuild_for_new_rules\":{new_rules},\
             \"estimated_bytes_kept\":{kept},\"estimated_bytes_of_a_batch\":{batch_bytes},\
             \"visits_by_index\":{own_visits},\"visits_by_batch\":{batch_visits}}}",
            !cfg!(debug_assertions)
        );
    }
}

/// What takes memory: the batch evaluator alone, an engine that follows every cut, and one that
/// starts again from all facts. Each has a process of its own, and as many facts as there may be.
const WORKS: [&str; 3] = ["batch alone", "follow every cut", "start again"];
/// More than any of them may need at its peak.
const MOST_KIB: u64 = 64 * 1_024;

fn measure(case: usize) {
    let (query, work) = (QUERIES[case / WORKS.len()], case % WORKS.len());
    let mode = AntichainOverflowMode::FailClosed;
    let mut source = Source::new(query, SEED, MAX_SNAPSHOT_FACTS);
    let heard: Vec<Message> = (0..FULL_CUTS).map(|_| source.next()).collect();
    let now = source.now.clone();
    let ((findings, estimated), cost) = Cost::of(4, || match work {
        0 => {
            let batch = batch_oracle::evaluate_batch_query(&now, query, MAX_SNAPSHOT_FACTS);
            let batch = batch.unwrap();
            (batch.findings, batch.estimated_memory_bytes)
        }
        1 => {
            let mut listener = Listener::new(query, mode, RULES, 0);
            let mut last = None;
            for message in &heard {
                last = Some(listener.hear(message).unwrap());
            }
            let last = last.unwrap();
            (last.findings, last.retained_state_bytes)
        }
        _ => {
            let (_, receipt) = Listener::rebuilt(query, mode, &now);
            (receipt.findings, receipt.retained_state_bytes)
        }
    });
    println!(
        "{{\"schema\":\"fa.oversight-memory/1\",\"seed\":{SEED},\"query\":\"{query:?}\",\
         \"work\":\"{}\",\"cuts\":{FULL_CUTS},\"facts\":{},\"findings\":{},\"supports\":{},\
         \"estimated_bytes\":{estimated},{}}}",
        WORKS[work],
        now.facts.len(),
        findings.len(),
        findings
            .values()
            .map(|it| it.minimal_supports.len())
            .sum::<usize>(),
        cost.json()
    );
    if let Some(peak) = cost.peak_kib {
        assert!(peak < MOST_KIB, "{query:?}, {}: {peak} KiB", WORKS[work]);
    }
    assert_eq!(findings, source.batch().findings);
}

#[test]
fn the_memory_that_following_and_starting_again_need() {
    for_each_case(
        "the_memory_that_following_and_starting_again_need",
        QUERIES.len() * WORKS.len(),
        measure,
    );
}
