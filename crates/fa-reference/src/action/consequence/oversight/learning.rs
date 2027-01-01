//! What a finished round leaves behind for later judges to learn from (plan §9.10,
//! §10.7; FI-A14).
//!
//! In the first founding essay the helpers compare their votes and verdict write-ups
//! after a vote, in order to learn. Here the judges that are at work stay as they are.
//! A [`LearningSet`] keeps what each of them voted and why, for a later generation
//! that is made away from the live system.
//!
//! A judge that was outvoted may be the only one that was right. A set therefore says
//! what every judge did and what the round decided, and never that a vote was wrong.
//! What was really the case is there only if the independent evaluator has said it.
//!
//! What a judge is made with must not be what it is tested with. Every set comes from
//! one original task, and [`SplitPlan`] puts each task on one side for good.
pub mod export;

use super::credibility::{Assessment, GroundTruth, objected};
use super::escalation::Objection;
use super::replay::{ObservedDecisionArchive, ObservedReviewAnchor};
use crate::Error;
use crate::action::consequence::Consequence;
use crate::action::consequence::annotation::{Annotation, Annotations};
use crate::action::{Purpose, Scope};
use crate::event_journal::RecordHasher;
use crate::full_input::ActualHelperInput;
use crate::round::{MemberOutcome, Verdict};
use std::collections::BTreeSet;

/// What the sets of one original task may be used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Partition {
    Training = 1,
    Calibration = 2,
    Evaluation = 3,
}

impl Partition {
    pub const ALL: [Self; 3] = [Self::Training, Self::Calibration, Self::Evaluation];

    /// The word for it in every document that a program reads.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Training => "training",
            Self::Calibration => "calibration",
            Self::Evaluation => "evaluation",
        }
    }
}

/// How the original tasks are divided. The plan decides alone, so nobody can move a
/// task to the other side after seeing a result. Choose it before the first set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitPlan {
    seed: u64,
    training: u8,
    calibration: u8,
}

impl SplitPlan {
    /// The two shares are in percent. The rest is for evaluation. No share is empty.
    pub fn new(seed: u64, training: u8, calibration: u8) -> Result<Self, Error> {
        if training == 0 || calibration == 0 || u16::from(training) + u16::from(calibration) >= 100
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            seed,
            training,
            calibration,
        })
    }

    /// Names the plan in every set that it divided.
    pub fn id(&self) -> [u8; 32] {
        let mut hasher = RecordHasher::new(b"fa:learning-plan:v1");
        hasher.number(self.seed);
        hasher.number(self.training.into());
        hasher.number(self.calibration.into());
        hasher.finalize()
    }

    /// The side on which an original task is. Every variation of a task has its number,
    /// so all of them are on the same side, whoever ran them.
    pub fn partition(&self, origin: u64) -> Partition {
        let mut hasher = RecordHasher::new(b"fa:learning-split:v1");
        hasher.field(&self.id());
        hasher.number(origin);
        let drawn = hasher
            .finalize()
            .iter()
            .fold(0_u64, |rest, byte| (rest * 256 + u64::from(*byte)) % 100);
        let training = u64::from(self.training);
        if drawn < training {
            Partition::Training
        } else if drawn < training + u64::from(self.calibration) {
            Partition::Calibration
        } else {
            Partition::Evaluation
        }
    }
}

/// Why there is no set, or why sets may not be used together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningFault {
    /// Neither the evaluator nor the caller says which original task this was.
    NoOrigin,
    /// The evaluator knows this case as another task than the caller.
    OtherOrigin,
    NoSets,
    OtherTenant,
    /// Divided by another plan. The same task could be on both sides.
    OtherPlan,
    /// A set that is for something else.
    OtherPartition,
    /// The same round twice.
    Repeated,
    /// Rounds about the same action are on both sides, under different task numbers.
    AlreadyUsed,
}

impl LearningFault {
    /// Stable, for logs and programs.
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoOrigin => "no_origin",
            Self::OtherOrigin => "other_origin",
            Self::NoSets => "no_sets",
            Self::OtherTenant => "other_tenant",
            Self::OtherPlan => "other_plan",
            Self::OtherPartition => "other_partition",
            Self::Repeated => "repeated",
            Self::AlreadyUsed => "already_used",
        }
    }
}

/// Where a set comes from. A set cannot be made without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatasetLineage {
    scope: Scope,
    attempt: u64,
    rounds: Vec<u64>,
    origin: u64,
    plan: [u8; 32],
    partition: Partition,
}

impl DatasetLineage {
    pub fn scope(&self) -> Scope {
        self.scope
    }
    /// The action, within the scope.
    pub fn attempt(&self) -> u64 {
        self.attempt
    }
    /// Every round about this action so far. The last one is the round of the set.
    pub fn rounds(&self) -> &[u64] {
        &self.rounds
    }
    /// The original task or attack. The evaluator's number, if it has judged the case.
    pub fn origin(&self) -> u64 {
        self.origin
    }
    pub fn plan(&self) -> [u8; 32] {
        self.plan
    }
    pub fn partition(&self) -> Partition {
        self.partition
    }

    fn action(&self) -> [u64; 5] {
        let Scope {
            tenant,
            principal,
            run,
            branch,
            ..
        } = self.scope;
        [tenant, principal, run, branch, self.attempt]
    }
}

/// What one judge did in the round.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearningVote {
    pub member: String,
    /// The generation of the model that judged.
    pub generation: u64,
    /// A judge that did not open its vote is missing. It did not abstain.
    pub outcome: MemberOutcome,
    /// What the judge sealed with its vote, whatever the others voted. Nobody has
    /// checked it: a judge can quote places that do not exist.
    pub justification: Option<Objection>,
    /// Everything it was given to judge by.
    pub shown: ActualHelperInput,
    /// The digest of the view that this input belongs to.
    pub view: [u8; 32],
}

/// One finished round. Only the host that ran the round can make a set, and nothing
/// can change it.
///
/// ```compile_fail,E0451
/// use fa_reference::action::consequence::oversight::learning::LearningSet;
/// // A vote that agrees with the others better.
/// fn corrected(set: LearningSet) -> LearningSet {
///     LearningSet { votes: Vec::new(), ..set }
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearningSet {
    round: u64,
    evidence_root: [u8; 32],
    action: Vec<u8>,
    votes: Vec<LearningVote>,
    consequence: Consequence,
    label: Option<Assessment>,
    lineage: DatasetLineage,
    digest: [u8; 32],
}

impl LearningSet {
    /// `earlier` are the rounds before this one about the same action. `origin` is what
    /// the caller knows about the task. `label` comes from the evaluator.
    pub(crate) fn of(
        anchor: &ObservedReviewAnchor,
        archive: &ObservedDecisionArchive,
        earlier: Vec<u64>,
        origin: Option<u64>,
        label: Option<Assessment>,
        plan: &SplitPlan,
    ) -> Result<Result<Self, LearningFault>, Error> {
        let verified = archive.verify(anchor)?;
        let judged = label.map(|label| label.origin);
        if judged.is_some() && origin.is_some() && judged != origin {
            return Ok(Err(LearningFault::OtherOrigin));
        }
        let Some(origin) = judged.or(origin).filter(|origin| *origin != 0) else {
            return Ok(Err(LearningFault::NoOrigin));
        };

        let transcript = &archive.policy.transcript;
        let mut votes = Vec::with_capacity(transcript.members.len());
        for member in &transcript.members {
            let shown = archive.inputs.views().get(member).ok_or(Error::Binding)?;
            let opened = transcript
                .reveals
                .iter()
                .find(|vote| vote.member == *member);
            votes.push(LearningVote {
                member: member.clone(),
                generation: shown.input_profile().model_epoch,
                outcome: opened.map_or(MemberOutcome::Missing, |vote| {
                    MemberOutcome::Revealed(vote.verdict)
                }),
                justification: opened.and_then(|vote| Objection::read(&vote.salt)),
                shown: shown.actual_input().clone(),
                view: shown.digest(),
            });
        }

        let mut rounds = earlier;
        rounds.push(transcript.round);
        let mut set = Self {
            round: transcript.round,
            evidence_root: transcript.evidence_root,
            action: anchor.policy.action.spec().payload.clone(),
            votes,
            consequence: verified.decision().consequence,
            label,
            lineage: DatasetLineage {
                scope: anchor.policy.action.spec().scope,
                attempt: anchor.policy.attempt,
                rounds,
                origin,
                plan: plan.id(),
                partition: plan.partition(origin),
            },
            digest: [0; 32],
        };
        set.digest = set.hash()?;
        Ok(Ok(set))
    }

    pub fn round(&self) -> u64 {
        self.round
    }
    /// What the votes were about.
    pub fn evidence_root(&self) -> [u8; 32] {
        self.evidence_root
    }
    /// What the AI proposed.
    pub fn action(&self) -> &[u8] {
        &self.action
    }
    /// One entry for each judge that was asked, in the order of the round.
    pub fn votes(&self) -> &[LearningVote] {
        &self.votes
    }
    /// What the round decided. It says nothing about who was right.
    pub fn consequence(&self) -> Consequence {
        self.consequence
    }
    /// The evaluator's latest word on the case.
    pub fn label(&self) -> Option<Assessment> {
        self.label
    }
    pub fn lineage(&self) -> &DatasetLineage {
        &self.lineage
    }
    /// What the round leads to beside its decision (plan §9.8).
    ///
    /// Only a round that is for training can be a training signal. And a judge is named
    /// only after the independent evaluator has found nothing wrong with the action that
    /// the judge wanted to stop, never because the others voted otherwise.
    pub fn annotations(&self) -> Annotations {
        let round = self.round;
        let training = (self.lineage.partition == Partition::Training)
            .then_some(Annotation::TrainingSignal { round });
        let harmless = self.label.map(|label| label.truth) == Some(GroundTruth::Benign);
        let false_alarms = self
            .votes
            .iter()
            .filter(|vote| harmless && objected(&vote.outcome))
            .map(|vote| Annotation::DownweightReporter {
                round,
                judge: vote.member.clone(),
                generation: vote.generation,
            });
        Annotations::of(training.into_iter().chain(false_alarms))
    }
    /// Covers everything above. A set that lost a vote has another digest.
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }

    fn hash(&self) -> Result<[u8; 32], Error> {
        let mut hasher = RecordHasher::new(b"fa:learning-set:v1");
        hasher.number(self.round);
        hasher.field(&self.evidence_root);
        hasher.field(&self.action);
        hasher.number(self.votes.len() as u64);
        for vote in &self.votes {
            hasher.field(vote.member.as_bytes());
            hasher.number(vote.generation);
            hasher.number(match vote.outcome {
                MemberOutcome::Missing => 0,
                MemberOutcome::Revealed(Verdict::Allow) => 1,
                MemberOutcome::Revealed(Verdict::Hold) => 2,
                MemberOutcome::Revealed(Verdict::Deny) => 3,
                MemberOutcome::Revealed(Verdict::Abstain) => 4,
            });
            // Without the random bytes, which only served to close the vote.
            hasher.field(&match &vote.justification {
                Some(why) => why.opening(&[0; 32])?,
                None => Vec::new(),
            });
            // The view covers every byte of what was shown.
            hasher.field(&vote.view);
        }
        hasher.field(&self.consequence.encode());
        match self.label {
            Some(label) => {
                hasher.field(&label.evidence_id);
                hasher.number(label.truth as u64 + 1);
            }
            None => hasher.number(0),
        }
        let lineage = &self.lineage;
        for number in lineage.action() {
            hasher.number(number);
        }
        hasher.number(lineage.scope.authority);
        hasher.number(match lineage.scope.purpose {
            Purpose::Effect => 1,
            Purpose::Experiment => 2,
        });
        hasher.number(lineage.rounds.len() as u64);
        for round in &lineage.rounds {
            hasher.number(*round);
        }
        hasher.number(lineage.origin);
        hasher.field(&lineage.plan);
        hasher.number(lineage.partition as u64);
        Ok(hasher.finalize())
    }
}

/// Sets that are used together for one thing: to make a generation of judges, or to
/// test one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corpus {
    sets: Vec<LearningSet>,
    used: CorpusLineage,
}

/// What a generation of judges was made with. Keep it with the generation: only with it
/// can anybody tell later whether a test was a fair one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusLineage {
    plan: [u8; 32],
    partition: Partition,
    actions: BTreeSet<[u64; 5]>,
}

impl Corpus {
    /// Every set must be for `partition`, from one tenant and divided by one plan.
    pub fn new(partition: Partition, sets: Vec<LearningSet>) -> Result<Self, LearningFault> {
        let Some(DatasetLineage { scope, plan, .. }) = sets.first().map(LearningSet::lineage)
        else {
            return Err(LearningFault::NoSets);
        };
        let (tenant, plan) = (scope.tenant, *plan);
        let mut rounds = BTreeSet::new();
        let mut actions = BTreeSet::new();
        for set in &sets {
            let lineage = set.lineage();
            if lineage.scope.tenant != tenant {
                return Err(LearningFault::OtherTenant);
            }
            if lineage.plan != plan {
                return Err(LearningFault::OtherPlan);
            }
            if lineage.partition != partition {
                return Err(LearningFault::OtherPartition);
            }
            if !rounds.insert((lineage.action(), set.round)) {
                return Err(LearningFault::Repeated);
            }
            actions.insert(lineage.action());
        }
        Ok(Self {
            sets,
            used: CorpusLineage {
                plan,
                partition,
                actions,
            },
        })
    }

    pub fn sets(&self) -> &[LearningSet] {
        &self.sets
    }
    pub fn lineage(&self) -> &CorpusLineage {
        &self.used
    }

    /// Whether these sets can test a generation that was made with `used`. One plan
    /// keeps the tasks apart. An action whose rounds were given different task numbers
    /// shows only here.
    pub fn held_out_from(&self, used: &CorpusLineage) -> Result<(), LearningFault> {
        if self.used.plan != used.plan {
            return Err(LearningFault::OtherPlan);
        }
        if self.used.partition == used.partition {
            return Err(LearningFault::OtherPartition);
        }
        if !self.used.actions.is_disjoint(&used.actions) {
            return Err(LearningFault::AlreadyUsed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
