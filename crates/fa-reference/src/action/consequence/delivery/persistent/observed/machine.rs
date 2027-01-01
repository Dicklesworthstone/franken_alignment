//! All decisions and accounting belong to the ORIGINAL OversightBroker.
//! Replaying this machine has no filesystem or process/network endpoint.
use super::super::super::{DispatchEnvelope, EndpointOutcome, PublicationEndpoint, StopReceipt};
use super::super::governance::{PolicyUpdateReceipt, PolicyUpdates};
use super::super::requests::RequestBook;
use super::super::{
    Event as BaseEvent, FileDeliverySnapshot, FileStopSweep, Reconciliation,
    abandonment::{FileAbandonReceipt, FileAbandonRequest},
    project_status,
};
use super::{
    FileOversightProfile,
    journal::{Event, HumanDecision},
    views::{Supplied, Views},
};
use crate::Error;
use crate::action::consequence::closure::DecisionClosure;
use crate::action::consequence::gate::TargetCeiling;
use crate::action::consequence::gate::containment::session::policy::controller::ControllerConfig;
use crate::action::consequence::oversight::human::{
    HumanPermit, HumanRequest, HumanReviewer, HumanRevocation,
};
use crate::action::consequence::oversight::{
    CommitteeInput, ObservedReceipt, ObservedSession, OversightBroker,
};
use crate::action::{ActionState, ElapsedTick, FrozenAction, Permit, Scope};
use std::collections::BTreeMap;

use super::containment::{ContainmentHistory, FileStateReceipt};
use crate::action::consequence::gate::containment::ResetReceipt;

mod campaigns;
mod consistency;
mod containment;
mod convening;
mod credential;
mod credibility;
mod decoder;
mod governance;
mod identity;
mod learned;
mod mediation;
mod memory;
mod narrowing;
mod objections;
mod publication;
mod reports;
mod requests;
mod source;
mod stream;

pub(super) enum Transition {
    LearnedSidecarFinished(Box<super::decoder::learned::sidecar::FileLearnedSidecarFinish>),
    Learned(Result<std::rc::Rc<crate::action::consequence::activation::tensor::kv::decoder::sampling::monitored::GenerationEvent>, Error>),
    Unit,
    EvaluationRecorded(bool),
    MediationChecked(Box<Result<crate::action::consequence::mediation::CutCheck, Error>>),
    ConsistencyForecast(Box<Result<crate::action::consequence::activation::consistency::Prediction, Error>>),
    LearnedConsistencyForecast(Box<Result<crate::action::consequence::activation::consistency::learned::LearnedForecastReport, Error>>),
    ConsistencyProposed(Result<FrozenAction, Error>),
    ConsistencyExpired(Result<bool, Error>),
    ActorRecorded(FileStateReceipt),
    ActorReset(ResetReceipt),
    Proposed(FrozenAction),
    Inputs(u64),
    Reviewed(Result<Box<ObservedReceipt>, Error>),
    HumanRequested(HumanRequest),
    HumansRevoked(HumanRevocation),
    Published(EndpointOutcome),
    Reconciled(Reconciliation),
    Swept(BTreeMap<u64, Result<Reconciliation, Error>>),
    Stopped(StopReceipt),
    StopProgressed(FileStopSweep),
    PolicyUpdated(PolicyUpdateReceipt),
    PublicationChecked(super::publication::CheckedPublication),
    SourceObserved(Result<crate::action::consequence::oversight::policy_state::StateFrontier, Error>),
    IdentityBegun(Result<crate::action::consequence::oversight::identity::IdentityChallenge, Error>),
    IdentityObserved(Box<super::identity::FileIdentityObservation>),
    IdentityApplied(Box<crate::action::consequence::oversight::identity::IdentityInstallation>),
    DecoderForced(Box<Result<crate::action::consequence::activation::monitor::decoder::MonitoredStep, Error>>),
    DecoderSampled(Box<Result<crate::action::consequence::activation::monitor::decoder::sampled::MonitoredSampledStep, Error>>),
    Abandoned(FileAbandonReceipt),
    AuthorityNarrowed(super::narrowing::FileAuthorityNarrowReceipt),
    Reported([u8; 32]),
}

/// What a finished review came to, as its journal keeps it.
pub(super) fn decided(round: u64, applied: Option<&ObservedReceipt>) -> DecisionClosure {
    DecisionClosure::of(round, applied.map(|receipt| &receipt.policy.control))
}

/// Puts the decision beside the votes, before they are stored together.
pub(super) fn record_decision(event: &mut Event, result: &Transition) -> bool {
    let (Event::Finish(round, _, _, recorded), Transition::Reviewed(applied)) = (event, result)
    else {
        return false;
    };
    *recorded = Some(decided(*round, applied.as_deref().ok()));
    true
}

pub(super) struct Machine {
    // Available only until the FIRST accepted event; never a live reset path.
    bootstrap: Option<FileOversightProfile>,
    // How many events of its owner's history an ordinary machine holds.
    applied: usize,
    // On the heap: this owner is moved by value through every opener, and the
    // broker is most of its size.
    pub(super) broker: Box<OversightBroker>,
    pub(super) containment: ContainmentHistory,
    pub(super) actions: BTreeMap<u64, FrozenAction>,
    pub(super) sessions: BTreeMap<u64, (u64, ObservedSession)>,
    pub(super) clock_ready: bool,
    pub(super) requests: RequestBook,
    pub(super) policy_updates: PolicyUpdates,
    pub(super) publication_guard: bool,
    pub(super) generated_text_only: bool,
    // Fixed-size identities bounded by the original request book. Captures
    // share this replayed projection; no text or numerical state is copied,
    // and equal output bytes never infer generation provenance.
    pub(super) native_text_messages:
        BTreeMap<u64, std::rc::Rc<super::stream::generated::FileTextMessageRequest>>,
    pub(super) credential_policy: Option<super::credential::FileCredentialPolicy>,
    pub(super) credential_generation: u64,
    pub(super) credential_revoked: bool,
    pub(super) credential_changes: Vec<super::credential::FileCredentialChange>,
    credibility: Option<credibility::CredibilityState>,
    mediation: Option<mediation::MediationState>,
    pub(super) consistency: Option<std::rc::Rc<super::consistency::FileConsistencyConfig>>,
    // Immutable source/timing contract, retained outside numerical checkpoints.
    // This is the original EnableLearned input, not another forecast ledger.
    pub(super) learned_consistency:
        Option<std::rc::Rc<super::consistency::learned::FileLearnedConsistencyConfig>>,
    // External key and its original next-attempt allocation, never effect rights.
    pub(super) consistency_request: Option<(u64, u64)>,
    decoder: Option<decoder::DecoderState>,
    learned: Option<learned::LearnedState>,
    identity: Option<identity::IdentityState>,
    campaigns: Option<campaigns::CampaignState>,
    file_source: Option<source::SourceState>,
    memory: Option<memory::JudgeMemory>,
    watch: Option<super::replay::situation::drift::ReviewerDriftPolicy>,
    written: objections::WrittenObjections,
    scope: Scope,
    clock_domain: u64,
    endpoint: PublicationEndpoint,
    automatic: BTreeMap<u64, Permit>,
    human_keys: BTreeMap<u64, HumanPermit>,
    reviewer: HumanReviewer,
    envelopes: BTreeMap<u64, DispatchEnvelope>,
    pub(super) abandonments: super::super::abandonment::Abandonments,
    pub(super) narrowings: BTreeMap<u64, super::narrowing::FileAuthorityNarrowReceipt>,
    /// What the person withdrew each time that they took back everything open. Keys
    /// that were used, or that this machine had withdrawn before, are not in it.
    pub(super) taken_back: Vec<HumanRevocation>,
}
impl Machine {
    pub(super) fn new(p: &FileOversightProfile) -> Result<Self, Error> {
        super::super::codec::validate_profile(&p.delivery)?;
        let d = &p.delivery;
        let endpoint = PublicationEndpoint::new(
            d.target,
            d.initial_payload.clone(),
            d.retention_ticks,
            d.max_deliveries,
        )?;
        Self::with_endpoint(p, endpoint)
    }
    fn with_endpoint(
        p: &FileOversightProfile,
        mut endpoint: PublicationEndpoint,
    ) -> Result<Self, Error> {
        let d = &p.delivery;
        let mut broker = OversightBroker::new(
            ControllerConfig {
                scope: d.scope,
                total: d.total,
                max_attempts: d.max_attempts,
                actor: d.actor.clone(),
                suspend_at_incident: d.suspend_at_incident,
                policy: d.policy.clone(),
                congress: d.congress.clone(),
                narrowed_targets: TargetCeiling::new(&d.narrowed_targets)?,
            },
            &mut endpoint,
            p.committee.clone(),
        )?;
        let reviewer = broker.enable_human_review(p.human)?;
        broker.confirm_fence(endpoint.install_fence(broker.fence_request())?)?;
        Ok(Self {
            bootstrap: Some(p.clone()),
            applied: 0,
            containment: ContainmentHistory::default(),
            policy_updates: PolicyUpdates::default(),
            requests: RequestBook::default(),
            scope: d.scope,
            clock_domain: d.clock_domain,
            broker: Box::new(broker),
            endpoint,
            reviewer,
            actions: BTreeMap::new(),
            sessions: BTreeMap::new(),
            automatic: BTreeMap::new(),
            human_keys: BTreeMap::new(),
            envelopes: BTreeMap::new(),
            clock_ready: false,
            publication_guard: false,
            generated_text_only: false,
            native_text_messages: BTreeMap::new(),
            credential_policy: None,
            credential_generation: 0,
            credential_revoked: false,
            credential_changes: Vec::new(),
            decoder: None,
            learned: None,
            identity: None,
            campaigns: None,
            file_source: None,
            memory: None,
            watch: None,
            written: objections::WrittenObjections::default(),
            credibility: None,
            consistency: None,
            learned_consistency: None,
            consistency_request: None,
            mediation: None,
            abandonments: super::super::abandonment::Abandonments::default(),
            narrowings: BTreeMap::new(),
            taken_back: Vec::new(),
        })
    }
    pub(super) fn replay(p: &FileOversightProfile, events: &[Event]) -> Result<Self, Error> {
        let mut machine = Self::new(p)?;
        for event in events {
            machine.apply(event)?;
        }
        Ok(machine)
    }
    pub(super) fn snapshot(&self, revision: usize) -> FileDeliverySnapshot {
        FileDeliverySnapshot {
            revision: revision as u64,
            control: self.broker.inspect(),
            dispatcher_epoch: self.broker.fence_request().epoch,
            stop: self.broker.stop_receipt().cloned(),
            target: self.endpoint.target(),
            payload: self.endpoint.payload().to_vec(),
            executions: self.endpoint.execution_count(),
            rewinds: self.containment.rewinds.clone(),
            labels: self.broker.evaluation_labels(),
            withdrawn: self.containment.withdrawn.keys().copied().collect(),
        }
    }
    fn now(&self) -> Result<ElapsedTick, Error> {
        self.broker
            .inspect()
            .ledger
            .elapsed
            .ok_or(Error::Incomplete)
    }
    fn historical_withdrawal_tick(&self) -> ElapsedTick {
        self.broker
            .inspect()
            .ledger
            .elapsed
            .unwrap_or(ElapsedTick(0))
    }
    fn observe(&mut self, tick: ElapsedTick) -> Result<(), Error> {
        self.broker.observe_time(tick)?;
        self.endpoint.observe_time(tick)?;
        self.clock_ready = true;
        Ok(())
    }
    fn capture(&self, attempt: u64, views: &Views) -> Result<CommitteeInput, Error> {
        CommitteeInput::capture(
            self.actions.get(&attempt).ok_or(Error::Missing)?,
            self.broker.contracts(),
            views.clone(),
        )
    }
    fn recorded(&self, attempt: u64, revision: u64) -> Result<CommitteeInput, Error> {
        if self.broker.input_revision(attempt)? != revision {
            return Err(Error::Stale);
        }
        self.broker
            .current_inputs(attempt)?
            .cloned()
            .ok_or(Error::Incomplete)
    }
    fn current(&self, attempt: u64, revision: u64) -> Result<CommitteeInput, Error> {
        let current = self.recorded(attempt, revision)?;
        self.check_source_inputs(attempt, &current)?;
        Ok(current)
    }
    /// How an event stores these inputs. Anything that differs from what is recorded for
    /// this attempt is stored whole, so that a refusal can still be explained later.
    pub(super) fn name_or_store(&self, attempt: u64, inputs: Option<&CommitteeInput>) -> Supplied {
        let Some(inputs) = inputs else {
            return Supplied::Nothing;
        };
        match (
            self.broker.current_inputs(attempt),
            self.broker.input_revision(attempt),
        ) {
            (Ok(Some(recorded)), Ok(revision)) if recorded == inputs => {
                Supplied::Recorded(revision)
            }
            _ => Supplied::Whole(inputs.views().clone()),
        }
    }
    /// The inputs that an event was given. A revision that is not the recorded one is
    /// refused: what it stood for is gone.
    pub(super) fn supplied(
        &self,
        attempt: u64,
        supplied: &Supplied,
    ) -> Result<Option<CommitteeInput>, Error> {
        match supplied {
            Supplied::Nothing => Ok(None),
            Supplied::Whole(views) => self.capture(attempt, views).map(Some),
            Supplied::Recorded(revision) => self.recorded(attempt, *revision).map(Some),
        }
    }
    fn withdraw_keys(&mut self) -> Result<HumanRevocation, Error> {
        let result = self
            .reviewer
            .revoke_all(self.historical_withdrawal_tick())?;
        self.human_keys.clear();
        Ok(result)
    }
    fn clear_sendable(&mut self) {
        self.sessions.clear();
        self.automatic.clear();
        self.human_keys.clear();
        self.envelopes.clear();
    }
    fn recover(&mut self) -> Result<(), Error> {
        self.recover_mediation()?;
        self.recover_consistency()?;
        self.pause_decoder();
        self.withdraw_identity()?;
        self.withdraw_policy_campaigns()?;
        self.withdraw_keys()?;
        self.broker.revoke_epoch()?;
        for (id, stage) in self.broker.inspect().ledger.stages {
            if matches!(
                stage,
                ActionState::Proposed
                    | ActionState::Prepared
                    | ActionState::Reviewing
                    | ActionState::Authorized
            ) {
                self.broker.cancel(id)?;
            }
        }
        let fence = self.broker.restart_dispatcher()?;
        self.broker
            .confirm_fence(self.endpoint.install_fence(fence)?)?;
        self.clear_sendable();
        self.withdraw_source()?;
        self.clock_ready = false;
        Ok(())
    }

    pub(super) fn apply(&mut self, event: &Event) -> Result<Transition, Error> {
        // Check the canonical source BEFORE expansion. Only a validated native
        // TextMessage can derive a message submission in the source-required mode.
        // Then use the SAME original admission, stop cleanup and request refresh.
        self.check_generated_text_origin(event)?;
        let derived = match event {
            Event::TextMessage(request, snapshot) => {
                Some(self.decoder_text_message_event(request, snapshot)?)
            }
            _ => None,
        };
        let native_text = match event {
            Event::TextMessage(request, _) => Some(request.as_ref()),
            _ => None,
        };
        let event = derived.as_ref().unwrap_or(event);
        let was_stopped = self.broker.stop_receipt().is_some();
        let result = self.apply_inner(event)?;
        // A forecast, proposed category or missing capture can install the
        // ORIGINAL consistency stop even when its returned observation refuses.
        // Complete the SAME manual-stop cleanup before this event is published.
        // Decoder events and recovery fences already perform their own cleanup.
        if !was_stopped
            && matches!(
                event,
                Event::Consistency(_)
                    | Event::Core(BaseEvent::Propose(..) | BaseEvent::SubmitRequest(..))
            )
            && let Some(request) = self.broker.stop_receipt().map(|receipt| receipt.request())
        {
            self.apply_core(&BaseEvent::Stop(request))?;
        }
        self.requests.refresh(&self.broker.inspect())?;
        if let Some(source) = native_text {
            self.native_text_messages
                .insert(source.request, std::rc::Rc::new(source.clone()));
        }
        self.bootstrap = None;
        self.applied = self.applied.checked_add(1).ok_or(Error::Overflow)?;
        Ok(result)
    }
    pub(super) fn numerical(&self) -> bool {
        self.decoder.is_some() || self.learned.is_some()
    }
    /// Whether this machine holds the first `through` events of its owner completely and
    /// does no numerical work. Only then may it be kept when the next one replaces it. An
    /// empty placeholder, or a machine that is still being recovered, never may.
    pub(super) fn ordinary_through(&self, through: usize) -> bool {
        !self.numerical() && self.applied == through
    }

    fn apply_inner(&mut self, event: &Event) -> Result<Transition, Error> {
        // Semantic replay enforces this too, not only the live preflight.
        self.check_consistency_route(event)?;
        // Incident evaluation remains available while inference is paused or
        // stopped. Assessments and held-out withdrawal cannot resume inference
        // or restore an effect key; evidence loss must remain durably recordable.
        if !matches!(
            event,
            Event::Credibility(
                super::credibility::CredibilityEvent::Assess(..)
                    | super::credibility::CredibilityEvent::WithdrawHeldOut(_)
                    | super::credibility::CredibilityEvent::RefuseHeldOut(_)
            ) | Event::Consistency(
                super::consistency::ConsistencyEvent::Unavailable
                    | super::consistency::ConsistencyEvent::Expire(..)
            ) | Event::Mediation(_)
                | Event::PublicationWitness(_)
        ) {
            self.check_decoder_admission(event)?;
        }
        // Abandonment only marks an existing charged Unknown as irrecoverable.
        // It remains available after a Fence without fresh time or a new effect.
        let without_current_time = matches!(
            event,
            Event::Core(
                BaseEvent::Time(_)
                    | BaseEvent::Cancel(_)
                    | BaseEvent::AbandonUnknown(_)
                    | BaseEvent::Fence
                    | BaseEvent::Stop(_)
                    | BaseEvent::StopProgress(_)
                    | BaseEvent::ReserveRecovery(_)
                    | BaseEvent::ReplacePolicy(_)
            ) | Event::InputsUnavailable(..)
                | Event::Human(_, HumanDecision::Reject | HumanDecision::Revoke)
                | Event::RevokeHumans
                | Event::PublicationGuard
                | Event::JudgeMemory(_)
                | Event::LimitRefinements(_)
                | Event::RequireReports(_)
                | Event::WatchReviewers(_)
                | Event::PublishChecked(..)
                | Event::PublishCredentialed(..)
                | Event::PublicationWitness(_)
                | Event::CredentialGuard(_)
                | Event::CredentialRotate(_)
                | Event::CredentialRevoke(_)
                | Event::Campaign(_)
                | Event::StreamBootstrap(_)
                | Event::GeneratedStreamBootstrap(_)
                | Event::Identity(_)
                | Event::Decoder(_)
                | Event::Credibility(_)
                | Event::Consistency(_)
                | Event::Mediation(_)
                | Event::Source(_)
                | Event::ActorState(_)
                | Event::ActorCheckpoint(..)
                | Event::ActorReset(..)
                | Event::ActorWithdraw(..)
                | Event::NarrowAuthority(_)
        );
        if !without_current_time && !self.clock_ready {
            return Err(Error::Incomplete);
        }
        match event {
            Event::NarrowAuthority(request) => return self.apply_authority_narrow(request),
            // Source-linked inputs are expanded exactly once by apply above.
            Event::TextMessage(..) => return Err(Error::Binding),
            Event::PublicationWitness(event) => return self.apply_publication_witness(event),
            Event::Mediation(event) => return self.apply_mediation(event),
            Event::Consistency(event) => return self.apply_consistency(event),
            Event::Credibility(event) => return self.apply_credibility(event),
            Event::Decoder(event) => return self.apply_decoder(event),
            Event::Identity(event) => return self.apply_identity(event),
            Event::StreamBootstrap(profile) => return self.bootstrap_stream(*profile),
            Event::GeneratedStreamBootstrap(profile) => {
                self.bootstrap_stream(*profile)?;
                self.generated_text_only = true;
                return Ok(Transition::Unit);
            }
            Event::Campaign(event) => return self.apply_campaign(event),
            Event::ActorState(update) => return self.record_actor_state(update),
            Event::ActorCheckpoint(id, revision, epoch) => {
                return self.capture_actor_checkpoint(*id, *revision, *epoch);
            }
            Event::ActorReset(id, request) => return self.reset_actor(*id, request, true),
            Event::ActorWithdraw(id, request) => return self.reset_actor(*id, request, false),
            Event::Source(event) => return self.apply_source(event),
            Event::CredentialGuard(policy) => return self.enable_credential_guard(policy),
            Event::CredentialRotate(request) => return self.rotate_credential(*request),
            Event::CredentialRevoke(request) => return self.revoke_credential(*request),
            Event::PublicationGuard => return self.enable_publication_guard(),
            Event::JudgeMemory(choice) => return self.enable_judge_memory(*choice),
            Event::LimitRefinements(allowance) => return self.limit_refinements(*allowance),
            Event::RequireReports(rules) => return self.require_reports(rules),
            Event::WatchReviewers(policy) => return self.watch_reviewers(*policy),
            Event::Report(id, revision, report) => {
                return self.file_report(*id, *revision, report);
            }
            Event::PublishChecked(id, supplied, snapshot, tick) => {
                return self.publish_checked(*id, supplied, snapshot, *tick, false);
            }
            Event::PublishCredentialed(id, supplied, snapshot, tick) => {
                return self.publish_checked(*id, supplied, snapshot, *tick, true);
            }
            Event::Core(event) => return self.apply_core(event),
            Event::Inputs(id, revision, views) => {
                let inputs = self.capture(*id, views)?;
                self.check_source_inputs(*id, &inputs)?;
                return Ok(Transition::Inputs(
                    self.broker.record_inputs(*id, *revision, inputs)?,
                ));
            }
            Event::InputsUnavailable(id, revision) => {
                return Ok(Transition::Inputs(
                    self.broker.inputs_unavailable(*id, *revision)?,
                ));
            }
            Event::Begin(id, round, root, window, snapshot) => {
                let session = self
                    .broker
                    .begin_review(*id, *round, *root, *window, snapshot)?;
                self.sessions.insert(*round, (*id, session));
                self.written.begin(*id);
            }
            Event::Commit(round, member, digest) => {
                let now = self.now()?;
                self.sessions
                    .get_mut(round)
                    .ok_or(Error::Missing)?
                    .1
                    .commit_from_worker(member, *digest, now)?;
            }
            Event::OpenReveals(round) => {
                let now = self.now()?;
                self.sessions
                    .get_mut(round)
                    .ok_or(Error::Missing)?
                    .1
                    .open_reveals(now)?;
            }
            Event::Reveal(round, member, verdict, salt) => {
                let now = self.now()?;
                let (attempt, session) = self.sessions.get_mut(round).ok_or(Error::Missing)?;
                session.reveal(member, *verdict, salt, now)?;
                let attempt = *attempt;
                if self.broker.report_rules().is_some() {
                    let contracts = self.broker.contracts();
                    let shown = session.inputs();
                    self.written
                        .keep(contracts, shown, *round, member, *verdict, salt);
                }
                self.remember_vote(attempt, member, *verdict);
            }
            Event::Finish(round, supplied, snapshot, recorded) => {
                let id = self.sessions.get(round).ok_or(Error::Missing)?.0;
                let current = self.supplied(id, supplied)?;
                let now = self.now()?;
                let review = self
                    .sessions
                    .get_mut(round)
                    .ok_or(Error::Missing)?
                    .1
                    .finish(now)?;
                self.sessions.remove(round);
                let applied = self.broker.apply_review(review, current.as_ref(), snapshot);
                let decided = decided(*round, applied.as_ref().ok());
                if recorded.is_some_and(|recorded| recorded != decided) {
                    return Err(Error::OtherDecision);
                }
                self.written.end(id, *round, applied.as_ref().ok());
                return Ok(Transition::Reviewed(applied.map(Box::new)));
            }
            Event::Authorize(id, revision, snapshot) => {
                let current = self.current(*id, *revision)?;
                let permit = self.broker.authorize(*id, Some(&current), snapshot)?;
                self.automatic.insert(*id, permit);
            }
            Event::RequestHuman(request, id, revision, expires) => {
                let current = self.current(*id, *revision)?;
                return Ok(Transition::HumanRequested(
                    self.broker
                        .request_human_approval(*request, *id, Some(&current), *expires)?,
                ));
            }
            Event::Human(request, decision) => {
                let evidence = self.broker.human_request(*request)?;
                match decision {
                    HumanDecision::Approve => {
                        self.check_source_inputs(evidence.attempt(), evidence.inputs())?;
                        let key = self.reviewer.approve(&evidence, self.now()?)?;
                        self.human_keys.insert(*request, key);
                    }
                    HumanDecision::Reject => {
                        self.reviewer
                            .reject(&evidence, self.historical_withdrawal_tick())?;
                        self.human_keys.remove(request);
                        self.remember_rejection(evidence.attempt());
                    }
                    HumanDecision::Revoke => {
                        self.reviewer
                            .revoke(&evidence, self.historical_withdrawal_tick())?;
                        self.human_keys.remove(request);
                    }
                }
            }
            Event::RevokeHumans => {
                let withdrawn = self.withdraw_keys()?;
                self.taken_back.push(withdrawn.clone());
                return Ok(Transition::HumansRevoked(withdrawn));
            }
            Event::Dispatch(id, request, revision, snapshot) => {
                let current = self.current(*id, *revision)?;
                let automatic = self.automatic.get(id).ok_or(Error::Missing)?;
                let human = self.human_keys.get(request).ok_or(Error::Missing)?;
                let action = self.actions.get(id).ok_or(Error::Missing)?;
                let envelope = self.broker.dispatch_with_human(
                    automatic,
                    human,
                    action,
                    Some(&current),
                    snapshot,
                )?;
                self.envelopes.insert(*id, envelope);
                self.automatic.remove(id);
                self.human_keys.remove(request);
            }
        }
        Ok(Transition::Unit)
    }

    pub(super) fn preflight_abandon_unknown(
        &self,
        request: FileAbandonRequest,
    ) -> Result<Option<FileAbandonReceipt>, Error> {
        self.abandonments
            .preflight(&request, &self.broker.inspect())
    }

    fn apply_abandonment(&mut self, request: FileAbandonRequest) -> Result<Transition, Error> {
        let action = self.actions.get(&request.attempt).ok_or(Error::Missing)?;
        let prepared = self
            .abandonments
            .prepare(request, action, &self.broker.inspect())?;
        self.broker.abandon_unknown(request.attempt)?;
        self.envelopes.remove(&request.attempt);
        Ok(Transition::Abandoned(self.abandonments.record(prepared)))
    }

    fn apply_core(&mut self, event: &BaseEvent) -> Result<Transition, Error> {
        match event {
            BaseEvent::ReserveRecovery(_) => {}
            BaseEvent::AbandonUnknown(request) => return self.apply_abandonment(*request),
            BaseEvent::ReplacePolicy(update) => return self.apply_policy_update(update),
            BaseEvent::Time(tick) => self.observe(*tick)?,
            BaseEvent::Propose(id, spec, snapshot) => {
                let result = self
                    .broker
                    .propose(*id, spec.clone(), snapshot)
                    .map(|proposal| proposal.action);
                if let Ok(action) = &result {
                    self.actions.insert(*id, action.clone());
                    self.remember_admitted(*id)?;
                }
                // A valid observed category was consumed BEFORE downstream
                // admission. Its native refusal must not rewind the likelihood.
                return if self.consistency.is_some() {
                    Ok(Transition::ConsistencyProposed(result))
                } else {
                    result.map(Transition::Proposed)
                };
            }
            BaseEvent::SubmitRequest(request, spec, snapshot) => {
                return self.apply_request(*request, spec, snapshot);
            }
            BaseEvent::Publish(id) => {
                if self.publication_guard {
                    return Err(Error::Incomplete);
                }
                let receipt = self
                    .endpoint
                    .deliver(self.envelopes.get(id).ok_or(Error::Missing)?)?;
                return Ok(Transition::Published(receipt.outcome()));
            }
            BaseEvent::Reconcile(id) => {
                let query = self.broker.status_query(*id)?;
                let status = self.endpoint.status(&query)?;
                return Ok(Transition::Reconciled(project_status(
                    self.broker.reconcile_status(&query, status)?,
                )));
            }
            BaseEvent::Seal(id) => {
                let query = self.broker.status_query(*id)?;
                let receipt = self.endpoint.seal_unexecuted(&query)?;
                let outcome = receipt.outcome();
                self.broker.accept_receipt(receipt)?;
                return Ok(Transition::Reconciled(Reconciliation::Resolved(outcome)));
            }
            BaseEvent::Sweep => {
                let outcomes = self.broker.reconcile_pending(&mut self.endpoint)?;
                return Ok(Transition::Swept(
                    outcomes
                        .into_iter()
                        .map(|(id, result)| (id, result.map(project_status)))
                        .collect(),
                ));
            }
            BaseEvent::Cancel(id) => {
                self.broker.cancel(*id)?;
                self.automatic.remove(id);
            }
            BaseEvent::Fence => self.recover()?,
            BaseEvent::Stop(request) => {
                let receipt = self.broker.request_stop(*request)?;
                self.pause_decoder();
                self.withdraw_identity()?;
                self.withdraw_policy_campaigns()?;
                self.withdraw_keys()?;
                self.clear_sendable();
                return Ok(Transition::Stopped(receipt));
            }
            BaseEvent::StopProgress(tick) => {
                self.broker.stop_receipt().ok_or(Error::Incomplete)?;
                self.observe(*tick)?;
                let sweep = self.broker.progress_stop(&mut self.endpoint)?;
                return Ok(Transition::StopProgressed(FileStopSweep {
                    outcomes: sweep
                        .outcomes
                        .into_iter()
                        .map(|(id, result)| (id, result.map(project_status)))
                        .collect(),
                    progress: sweep.progress,
                }));
            }
            _ => return Err(Error::Binding),
        }
        Ok(Transition::Unit)
    }
}
