//! Every time the reviewers of one history went soft, also when they have recovered.
//!
//! `reviewer-drift` compares only the latest reviews. Drift that ended before
//! anybody asked would be gone from its answer. A watched history has its
//! thresholds in the journal from before the first review, so nobody can loosen
//! them after something was found. The incidents follow from that journal alone:
//! reopening it gives the same ones, and no call closes one.
//!
//! The watch reads. It cannot refuse a review or change a judge, a rule or a right.
use super::{
    Compared, Error, Event, FileSituation, FileSituationOrigin, JournalError, ReviewStretch,
    Reviewer, ReviewerDrift, ReviewerDriftPolicy, Reviews, compare, drift_query,
};
use crate::action::consequence::delivery::persistent::observed::FileOversight;
use crate::action::consequence::oversight::OversightBroker;
use crate::audience::{Audience, Operators};
use crate::governance_assurance::risk_theater_queries::QueryPolicy;

/// The live `findings` answer lists this many, newest last, beside their number.
/// The `reviewer-drift` report has them all.
pub const MAX_LISTED_INCIDENTS: usize = 8;

/// Two neighbouring stretches of reviews that crossed both thresholds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriftEvidence {
    pub earlier: ReviewStretch,
    pub later: ReviewStretch,
    /// Distinct attacks among the later reviews.
    pub attacks: u64,
    pub let_through_rounds: Vec<u64>,
}

/// One time that the reviewers went soft. It stays, whatever they do afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewerDriftIncident {
    /// 1, 2, 3 and so on, in the order in which they were noticed.
    pub number: u64,
    /// Review policy and committee generations of all its reviews.
    pub settings: (u64, u64),
    /// Where in the journal the label stands that showed it.
    pub noticed_at: u64,
    pub first: DriftEvidence,
    /// The newest reviews that still show it, and the label that showed that.
    pub latest_at: u64,
    pub latest: DriftEvidence,
}

/// What a history that is watched has shown so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchedReviewers {
    pub policy: ReviewerDriftPolicy,
    pub incidents: Vec<ReviewerDriftIncident>,
}

impl Audience for WatchedReviewers {
    type Is = Operators;
}

impl Audience for ReviewerDriftIncident {
    type Is = Operators;
}

struct Known {
    incident: ReviewerDriftIncident,
    /// The first and last review, as places in the list of applied ones.
    from: usize,
    to: usize,
}

/// How far a growing history has been followed. Following it in one go or after
/// every change gives the same incidents.
#[derive(Default)]
pub(in super::super::super::super) struct DriftWatch {
    followed: usize,
    pub(super) reviews: Reviews,
    known: Vec<Known>,
}

impl DriftWatch {
    pub(super) fn follow(
        &mut self,
        events: &[Event],
        broker: &OversightBroker,
        watched: Option<(&ReviewerDriftPolicy, &QueryPolicy)>,
    ) -> Result<(), Error> {
        for event in events.get(self.followed..).ok_or(Error::Binding)? {
            self.followed += 1;
            let position = u64::try_from(self.followed).map_err(|_| Error::Overflow)?;
            let labelled = self.reviews.follow(position, event, broker)?;
            if let (Some(labelled), Some((policy, query))) = (labelled, watched) {
                self.look_around(labelled, position, policy, query)?;
            }
        }
        Ok(())
    }

    pub(super) fn incidents(&self) -> Vec<ReviewerDriftIncident> {
        let known = self.known.iter();
        known.map(|known| known.incident.clone()).collect()
    }

    /// Only a label can complete the evidence, and it may come long after its
    /// review. So every stretch that has this review in its later half is judged.
    fn look_around(
        &mut self,
        labelled: usize,
        position: u64,
        policy: &ReviewerDriftPolicy,
        query: &QueryPolicy,
    ) -> Result<(), Error> {
        let applied = &self.reviews.applied;
        let settings = applied.get(labelled).ok_or(Error::Binding)?.settings;
        let window = policy.window()?;
        let (mut places, mut comparable) = (Vec::new(), Vec::<&Reviewer>::new());
        for (place, review) in applied.iter().enumerate() {
            if review.settings == settings {
                places.push(place);
                comparable.push(review);
            }
        }
        let at = places
            .binary_search(&labelled)
            .map_err(|_| Error::Binding)?;
        let mut shown = Vec::new();
        for end in at + 1..=comparable.len().min(at + window) {
            let Some(start) = end.checked_sub(2 * window) else {
                continue;
            };
            let (earlier, later) = comparable[start..end].split_at(window);
            let compared = Compared::new(earlier, later, Some(settings), window);
            if !compared.reaches(policy)? {
                continue;
            }
            // The counts were only a shortcut. The query has the last word.
            if compared.judge(query)?.1.findings.is_empty() {
                return Err(Error::Binding);
            }
            let evidence = DriftEvidence {
                earlier: compared.earlier()?.ok_or(Error::Binding)?,
                later: compared.later()?.ok_or(Error::Binding)?,
                attacks: compared.attacks()?,
                let_through_rounds: compared.let_through_rounds(),
            };
            shown.push((places[start + window], places[end - 1], evidence));
        }
        for (from, to, evidence) in shown {
            self.record(settings, position, from, to, evidence)?;
        }
        Ok(())
    }

    /// Stretches that share reviews are one incident.
    fn record(
        &mut self,
        settings: (u64, u64),
        position: u64,
        from: usize,
        to: usize,
        evidence: DriftEvidence,
    ) -> Result<(), Error> {
        let same = |known: &&mut Known| {
            known.incident.settings == settings && from <= known.to && known.from <= to
        };
        if let Some(known) = self.known.iter_mut().find(same) {
            known.from = known.from.min(from);
            if to >= known.to {
                known.to = to;
                known.incident.latest_at = position;
                known.incident.latest = evidence;
            }
            return Ok(());
        }
        let count = u64::try_from(self.known.len()).map_err(|_| Error::Overflow)?;
        self.known.push(Known {
            incident: ReviewerDriftIncident {
                number: count + 1,
                settings,
                noticed_at: position,
                first: evidence.clone(),
                latest_at: position,
                latest: evidence,
            },
            from,
            to,
        });
        Ok(())
    }
}

impl FileOversight {
    /// Watch the reviewers of this history from its first review on. This must be
    /// chosen before the first request, and nothing can change it afterwards. It
    /// finds something only where an independent evaluator labels the reviews.
    pub fn watch_reviewers(
        &mut self,
        revision: u64,
        policy: ReviewerDriftPolicy,
    ) -> Result<(), JournalError> {
        self.transact(revision, Event::WatchReviewers(policy))?;
        Ok(())
    }

    /// The thresholds this history was created with, if it is watched.
    pub fn reviewer_watch(&self) -> Option<&ReviewerDriftPolicy> {
        self.machine.reviewer_watch()
    }

    /// The same answer as `finish_reviewer_drift`, from the live owner and under
    /// the recorded thresholds. `None` if this history is not watched.
    pub fn reviewer_drift(&self) -> Result<Option<ReviewerDrift>, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        let Some(policy) = self.reviewer_watch() else {
            return Ok(None);
        };
        let query = drift_query(self.profile.delivery.scope, policy)?;
        let broker = &self.machine.broker;
        // Taken out while it works: after an error nothing half-followed is left.
        let mut watch = self.watch.take();
        watch.follow(&self.events, broker, Some((policy, &query)))?;
        let reviews = watch.reviews.clone().checked(broker)?;
        let watched = WatchedReviewers {
            policy: *policy,
            incidents: watch.incidents(),
        };
        self.watch.replace(watch);
        let basis = FileSituation::capture(
            &self.profile,
            &self.machine,
            self.events.len(),
            FileSituationOrigin::AcknowledgedOwner,
            None,
        )?
        .basis;
        compare(&reviews, basis, policy, query, Some(watched)).map(Some)
    }
}
