//! An independently declared calibration domain for exact policy successors.
//!
//! This declaration is not calibration evidence or approval to promote. The
//! original governor still approves the complete native policy replay. One
//! lifetime predictor keeps every observation, spent job and incident latch.

use super::{ForecastModel, OversightBroker};
use crate::Error;
use crate::action::consequence::activation::consistency::learned::LearnedForecastModel;
use crate::action::consequence::gate::containment::session::policy::Policy;

pub const MAX_CONSISTENCY_POLICIES: usize = 16;

/// Exact independently selected policies covered by one declared predictor
/// calibration contract. The first is the original bootstrap policy. Further
/// policies must have strictly increasing generations and remain exact values,
/// including every literal and predicate. Matching a generation alone is not a
/// match. Selection is finite and made before any observation or actor work.
///
/// This type declares the intended domain; it does not prove calibration on any
/// member. Neither a compatible policy nor quiet forecasts grant effect rights.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsistencyPolicyDomain {
    policies: Vec<Policy>,
}

impl ConsistencyPolicyDomain {
    pub fn new(policies: Vec<Policy>) -> Result<Self, Error> {
        if policies.len() < 2 {
            return Err(Error::InvalidInput);
        }
        if policies.len() > MAX_CONSISTENCY_POLICIES {
            return Err(Error::Limit);
        }
        if policies
            .windows(2)
            .any(|pair| pair[0].generation() >= pair[1].generation())
        {
            return Err(Error::Binding);
        }
        Ok(Self { policies })
    }

    pub fn policies(&self) -> &[Policy] {
        &self.policies
    }

    fn contains(&self, policy: &Policy) -> bool {
        self.policies.iter().any(|declared| declared == policy)
    }
}

pub(in super::super) struct PreparedPolicyForecast {
    model: ForecastModel,
    learned: Option<LearnedForecastModel>,
}

impl OversightBroker {
    /// Only the original durable learned Enable installs this declaration,
    /// together with its exact recipe-owned predictor. No public two-stage
    /// installer can select a domain after observing actor work. Old predictors
    /// without this declaration remain bound to one policy.
    pub(crate) fn enable_consistency_policy_domain(
        &mut self,
        domain: ConsistencyPolicyDomain,
    ) -> Result<(), Error> {
        if !self.inputs.is_empty()
            || !self.started_rounds.is_empty()
            || self.inspect().sequence != 0
        {
            return Err(Error::WrongState);
        }
        let policy = self.delivery.controller().policy();
        let state = self.consistency.as_mut().ok_or(Error::Incomplete)?;
        if state.policy_domain.is_some() {
            return Err(Error::Duplicate);
        }
        if state.jobs != 0
            || state.pending.is_some()
            || !state.observations.is_empty()
            || state.evidence.samples() != 0
            || state.coverage_lost
        {
            return Err(Error::WrongState);
        }
        if domain.policies.first() != Some(policy)
            || state.config.model.policy_generation() != policy.generation()
        {
            return Err(Error::Binding);
        }
        state.policy_domain = Some(domain);
        Ok(())
    }

    /// Read the immutable declaration, not a promotion permit or calibration
    /// qualification. Runtime state retains the same domain across transitions.
    pub fn consistency_policy_domain(&self) -> Option<&ConsistencyPolicyDomain> {
        self.consistency.as_ref()?.policy_domain.as_ref()
    }

    pub(crate) fn check_consistency_policy_promotion(
        &self,
        candidate: &Policy,
    ) -> Result<(), Error> {
        let Some(state) = &self.consistency else {
            return Ok(());
        };
        let current = self.delivery.controller().policy();
        let domain = state.policy_domain.as_ref().ok_or(Error::Binding)?;
        if !domain.contains(current)
            || !domain.contains(candidate)
            || candidate.generation() <= current.generation()
        {
            return Err(Error::Binding);
        }
        // The existing native settled-boundary check includes pending/lost/
        // crossed evidence, stale policy identity and every original work cap.
        self.check_consistency_weight_promotion()
    }

    /// Finish every fallible check before the original authority transaction.
    /// Only model bindings are prepared: no observer, evidence or allowance is
    /// replaced. A failed policy transaction drops this inert preparation.
    pub(in super::super) fn prepare_consistency_policy_promotion(
        &self,
        candidate: &Policy,
    ) -> Result<Option<PreparedPolicyForecast>, Error> {
        let Some(state) = &self.consistency else {
            return Ok(None);
        };
        // Original direct native promotions could leave a single-policy
        // predictor stale. Keep those historical transitions replayable without
        // manufacturing a successor binding. The paid port still refuses them.
        if state.policy_domain.is_none() {
            return Ok(None);
        }
        self.check_consistency_policy_promotion(candidate)?;
        Ok(Some(PreparedPolicyForecast {
            model: state
                .config
                .model
                .for_policy_generation(candidate.generation()),
            learned: state
                .learned
                .as_ref()
                .map(|lane| lane.model_for_policy(candidate.generation())),
        }))
    }

    /// Infallible successor selection after the existing policy transaction.
    /// Historical forecasts keep their original generation and exact factors.
    pub(in super::super) fn apply_consistency_policy_promotion(
        &mut self,
        prepared: Option<PreparedPolicyForecast>,
    ) {
        let Some(prepared) = prepared else {
            return;
        };
        let state = self
            .consistency
            .as_mut()
            .expect("prepared original predictor");
        state.config.model = prepared.model;
        match (&mut state.learned, prepared.learned) {
            (Some(lane), Some(model)) => lane.select_policy_model(model),
            (None, None) => {}
            _ => unreachable!("prepared original predictor source mode"),
        }
    }
}
