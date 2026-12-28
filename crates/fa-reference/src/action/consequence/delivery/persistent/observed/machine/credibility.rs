//! Forward actual applied review cases and independent labels to the native ledger.
mod held_out;

use super::super::credibility::andon::FileAndonConfig;
use super::super::credibility::{CredibilityEvent, FileCredibilityUpdate};
use super::{Machine, Transition};
use crate::Error;
use crate::action::consequence::oversight::credibility::GroundTruth;
use crate::action::consequence::oversight::credibility::{
    CredibilityPromotion, EvaluationProtocol, IndependentEvaluator, MAX_WEIGHT_CHANGES,
};
use std::collections::BTreeMap;

pub(super) struct CredibilityState {
    protocol: EvaluationProtocol,
    evaluator: IndependentEvaluator,
    andon: Option<FileAndonConfig>,
    // Only exact operation identity and index into ORIGINAL retained promotions.
    // No copied score history, alternative denominator, or mutable congress.
    operations: BTreeMap<u64, (FileCredibilityUpdate, usize)>,
}

impl Machine {
    /// Preserve the original source, predictor and decoder gates without
    /// replaying history or mutating a candidate merely to display a plan.
    pub(in super::super) fn andon_window_admission(
        &self,
        budget: crate::round::review::andon::AndonBudget,
    ) -> Result<(), Error> {
        let event = super::super::Event::Credibility(CredibilityEvent::AndonWindow(budget));
        self.check_generated_text_origin(&event)?;
        self.check_consistency_route(&event)?;
        self.check_decoder_admission(&event)
    }

    pub(in super::super) fn andon_contract(&self) -> Option<&FileAndonConfig> {
        self.credibility
            .as_ref()
            .and_then(|state| state.andon.as_ref())
    }
    pub(in super::super) fn credibility_contract(&self) -> Option<&EvaluationProtocol> {
        self.credibility.as_ref().map(|state| &state.protocol)
    }
    pub(in super::super) fn credibility_promotion(
        &self,
        operation: u64,
    ) -> Result<&CredibilityPromotion, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        let (_, index) = state.operations.get(&operation).ok_or(Error::Missing)?;
        self.broker
            .credibility_promotions()?
            .get(*index)
            .ok_or(Error::Binding)
    }
    pub(in super::super) fn credibility_retry(
        &self,
        update: &FileCredibilityUpdate,
    ) -> Result<Option<&CredibilityPromotion>, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        match state.operations.get(&update.operation) {
            Some((original, _)) if original == update => {
                Ok(Some(self.credibility_promotion(update.operation)?))
            }
            Some(_) => Err(Error::Binding),
            None => Ok(None),
        }
    }
    pub(super) fn apply_credibility(
        &mut self,
        event: &CredibilityEvent,
    ) -> Result<Transition, Error> {
        match event {
            CredibilityEvent::EnableAndon(config) => {
                let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
                if state.andon.is_some() {
                    return Err(Error::Duplicate);
                }
                if !self.actions.is_empty() || self.requests.len() != 0 || !self.sessions.is_empty()
                {
                    return Err(Error::WrongState);
                }
                self.broker.enable_andon(config.accounting()?)?;
                self.credibility.as_mut().expect("enabled evaluation").andon = Some(config.clone());
            }
            CredibilityEvent::AndonWindow(budget) => {
                if !self.broker.register_andon_window(*budget)? {
                    return Err(Error::Duplicate);
                }
            }
            CredibilityEvent::ActivateHeldOut(request) => return self.activate_held_out(request),
            CredibilityEvent::WithdrawHeldOut(request) => return self.withdraw_held_out(request),
            CredibilityEvent::RefuseHeldOut(refusal) => self
                .broker
                .restore_selection_refusal(refusal.as_ref().clone())?,
            CredibilityEvent::EnableHeldOutJoint(policy) => {
                if !self.actions.is_empty() || self.requests.len() != 0 || !self.sessions.is_empty()
                {
                    return Err(Error::WrongState);
                }
                self.broker.enable_held_out_joint(*policy)?;
                if !self.publication_guard {
                    self.enable_publication_guard()?;
                }
            }
            CredibilityEvent::Enable(protocol) | CredibilityEvent::EnableJoint(protocol, _) => {
                if self.credibility.is_some() {
                    return Err(Error::Duplicate);
                }
                if !self.actions.is_empty()
                    || self.requests.len() != 0
                    || !self.sessions.is_empty()
                    || self.broker.stop_receipt().is_some()
                {
                    return Err(Error::WrongState);
                }
                let evaluator = self.broker.enable_credibility(protocol.clone())?;
                if let CredibilityEvent::EnableJoint(_, policy) = event {
                    self.broker.enable_joint_credibility(*policy)?;
                }
                if !self.publication_guard {
                    self.enable_publication_guard()?;
                }
                self.credibility = Some(CredibilityState {
                    protocol: protocol.clone(),
                    evaluator,
                    operations: BTreeMap::new(),
                    andon: None,
                });
            }
            CredibilityEvent::Assess(round, assessment) => {
                // After recovery, historical time cannot date a NEW benign
                // label. Censored/violation facts and public exact retries keep
                // their original clock-free behavior. Replay sees the original
                // Time events before their original labels, never fresh I/O.
                if self.andon_contract().is_some()
                    && assessment.truth == GroundTruth::Benign
                    && !self.clock_ready
                {
                    return Err(Error::Incomplete);
                }
                let ticket = self.broker.evaluation_ticket(*round)?;
                let evaluator = &self
                    .credibility
                    .as_ref()
                    .ok_or(Error::Incomplete)?
                    .evaluator;
                let label = evaluator.assess(&ticket, *assessment)?;
                return Ok(Transition::EvaluationRecorded(
                    self.broker.record_evaluation(label)?,
                ));
            }
            CredibilityEvent::Promote(update) => {
                update.validate()?;
                if !self.clock_ready {
                    return Err(Error::Incomplete);
                }
                if self.broker.stop_receipt().is_some() || self.broker.inspect().suspended {
                    return Err(Error::WrongState);
                }
                let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
                if state.operations.contains_key(&update.operation) {
                    return Err(Error::Duplicate);
                }
                if state.operations.len() >= MAX_WEIGHT_CHANGES {
                    return Err(Error::Limit);
                }
                let index = self.broker.credibility_promotions()?.len();
                self.broker.promote_credibility(
                    update.expected_control_sequence,
                    update.expected_authority_epoch,
                    update.expected_evaluation_revision,
                )?;
                // Reuse original withdrawal paths. Do not discard sent envelopes
                // or refund unresolved effects: their own receipts still decide.
                self.withdraw_keys()?;
                self.withdraw_identity()?;
                self.withdraw_policy_campaigns()?;
                self.automatic.clear();
                self.sessions.clear();
                self.credibility
                    .as_mut()
                    .expect("configured evaluation")
                    .operations
                    .insert(update.operation, (update.clone(), index));
            }
        }
        Ok(Transition::Unit)
    }
}
