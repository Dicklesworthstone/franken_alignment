//! Private evidence adapters for the ONE supervised state machine.
//! An observation refusal is different from failure to persist that observation.
use super::{
    CommitteeContract, DriverEvidence, ElapsedTick, Error, FileOversight, FrozenAction,
    JournalError,
};

/// Not a public provider extension point. The callback adapter preserves the
/// original API; the concrete file adapter can update the same borrowed owner.
/// Outer failure stops the transition. Inner failure can feed a restrictive
/// review or original endpoint seal, but never a permitting evidence fallback.
pub(super) trait EvidenceProvider {
    fn capture<F>(
        &mut self,
        host: &mut FileOversight,
        action: &FrozenAction,
        clock: &mut F,
    ) -> Result<Result<DriverEvidence, Error>, JournalError>
    where
        F: FnMut() -> ElapsedTick;

    /// Whether the evidence, read now, is what the journal already holds. A look at
    /// helpers that are still thinking then has nothing to record. The default never
    /// says so, and every look goes through `capture`. The owner took `now` from its
    /// clock just before.
    fn unchanged(
        &mut self,
        _host: &mut FileOversight,
        _action: &FrozenAction,
        _now: ElapsedTick,
    ) -> bool {
        false
    }

    /// Only the original first-publication path calls this, after its exact
    /// endpoint/expiry preflight. Ordinary review and dispatch retain capture's
    /// ordering. An adapter may finish publication-specific observations AFTER
    /// acquiring policy; it cannot publish or bypass the original final gate.
    fn capture_for_publication<F>(
        &mut self,
        host: &mut FileOversight,
        action: &FrozenAction,
        clock: &mut F,
    ) -> Result<Result<DriverEvidence, Error>, JournalError>
    where
        F: FnMut() -> ElapsedTick,
    {
        self.capture(host, action, clock)
    }
}

pub(super) struct Callback<P>(pub(super) P);
impl<P> EvidenceProvider for Callback<P>
where
    P: FnMut(&FrozenAction, &CommitteeContract) -> Result<DriverEvidence, Error>,
{
    fn capture<F>(
        &mut self,
        host: &mut FileOversight,
        action: &FrozenAction,
        _clock: &mut F,
    ) -> Result<Result<DriverEvidence, Error>, JournalError>
    where
        F: FnMut() -> ElapsedTick,
    {
        // Do not add clock calls or mutate a source for the legacy callback API.
        Ok(self.0(action, &host.profile.committee))
    }
}

/// Add what the history has for the judges: their list of earlier requests, and a
/// report about this action.
pub(super) fn for_judges(
    host: &FileOversight,
    attempt: u64,
    mut evidence: DriverEvidence,
) -> Result<DriverEvidence, Error> {
    evidence.inputs = evidence
        .inputs
        .map(|inputs| host.machine.for_judges(attempt, inputs))
        .transpose()?;
    Ok(evidence)
}

pub(super) fn validate(
    evidence: DriverEvidence,
    action: &FrozenAction,
    contracts: &CommitteeContract,
) -> Result<DriverEvidence, Error> {
    if !evidence.snapshot.complete {
        return Err(Error::Incomplete);
    }
    evidence
        .inputs
        .as_ref()
        .ok_or(Error::Incomplete)?
        .validate_for(action, contracts)?;
    Ok(evidence)
}
