//! One acknowledged catch-up cut, using ONLY original notice/heartbeat events.
use super::super::super::super::super::{Event, Transition, journal};
use super::super::super::super::witness_gate::{WitnessEvent, freshness::FreshnessEvent};
use super::super::super::{FilePublicationCapture, SourceBinding};
use super::super::{FileCaptureError, FileOversight, JournalError, JournalFailure, JournalIo};
use super::{MAX_FEED_RECORDS, PublicationFeedBatch, PublicationFeedFile};
use crate::Error;
use crate::action::ElapsedTick;
use crate::action::consequence::delivery::persistent::observed::decoder::{
    DecoderEvent, learned::LearnedEvent,
};
use crate::action::consequence::delivery::publication_gate::changes::freshness::{
    PublicationFreshnessStatus, PublicationHeartbeat,
};
use crate::action::consequence::delivery::publication_gate::changes::{
    PublicationChangeReport, PublicationChangeStatus,
};
use std::io;
use std::rc::Rc;

/// Acknowledged observations, not a permission. An empty changes vector can mean
/// a replayed window OR an uncovered gap: inspect status and freshness. Reports
/// never escape a failed final replacement or turn a read identity into a permit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicationFeedReport {
    pub heartbeat: PublicationHeartbeat,
    pub before: u64,
    pub changes: Vec<Rc<PublicationChangeReport>>,
    pub status: PublicationChangeStatus,
    pub freshness: PublicationFreshnessStatus,
}
// Initial requirements and current observations use different ORIGINAL events.
// This private choice cannot be supplied by an actor or imported from a report.
enum FeedObservation {
    Current(Rc<FilePublicationCapture>),
    Original(u64, Rc<SourceBinding>),
}

impl FileOversight {
    /// Commit feed unavailability BEFORE concrete I/O. Decode the entire bounded
    /// window, sample trusted time, validate overlap, and atomically install its
    /// unseen contiguous suffix plus heartbeat in the ORIGINAL canonical journal.
    /// A too-new window records its head but cannot synthesize its missing prefix.
    ///
    /// Read/packet failure is an inner error with withdrawal retained. After a
    /// successful read, clock unwind, conflicting history, capacity, replay or I/O
    /// failure quarantines the owner. Recovery fences old keys; never infer an
    /// effect outcome or a refund from this API's failure.
    pub fn refresh_publication_feed<F>(
        &mut self,
        revision: u64,
        source: &PublicationFeedFile,
        mut clock: F,
    ) -> Result<Result<PublicationFeedReport, FileCaptureError>, JournalError>
    where
        F: FnMut() -> ElapsedTick,
    {
        self.publication_changes_unavailable(revision, source.source())?;
        let batch = match source.read_batch() {
            Ok(batch) => batch,
            Err(error) => return Ok(Err(error)),
        };
        self.fault = Some(JournalFailure {
            operation: JournalIo::Stage,
            kind: io::ErrorKind::Other,
            replacement_may_be_visible: false,
        });
        let now = clock();
        self.install_feed_observation(batch, now, None).map(Ok)
    }

    /// Whether a recorded look at this feed would teach the journal nothing: the
    /// newest notice is the recorded one, no notice is missing before it, and every
    /// notice the feed still keeps reads as recorded. A newer heartbeat that counts
    /// now only says once more that nothing happened. It is news if the recorded one
    /// does not count. One that is out of date stays so, however often it is read.
    ///
    /// This reads the feed and changes nothing. A feed that cannot be read, or that
    /// contradicts the journal, is left to a recorded look. Every key and the
    /// publication itself refresh the feed in any case.
    pub(in crate::action::consequence::delivery::persistent::observed) fn feed_has_no_news(
        &self,
        source: &PublicationFeedFile,
        now: ElapsedTick,
    ) -> bool {
        let (Ok(status), Ok(freshness)) = (
            self.machine.broker.publication_change_status(),
            self.machine.broker.publication_change_freshness(),
        ) else {
            return false;
        };
        let Some(recorded) = freshness.heartbeat else {
            return false;
        };
        if self.storage_failure().is_some() || !status.complete() {
            return false;
        }
        let Ok(batch) = source.read_batch() else {
            return false;
        };
        let current = batch.heartbeat;
        let expired = |heartbeat: PublicationHeartbeat| {
            let age = freshness.policy.max_age_ticks;
            now.0 >= heartbeat.produced_at.0.saturating_add(age)
        };
        let no_change = if current == recorded {
            freshness.eligibility.is_ok() || expired(recorded)
        } else {
            freshness.eligibility.is_ok()
                && current.source == recorded.source
                && current.clock_domain == recorded.clock_domain
                && current.generation > recorded.generation
                && current.produced_at >= recorded.produced_at
                && current.produced_at <= now
                && !expired(current)
        };
        no_change
            && current.through == status.through
            && check_feed_overlap(&self.events, &batch, status.through).is_ok()
    }

    pub(in crate::action::consequence::delivery::persistent::observed) fn install_feed_observation(
        &mut self,
        batch: PublicationFeedBatch,
        now: ElapsedTick,
        capture: Option<FilePublicationCapture>,
    ) -> Result<PublicationFeedReport, JournalError> {
        self.install_feed(
            batch,
            now,
            capture.map(Rc::new).map(FeedObservation::Current),
        )
    }

    pub(in crate::action::consequence::delivery::persistent::observed) fn install_feed_binding(
        &mut self,
        batch: PublicationFeedBatch,
        now: ElapsedTick,
        attempt: u64,
        binding: Rc<SourceBinding>,
    ) -> Result<PublicationFeedReport, JournalError> {
        self.install_feed(
            batch,
            now,
            Some(FeedObservation::Original(attempt, binding)),
        )
    }

    fn install_feed(
        &mut self,
        batch: PublicationFeedBatch,
        now: ElapsedTick,
        observation: Option<FeedObservation>,
    ) -> Result<PublicationFeedReport, JournalError> {
        let before = self.machine.broker.publication_change_status()?.through;
        check_feed_overlap(&self.events, &batch, before)?;
        // A packet's retained window is not proof of earlier omitted records.
        let pending = batch
            .records
            .iter()
            .filter(|record| batch.after <= before && record.sequence > before);
        let added = pending
            .clone()
            .count()
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        let count = self
            .events
            .len()
            .checked_add(added)
            .and_then(|count| count.checked_add(usize::from(observation.is_some())))
            .ok_or(Error::Overflow)?;
        if count > self.profile.delivery.limits.events {
            return Err(Error::Limit.into());
        }
        let mut history = Vec::new();
        history.try_reserve_exact(count).map_err(|_| Error::Limit)?;
        history.extend(self.events.iter().cloned());
        for record in pending {
            history.push(Event::PublicationWitness(WitnessEvent::Change(*record)));
        }
        history.push(Event::PublicationWitness(WitnessEvent::Freshness(
            FreshnessEvent::Observed(batch.heartbeat, now),
        )));
        // The original encoder checks EVERY prefix, including recovery reserves,
        // before candidate execution. No special batch exemption or new wire tag.
        let mut bytes = journal::encode(&self.profile, self.store.identity(), &history)?;
        let (mut candidate, retain_replay) = self.replay_control_candidate()?;
        let mut changes = Vec::new();
        changes
            .try_reserve_exact(added - 1)
            .map_err(|_| Error::Limit)?;
        for event in &history[self.events.len()..] {
            candidate.apply(event)?;
            if matches!(event, Event::PublicationWitness(WitnessEvent::Change(_))) {
                changes.push(
                    candidate
                        .broker
                        .publication_change_report()?
                        .ok_or(Error::Incomplete)?,
                );
            }
        }
        if let Some(observation) = observation {
            let (event, initial) = match observation {
                FeedObservation::Current(capture) => {
                    let attempt = capture.attempt();
                    // Catch-up may have withdrawn the attempt again. Its NEW
                    // revision, not the pre-read revision, owns this capture.
                    let expected = candidate.broker.publication_input_revision(attempt)?;
                    (
                        Event::PublicationWitness(WitnessEvent::Captured(
                            attempt, expected, capture,
                        )),
                        false,
                    )
                }
                FeedObservation::Original(attempt, binding) => {
                    // Binding at the caught-up cut does not install a current
                    // observation, run a helper, or replace an existing recipe.
                    (
                        Event::PublicationWitness(WitnessEvent::SourceBind(attempt, binding)),
                        true,
                    )
                }
            };
            self.check_source_admission(&event)?;
            bytes =
                journal::encode_appended(&self.profile, self.store.identity(), &history, &event)?;
            candidate.preflight_consistency(&event)?;
            match (initial, candidate.apply(&event)?) {
                (true, Transition::Unit) | (false, Transition::Inputs(_)) => {}
                _ => return Err(Error::Binding.into()),
            }
            history.push(event);
        }
        let report = PublicationFeedReport {
            heartbeat: batch.heartbeat,
            before,
            changes,
            status: candidate.broker.publication_change_status()?,
            freshness: candidate.broker.publication_change_freshness()?,
        };
        self.fault = Some(JournalFailure {
            operation: JournalIo::Stage,
            kind: io::ErrorKind::Other,
            replacement_may_be_visible: true,
        });
        if let Err(error) = self.store.replace(&bytes) {
            if let JournalError::Io(failure) = &error {
                self.fault = Some(failure.clone());
            }
            return Err(error);
        }
        for event in &history[self.events.len()..] {
            self.source_operation_committed(event);
        }
        // The retired live owner represents the PRE-batch prefix. Every notice,
        // heartbeat and capture in this acknowledged suffix still needs replay.
        let through = self.events.len();
        self.events = history;
        let retired = std::mem::replace(&mut self.machine, candidate);
        self.fault = None;
        if retain_replay {
            self.retain_control_replay(through, retired);
        }
        Ok(report)
    }
}

// Shared by live catch-up and the unexposed atomic completion candidate.
pub(in crate::action::consequence::delivery::persistent::observed) fn check_feed_overlap(
    history: &[Event],
    batch: &PublicationFeedBatch,
    through: u64,
) -> Result<(), Error> {
    let mut bootstrap = None;
    for event in history {
        let after = match event {
            Event::PublicationWitness(WitnessEvent::ChangeProfile(policy)) => Some(policy.after),
            Event::Decoder(DecoderEvent::Learned(LearnedEvent::Enable(config))) => {
                // Learned Enable can own the original feed bootstrap. Read only
                // its independently bound exact runtime recipe, never reconstruct
                // a configuration or current evidence from saved journal bytes.
                config
                    .runtime()?
                    .required_publication_validation()
                    .and_then(|profile| profile.feed)
                    .map(|feed| feed.changes.after)
            }
            _ => None,
        };
        if after.is_some() {
            bootstrap = after;
            break;
        }
    }
    let bootstrap = bootstrap.ok_or(Error::Incomplete)?;
    let mut seen = [false; MAX_FEED_RECORDS];
    for event in history {
        let Event::PublicationWitness(WitnessEvent::Change(prior)) = event else {
            continue;
        };
        if prior.source != batch.heartbeat.source
            || prior.sequence <= batch.after
            || prior.sequence > batch.heartbeat.through
        {
            continue;
        }
        let position =
            usize::try_from(prior.sequence - batch.after - 1).map_err(|_| Error::Limit)?;
        // Include earlier out-of-order notices too. Same sequence different
        // contents is not a retry, even if both would conservatively withdraw.
        if batch.records.get(position) != Some(prior) {
            return Err(Error::Binding);
        }
        seen[position] = true;
    }
    for (position, record) in batch.records.iter().enumerate() {
        if record.sequence > bootstrap && record.sequence <= through && !seen[position] {
            return Err(Error::Incomplete);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
