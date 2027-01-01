//! Own the delivery path and its exact empirical-input dependency.
//! Capture and evaluator authenticity remain explicit reference assumptions.

mod activation;
pub mod consistency;
pub mod decoder_gate;
pub mod decoder_host;
mod fleet;
pub mod human;
pub mod identity;
pub mod learned_host;
mod mediation;
pub mod policy_governance;
mod publication;
pub mod refinement;
mod reliability;
mod reports;
mod session;
mod state_source;
mod stopping;
mod stream;
pub use activation::{DescribedTensor, DescribedTensorError};
pub use session::{ObservedReview, ObservedSession, ReviewWindow};

use super::{CommitteeContract, CommitteeInput};
use crate::action::consequence::Consequence;
use crate::action::consequence::delivery::{
    DeliveryBroker, DispatchEnvelope, EndpointReceipt, EndpointStatus, FenceAcknowledgment,
    FenceRequest, PublicationEndpoint, StatusQuery,
};
use crate::action::consequence::gate::ControlInspection;
use crate::action::consequence::gate::containment::session::policy::Policy;
use crate::action::consequence::gate::containment::session::policy::controller::{
    ControllerConfig, PolicyChange, PolicyReceipt, Proposal,
};
use crate::action::consequence::gate::containment::{
    ActorState, CheckpointHandle, ResetReceipt, ResetRequest,
};
use crate::action::{ActionSpec, ActionState, ElapsedTick, FrozenAction, Permit, Scope};
use crate::{Error, Snapshot};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

pub const MAX_OBSERVED_ROUNDS: usize = 512;
pub const MAX_CAPTURED_INPUT_BYTES: usize = 8 * 1_048_576;

#[derive(Debug)]
struct InputSlot {
    action: FrozenAction,
    revision: u64,
    current: Option<Rc<CommitteeInput>>,
    approved: Option<u64>,
    /// Who voted against the action in the review that was applied last.
    objections: human::Objections,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedReceipt {
    pub policy: PolicyReceipt,
    pub input_revision: u64,
    pub inputs: Rc<CommitteeInput>,
    pub window: ReviewWindow,
    pub started_at: ElapsedTick,
    pub completed_at: ElapsedTick,
}

#[derive(Debug)]
pub struct OversightBroker {
    delivery: DeliveryBroker,
    scope: Scope,
    contracts: CommitteeContract,
    issuer: Rc<()>,
    inputs: BTreeMap<u64, InputSlot>,
    started_rounds: BTreeSet<u64>,
    /// The reviews that did not let their action pass.
    stopped: human::StopRecord,
    captured_bytes: usize,
    credibility: Option<reliability::EvaluationState>,
    human: Option<human::HumanGate>,
    activation: Option<activation::ActivationState>,
    consistency: Option<consistency::ConsistencyState>,
    policy_campaigns: Option<policy_governance::PolicyCampaignGate>,
    identity: Option<identity::IdentityGate>,
    decoder: Option<decoder_gate::DecoderGate>,
    decoder_host: Option<decoder_host::DecoderHost>,
    learned_host: Option<learned_host::LearnedHost>,
    refinement: refinement::RefinementState,
    reports: Option<reports::ReportGate>,
}

impl OversightBroker {
    /// Original applied evidence, not a caller-supplied replay or a reconstructed
    /// authority key. The bounded owner retains only successful applications.
    pub(crate) fn latest_applied_review(&self, attempt: u64) -> Option<&PolicyReceipt> {
        self.delivery
            .controller()
            .review_receipts()
            .iter()
            .rev()
            .find(|receipt| receipt.control.attempt == attempt)
    }

    pub(crate) fn review_round_used(&self, round: u64) -> bool {
        self.started_rounds.contains(&round)
    }

    /// Also true for a number that a narrowing or a reset used instead.
    pub(crate) fn round_unavailable(&self, round: u64) -> bool {
        self.review_round_used(round) || self.delivery.controller().round_used(round)
    }

    pub(crate) fn review_round_count(&self) -> usize {
        self.started_rounds.len()
    }

    pub(crate) fn narrow_targets(
        &mut self,
        sequence: u64,
        epoch: u64,
        retained: crate::action::consequence::gate::TargetCeiling,
    ) -> Result<crate::action::consequence::gate::TargetNarrowReceipt, Error> {
        let receipt = self.delivery.narrow_targets(sequence, epoch, retained)?;
        for id in &receipt.cancelled {
            if let Some(input) = self.inputs.get_mut(id) {
                input.approved = None;
            }
        }
        Ok(receipt)
    }

    pub fn new(
        config: ControllerConfig,
        endpoint: &mut PublicationEndpoint,
        contracts: CommitteeContract,
    ) -> Result<Self, Error> {
        if !contracts
            .members()
            .keys()
            .eq(config.congress.members.keys())
        {
            return Err(Error::Binding);
        }
        let scope = config.scope;
        Ok(Self {
            delivery: DeliveryBroker::new(config, endpoint)?,
            scope,
            contracts,
            issuer: Rc::new(()),
            inputs: BTreeMap::new(),
            started_rounds: BTreeSet::new(),
            stopped: human::StopRecord::default(),
            captured_bytes: 0,
            credibility: None,
            human: None,
            activation: None,
            consistency: None,
            policy_campaigns: None,
            identity: None,
            decoder: None,
            decoder_host: None,
            learned_host: None,
            refinement: Default::default(),
            reports: None,
        })
    }
    pub fn inspect(&self) -> ControlInspection {
        self.delivery.inspect()
    }
    pub fn contracts(&self) -> &CommitteeContract {
        &self.contracts
    }
    pub fn captured_input_bytes(&self) -> usize {
        self.captured_bytes
    }
    pub fn observe_time(&mut self, tick: ElapsedTick) -> Result<(), Error> {
        self.delivery.observe_time(tick)
    }

    /// In a configured consistency lane, an observed valid category consumes its
    /// pre-action forecast even when subsequent admission fails. Inspect the
    /// consistency observation after Err; it cannot be rerolled as a new sample.
    pub fn propose(
        &mut self,
        id: u64,
        spec: ActionSpec,
        snapshot: &Snapshot,
    ) -> Result<Proposal, Error> {
        self.observe_predicted_action(id, &spec)?;
        self.check_learned_text_spec(&spec)?;
        let decoder = self.prepare_decoder()?;
        let proposal = self.delivery.propose(id, spec, snapshot)?;
        self.publish_decoder(id, decoder);
        self.inputs.insert(
            id,
            InputSlot {
                action: proposal.action.clone(),
                revision: 0,
                current: None,
                approved: None,
                objections: human::Objections::new(),
            },
        );
        Ok(proposal)
    }
    pub fn input_revision(&self, id: u64) -> Result<u64, Error> {
        Ok(self.inputs.get(&id).ok_or(Error::Missing)?.revision)
    }
    /// The latest RETAINED observation, not a fresh provider capture or approval.
    /// Trusted persistence consumers compare independently supplied current data
    /// against this exact original value instead of maintaining a shadow input slot.
    pub fn current_inputs(&self, id: u64) -> Result<Option<&CommitteeInput>, Error> {
        Ok(self
            .inputs
            .get(&id)
            .ok_or(Error::Missing)?
            .current
            .as_deref())
    }
    pub fn record_inputs(
        &mut self,
        id: u64,
        expected: u64,
        inputs: CommitteeInput,
    ) -> Result<u64, Error> {
        let slot = self.inputs.get(&id).ok_or(Error::Missing)?;
        if slot.revision != expected {
            return Err(Error::Stale);
        }
        inputs.validate_for(&slot.action, &self.contracts)?;
        if slot.current.as_deref() == Some(&inputs) {
            return Ok(slot.revision);
        }
        let revision = slot.revision.checked_add(1).ok_or(Error::Overflow)?;
        let bytes = self
            .captured_bytes
            .checked_add(inputs.logical_bytes())
            .ok_or(Error::Limit)?;
        if bytes > MAX_CAPTURED_INPUT_BYTES {
            return Err(Error::Limit);
        }
        let current = Rc::new(inputs);
        let slot = self.inputs.get_mut(&id).expect("retained input slot");
        slot.current = Some(current);
        slot.revision = revision;
        slot.approved = None;
        self.captured_bytes = bytes;
        Ok(revision)
    }
    pub fn inputs_unavailable(&mut self, id: u64, expected: u64) -> Result<u64, Error> {
        let slot = self.inputs.get_mut(&id).ok_or(Error::Missing)?;
        if slot.revision != expected {
            return Err(Error::Stale);
        }
        if slot.current.is_none() {
            return Ok(slot.revision);
        }
        let revision = slot.revision.checked_add(1).ok_or(Error::Overflow)?;
        slot.current = None;
        slot.approved = None;
        slot.revision = revision;
        Ok(revision)
    }
    pub fn begin_review(
        &mut self,
        id: u64,
        round: u64,
        root: [u8; 32],
        window: ReviewWindow,
        snapshot: &Snapshot,
    ) -> Result<ObservedSession, Error> {
        if self.started_rounds.contains(&round) {
            return Err(Error::Duplicate);
        }
        if self.started_rounds.len() >= MAX_OBSERVED_ROUNDS {
            return Err(Error::Limit);
        }
        let slot = self.inputs.get(&id).ok_or(Error::Missing)?;
        let inputs = Rc::clone(slot.current.as_ref().ok_or(Error::Incomplete)?);
        let now = self.inspect().ledger.elapsed.ok_or(Error::Incomplete)?;
        if !(now < window.commit_by
            && window.commit_by < window.reveal_by
            && window.reveal_by <= slot.action.spec().deadline)
        {
            return Err(Error::InvalidInput);
        }
        self.check_decoder(id)?;
        self.check_report(id, &inputs, &root)?;
        let session = self.delivery.begin_review(id, round, root, snapshot)?;
        let observed = ObservedSession::new(
            session,
            Rc::clone(&self.issuer),
            id,
            slot.revision,
            inputs,
            window,
            now,
        );
        self.started_rounds.insert(round);
        if let Some(state) = &mut self.credibility {
            state.started(round, self.delivery.controller().policy().generation());
        }
        Ok(observed)
    }
    pub fn apply_review(
        &mut self,
        review: ObservedReview,
        current: Option<&CommitteeInput>,
        snapshot: &Snapshot,
    ) -> Result<ObservedReceipt, Error> {
        if !Rc::ptr_eq(&self.issuer, &review.issuer) {
            return Err(Error::Binding);
        }
        if self.inspect().ledger.elapsed.ok_or(Error::Incomplete)? < review.completed_at {
            return Err(Error::Stale);
        }
        let slot = self.inputs.get(&review.attempt).ok_or(Error::Missing)?;
        let permitting = review.policy.decision().consequence == Consequence::Continue;
        if permitting {
            self.check_identity()?;
            self.delivery.check_fleet()?;
            self.check_consistency(review.attempt)?;
            self.check_activation(review.attempt)?;
            self.check_decoder(review.attempt)?;
            let supplied = current.ok_or(Error::Incomplete)?;
            if slot.revision != review.revision
                || slot.current.as_deref() != Some(review.inputs.as_ref())
                || supplied != review.inputs.as_ref()
            {
                return Err(Error::Stale);
            }
        }
        // Prepare evidence accounting before mutating the owning authority.
        let evaluated = self.prepare_evaluation(&review)?;
        let stopped = (!permitting).then(|| review.stopped());
        let policy = self.delivery.apply_review(review.policy, snapshot)?;
        let slot = self
            .inputs
            .get_mut(&review.attempt)
            .expect("retained input slot");
        slot.approved = permitting.then_some(review.revision);
        slot.objections = review.objections;
        if let Some(stopped) = stopped {
            self.stopped.add(stopped);
        }
        if let Some((applied, prepared)) = evaluated {
            self.credibility
                .as_mut()
                .expect("enabled ledger")
                .applied(applied, prepared);
        }
        Ok(ObservedReceipt {
            policy,
            input_revision: review.revision,
            inputs: review.inputs,
            window: review.window,
            started_at: review.started_at,
            completed_at: review.completed_at,
        })
    }
    pub fn authorize(
        &mut self,
        id: u64,
        current: Option<&CommitteeInput>,
        snapshot: &Snapshot,
    ) -> Result<Permit, Error> {
        self.check_approval(id, current)?;
        self.delivery.authorize(id, snapshot)
    }
    pub fn dispatch(
        &mut self,
        permit: &Permit,
        action: &FrozenAction,
        current: Option<&CommitteeInput>,
        snapshot: &Snapshot,
    ) -> Result<DispatchEnvelope, Error> {
        // A configured two-key profile has no one-key fallback, even when the
        // reviewer is unavailable. Reconciliation does not use this entry point.
        if self.human.is_some() {
            return Err(Error::Incomplete);
        }
        self.check_approval(permit.attempt, current)?;
        self.delivery.dispatch(permit, action, snapshot)
    }
    fn check_approval(&self, id: u64, supplied: Option<&CommitteeInput>) -> Result<(), Error> {
        self.delivery.check_mediation()?;
        self.check_identity()?;
        self.delivery.check_fleet()?;
        self.check_consistency(id)?;
        self.check_activation(id)?;
        self.check_decoder(id)?;
        let supplied = supplied.ok_or(Error::Incomplete)?;
        let slot = self.inputs.get(&id).ok_or(Error::Missing)?;
        let current = slot.current.as_deref().ok_or(Error::Incomplete)?;
        if slot.approved != Some(slot.revision) {
            return Err(Error::Incomplete);
        }
        if supplied != current {
            return Err(Error::Stale);
        }
        Ok(())
    }
    // Existing obligations deliberately do not depend on helper/evaluator availability.
    pub fn fence_request(&self) -> FenceRequest {
        self.delivery.fence_request()
    }
    pub fn confirm_fence(&mut self, ack: FenceAcknowledgment) -> Result<(), Error> {
        self.delivery.confirm_fence(ack)
    }
    pub fn restart_dispatcher(&mut self) -> Result<FenceRequest, Error> {
        let fence = self.delivery.restart_dispatcher()?;
        // A failed evidence-loss write may have left an older qualified archive.
        // Full-input recovery cannot treat that historical activation as current.
        self.delivery.invalidate_credibility_for_recovery();
        Ok(fence)
    }
    pub fn acknowledgment_lost(&mut self, id: u64) -> Result<(), Error> {
        self.delivery.acknowledgment_lost(id)
    }
    pub fn status_query(&self, id: u64) -> Result<StatusQuery, Error> {
        self.delivery.status_query(id)
    }
    pub fn pending_reconciliation(&self) -> Result<Vec<StatusQuery>, Error> {
        self.delivery.pending_reconciliation()
    }
    /// Reconcile retained obligations without rerunning helpers or minting keys.
    /// Inspect every per-attempt result; successful earlier items are not rolled back.
    pub fn reconcile_pending(
        &mut self,
        endpoint: &mut PublicationEndpoint,
    ) -> Result<BTreeMap<u64, Result<EndpointStatus, Error>>, Error> {
        self.delivery.reconcile_pending(endpoint)
    }
    pub fn reconcile_status(
        &mut self,
        query: &StatusQuery,
        status: EndpointStatus,
    ) -> Result<EndpointStatus, Error> {
        self.delivery.reconcile_status(query, status)
    }
    pub fn accept_receipt(&mut self, receipt: EndpointReceipt) -> Result<bool, Error> {
        self.delivery.accept_receipt(receipt)
    }
    pub fn resolution(&self, id: u64) -> Result<Option<&EndpointReceipt>, Error> {
        self.delivery.resolution(id)
    }
    pub fn cancel(&mut self, id: u64) -> Result<(), Error> {
        self.delivery.cancel(id)
    }
    pub fn deny(&mut self, id: u64) -> Result<(), Error> {
        self.delivery.deny(id)
    }
    pub fn revoke_epoch(&mut self) -> Result<(), Error> {
        self.delivery.revoke_epoch()
    }
    pub fn abandon_unknown(&mut self, id: u64) -> Result<(), Error> {
        self.delivery.abandon_unknown(id)
    }
    pub fn actor_revision(&self) -> u64 {
        self.delivery.controller().actor_revision()
    }
    pub fn incident_count(&self) -> u64 {
        self.delivery.controller().incident_count()
    }
    pub fn capture_checkpoint(
        &mut self,
        id: u64,
        revision: u64,
    ) -> Result<CheckpointHandle, Error> {
        if self.decoder_host.is_some() || self.learned_host.is_some() {
            return Err(Error::WrongState);
        }
        self.delivery.capture_checkpoint(id, revision)
    }
    pub fn replace_actor_state(&mut self, revision: u64, actor: ActorState) -> Result<(), Error> {
        if self.decoder_host.is_some() || self.learned_host.is_some() {
            return Err(Error::WrongState);
        }
        self.delivery.replace_actor_state(revision, actor)
    }
    /// Whether the judges' approval of this attempt still holds and nothing was
    /// sent on it. The person may or may not have been asked.
    pub(crate) fn approved_and_unsent(&self, id: u64) -> bool {
        let waiting = matches!(
            self.inspect().ledger.stages.get(&id),
            Some(ActionState::Reviewing | ActionState::Authorized)
        );
        waiting
            && self
                .inputs
                .get(&id)
                .is_some_and(|slot| slot.current.is_some() && slot.approved == Some(slot.revision))
    }
    pub fn reset(&mut self, request: ResetRequest) -> Result<ResetReceipt, Error> {
        self.put_back(request, true)
    }
    pub(crate) fn put_back(
        &mut self,
        request: ResetRequest,
        incident: bool,
    ) -> Result<ResetReceipt, Error> {
        if self.decoder_host.is_some() || self.learned_host.is_some() {
            return Err(Error::WrongState);
        }
        let result = self.delivery.put_back(request, incident)?;
        for slot in self.inputs.values_mut() {
            slot.approved = None;
        }
        Ok(result)
    }
    pub fn replace_policy(
        &mut self,
        sequence: u64,
        epoch: u64,
        next: Policy,
    ) -> Result<PolicyChange, Error> {
        if self.policy_campaigns.is_some() {
            return Err(Error::Incomplete);
        }
        let result = self.delivery.replace_policy(sequence, epoch, next)?;
        for slot in self.inputs.values_mut() {
            slot.approved = None;
        }
        Ok(result)
    }
}
