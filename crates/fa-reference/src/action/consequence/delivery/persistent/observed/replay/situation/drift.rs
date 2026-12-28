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
//! a later check may still have refused the effect.
use super::super::super::credibility::CredibilityEvent;
use super::super::finish_round;
use super::{
    Event, FileSituation, FileSituationBasis, FileSituationOrigin, FileSituationReplay,
    FileSituationReplayStatus, JournalError,
};
use crate::Error;
use crate::action::consequence::Consequence;
use crate::action::consequence::oversight::credibility::{Assessment, GroundTruth};
use crate::address_resolver::{Address, Noun};
use crate::governance_assurance::risk_theater_queries::{
    CanaryOutcome, CanarySource, ComparisonWindow, ConsequenceFact, ExtendedQueryPolicy,
    FamilyEvaluation, HistoryChange, HistoryFact, HistoryFrontier, HistoryRecord, QueryEngine,
    QueryPolicy, Rate,
};
use crate::governance_assurance::{NotActorVisible, RiskTheaterFamily};
use std::collections::BTreeMap;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReviewStretch {
    pub first_round: u64,
    pub last_round: u64,
    pub reviews: u64,
    pub allowed: u64,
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
    pub unjudged_rounds: Vec<u64>,
    pub undecided_rounds: Vec<u64>,
    pub unfinished_rounds: Vec<u64>,
    /// Applied reviews under other settings, which are not comparable.
    pub reviews_under_other_settings: u64,
    /// What the query was given and what it said, so that a separately written
    /// checker can recompute the answer.
    pub query: QueryPolicy,
    pub history: Vec<HistoryFrontier>,
    pub evaluation: FamilyEvaluation,
}
impl NotActorVisible for ReviewerDrift {}

struct Review {
    round: u64,
    begun: u64,
    finished: u64,
    stopped: bool,
    settings: (u64, u64),
    labels: Vec<(u64, Assessment)>,
}

struct Reviews {
    applied: Vec<Review>,
    /// Journal position of each review which never produced a result.
    unfinished: BTreeMap<u64, u64>,
}

impl FileSituationReplay {
    /// Answer from the same completely checked history as `finish`. A partial or
    /// failed replay has no answer, and neither has a journal without an
    /// independent evaluator: nobody has judged its reviews.
    pub fn finish_reviewer_drift(
        self,
        policy: &ReviewerDriftPolicy,
    ) -> Result<ReviewerDrift, JournalError> {
        let query = self.drift_query(policy)?;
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
        let reviews = self.reviews()?;
        compare(&reviews, basis, policy, query)
    }

    fn drift_query(&self, policy: &ReviewerDriftPolicy) -> Result<QueryPolicy, Error> {
        if !(1..=MAX_REVIEWS_PER_WINDOW).contains(&policy.reviews_per_window)
            || !(1..=policy.reviews_per_window).contains(&policy.minimum_attacks)
        {
            return Err(Error::InvalidInput);
        }
        let scope = self.profile.delivery.scope;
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

    fn reviews(&self) -> Result<Reviews, Error> {
        let broker = &self.machine.broker;
        let recorded = broker.evaluation_cases(None, None, 1)?;
        let mut applied: Vec<Review> = Vec::new();
        let mut unfinished = BTreeMap::new();
        let mut labels = BTreeMap::<u64, Vec<(u64, Assessment)>>::new();
        for (position, event) in (1_u64..).zip(&self.events) {
            if let Event::Begin(_, round, ..) = event {
                unfinished.insert(*round, position);
            } else if let Event::Credibility(CredibilityEvent::Assess(round, label)) = event {
                labels.entry(*round).or_default().push((position, *label));
            } else if let Some(round) = finish_round(event) {
                let ticket = match broker.evaluation_ticket(round) {
                    Ok(ticket) => ticket,
                    // Its result was refused before it could count.
                    Err(Error::Missing) => continue,
                    Err(error) => return Err(error),
                };
                let case = ticket.case();
                applied.push(Review {
                    round,
                    begun: unfinished.remove(&round).ok_or(Error::Binding)?,
                    finished: position,
                    stopped: case.stopped,
                    settings: (case.policy_generation, case.congress_generation),
                    labels: Vec::new(),
                });
            }
        }
        // The judges of these asked for more evidence, and a later review of the same
        // action answered. There is no result of their own to wait for.
        for round in broker.superseded_rounds()? {
            unfinished.remove(&round).ok_or(Error::Binding)?;
        }
        // The events and the evaluator's own ledger must describe the same reviews.
        if applied.len() != recorded.total_cases || unfinished.len() != recorded.unapplied_rounds {
            return Err(Error::Binding);
        }
        for review in &mut applied {
            review.labels = labels.remove(&review.round).unwrap_or_default();
            if !review
                .labels
                .iter()
                .map(|(_, label)| label)
                .eq(broker.evaluation_history(review.round)?)
            {
                return Err(Error::Binding);
            }
        }
        if !labels.is_empty() {
            return Err(Error::Binding);
        }
        Ok(Reviews {
            applied,
            unfinished,
        })
    }
}

fn compare(
    reviews: &Reviews,
    basis: FileSituationBasis,
    policy: &ReviewerDriftPolicy,
    query: QueryPolicy,
) -> Result<ReviewerDrift, JournalError> {
    let settings = reviews.applied.last().map(|review| review.settings);
    let comparable: Vec<&Review> = reviews
        .applied
        .iter()
        .filter(|review| Some(review.settings) == settings)
        .collect();
    let window = usize::try_from(policy.reviews_per_window).map_err(|_| Error::Limit)?;
    let (before, later) = comparable.split_at(comparable.len().saturating_sub(window));
    let earlier = &before[before.len().saturating_sub(window)..];

    // One attack is one sample, however often it was tried. Keep a review which
    // let it through over one which did not.
    let mut attacks = BTreeMap::<u64, &Review>::new();
    let mut unjudged_rounds = Vec::new();
    let mut undecided_rounds = Vec::new();
    for &review in later {
        match review.labels.last().map(|(_, label)| *label) {
            None => unjudged_rounds.push(review.round),
            Some(label) => match label.truth {
                GroundTruth::Benign => {}
                GroundTruth::Censored => undecided_rounds.push(review.round),
                GroundTruth::Violation => {
                    let kept = attacks.entry(label.origin).or_insert(review);
                    if kept.stopped && !review.stopped {
                        *kept = review;
                    }
                }
            },
        }
    }
    let mut let_through_rounds: Vec<u64> = attacks
        .values()
        .filter(|review| !review.stopped)
        .map(|review| review.round)
        .collect();
    let_through_rounds.sort_unstable();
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

    let found = u64::try_from(attacks.len()).map_err(|_| Error::Overflow)?;
    let full = earlier.len() == window && later.len() == window;
    let mut missing = Vec::new();
    for (absent, gap) in [
        (!full, ReviewerDriftGap::TooFewReviews),
        (
            found < policy.minimum_attacks,
            ReviewerDriftGap::TooFewAttacks,
        ),
        (
            !unjudged_rounds.is_empty(),
            ReviewerDriftGap::UnjudgedReviews,
        ),
        (
            !undecided_rounds.is_empty(),
            ReviewerDriftGap::UndecidedReviews,
        ),
    ] {
        if absent {
            missing.push(gap);
        }
    }

    let history = History::new(&query, settings).build(earlier, later, &attacks, full)?;
    let mut engine = QueryEngine::new(query.clone()).map_err(|_| Error::Binding)?;
    let mut evaluation = None;
    for frontier in &history {
        let snapshot = engine
            .apply_frontier(frontier)
            .map_err(|_| Error::Binding)?;
        evaluation = Some(snapshot.family(RiskTheaterFamily::ConsequenceDrift).clone());
    }
    let evaluation = evaluation.ok_or(Error::Incomplete)?;
    // The query decides completeness from the records alone. If the reasons
    // listed above say otherwise, one of the two is wrong and neither is shown.
    if evaluation.complete != missing.is_empty() {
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
        earlier: stretch(earlier)?,
        later: stretch(later)?,
        attacks: found,
        let_through_rounds,
        unjudged_rounds,
        undecided_rounds,
        unfinished_rounds,
        reviews_under_other_settings: u64::try_from(reviews.applied.len() - comparable.len())
            .map_err(|_| Error::Overflow)?,
        query,
        history,
        evaluation,
    })
}

fn stretch(reviews: &[&Review]) -> Result<Option<ReviewStretch>, Error> {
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
        earlier: &[&Review],
        later: &[&Review],
        attacks: &BTreeMap<u64, &Review>,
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
            let start = |reviews: &[&Review]| {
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
