//! Same canonical recovery-space admission as the simpler persistent owner.
mod terminal;
use super::super::{JournalCapacity, RecoveryReserve};
use super::{BaseEvent, Event, FileOversight, JournalError};

impl FileOversight {
    /// Before any work, optionally alongside pre-proposal publication guarding.
    /// Mandatory human approval and all original authority rules stay unchanged.
    pub fn enable_recovery_reserve(
        &mut self,
        revision: u64,
        reserve: RecoveryReserve,
    ) -> Result<(), JournalError> {
        self.transact(revision, Event::Core(BaseEvent::ReserveRecovery(reserve)))?;
        Ok(())
    }
    /// A closed owner still answers this while the file is known to hold the
    /// acknowledged history, so that its supervisor can say what ran out.
    pub fn journal_capacity(&self) -> Result<JournalCapacity, JournalError> {
        self.check_terminal_admission()?;
        let bytes =
            super::journal::encode(&self.profile, self.store.identity(), &self.events)?.len();
        let reserve = self.events.iter().find_map(|event| match event {
            Event::Core(BaseEvent::ReserveRecovery(reserve)) => Some(*reserve),
            _ => None,
        });
        Ok(JournalCapacity::new(
            self.profile.delivery.limits,
            reserve,
            self.events.len(),
            bytes,
        ))
    }

    /// A live owner closes itself when an observation it already knows about,
    /// or a computation it already began, may not reach the journal. Reads and
    /// work are then refused, so that no older quiet state can be used instead.
    /// Its terminal Stop and the sweep after it can only take authority away,
    /// and a full journal is exactly when they are needed. They stay possible as
    /// long as NO replacement was started since the last acknowledgment: the
    /// file and the live machine then still hold the same history. After an
    /// unclear write only an exclusive reopening can tell what the file holds.
    pub(super) fn check_terminal_admission(&self) -> Result<(), JournalError> {
        let Some(fault) = &self.fault else {
            return Ok(());
        };
        if fault.replacement_may_be_visible || self.store.replacement_unacknowledged() {
            return Err(JournalError::Unavailable);
        }
        Ok(())
    }

    /// Observe trusted time and reconcile ONE original attempt in one canonical
    /// replacement. This is query-only: it never publishes, seals an unexecuted
    /// effect, acquires review evidence, or issues an automatic/human permit.
    /// Unknown outcomes retain their original charges and remain recoverable.
    ///
    /// Both original records must fit before either is committed. A stale tick,
    /// invalid attempt or insufficient event/byte capacity cannot leave a lone
    /// Time record behind. Ordinary recovery does not spend a terminal reserve.
    /// An already-current live clock needs only the original Reconcile record;
    /// a recovered historical clock still requires an explicit Time record.
    ///
    /// An ambiguous replacement poisons this owner and returns no candidate
    /// receipt or refund. Inspection remains the last acknowledged cut; recovery
    /// must reopen the exclusive store to determine the actual durable outcome.
    pub fn reconcile_attempt_at(
        &mut self,
        revision: u64,
        attempt: u64,
        observed_tick: crate::action::ElapsedTick,
    ) -> Result<super::Reconciliation, JournalError> {
        use super::{JournalFailure, JournalIo, Transition, journal};
        use crate::Error;

        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if revision != self.revision() {
            return Err(Error::Stale.into());
        }
        if self.clock_ready() && self.inspect().control.ledger.elapsed == Some(observed_tick) {
            return self.reconcile(revision, attempt);
        }
        // A fixed query-only sequence, not a public batch/event-import surface.
        let next = [
            Event::Core(BaseEvent::Time(observed_tick)),
            Event::Core(BaseEvent::Reconcile(attempt)),
        ];
        let count = self
            .events
            .len()
            .checked_add(next.len())
            .ok_or(Error::Overflow)?;
        if count > self.profile.delivery.limits.events {
            return Err(Error::Limit.into());
        }
        let mut history = Vec::new();
        history.try_reserve_exact(count).map_err(|_| Error::Limit)?;
        // Validate every encoded prefix, including ordinary/recovery-reserve
        // admission and byte limits, before native replay or external storage.
        let mut bytes = journal::encode_next(
            &self.profile,
            self.store.identity(),
            &self.events,
            &next[0],
            &self.image,
        )?;
        history.extend(self.events.iter().cloned());
        for (index, event) in next.iter().enumerate() {
            self.check_source_admission(event)?;
            if index != 0 {
                bytes = journal::encode_appended(
                    &self.profile,
                    self.store.identity(),
                    &history,
                    event,
                )?;
            }
            history.push(event.clone());
        }
        let (mut candidate, retain_replay) = self.replay_control_candidate()?;
        let mut outcome = None;
        for event in &next {
            candidate.preflight_consistency(event)?;
            if let Transition::Reconciled(result) = candidate.apply(event)? {
                outcome = Some(result);
            }
        }
        let outcome = outcome.ok_or(Error::Incomplete)?;
        // Latch before replacement, including caught unwinds. Neither a newer
        // visible disk image nor a failed directory sync authorizes a refund.
        self.fault = Some(JournalFailure {
            operation: JournalIo::Stage,
            kind: std::io::ErrorKind::Other,
            replacement_may_be_visible: true,
        });
        if let Err(error) = self.store.replace(&bytes) {
            if let JournalError::Io(failure) = &error {
                self.fault = Some(failure.clone());
            }
            return Err(error);
        }
        for event in &next {
            self.source_operation_committed(event);
        }
        let through = self.events.len();
        self.events = history;
        let retired = std::mem::replace(&mut self.machine, candidate);
        self.fault = None;
        if retain_replay {
            self.retain_control_replay(through, retired);
        }
        Ok(outcome)
    }
}
