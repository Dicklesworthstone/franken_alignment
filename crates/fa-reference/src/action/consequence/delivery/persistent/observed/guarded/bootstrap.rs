//! Publish the complete configured guard set in the FIRST canonical image.
//! No intermediate unguarded owner, callback, effect, or new journal format.

use super::super::credential::FileCredentialPolicy;
use super::super::decoder::DecoderEvent;
use super::super::governance::campaigns::CampaignEvent;
use super::super::identity::IdentityEvent;
use super::super::source::SourceEvent;
use super::super::{
    Event, FileOversight, FileOversightProfile, JournalError, Machine, journal, storage,
};
use super::{FileGuardSet, FileOversightRoles};
use crate::Error;
use crate::action::consequence::delivery::credential_broker::BrokerRouteBinding;
use crate::action::consequence::oversight::earlier::EarlierChoice;
use crate::perimeter_inventory::LoadedPerimeterInventory;
use std::path::Path;
use std::rc::Rc;

/// Independently loaded perimeter data. The ORIGINAL credential resolver must
/// approve this route; a FileCredentialPolicy assertion alone cannot enable it.
/// This borrows nonsecret registration data, not a broker/provider credential.
pub struct FileCredentialRegistration<'a> {
    pub inventory: &'a LoadedPerimeterInventory,
    pub binding: &'a BrokerRouteBinding,
}

// Kept inside the guarded implementation for actual Store fault tests. There is
// no public prepared-image constructor or caller-supplied replay projection.
pub(super) struct PreparedGuardedBootstrap {
    profile: FileOversightProfile,
    events: Vec<Event>,
    machine: Machine,
}

impl PreparedGuardedBootstrap {
    pub(super) fn prepare(
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
    ) -> Result<Self, JournalError> {
        Self::prepare_with_reserve(profile, guards, registration, None, None)
    }

    /// Reserve the original terminal tail before any bootstrap guard counts as
    /// work. The complete first image is still published only once.
    pub(super) fn prepare_reserved(
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        reserve: super::super::super::RecoveryReserve,
    ) -> Result<Self, JournalError> {
        use super::super::super::recovery_capacity::{Admission, Class};
        Admission::new(profile.delivery.limits).record(Class::Install(reserve), 0, 0)?;
        Self::prepare_with_reserve(profile, guards, registration, Some(reserve), None)
    }

    /// The same checked first image without an implicit recovery reserve.
    pub(super) fn prepare_publication(
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        publication: crate::action::consequence::delivery::publication_gate::PublicationLimits,
    ) -> Result<Self, JournalError> {
        Self::prepare_with_reserve(profile, guards, registration, None, Some(publication))
    }

    pub(super) fn prepare_publication_reserved(
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        reserve: super::super::super::RecoveryReserve,
        publication: crate::action::consequence::delivery::publication_gate::PublicationLimits,
    ) -> Result<Self, JournalError> {
        use super::super::super::recovery_capacity::{Admission, Class};
        Admission::new(profile.delivery.limits).record(Class::Install(reserve), 0, 0)?;
        if guards.stream.is_some() {
            return Err(Error::InvalidInput.into());
        }
        Self::prepare_with_reserve(
            profile,
            guards,
            registration,
            Some(reserve),
            Some(publication),
        )
    }

    fn prepare_with_reserve(
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        reserve: Option<super::super::super::RecoveryReserve>,
        publication: Option<
            crate::action::consequence::delivery::publication_gate::PublicationLimits,
        >,
    ) -> Result<Self, JournalError> {
        profile.delivery.limits.check()?;
        guards.validate()?;
        let credential = match (&guards.credential, registration) {
            (None, None) => None,
            (Some(expected), Some(registration)) => {
                let actual = FileCredentialPolicy::resolve(
                    registration.inventory,
                    registration.binding,
                    profile.delivery.scope,
                    profile.delivery.target,
                )?;
                if &actual != expected {
                    return Err(Error::Binding.into());
                }
                Some(actual)
            }
            _ => return Err(Error::InvalidInput.into()),
        };
        // Exactly one first-image publication guard. A checked witness profile
        // replaces the ordinary PublicationGuard; it is never layered on top of
        // stream bootstrap or silently reduced to the weaker guard.
        let mut events = vec![match (publication, guards.stream) {
            (Some(limits), None) => Event::PublicationWitness(
                super::super::publication::witness_gate::WitnessEvent::Enable(limits),
            ),
            (None, Some(stream)) => Event::StreamBootstrap(stream),
            (None, None) => Event::PublicationGuard,
            (Some(_), Some(_)) => return Err(Error::InvalidInput.into()),
        }];
        if let Some(reserve) = reserve {
            events.push(Event::Core(super::super::BaseEvent::ReserveRecovery(
                reserve,
            )));
        }
        if let Some(source) = guards.source {
            events.push(Event::Source(SourceEvent::Enable(source)));
        }
        if let Some(rule) = guards.judges.memory {
            events.push(Event::JudgeMemory(EarlierChoice::new(rule)));
        }
        if let Some(allowance) = guards.judges.refinements {
            events.push(Event::LimitRefinements(allowance));
        }
        if let Some(rules) = &guards.judges.reports {
            events.push(Event::RequireReports(rules.clone()));
        }
        if let Some(policy) = guards.judges.watch {
            events.push(Event::WatchReviewers(policy));
        }
        if let Some(identity) = &guards.identity {
            events.push(Event::Identity(IdentityEvent::Enable(
                Rc::new(identity.passport.clone()),
                identity.policy,
            )));
        }
        if let Some(campaigns) = guards.campaigns {
            events.push(Event::Campaign(CampaignEvent::Enable(
                campaigns.limits,
                campaigns.max_campaigns,
            )));
        }
        if let Some(credential) = credential {
            events.push(Event::CredentialGuard(credential));
        }
        if let Some(config) = &guards.decoder {
            events.push(Event::Decoder(DecoderEvent::Enable(Rc::new(
                config.clone(),
            ))));
        }
        if let Some(policy) = guards.decoder_stop {
            events.push(Event::Decoder(DecoderEvent::StopPolicy(policy)));
        }
        // Validate the SAME native transition sequence before creating storage.
        // No profile is silently dropped, reordered after work, or downgraded.
        let machine = Machine::replay(&profile, &events)?;
        guards.check(&machine, &events)?;
        Ok(Self {
            profile,
            events,
            machine,
        })
    }

    /// Append the native evaluation bootstrap BEFORE the sole canonical write.
    pub(super) fn evaluated(
        mut self,
        protocol: crate::action::consequence::oversight::credibility::EvaluationProtocol,
    ) -> Result<Self, JournalError> {
        let event = Event::Credibility(super::super::credibility::CredibilityEvent::Enable(
            protocol,
        ));
        self.machine.apply(&event)?;
        self.events.push(event);
        Ok(self)
    }

    /// Activate native accounting in the SAME first image as every guard and
    /// the evaluation protocol. No usable pre-accounting owner escapes.
    pub(super) fn with_andon(
        mut self,
        config: &super::super::credibility::andon::FileAndonConfig,
    ) -> Result<Self, JournalError> {
        let event = Event::Credibility(super::super::credibility::CredibilityEvent::EnableAndon(
            config.clone(),
        ));
        self.machine.apply(&event)?;
        self.events.push(event);
        Ok(self)
    }

    /// Freeze marginal AND joint evaluation before the first canonical image.
    pub(super) fn jointly_evaluated(
        mut self,
        protocol: crate::action::consequence::oversight::credibility::EvaluationProtocol,
        policy: crate::action::consequence::oversight::joint_credibility::JointPromotionPolicy,
    ) -> Result<Self, JournalError> {
        let event = Event::Credibility(super::super::credibility::CredibilityEvent::EnableJoint(
            protocol, policy,
        ));
        self.machine.apply(&event)?;
        self.events.push(event);
        Ok(self)
    }

    /// Apply the original predictor gate before the FIRST canonical write.
    pub(super) fn predictive(
        mut self,
        config: super::super::consistency::FileConsistencyConfig,
    ) -> Result<Self, JournalError> {
        let event = Event::Consistency(super::super::consistency::ConsistencyEvent::Enable(
            Rc::new(config),
        ));
        self.machine.apply(&event)?;
        self.events.push(event);
        Ok(self)
    }

    /// Install the original topology gate, uncertified, before publishing roles.
    pub(super) fn mediated(
        mut self,
        graph: crate::action::consequence::mediation::AuthorityGraph,
    ) -> Result<Self, JournalError> {
        let event = Event::Mediation(super::super::mediation::MediationEvent::Enable(graph));
        self.machine.apply(&event)?;
        self.events.push(event);
        Ok(self)
    }

    /// Install the original learned recipe before the sole canonical write.
    pub(super) fn learned(
        mut self,
        config: super::super::decoder::learned::FileLearnedConfig,
    ) -> Result<Self, JournalError> {
        use super::super::decoder::learned::{Configuration, LearnedEvent};
        let event = Event::Decoder(DecoderEvent::Learned(LearnedEvent::Enable(
            Configuration::new(config),
        )));
        self.machine.apply(&event)?;
        self.events.push(event);
        Ok(self)
    }

    /// Compare the complete independently declared guard inventory after native
    /// recipe-owned installations, while the entire bootstrap remains private.
    pub(super) fn checked_guards(self, guards: &FileGuardSet) -> Result<Self, JournalError> {
        guards.check(&self.machine, &self.events)?;
        Ok(self)
    }

    /// Match the complete ordinary predictor and guard inventory, including
    /// owned representation/work bounds, before publishing any separate role.
    pub(super) fn checked_predictive(
        self,
        guards: &FileGuardSet,
        protocol: Option<&crate::action::consequence::oversight::credibility::EvaluationProtocol>,
        prediction: &super::mediated::predictive::FileMediatedPredictor,
    ) -> Result<Self, JournalError> {
        prediction.check_machine(&self.machine)?;
        guards.check_predictive(
            &self.machine,
            &self.events,
            protocol,
            Some(prediction.consistency()),
        )?;
        Ok(self)
    }

    /// Compare the full guard inventory after the native evaluator installation.
    pub(super) fn checked_evaluated(
        self,
        guards: &FileGuardSet,
        protocol: &crate::action::consequence::oversight::credibility::EvaluationProtocol,
    ) -> Result<Self, JournalError> {
        guards.check_evaluated(&self.machine, &self.events, Some(protocol))?;
        Ok(self)
    }

    /// Admit the complete first-image event inventory before creating storage.
    /// The canonical encoder still validates every byte with the final store
    /// identity. Bootstrap extensions cannot borrow the terminal recovery tail.
    pub(super) fn checked_event_capacity(self) -> Result<Self, JournalError> {
        use super::super::super::recovery_capacity::{Admission, Class};
        if self.events.len() > self.profile.delivery.limits.events {
            return Err(Error::Limit.into());
        }
        if let Some(reserve) = self.events.iter().find_map(|event| match event {
            Event::Core(super::super::BaseEvent::ReserveRecovery(reserve)) => Some(*reserve),
            _ => None,
        }) {
            Admission::new(self.profile.delivery.limits).record(
                Class::Install(reserve),
                self.events.len(),
                0,
            )?;
        }
        Ok(self)
    }

    /// Check the complete learned/guarded topology inventory before its first
    /// image exists. Native recipe-owned source installation remains unique.
    pub(super) fn checked_mediated(
        self,
        guards: &FileGuardSet,
        protocol: Option<&crate::action::consequence::oversight::credibility::EvaluationProtocol>,
        topology: &crate::action::consequence::mediation::AuthorityGraph,
    ) -> Result<Self, JournalError> {
        guards.check_mediated(&self.machine, &self.events, protocol, None, Some(topology))?;
        Ok(self)
    }

    /// Match the complete recipe-owned predictor and mediation inventory before
    /// the first image exists, including owned representation and work ceilings.
    pub(super) fn checked_predictive_mediated(
        self,
        guards: &FileGuardSet,
        protocol: Option<&crate::action::consequence::oversight::credibility::EvaluationProtocol>,
        prediction: &super::mediated::predictive::FileMediatedPredictor,
        topology: &crate::action::consequence::mediation::AuthorityGraph,
    ) -> Result<Self, JournalError> {
        prediction.check_machine(&self.machine)?;
        guards.check_mediated(
            &self.machine,
            &self.events,
            protocol,
            Some(prediction.consistency()),
            Some(topology),
        )?;
        Ok(self)
    }

    pub(super) fn create(
        self,
        directory: &Path,
    ) -> Result<(FileOversight, FileOversightRoles), JournalError> {
        let store = storage::Store::create_with_image(directory, |identity| {
            journal::encode(&self.profile, identity, &self.events)
        })?;
        Ok(self.provision(store))
    }

    // Storage fault fixtures supply a locked store with an injected failure.
    #[cfg(test)]
    pub(super) fn publish(
        self,
        store: storage::Store,
    ) -> Result<(FileOversight, FileOversightRoles), JournalError> {
        let bytes = journal::encode(&self.profile, store.identity(), &self.events)?;
        // The only canonical replacement. A failed or ambiguous write returns
        // neither owner nor roles. Recovery validates the actual canonical image.
        store.replace(&bytes)?;
        Ok(self.provision(store))
    }

    fn provision(self, store: storage::Store) -> (FileOversight, FileOversightRoles) {
        let (host, human) = FileOversight::owner(self.profile, store, self.events, self.machine);
        let roles = FileOversightRoles::provision(&host, human);
        (host, roles)
    }
}

impl FileOversight {
    /// Validate every configured native gate, then publish them together before
    /// exposing ANY role or owner. No current source, clock, identity match,
    /// campaign approval, effect key or provider secret is restored or invented.
    /// Use the original interfaces to supply them separately after bootstrap.
    /// Existing directories are refused; this is not an in-place upgrade API.
    pub fn create_guarded(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
    ) -> Result<(Self, FileOversightRoles), JournalError> {
        let prepared = PreparedGuardedBootstrap::prepare(profile, guards, registration)?
            .checked_event_capacity()?;
        prepared.create(directory.as_ref())
    }

    /// Publish every independently selected guard and the original terminal
    /// recovery reserve in one first image. Invalid configuration or an
    /// inadmissible reserve refuses before any store directory is created.
    /// The returned governor still needs a complete original campaign and an
    /// explicit independent approval; bootstrap grants no promotion or effect.
    pub fn create_guarded_reserved(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        reserve: super::super::super::RecoveryReserve,
    ) -> Result<(Self, FileOversightRoles), JournalError> {
        let prepared =
            PreparedGuardedBootstrap::prepare_reserved(profile, guards, registration, reserve)?
                .checked_event_capacity()?;
        prepared.create(directory.as_ref())
    }

    /// Publish the original plain witness gate, all selected guards and the
    /// terminal reserve together before exposing any owner or role. A checked
    /// bootstrap never falls back to the weaker ordinary publication guard.
    /// Stream, change-feed, snapshot and joint publication profiles require
    /// their own complete constructors and are not implied by these limits.
    pub fn create_guarded_publication_reserved(
        directory: impl AsRef<Path>,
        profile: FileOversightProfile,
        guards: &FileGuardSet,
        registration: Option<FileCredentialRegistration<'_>>,
        reserve: super::super::super::RecoveryReserve,
        publication: crate::action::consequence::delivery::publication_gate::PublicationLimits,
    ) -> Result<(Self, FileOversightRoles), JournalError> {
        let prepared = PreparedGuardedBootstrap::prepare_publication_reserved(
            profile,
            guards,
            registration,
            reserve,
            publication,
        )?
        .checked_event_capacity()?;
        prepared.create(directory.as_ref())
    }
}

#[cfg(test)]
#[path = "bootstrap/reserved_tests.rs"]
mod reserved_tests;
