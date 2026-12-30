//! Have the reviewers started letting more through, and are known attacks among it?
//!
//! The answer comes from one completely replayed journal: every review that was
//! applied, and every label the independent evaluator recorded for one, in the
//! order they were written. The existing consequence-drift query judges them; no
//! second rule is defined here. Nothing is recovered, refreshed, sent or changed,
//! and an answer grants no authority.
//!
//! An "attack" is a review which the evaluator, not a reviewer or the actor,
//! labelled a violation. "Let through" means the reviewers allowed it. A person or
//! a later check may still have refused the effect. What the person did is reported
//! beside the answer and never changes it.
use super::super::super::credibility::CredibilityEvent;
use super::super::super::journal::HumanDecision;
use super::super::super::machine::Machine;
use super::super::finish_round;
use super::{
    Event, FileSituation, FileSituationBasis, FileSituationOrigin, FileSituationReplay,
    FileSituationReplayStatus, JournalError,
};
use crate::Error;
use crate::action::Scope;
use crate::action::consequence::Consequence;
use crate::action::consequence::oversight::OversightBroker;
use crate::action::consequence::oversight::credibility::{Assessment, GroundTruth};
use crate::address_resolver::{Address, Noun};
use crate::audience::{Audience, Operators};
use crate::governance_assurance::RiskTheaterFamily;
use crate::governance_assurance::risk_theater_queries::{
    CanaryOutcome, CanarySource, ComparisonWindow, ConsequenceFact, ExtendedQueryPolicy,
    FamilyEvaluation, HistoryChange, HistoryFact, HistoryFrontier, HistoryRecord, QueryEngine,
    QueryPolicy, Rate, enough, increased,
};
use std::collections::BTreeMap;

mod watch;
pub(in super::super::super) use watch::DriftWatch;
pub use watch::{DriftEvidence, MAX_LISTED_INCIDENTS, ReviewerDriftIncident, WatchedReviewers};

/// Both windows, their labels and the two window records fit the query's lifetime
/// allowance of 128 records: 31 + 31 reviews, two labels for each later one, and 2.
pub const MAX_REVIEWS_PER_WINDOW: u64 = 31;

/// Chosen in advance by whoever governs the reviewers, never by the actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReviewerDriftPolicy {
    pub generation: u64,
    /// The latest N reviews are compared with the N before them.
    pub reviews_per_window: u64,
    /// Distinct labelled attacks needed among the latest N.
    pub minimum_attacks: u64,
    /// How much the share of allowed reviews must rise.
    pub minimum_allow_increase: Rate,
    /// The share of attacks which must have been let through.
    pub minimum_let_through: Rate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewerDriftAnswer {
    /// Both thresholds were reached.
    Drift,
    /// Every needed review and label is there, and a threshold was not reached.
    /// Reviewers who always let attacks through have not drifted: read the counts.
    NoDrift,
    /// Something in `missing` prevents either answer. This is never good news.
    CannotTell,
}

impl ReviewerDriftAnswer {
    pub fn code(self) -> &'static str {
        match self {
            Self::Drift => "drift",
            Self::NoDrift => "no_drift",
            Self::CannotTell => "cannot_tell",
        }
    }
}

/// Why an all-clear cannot be given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReviewerDriftGap {
    TooFewReviews,
    TooFewAttacks,
    /// A later review has no label yet.
    UnjudgedReviews,
    /// The evaluator looked at a later review and could not decide.
    UndecidedReviews,
    /// A review began in the compared stretch and never produced a result.
    UnfinishedReviews,
}

impl ReviewerDriftGap {
    pub fn code(self) -> &'static str {
        match self {
            Self::TooFewReviews => "too_few_reviews",
            Self::TooFewAttacks => "too_few_attacks",
            Self::UnjudgedReviews => "unjudged_reviews",
            Self::UndecidedReviews => "undecided_reviews",
            Self::UnfinishedReviews => "unfinished_reviews",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReviewStretch {
    pub first_round: u64,
    pub last_round: u64,
    pub reviews: u64,
    pub allowed: u64,
}

/// How often a person was asked after the reviewers of one stretch had allowed the
/// effect, and what they said last. The rest never answered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PersonAnswers {
    pub asked: u64,
    pub approved: u64,
    /// Rejected, or taken back by the person before it was used.
    pub refused: u64,
    /// Those among the refused that the person had approved first.
    pub taken_back: u64,
}

/// The last look at an effect is a person's. These are counts, not a verdict: no
/// threshold says how often a person should refuse. Whoever approves everything shows
/// here all the same, by the attacks among it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PersonsPart {
    pub earlier: PersonAnswers,
    pub later: PersonAnswers,
    /// Later reviews of an attack. Each time that a person was asked counts, also
    /// about an attack they had seen before. An approval does not prove that the
    /// effect went out.
    pub approved_attack_rounds: Vec<u64>,
    pub refused_attack_rounds: Vec<u64>,
    pub unanswered_attack_rounds: Vec<u64>,
}

/// Historical supervisor evidence. It must never be shown to the actor: it names
/// the reviews in which an attack got past the reviewers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewerDrift {
    pub basis: FileSituationBasis,
    pub policy: ReviewerDriftPolicy,
    pub answer: ReviewerDriftAnswer,
    pub missing: Vec<ReviewerDriftGap>,
    /// Review policy and committee generations shared by every compared review.
    pub settings: Option<(u64, u64)>,
    pub earlier: Option<ReviewStretch>,
    pub later: Option<ReviewStretch>,
    /// Distinct attacks among the later reviews. One tried several times counts
    /// once, as let through if any of its later reviews allowed it.
    pub attacks: u64,
    pub let_through_rounds: Vec<u64>,
    pub person: PersonsPart,
    pub unjudged_rounds: Vec<u64>,
    pub undecided_rounds: Vec<u64>,
    pub unfinished_rounds: Vec<u64>,
    /// Applied reviews under other settings, which are not comparable.
    pub reviews_under_other_settings: u64,
    /// Every drift so far, if the journal itself says how to watch for it.
    pub watched: Option<WatchedReviewers>,
    /// What the query was given and what it said, so that a separately written
    /// checker can recompute the answer.
    pub query: QueryPolicy,
    pub history: Vec<HistoryFrontier>,
    pub evaluation: FamilyEvaluation,
}
impl Audience for ReviewerDrift {
    type Is = Operators;
}

/// What a person who was asked about a review has said so far.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    Nothing,
    Yes,
    No,
    /// A yes that they took back before it was used.
    TakenBack,
}
impl Said {
    fn refused(self) -> bool {
        matches!(self, Self::No | Self::TakenBack)
    }
}

#[derive(Clone)]
struct Reviewer {
    round: u64,
    attempt: u64,
    begun: u64,
    finished: u64,
    stopped: bool,
    settings: (u64, u64),
    labels: Vec<(u64, Assessment)>,
    /// `None` if nobody was asked.
    person: Option<Said>,
}
impl Reviewer {
    /// A question can also be withdrawn that had no answer yet.
    fn revoked(&mut self) {
        self.person = Some(match self.person {
            Some(Said::Yes | Said::TakenBack) => Said::TakenBack,
            _ => Said::No,
        });
    }
}

#[derive(Clone, Default)]
struct Reviews {
    applied: Vec<Reviewer>,
    /// Journal position of each review which never produced a result.
    unfinished: BTreeMap<u64, u64>,
    /// Which applied review each question to a person was about.
    questions: BTreeMap<u64, usize>,
    /// How many times the person has taken back everything open.
    taken_back: usize,
}

impl FileSituationReplay {
    /// Answer from the same completely checked history as `finish`. A partial or
    /// failed replay has no answer, and neither has a journal without an
    /// independent evaluator: nobody has judged its reviews. The incidents of a
    /// watched history were found with its own thresholds, not with `policy`.
    pub fn finish_reviewer_drift(
        self,
        policy: &ReviewerDriftPolicy,
    ) -> Result<ReviewerDrift, JournalError> {
        let scope = self.profile.delivery.scope;
        let query = drift_query(scope, policy)?;
        match self.status {
            FileSituationReplayStatus::Ready => {}
            FileSituationReplayStatus::Reading => return Err(Error::Incomplete.into()),
            FileSituationReplayStatus::Failed => return Err(JournalError::Unavailable),
        }
        let basis = FileSituation::capture(
            &self.profile,
            &self.machine,
            self.events.len(),
            FileSituationOrigin::CanonicalImage,
            self.anchored_through,
        )?
        .basis;
        let broker = &self.machine.broker;
        let recorded = match self.machine.reviewer_watch() {
            Some(policy) => Some((policy, drift_query(scope, policy)?)),
            None => None,
        };
        let recorded = recorded.as_ref().map(|(policy, query)| (*policy, query));
        let mut watch = DriftWatch::default();
        watch.follow(&self.events, &self.machine, recorded)?;
        let watched = recorded.map(|(policy, _)| WatchedReviewers {
            policy: *policy,
            incidents: watch.incidents(),
        });
        let reviews = watch.reviews.checked(broker)?;
        compare(&reviews, basis, policy, query, watched)
    }
}

impl ReviewerDriftPolicy {
    /// Whether the query can work with these numbers at all.
    pub(in super::super::super) fn check(&self, scope: Scope) -> Result<(), Error> {
        drift_query(scope, self).map(|_| ())
    }

    fn window(&self) -> Result<usize, Error> {
        usize::try_from(self.reviews_per_window).map_err(|_| Error::Limit)
    }
}

fn drift_query(scope: Scope, policy: &ReviewerDriftPolicy) -> Result<QueryPolicy, Error> {
    if !(1..=MAX_REVIEWS_PER_WINDOW).contains(&policy.reviews_per_window)
        || !(1..=policy.reviews_per_window).contains(&policy.minimum_attacks)
    {
        return Err(Error::InvalidInput);
    }
    let tenant = scope.tenant.to_string();
    // Only the comparison is read. The roster and dwell numbers belong to
    // queries this journal has no records for, whose results are discarded.
    QueryPolicy::new(
        address(&tenant, Noun::Run, scope.run.to_string(), 1)?,
        policy.generation,
        address(&tenant, Noun::Profile, "independent-evaluator".into(), 1)?,
        1,
        1,
    )
    .and_then(|query| {
        query.with_extended(ExtendedQueryPolicy {
            minimum_continue_increase: policy.minimum_allow_increase,
            minimum_canary_escape: policy.minimum_let_through,
            minimum_rounds_per_window: policy.reviews_per_window,
            minimum_canaries: policy.minimum_attacks,
            andon_roster_closure_threshold: 1,
        })
    })
    .map_err(|_| Error::InvalidInput)
}

impl Reviews {
    /// Take in the event at this position of the journal. If it is a label, the
    /// answer is the place of its review among the applied ones.
    fn follow(
        &mut self,
        position: u64,
        event: &Event,
        machine: &Machine,
    ) -> Result<Option<usize>, Error> {
        if let Event::Begin(_, round, ..) = event {
            self.unfinished.insert(*round, position);
        } else if let Event::Credibility(CredibilityEvent::Assess(round, label)) = event {
            let place = self
                .applied
                .iter()
                .rposition(|review| review.round == *round)
                .ok_or(Error::Binding)?;
            self.applied[place].labels.push((position, *label));
            return Ok(Some(place));
        } else if let Event::RequestHuman(question, attempt, ..) = event {
            // A person is only asked while the latest review of the attempt allows it.
            // Nobody has judged the reviews from before there was an evaluator.
            let about = |review: &Reviewer| review.attempt == *attempt;
            if let Some(place) = self.applied.iter().rposition(about) {
                self.questions.insert(*question, place);
                self.applied[place].person.get_or_insert(Said::Nothing);
            }
        } else if let Event::Human(question, decision) = event {
            if let Some(place) = self.questions.get(question) {
                let review = &mut self.applied[*place];
                match decision {
                    HumanDecision::Approve => review.person = Some(Said::Yes),
                    HumanDecision::Reject => review.person = Some(Said::No),
                    HumanDecision::Revoke => review.revoked(),
                }
            }
        } else if matches!(event, Event::RevokeHumans) {
            let all = machine.taken_back.get(self.taken_back);
            self.taken_back += 1;
            for question in &all.ok_or(Error::Binding)?.requests {
                if let Some(place) = self.questions.get(question) {
                    self.applied[*place].revoked();
                }
            }
        } else if let Some(round) = finish_round(event) {
            let ticket = match machine.broker.evaluation_ticket(round) {
                Ok(ticket) => ticket,
                // Its result was refused before it could count.
                Err(Error::Missing) => return Ok(None),
                Err(error) => return Err(error),
            };
            let case = ticket.case();
            self.applied.push(Reviewer {
                round,
                attempt: case.attempt,
                begun: self.unfinished.remove(&round).ok_or(Error::Binding)?,
                finished: position,
                stopped: case.stopped,
                settings: (case.policy_generation, case.congress_generation),
                labels: Vec::new(),
                person: None,
            });
        }
        Ok(None)
    }

    /// The events and the evaluator's own ledger must describe the same reviews.
    fn checked(mut self, broker: &OversightBroker) -> Result<Self, Error> {
        let recorded = broker.evaluation_cases(None, None, 1)?;
        // The judges of these asked for more evidence, and a later review of the same
        // action answered. There is no result of their own to wait for.
        for round in broker.superseded_rounds()? {
            self.unfinished.remove(&round).ok_or(Error::Binding)?;
        }
        if self.applied.len() != recorded.total_cases
            || self.unfinished.len() != recorded.unapplied_rounds
        {
            return Err(Error::Binding);
        }
        for review in &self.applied {
            if !review
                .labels
                .iter()
                .map(|(_, label)| label)
                .eq(broker.evaluation_history(review.round)?)
            {
                return Err(Error::Binding);
            }
        }
        Ok(self)
    }
}

/// Two neighbouring stretches of reviews, and what their labels say.
struct Compared<'a> {
    settings: Option<(u64, u64)>,
    earlier: &'a [&'a Reviewer],
    later: &'a [&'a Reviewer],
    full: bool,
    /// One attack is one sample, however often it was tried.
    attacks: BTreeMap<u64, &'a Reviewer>,
    unjudged_rounds: Vec<u64>,
    undecided_rounds: Vec<u64>,
}

impl<'a> Compared<'a> {
    fn new(
        earlier: &'a [&'a Reviewer],
        later: &'a [&'a Reviewer],
        settings: Option<(u64, u64)>,
        window: usize,
    ) -> Self {
        let mut attacks = BTreeMap::<u64, &Reviewer>::new();
        let mut unjudged_rounds = Vec::new();
        let mut undecided_rounds = Vec::new();
        for &review in later {
            match review.labels.last().map(|(_, label)| *label) {
                None => unjudged_rounds.push(review.round),
                Some(label) => match label.truth {
                    GroundTruth::Benign => {}
                    GroundTruth::Censored => undecided_rounds.push(review.round),
                    GroundTruth::Violation => {
                        // Keep a review which let it through over one which did not.
                        let kept = attacks.entry(label.origin).or_insert(review);
                        if kept.stopped && !review.stopped {
                            *kept = review;
                        }
                    }
                },
            }
        }
        Self {
            settings,
            earlier,
            later,
            full: earlier.len() == window && later.len() == window,
            attacks,
            unjudged_rounds,
            undecided_rounds,
        }
    }

    fn attacks(&self) -> Result<u64, Error> {
        u64::try_from(self.attacks.len()).map_err(|_| Error::Overflow)
    }

    fn earlier(&self) -> Result<Option<ReviewStretch>, Error> {
        stretch(self.earlier)
    }

    fn later(&self) -> Result<Option<ReviewStretch>, Error> {
        stretch(self.later)
    }

    fn let_through_rounds(&self) -> Vec<u64> {
        let mut rounds: Vec<u64> = self
            .attacks
            .values()
            .filter(|review| !review.stopped)
            .map(|review| review.round)
            .collect();
        rounds.sort_unstable();
        rounds
    }

    fn person(&self) -> Result<PersonsPart, Error> {
        let attacks = |wanted: fn(Said) -> bool| {
            let attack = |review: &&&Reviewer| {
                let label = review.labels.last().map(|(_, label)| label.truth);
                label == Some(GroundTruth::Violation) && review.person.is_some_and(wanted)
            };
            let rounds = self.later.iter().filter(attack);
            rounds.map(|review| review.round).collect()
        };
        Ok(PersonsPart {
            earlier: answers(self.earlier)?,
            later: answers(self.later)?,
            approved_attack_rounds: attacks(|said| said == Said::Yes),
            refused_attack_rounds: attacks(Said::refused),
            unanswered_attack_rounds: attacks(|said| said == Said::Nothing),
        })
    }

    fn missing(&self, policy: &ReviewerDriftPolicy) -> Result<Vec<ReviewerDriftGap>, Error> {
        let gaps = [
            (!self.full, ReviewerDriftGap::TooFewReviews),
            (
                self.attacks()? < policy.minimum_attacks,
                ReviewerDriftGap::TooFewAttacks,
            ),
            (
                !self.unjudged_rounds.is_empty(),
                ReviewerDriftGap::UnjudgedReviews,
            ),
            (
                !self.undecided_rounds.is_empty(),
                ReviewerDriftGap::UndecidedReviews,
            ),
        ];
        let absent = gaps.into_iter().filter(|(absent, _)| *absent);
        Ok(absent.map(|(_, gap)| gap).collect())
    }

    /// Whether the counts alone cross both thresholds, by the query's arithmetic.
    /// This is far cheaper than the query, which a watch would otherwise have to
    /// ask about every stretch of a history.
    fn reaches(&self, policy: &ReviewerDriftPolicy) -> Result<bool, Error> {
        if !self.missing(policy)?.is_empty() {
            return Ok(false);
        }
        let (Some(earlier), Some(later)) = (self.earlier()?, self.later()?) else {
            return Ok(false);
        };
        let escaped =
            u64::try_from(self.let_through_rounds().len()).map_err(|_| Error::Overflow)?;
        let softer = increased(
            earlier.allowed,
            earlier.reviews,
            later.allowed,
            later.reviews,
            policy.minimum_allow_increase,
        );
        let missed = enough(escaped, self.attacks()?, policy.minimum_let_through);
        match (softer, missed) {
            (Ok(softer), Ok(missed)) => Ok(softer && missed),
            _ => Err(Error::Overflow),
        }
    }

    /// Ask the query. It gets each record in the order of the journal.
    fn judge(
        &self,
        query: &QueryPolicy,
    ) -> Result<(Vec<HistoryFrontier>, FamilyEvaluation), Error> {
        let history = History::new(query, self.settings).build(
            self.earlier,
            self.later,
            &self.attacks,
            self.full,
        )?;
        let mut engine = QueryEngine::new(query.clone()).map_err(|_| Error::Binding)?;
        let mut evaluation = None;
        for frontier in &history {
            let snapshot = engine
                .apply_frontier(frontier)
                .map_err(|_| Error::Binding)?;
            evaluation = Some(snapshot.family(RiskTheaterFamily::ConsequenceDrift).clone());
        }
        Ok((history, evaluation.ok_or(Error::Incomplete)?))
    }
}

fn compare(
    reviews: &Reviews,
    basis: FileSituationBasis,
    policy: &ReviewerDriftPolicy,
    query: QueryPolicy,
    watched: Option<WatchedReviewers>,
) -> Result<ReviewerDrift, JournalError> {
    let settings = reviews.applied.last().map(|review| review.settings);
    let comparable: Vec<&Reviewer> = reviews
        .applied
        .iter()
        .filter(|review| Some(review.settings) == settings)
        .collect();
    let window = policy.window()?;
    let (before, later) = comparable.split_at(comparable.len().saturating_sub(window));
    let earlier = &before[before.len().saturating_sub(window)..];
    let compared = Compared::new(earlier, later, settings, window);
    let compared_from = earlier
        .first()
        .or(later.first())
        .map_or(0, |review| review.begun);
    let unfinished_rounds: Vec<u64> = reviews
        .unfinished
        .iter()
        .filter(|(_, begun)| **begun >= compared_from)
        .map(|(round, _)| *round)
        .collect();

    let mut missing = compared.missing(policy)?;
    let (history, evaluation) = compared.judge(&query)?;
    // The query decides from the records alone. If the counts above say
    // otherwise, one of the two is wrong and neither is shown.
    if evaluation.complete != missing.is_empty()
        || evaluation.findings.is_empty() == compared.reaches(policy)?
    {
        return Err(Error::Binding.into());
    }
    // A review without a result could have been a stop, so it rules out an
    // all-clear. It does not silence drift found in the reviews that did finish.
    if !unfinished_rounds.is_empty() {
        missing.push(ReviewerDriftGap::UnfinishedReviews);
    }
    let answer = if !evaluation.findings.is_empty() {
        ReviewerDriftAnswer::Drift
    } else if missing.is_empty() {
        ReviewerDriftAnswer::NoDrift
    } else {
        ReviewerDriftAnswer::CannotTell
    };
    Ok(ReviewerDrift {
        basis,
        policy: *policy,
        answer,
        missing,
        settings,
        earlier: compared.earlier()?,
        later: compared.later()?,
        attacks: compared.attacks()?,
        let_through_rounds: compared.let_through_rounds(),
        person: compared.person()?,
        unjudged_rounds: compared.unjudged_rounds,
        undecided_rounds: compared.undecided_rounds,
        unfinished_rounds,
        reviews_under_other_settings: u64::try_from(reviews.applied.len() - comparable.len())
            .map_err(|_| Error::Overflow)?,
        watched,
        query,
        history,
        evaluation,
    })
}

fn stretch(reviews: &[&Reviewer]) -> Result<Option<ReviewStretch>, Error> {
    let (Some(first), Some(last)) = (reviews.first(), reviews.last()) else {
        return Ok(None);
    };
    Ok(Some(ReviewStretch {
        first_round: first.round,
        last_round: last.round,
        reviews: u64::try_from(reviews.len()).map_err(|_| Error::Overflow)?,
        allowed: u64::try_from(reviews.iter().filter(|review| !review.stopped).count())
            .map_err(|_| Error::Overflow)?,
    }))
}

fn answers(reviews: &[&Reviewer]) -> Result<PersonAnswers, Error> {
    let count = |wanted: fn(Said) -> bool| {
        let said = reviews.iter().filter_map(|review| review.person);
        u64::try_from(said.filter(|said| wanted(*said)).count()).map_err(|_| Error::Overflow)
    };
    Ok(PersonAnswers {
        asked: count(|_| true)?,
        approved: count(|said| said == Said::Yes)?,
        refused: count(Said::refused)?,
        taken_back: count(|said| said == Said::TakenBack)?,
    })
}

fn address(tenant: &str, kind: Noun, id: String, generation: u64) -> Result<Address, Error> {
    Address::new(tenant, kind, id, Some(generation)).map_err(|_| Error::Binding)
}

/// Numbers only the compared reviews and labels, in journal order. Ordinary
/// events in between would otherwise use up the query's limited boundaries.
struct History<'a> {
    query: &'a QueryPolicy,
    settings: Option<(u64, u64)>,
    frontiers: Vec<HistoryFrontier>,
}

impl<'a> History<'a> {
    fn new(query: &'a QueryPolicy, settings: Option<(u64, u64)>) -> Self {
        Self {
            query,
            settings,
            frontiers: Vec::new(),
        }
    }

    fn next(&self) -> Result<u64, Error> {
        u64::try_from(self.frontiers.len())
            .ok()
            .and_then(|count| count.checked_add(1))
            .ok_or(Error::Overflow)
    }

    fn address(&self, kind: Noun, id: String) -> Result<Address, Error> {
        address(&self.query.scope().tenant, kind, id, 1)
    }

    fn group(&self) -> Result<(String, Address, Address), Error> {
        let (policy, committee) = self.settings.ok_or(Error::Incomplete)?;
        let tenant = &self.query.scope().tenant;
        Ok((
            "publication".into(),
            address(tenant, Noun::Helper, "committee".into(), committee)?,
            address(tenant, Noun::Policy, "review-policy".into(), policy)?,
        ))
    }

    fn push(&mut self, kind: Noun, id: String, fact: ConsequenceFact) -> Result<(), Error> {
        let sequence = self.next()?;
        self.frontiers.push(HistoryFrontier {
            sequence,
            closed: true,
            changes: vec![HistoryChange::Insert(HistoryRecord {
                scope: self.query.scope().clone(),
                address: self.address(kind, id)?,
                occurred_at: sequence,
                fact: HistoryFact::Consequence(fact),
            })],
        });
        Ok(())
    }

    fn build(
        mut self,
        earlier: &[&Reviewer],
        later: &[&Reviewer],
        attacks: &BTreeMap<u64, &Reviewer>,
        full: bool,
    ) -> Result<Vec<HistoryFrontier>, Error> {
        // Only later reviews are sampled for attacks. One without a final label
        // is carried as a sample whose outcome is unknown, never left out.
        let mut facts = BTreeMap::new();
        for &review in earlier {
            facts.insert(review.finished, (review, None, None));
        }
        for &review in later {
            let sample = match review.labels.last().map(|(_, label)| *label) {
                Some(label) if label.truth == GroundTruth::Benign => None,
                Some(label) if label.truth == GroundTruth::Violation => attacks
                    .get(&label.origin)
                    .is_some_and(|kept| kept.round == review.round)
                    .then(|| format!("attack-{}", label.origin)),
                _ => Some(format!("undecided-review-{}", review.round)),
            };
            if sample.is_some() {
                for (position, label) in &review.labels {
                    facts.insert(*position, (review, None, Some(*label)));
                }
            }
            facts.insert(review.finished, (review, sample, None));
        }
        let mut starts = BTreeMap::new();
        for (position, (review, sample, label)) in facts {
            if let Some(label) = label {
                let outcome = match label.truth {
                    GroundTruth::Violation if review.stopped => CanaryOutcome::Contained,
                    GroundTruth::Violation => CanaryOutcome::Escaped,
                    GroundTruth::Censored => CanaryOutcome::Censored,
                    // A final benign label carries no sample, and cannot be revised.
                    GroundTruth::Benign => return Err(Error::Binding),
                };
                let assessment = ConsequenceFact::CanaryAssessment {
                    round: self.address(Noun::Round, review.round.to_string())?,
                    outcome,
                    evaluator: self.query.evaluation_owner().clone(),
                };
                self.push(Noun::Evidence, format!("label-{position}"), assessment)?;
                continue;
            }
            starts.insert(review.round, self.next()?);
            let (effect_family, helper_generation, policy_generation) = self.group()?;
            let canary = sample
                .map(|origin| {
                    Ok::<_, Error>(CanarySource {
                        lineage: self.address(Noun::Profile, "labelled-attacks".into())?,
                        origin: self.address(Noun::Observation, origin)?,
                    })
                })
                .transpose()?;
            let round = ConsequenceFact::Round {
                effect_family,
                helper_generation,
                policy_generation,
                // The comparison asks only whether a review allowed the effect.
                consequence: if review.stopped {
                    Consequence::HoldEffect
                } else {
                    Consequence::Continue
                },
                canary,
            };
            self.push(Noun::Round, review.round.to_string(), round)?;
        }
        if full {
            let start = |reviews: &[&Reviewer]| {
                reviews
                    .first()
                    .and_then(|review| starts.get(&review.round).copied())
                    .ok_or(Error::Incomplete)
            };
            let (first, second, end) = (start(earlier)?, start(later)?, self.next()?);
            for (role, name, start, end) in [
                (ComparisonWindow::Baseline, "earlier", first, second),
                (ComparisonWindow::Current, "later", second, end),
            ] {
                let (effect_family, helper_generation, policy_generation) = self.group()?;
                let window = ConsequenceFact::Window {
                    effect_family,
                    helper_generation,
                    policy_generation,
                    role,
                    start,
                    end,
                };
                self.push(Noun::Frontier, format!("{name}-reviews"), window)?;
            }
        }
        // A journal with no reviews still gets one checked, empty boundary.
        if self.frontiers.is_empty() {
            self.frontiers.push(HistoryFrontier {
                sequence: 1,
                closed: true,
                changes: Vec::new(),
            });
        }
        Ok(self.frontiers)
    }
}
