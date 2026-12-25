//! Atomic ordinary publication with original topology and independent accounting.
//! Every selected guard precedes the sole first canonical replacement.
use super::super::super::mediated::{
    FileMediatedBootstrap, FileMediatedRoles, FileTopologyRequirement,
};
use super::{
    EvaluationProtocol, FileAndonConfig, FileAndonRecoveryRequirements, FileCredentialRegistration,
    FileCredibilitySnapshot, FileGuardSet, FileHistoryAnchor, FileNativeAndonSnapshot,
    FileOversight, FileOversightProfile, JointPromotionPolicy, JournalError, Machine,
    PreparedGuardedBootstrap, journal, storage,
};
use std::path::Path;

impl FileOversight {
    /// Create one original guarded owner with a terminal reserve, optional plain
    /// publication witness, exact evaluation protocol, optional joint policy,
    /// native Andon accounting and an UNCERTIFIED topology. All native checks
    /// run before storage creation; a failed replacement returns no live roles.
    ///
    /// The source observer, independent evaluator and human reviewer remain
    /// separately held. No cut, label, forecast, human approval or permission is
    /// inferred from bootstrap. Prediction and learned-generation owners retain
    /// their distinct complete constructors and recovery contracts.
    pub fn create_mediated_andon_guarded_reserved(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        bootstrap: FileMediatedBootstrap,
        protocol: EvaluationProtocol,
        joint: Option<JointPromotionPolicy>,
        accounting: &FileAndonConfig,
    ) -> Result<(Self, FileMediatedRoles), JournalError> {
        let prepared = match bootstrap.publication {
            Some(publication) => PreparedGuardedBootstrap::prepare_publication_reserved(
                profile,
                guards,
                registration,
                bootstrap.reserve,
                publication,
            )?,
            None => PreparedGuardedBootstrap::prepare_reserved(
                profile,
                guards,
                registration,
                bootstrap.reserve,
            )?,
        };
        let prepared = match joint {
            Some(joint) => prepared.jointly_evaluated(protocol.clone(), joint)?,
            None => prepared.evaluated(protocol.clone())?,
        };
        let prepared = prepared
            .with_andon(accounting)?
            .mediated(bootstrap.topology.clone())?
            .checked_mediated(guards, Some(&protocol), &bootstrap.topology)?
            .checked_event_capacity()?;
        let (host, oversight) = prepared.create(directory.as_ref())?;
        let roles = FileMediatedRoles::provision(&host, oversight, false, true);
        Ok((host, roles))
    }

    /// Inspect original native labels, pending cases and Andon charges under
    /// the same complete independent topology/accounting/history requirements.
    /// Replay one canonical image without acquiring a writer, refreshing source,
    /// sampling time, fencing, cleaning staging or issuing any live role.
    pub fn read_mediated_andon_guarded(
        directory: impl AsRef<Path>,
        profile: &FileOversightProfile,
        expected: &FileAndonRecoveryRequirements,
        topology: &FileTopologyRequirement,
        protocol: &EvaluationProtocol,
        anchor: &FileHistoryAnchor,
    ) -> Result<FileNativeAndonSnapshot, JournalError> {
        profile.delivery.limits.check()?;
        let identity = storage::identity(directory.as_ref())?;
        let bytes = storage::read(
            &identity.join(storage::CANONICAL),
            profile.delivery.limits.bytes,
        )?;
        let events = journal::decode(profile, &identity, &bytes)?;
        anchor.check(profile, &identity, &events)?;
        expected.preflight_evaluated_with_topology(&events, protocol, None, Some(topology))?;
        let machine = Machine::replay(profile, &events)?;
        expected.check_replayed_with_topology(
            profile,
            &machine,
            &events,
            protocol,
            None,
            Some(topology),
        )?;
        let source = machine.broker.andon_source()?;
        Ok(FileNativeAndonSnapshot {
            credibility: FileCredibilitySnapshot {
                journal: machine.snapshot(events.len()),
                report: machine.broker.credibility_report()?,
                promotions: machine.broker.credibility_promotions()?.to_vec(),
            },
            accounting: source.ledger().clone(),
            receipts: source
                .receipts()
                .iter()
                .map(|receipt| (**receipt).clone())
                .collect(),
            source_revision: source.revision(),
        })
    }
}
