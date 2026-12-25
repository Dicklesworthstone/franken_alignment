//! Atomic guarded bootstrap and anchored native evaluation/Andon recovery.
//! Every label, pending case, receipt and incident is recomputed by the original
//! Machine. No scores, label roles or compact accounting seeds are imported.
pub mod generated;
pub mod joint;
pub mod learned;
pub mod mediated;

use super::super::super::credibility::{CredibilityEvent, andon::FileAndonConfig};
use super::super::super::{
    Event, FileOversight, FileOversightProfile, JournalError, Machine, journal, storage,
};
use super::super::anchored::FileHistoryAnchor;
use super::super::bootstrap::PreparedGuardedBootstrap;
use super::super::mediated::FileTopologyRequirement;
pub use super::super::recovery::{FileAndonRecovery, FileMediatedAndonRecovery};
use super::super::{FileCredentialRegistration, FileGuardSet, FileRecoveryRequirements};
use super::{FileCredibilitySnapshot, FileEvaluatedOversightRoles};
use crate::Error;
use crate::action::consequence::delivery::persistent::RecoveryReserve;
use crate::action::consequence::delivery::publication_gate::PublicationLimits;
use crate::action::consequence::oversight::credibility::EvaluationProtocol;
use crate::action::consequence::oversight::credibility::native_andon::NativeEvaluatedFalseHold;
use crate::action::consequence::oversight::joint_credibility::JointPromotionPolicy;
use crate::round::review::andon::{AndonBudget, AndonLedger};
use std::path::Path;

/// Operator-retained expectations, never discovered from the journal under
/// recovery. The complete current window inventory includes later registrations.
/// The independent exact history anchor is additionally mandatory on open/read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileAndonRecoveryRequirements {
    base: FileRecoveryRequirements,
    config: FileAndonConfig,
    windows: Vec<AndonBudget>,
    minimum_evaluation_revision: u64,
    // None requires the original marginal-only profile, never any policy on disk.
    joint: Option<JointPromotionPolicy>,
    publication: Option<PublicationLimits>,
}
impl FileAndonRecoveryRequirements {
    pub fn new(
        base: FileRecoveryRequirements,
        config: FileAndonConfig,
        windows: Vec<AndonBudget>,
        minimum_evaluation_revision: u64,
    ) -> Result<Self, Error> {
        let inventory = FileAndonConfig::new(config.identity(), windows)?;
        let ledger = inventory.accounting()?;
        for initial in config.windows() {
            if ledger
                .windows()
                .get(&initial.window)
                .map(|state| state.budget)
                != Some(*initial)
            {
                return Err(Error::Binding);
            }
        }
        Ok(Self {
            base,
            config,
            windows: inventory.windows().to_vec(),
            minimum_evaluation_revision,
            joint: None,
            publication: None,
        })
    }
    pub fn base(&self) -> &FileRecoveryRequirements {
        &self.base
    }
    pub fn config(&self) -> &FileAndonConfig {
        &self.config
    }
    pub fn windows(&self) -> &[AndonBudget] {
        &self.windows
    }
    pub fn minimum_evaluation_revision(&self) -> u64 {
        self.minimum_evaluation_revision
    }

    pub fn require_publication(mut self, limits: PublicationLimits) -> Result<Self, Error> {
        if self.publication.is_some() {
            return Err(Error::Duplicate);
        }
        self.publication = Some(limits);
        Ok(self)
    }
    pub fn publication(&self) -> Option<PublicationLimits> {
        self.publication
    }

    // Shared by synchronous historical reads and the sealed cooperative cursor.
    // No machine or original-event importer is exposed outside guarded recovery.
    pub(in super::super) fn preflight_evaluated(
        &self,
        events: &[Event],
        protocol: &EvaluationProtocol,
    ) -> Result<(), Error> {
        self.preflight_evaluated_with_publication(events, protocol, None)
    }

    // Learned Enable installs its recipe-owned witness gate within that SAME
    // original transition. Only the sealed learned cursor may supply this
    // additional activation, from its independently bound complete recipe.
    // Ordinary/generated recovery retains its exact top-level-only inventory.
    fn preflight_evaluated_with_publication(
        &self,
        events: &[Event],
        protocol: &EvaluationProtocol,
        recipe_publication: Option<PublicationLimits>,
    ) -> Result<(), Error> {
        self.preflight_evaluated_with_topology(events, protocol, recipe_publication, None)
    }

    // Only sealed mediated cursors supply topology. The ordinary entry points
    // continue to require its absence before original semantic replay.
    pub(in super::super) fn preflight_evaluated_with_topology(
        &self,
        events: &[Event],
        protocol: &EvaluationProtocol,
        recipe_publication: Option<PublicationLimits>,
        topology: Option<&FileTopologyRequirement>,
    ) -> Result<(), Error> {
        self.preflight(events)?;
        self.base.guards.check_mediated_replay_config(
            events,
            None,
            topology.map(|required| &required.initial),
        )?;
        joint::check_protocol(events, protocol, self.joint)?;
        self.check_publication(events, recipe_publication)?;
        if let Some(required) = topology {
            use super::super::super::mediation::MediationEvent;
            let current = events.iter().rev().find_map(|event| match event {
                Event::Mediation(MediationEvent::Update(update)) => update.next.as_ref(),
                Event::Mediation(MediationEvent::Enable(graph)) => Some(graph),
                _ => None,
            });
            if current != Some(&required.current) {
                return Err(Error::Binding);
            }
        }
        Ok(())
    }

    pub(in super::super) fn check_replayed(
        &self,
        profile: &FileOversightProfile,
        machine: &Machine,
        events: &[Event],
        protocol: &EvaluationProtocol,
    ) -> Result<(), Error> {
        self.check_replayed_with_publication(profile, machine, events, protocol, None)
    }

    fn check_replayed_with_publication(
        &self,
        profile: &FileOversightProfile,
        machine: &Machine,
        events: &[Event],
        protocol: &EvaluationProtocol,
        recipe_publication: Option<PublicationLimits>,
    ) -> Result<(), Error> {
        self.check_replayed_with_topology(
            profile,
            machine,
            events,
            protocol,
            recipe_publication,
            None,
        )
    }

    pub(in super::super) fn check_replayed_with_topology(
        &self,
        profile: &FileOversightProfile,
        machine: &Machine,
        events: &[Event],
        protocol: &EvaluationProtocol,
        recipe_publication: Option<PublicationLimits>,
        topology: Option<&FileTopologyRequirement>,
    ) -> Result<(), Error> {
        self.base.check_mediated(
            profile,
            machine,
            events,
            Some(protocol),
            None,
            topology.map(|required| &required.initial),
        )?;
        self.check_accounting(machine, events, recipe_publication)?;
        if let Some(required) = topology {
            let actual = machine.mediation_snapshot(events.len() as u64)?;
            if actual.graph != required.current || actual.available != required.available {
                return Err(Error::Binding);
            }
        }
        Ok(())
    }

    // Shared by sealed ordinary, mediated and predictive learned recovery.
    // Each wrapper must first apply its complete original guard/predictor law.
    // This only checks accounting; it never imports a ledger or grants custody.
    fn check_accounting(
        &self,
        machine: &Machine,
        events: &[Event],
        recipe_publication: Option<PublicationLimits>,
    ) -> Result<(), Error> {
        if machine.andon_contract() != Some(&self.config)
            || machine.broker.joint_credibility_policy() != self.joint
        {
            return Err(Error::Binding);
        }
        self.check_publication(events, recipe_publication)?;
        let source = machine.broker.andon_source()?;
        if source.revision() < self.minimum_evaluation_revision {
            return Err(Error::Stale);
        }
        if !source
            .ledger()
            .windows()
            .values()
            .map(|state| state.budget)
            .eq(self.windows.iter().copied())
        {
            return Err(Error::Binding);
        }
        Ok(())
    }

    fn check_publication(
        &self,
        events: &[Event],
        recipe_publication: Option<PublicationLimits>,
    ) -> Result<(), Error> {
        let mut publication = recipe_publication
            .into_iter()
            .chain(events.iter().filter_map(|event| match event {
                Event::PublicationWitness(
                    super::super::super::publication::witness_gate::WitnessEvent::Enable(limits),
                ) => Some(*limits),
                _ => None,
            }));
        if publication.next() != self.publication || publication.next().is_some() {
            return Err(Error::Binding);
        }
        Ok(())
    }

    fn preflight(&self, events: &[Event]) -> Result<(), Error> {
        let mut activations = events.iter().filter_map(|event| match event {
            Event::Credibility(CredibilityEvent::EnableAndon(config)) => Some(config),
            _ => None,
        });
        if activations.next() != Some(&self.config) || activations.next().is_some() {
            return Err(Error::Binding);
        }
        let mut inventory = self.config.accounting()?;
        for event in events {
            if let Event::Credibility(CredibilityEvent::AndonWindow(window)) = event
                && !inventory.register_window(*window)?
            {
                return Err(Error::Duplicate);
            }
        }
        if !inventory
            .windows()
            .values()
            .map(|state| state.budget)
            .eq(self.windows.iter().copied())
        {
            return Err(Error::Binding);
        }
        Ok(())
    }
}

/// Historical data at one validated canonical cut. Pending labels remain in
/// the credibility report; complete accounting is not a claim they resolved.
///
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::observed::guarded::evaluation::andon::FileNativeAndonSnapshot;
/// use fa_reference::action::consequence::delivery::persistent::FilePermit;
/// fn authorize(snapshot: FileNativeAndonSnapshot) -> FilePermit { snapshot }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileNativeAndonSnapshot {
    pub credibility: FileCredibilitySnapshot,
    pub accounting: AndonLedger,
    pub receipts: Vec<NativeEvaluatedFalseHold>,
    pub source_revision: u64,
}

impl FileOversight {
    /// Validate all guards, native evaluation and accounting before storage is
    /// created. The ORIGINAL first replacement publishes them together; a failed
    /// or uncertain write returns neither owner nor evaluator/human roles.
    pub fn create_andon_guarded(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        protocol: EvaluationProtocol,
        config: &FileAndonConfig,
    ) -> Result<(Self, FileEvaluatedOversightRoles), JournalError> {
        let prepared = PreparedGuardedBootstrap::prepare(profile, guards, registration)?
            .evaluated(protocol)?
            .with_andon(config)?;
        let (host, oversight) = prepared.create(directory.as_ref())?;
        let roles = FileEvaluatedOversightRoles::provision(&host, oversight);
        Ok((host, roles))
    }

    /// Create a checked native accounting owner without silently installing a
    /// recovery reserve. All gates are prepared before the sole first write.
    /// The reserved constructor remains the separate live-publication choice.
    pub fn create_checked_andon_guarded(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        protocol: EvaluationProtocol,
        config: &FileAndonConfig,
        publication: PublicationLimits,
    ) -> Result<(Self, FileEvaluatedOversightRoles), JournalError> {
        let prepared = PreparedGuardedBootstrap::prepare_publication(
            profile,
            guards,
            registration,
            publication,
        )?
        .evaluated(protocol)?
        .with_andon(config)?;
        let (host, oversight) = prepared.create(directory.as_ref())?;
        let roles = FileEvaluatedOversightRoles::provision(&host, oversight);
        Ok((host, roles))
    }

    pub fn create_checked_andon_guarded_reserved(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        protocol: EvaluationProtocol,
        config: &FileAndonConfig,
        publication: PublicationLimits,
        reserve: RecoveryReserve,
    ) -> Result<(Self, FileEvaluatedOversightRoles), JournalError> {
        let prepared = PreparedGuardedBootstrap::prepare_publication_reserved(
            profile,
            guards,
            registration,
            reserve,
            publication,
        )?
        .evaluated(protocol)?
        .with_andon(config)?;
        let (host, oversight) = prepared.create(directory.as_ref())?;
        let roles = FileEvaluatedOversightRoles::provision(&host, oversight);
        Ok((host, roles))
    }

    /// Pin the complete accounting/evaluation contracts, all original guards,
    /// independent counter floors AND exact history before cleanup or fencing.
    /// Native replay restores source labels and receipts, not old role brands or
    /// approval keys. A fresh clock is required for every NEW Benign assessment.
    pub fn open_andon_guarded(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        protocol: &EvaluationProtocol,
        anchor: &FileHistoryAnchor,
    ) -> Result<(Self, FileEvaluatedOversightRoles), JournalError> {
        profile.delivery.limits.check()?;
        let store = storage::Store::open(directory.as_ref())?;
        Self::open_andon_guarded_store(store, profile, expected, protocol, anchor)
    }

    fn open_andon_guarded_store(
        store: storage::Store,
        profile: FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        protocol: &EvaluationProtocol,
        anchor: &FileHistoryAnchor,
    ) -> Result<(Self, FileEvaluatedOversightRoles), JournalError> {
        FileAndonRecovery::begin_store(store, profile, expected, protocol, anchor)?
            .finish_synchronously()
    }

    /// Read a historical canonical image beside a locked/faulted owner. The
    /// same anchor, inventory, floors and original replay apply. No cleanup,
    /// fresh clock, helper invocation, fence or evaluator role is issued.
    pub fn read_andon_guarded(
        directory: impl AsRef<Path>,
        profile: &FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        protocol: &EvaluationProtocol,
        anchor: &FileHistoryAnchor,
    ) -> Result<FileNativeAndonSnapshot, JournalError> {
        profile.delivery.limits.check()?;
        let identity = storage::identity(directory.as_ref())?;
        let bytes = storage::read(
            &identity.join(storage::CANONICAL),
            profile.delivery.limits.bytes,
        )?;
        let (events, machine) =
            checked_image(profile, &identity, &bytes, expected, protocol, anchor)?;
        let source = machine.broker.andon_source()?;
        let receipts = source
            .receipts()
            .iter()
            .map(|receipt| (**receipt).clone())
            .collect();
        Ok(FileNativeAndonSnapshot {
            credibility: FileCredibilitySnapshot {
                journal: machine.snapshot(events.len()),
                report: machine.broker.credibility_report()?,
                promotions: machine.broker.credibility_promotions()?.to_vec(),
            },
            accounting: source.ledger().clone(),
            receipts,
            source_revision: source.revision(),
        })
    }
}

fn checked_image(
    profile: &FileOversightProfile,
    identity: &Path,
    bytes: &[u8],
    expected: &FileAndonRecoveryRequirements,
    protocol: &EvaluationProtocol,
    anchor: &FileHistoryAnchor,
) -> Result<(Vec<Event>, Machine), JournalError> {
    let events = journal::decode(profile, identity, bytes)?;
    anchor.check(profile, identity, &events)?;
    expected.preflight_evaluated(&events, protocol)?;
    let machine = Machine::replay(profile, &events)?;
    expected.check_replayed(profile, &machine, &events, protocol)?;
    Ok((events, machine))
}

#[cfg(test)]
mod tests;
