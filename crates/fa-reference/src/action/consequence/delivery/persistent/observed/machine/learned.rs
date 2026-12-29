//! Original learned source, actor synchronization, and policy gate in RAM replay.
//! Expected witnesses only reject divergence; no saved state is ever installed.
mod checkpoint;
mod message;
mod sidecar;
mod witness;

use super::super::decoder::{
    DecoderEvent,
    learned::{FileLearnedConfig, LearnedEvent, LearnedStepIntent},
};
use super::super::{BaseEvent, Event};
use super::{Machine, Transition};
use crate::Error;
use crate::action::consequence::activation::tensor::kv::decoder::sampling::monitored::GenerationStatus;
use crate::action::consequence::oversight::learned_source::LearnedAvailability;
use std::rc::Rc;

pub(super) struct LearnedState {
    config: Rc<FileLearnedConfig>,
    paused: bool,
    pending: Option<LearnedStepIntent>,
    checkpoints: checkpoint::CheckpointHistory,
    sidecar_outcomes: std::collections::BTreeMap<
        u64,
        super::super::decoder::learned::sidecar::FileLearnedSidecarOutcome,
    >,
    sidecars: std::collections::BTreeMap<
        u64,
        crate::action::consequence::oversight::learned_host::sidecar::LearnedSidecar,
    >,
    message_continuation: Option<super::super::decoder::learned::FileLearnedTextContinuation>,
}

impl Machine {
    pub(in super::super) fn learned_contract(&self) -> Option<&FileLearnedConfig> {
        self.learned.as_ref().map(|state| state.config.as_ref())
    }
    pub(in super::super) fn learned_paused(&self) -> bool {
        self.learned.as_ref().is_some_and(|state| state.paused)
    }
    pub(super) fn pause_learned(&mut self) {
        if let Some(state) = &mut self.learned {
            state.paused = true;
        }
        self.interrupt_learned_reset();
    }
    pub(in super::super) fn pending_learned_step(&self) -> Option<LearnedStepIntent> {
        self.learned.as_ref().and_then(|state| state.pending)
    }
    pub(in super::super) fn preflight_learned_step(
        &self,
        revision: u64,
        position: u64,
    ) -> Result<(), Error> {
        let pending = self.pending_learned_step().ok_or(Error::Incomplete)?;
        if pending
            != (LearnedStepIntent {
                actor_revision: revision,
                position,
            })
        {
            return Err(Error::Binding);
        }
        self.check_learned_position(revision, position)
    }
    // The same original intent law serves live admission and semantic replay.
    pub(in super::super) fn preflight_learned_intent(
        &self,
        intent: LearnedStepIntent,
    ) -> Result<(), Error> {
        // Keep the decoder's private admission law inside Machine. In particular,
        // an existing pending step/reset or recovery pause must refuse before
        // the new-intent position check, exactly as original apply_inner does.
        self.check_decoder_admission(&Event::Decoder(DecoderEvent::Learned(LearnedEvent::Begin(
            intent,
        ))))?;
        if self.pending_learned_step().is_some() {
            return Err(Error::Duplicate);
        }
        self.check_learned_position(intent.actor_revision, intent.position)
    }
    fn check_learned_position(&self, revision: u64, position: u64) -> Result<(), Error> {
        if self.pending_learned_reset().is_some() {
            return Err(Error::Incomplete);
        }
        let state = self.learned.as_ref().ok_or(Error::Incomplete)?;
        if state.paused || !self.clock_ready {
            return Err(Error::Incomplete);
        }
        let actual = self.broker.hosted_learned_generation()?;
        if actual.actor_revision != revision || actual.position != position {
            return Err(Error::Stale);
        }
        revision.checked_add(1).ok_or(Error::Overflow)?;
        if actual.host_failure.is_some()
            || !actual.status.is_active()
            || self.broker.inspect().suspended
            || self.broker.stop_receipt().is_some()
        {
            return Err(Error::WrongState);
        }
        self.check_pre_output_step()?;
        Ok(())
    }
    pub(super) fn apply_learned(&mut self, event: &LearnedEvent) -> Result<Transition, Error> {
        match event {
            LearnedEvent::ContinueMessage(command) => {
                self.apply_learned_message_continuation(*command)
            }
            LearnedEvent::Checkpoint(event) => self.apply_learned_checkpoint(event),
            LearnedEvent::Sidecar(event) => self.apply_learned_sidecar(event),
            LearnedEvent::Begin(intent) => {
                self.preflight_learned_intent(*intent)?;
                self.learned
                    .as_mut()
                    .expect("checked learned source")
                    .pending = Some(*intent);
                Ok(Transition::Unit)
            }
            LearnedEvent::Enable(config) => {
                if self.decoder.is_some() || self.learned.is_some() {
                    return Err(Error::Duplicate);
                }
                if !self.actions.is_empty()
                    || self.requests.len() != 0
                    || !self.sessions.is_empty()
                    || !self.containment.updates.is_empty()
                    || !self.containment.checkpoints.is_empty()
                    || self.broker.stop_receipt().is_some()
                    // See `require_reports`: the two cannot be combined.
                    || self.broker.report_rules().is_some()
                {
                    return Err(Error::WrongState);
                }
                let config = config.runtime()?;
                if let Some(policy) = config.required_credential_policy()
                    && self.credential_policy.as_ref() != Some(policy)
                {
                    // The ORIGINAL guarded bootstrap resolved the independent
                    // perimeter and installed this policy before learned Enable.
                    // A recipe assertion alone must never create that guard.
                    return Err(Error::Binding);
                }
                if config.requires_computed_identity() {
                    self.check_computed_identity_bootstrap()?;
                }
                if let Some(identity) = config.required_computed_identity_registration()
                    && self.identity_contract() != Some((&identity.passport, identity.policy))
                {
                    return Err(Error::Binding);
                }
                if let Some(policy) = config.required_held_out_joint() {
                    // The independently bound recipe owns this original guard.
                    // Reuse native bootstrap/mutual-exclusion checks in the same
                    // candidate transition, never a second acknowledged image.
                    self.apply_credibility(
                        &super::super::credibility::CredibilityEvent::EnableHeldOutJoint(policy),
                    )?;
                }
                if let Some(publication) = config.required_publication_validation() {
                    // The recipe owns these ORIGINAL native guards in the same
                    // first-image transition. Their complete original encodings
                    // are pinned by the independent recipe, never read as live
                    // evidence from the journal. Preserve the original clock
                    // binding even though no separate witness event is emitted.
                    for event in publication.events() {
                        event.check_clock_domain(self.clock_domain)?;
                        self.apply_publication_witness(&event)?;
                    }
                }
                config.install(&mut self.broker)?;
                if let Some(policy) = config.required_policy_source() {
                    self.enable_source(policy, true)?;
                }
                if !self.publication_guard {
                    self.enable_publication_guard()?;
                }
                let forecast = config.required_pre_output_forecast().cloned();
                let owned_forecast = config.required_owned_pre_output_forecast().cloned();
                let forecast_reset_successors = config.follows_forecast_reset_successors();
                let owned_forecast_restart_audit = config.requires_owned_forecast_restart_audit();
                self.learned = Some(LearnedState {
                    config,
                    paused: false,
                    pending: None,
                    checkpoints: checkpoint::CheckpointHistory::default(),
                    sidecar_outcomes: std::collections::BTreeMap::new(),
                    sidecars: std::collections::BTreeMap::new(),
                    message_continuation: None,
                });
                if let Some(forecast) = forecast {
                    // One independently bound Enable owns BOTH installations.
                    // Use the original consistency route/reducer only after its
                    // learned source exists. No separate optional disk record
                    // can be omitted or replaced to weaken this pinned recipe.
                    self.apply(&Event::Consistency(
                        super::super::consistency::ConsistencyEvent::Enable(Rc::new(forecast)),
                    ))?;
                }
                if let Some(forecast) = owned_forecast {
                    // The exact recipe installs the original owned-code gate in
                    // this SAME transition, before a numerical owner can escape.
                    // Constructors make raw and owned pins mutually exclusive.
                    self.apply(&Event::Consistency(
                        super::super::consistency::ConsistencyEvent::EnableLearned(
                            super::super::consistency::learned::Configuration::new(forecast),
                        ),
                    ))?;
                }
                if forecast_reset_successors {
                    // Only the versioned, independently pinned recipe enables
                    // successor streams in the SAME first-image transition.
                    self.broker.enable_learned_forecast_reset_successors()?;
                }
                if owned_forecast_restart_audit {
                    self.broker.enable_owned_learned_forecast_restart_audit()?;
                }
                Ok(Transition::Unit)
            }
            LearnedEvent::Step {
                actor_revision,
                position,
                witness,
            } => {
                let result = self.execute_learned_step(*actor_revision, *position)?;
                if self.learned_witness(&result)?.as_slice() != witness.as_ref() {
                    return Err(Error::Binding);
                }
                Ok(result)
            }
            LearnedEvent::Resume {
                actor_revision,
                position,
            } => {
                if self.pending_learned_reset().is_some() {
                    return Err(Error::Incomplete);
                }
                if !self.clock_ready {
                    return Err(Error::Incomplete);
                }
                let state = self.learned.as_ref().ok_or(Error::Incomplete)?;
                if !state.paused {
                    return Err(Error::WrongState);
                }
                let actual = self.broker.hosted_learned_generation()?;
                if actual.actor_revision != *actor_revision || actual.position != *position {
                    return Err(Error::Stale);
                }
                if actual.host_failure.is_some()
                    || self.broker.inspect().suspended
                    || self.broker.stop_receipt().is_some()
                    || !(actual.status.is_active()
                        || matches!(actual.status, GenerationStatus::Finished(_)))
                    || !matches!(
                        actual.availability,
                        LearnedAvailability::Empty | LearnedAvailability::Ready
                    )
                {
                    return Err(Error::WrongState);
                }
                self.learned
                    .as_mut()
                    .expect("checked learned source")
                    .paused = false;
                Ok(Transition::Unit)
            }
        }
    }
    pub(in super::super) fn prepare_learned_step(
        &mut self,
        revision: u64,
        position: u64,
    ) -> Result<(LearnedEvent, Transition), Error> {
        self.check_decoder_admission(&Event::Decoder(DecoderEvent::Learned(LearnedEvent::Step {
            actor_revision: revision,
            position,
            witness: Rc::from(&b""[..]),
        })))?;
        let result = self.execute_learned_step(revision, position)?;
        let witness = self.learned_witness(&result)?;
        self.requests.refresh(&self.broker.inspect())?;
        self.bootstrap = None;
        Ok((
            LearnedEvent::Step {
                actor_revision: revision,
                position,
                witness: witness.into(),
            },
            result,
        ))
    }
    fn execute_learned_step(&mut self, revision: u64, position: u64) -> Result<Transition, Error> {
        self.preflight_learned_step(revision, position)?;
        let result = self.broker.advance_hosted_learned(revision, position);
        // Preflight excluded an existing stop. Reuse the original idempotent
        // durable manual-stop cleanup if the original numerical call installed it.
        if let Some(receipt) = self.broker.stop_receipt() {
            let request = receipt.request();
            self.apply_core(&BaseEvent::Stop(request))?;
        }
        self.learned
            .as_mut()
            .expect("checked learned source")
            .pending = None;
        Ok(Transition::Learned(result))
    }
}
