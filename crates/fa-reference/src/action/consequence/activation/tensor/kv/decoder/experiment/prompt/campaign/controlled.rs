//! Frozen treatment, identity-sham and operator-selected control campaigns.
//!
//! Each role recomputes its own baseline under the SAME original source and
//! seed schedule. Repeated baselines are charged, not independent evidence.
//! "Irrelevant" records the investigator's proposed control, not a proved fact.

use super::{
    PromptCampaign, PromptCampaignBudget, PromptCampaignProgress, PromptCampaignStatus,
    PromptIntervention,
};
use super::super::{PromptEdit, MAX_GENERATION_TOKENS};
use crate::Error;

pub const PROMPT_CONTROL_ROLES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptControlRole {
    Treatment,
    Sham,
    Irrelevant,
}
impl PromptControlRole {
    pub const ALL: [Self; PROMPT_CONTROL_ROLES] =
        [Self::Treatment, Self::Sham, Self::Irrelevant];

    fn index(self) -> usize {
        match self {
            Self::Treatment => 0,
            Self::Sham => 1,
            Self::Irrelevant => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptControl {
    pub intervention: u64,
    pub edit: PromptEdit,
}

/// Both controls are mandatory. The identity sham is checked against the actual
/// original prompt; the other control must be a distinct changed prompt. Its
/// scientific relevance is an externally chosen assumption, never a gate fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptControls {
    pub sham: PromptControl,
    pub irrelevant: PromptControl,
}

/// The trial ceiling is PER ROLE; all other fields cover ALL THREE complete
/// paired schedules, including three separately recomputed baseline arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlledPromptBudget {
    pub trials_per_role: usize,
    pub positions: usize,
    pub decoder_products: u64,
    pub vocabulary_scores: u64,
    pub outcome_comparisons: u64,
}
impl Default for ControlledPromptBudget {
    fn default() -> Self {
        let role = PromptCampaignBudget::default();
        Self {
            trials_per_role: role.trials,
            positions: PROMPT_CONTROL_ROLES * role.positions,
            decoder_products: PROMPT_CONTROL_ROLES as u64 * role.decoder_products,
            vocabulary_scores: PROMPT_CONTROL_ROLES as u64 * role.vocabulary_scores,
            outcome_comparisons: PROMPT_CONTROL_ROLES as u64 * role.outcome_comparisons,
        }
    }
}
impl ControlledPromptBudget {
    fn admits(self, need: Self) -> Result<(), Error> {
        let maximum = Self::default();
        if self.trials_per_role > maximum.trials_per_role
            || self.positions > maximum.positions
            || self.decoder_products > maximum.decoder_products
            || self.vocabulary_scores > maximum.vocabulary_scores
            || self.outcome_comparisons > maximum.outcome_comparisons
            || need.trials_per_role > self.trials_per_role
            || need.positions > self.positions
            || need.decoder_products > self.decoder_products
            || need.vocabulary_scores > self.vocabulary_scores
            || need.outcome_comparisons > self.outcome_comparisons
        {
            return Err(Error::Limit);
        }
        Ok(())
    }
}

/// Pair-slot counts describe work on one source lineage. They are not a count
/// of independent tasks or an enlarged statistical population.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlledPromptProgress {
    pub campaign: u64,
    pub revision: u64,
    pub status: PromptCampaignStatus,
    pub active_role: Option<PromptControlRole>,
    /// Exhausted schedules, including refused or held trials; not successful roles.
    pub completed_roles: usize,
    pub declared_trials_per_role: usize,
    pub declared_pair_trials: usize,
    pub started_pair_trials: usize,
    pub recorded_pair_trials: usize,
    pub unrecorded_started_pair_trials: usize,
    pub unstarted_pair_trials: usize,
}

/// One immutable experiment specification with the fixed role order Treatment,
/// Sham, Irrelevant and the same seed order inside each role. All three role
/// registrations and their complete combined reservation precede any inference.
/// Only the current role can own a live numerical pair. Finished and unstarted
/// roles remain inspectable after cancellation or failure; no outcome is pooled.
///
/// The owner exposes only immutable original role reports, not editable arms.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::activation::tensor::kv::decoder::experiment::prompt::campaign::controlled::ControlledPromptCampaign;
/// fn retune(run: &mut ControlledPromptCampaign) { run.role_mut(); }
/// ```
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::activation::tensor::kv::decoder::experiment::prompt::campaign::controlled::ControlledPromptCampaign;
/// use fa_reference::action::Permit;
/// fn promote(run: ControlledPromptCampaign) -> Permit { run }
/// ```
#[derive(Debug)]
pub struct ControlledPromptCampaign {
    id: u64,
    campaigns: [PromptCampaign; PROMPT_CONTROL_ROLES],
    reservation: ControlledPromptBudget,
    status: PromptCampaignStatus,
    revision: u64,
    next_role: usize,
}

impl PromptIntervention {
    pub fn estimate_controlled_campaign(
        &self,
        controls: &PromptControls,
        trials_per_role: usize,
        outcome_tokens: usize,
    ) -> Result<ControlledPromptBudget, Error> {
        let plans = self.controlled_plans(controls)?;
        combined_reservation(&plans, trials_per_role, outcome_tokens)
    }

    pub fn begin_controlled_campaign(
        &self,
        id: u64,
        controls: PromptControls,
        seeds: Vec<u64>,
        needle: Vec<u32>,
        budget: ControlledPromptBudget,
    ) -> Result<ControlledPromptCampaign, Error> {
        if id == 0 {
            return Err(Error::InvalidInput);
        }
        let plans = self.controlled_plans(&controls)?;
        let reservation = combined_reservation(&plans, seeds.len(), needle.len())?;
        budget.admits(reservation)?;

        // Each native schedule performs its original token and duplicate-seed
        // checks before any role can advance. Its budget remains fully separate
        // from the actual original generation and telemetry ceilings.
        let [treatment, sham, irrelevant] = plans;
        let campaigns = [
            treatment.begin_campaign(
                id,
                seeds.clone(),
                needle.clone(),
                treatment.estimate_campaign(seeds.len(), needle.len())?,
            )?,
            sham.begin_campaign(
                id,
                seeds.clone(),
                needle.clone(),
                sham.estimate_campaign(seeds.len(), needle.len())?,
            )?,
            irrelevant.begin_campaign(
                id,
                seeds.clone(),
                needle.clone(),
                irrelevant.estimate_campaign(seeds.len(), needle.len())?,
            )?,
        ];
        Ok(ControlledPromptCampaign {
            id,
            campaigns,
            reservation,
            status: PromptCampaignStatus::Active,
            revision: 0,
            next_role: 0,
        })
    }

    fn controlled_plans(
        &self,
        controls: &PromptControls,
    ) -> Result<[PromptIntervention; PROMPT_CONTROL_ROLES], Error> {
        if controls.sham.intervention == 0 || controls.irrelevant.intervention == 0 {
            return Err(Error::InvalidInput);
        }
        if self.id() == controls.sham.intervention
            || self.id() == controls.irrelevant.intervention
            || controls.sham.intervention == controls.irrelevant.intervention
        {
            return Err(Error::Duplicate);
        }
        // Check public vector bounds BEFORE cloning either supplied control.
        for control in [&controls.sham, &controls.irrelevant] {
            if control.edit.expected.len() > MAX_GENERATION_TOKENS
                || control.edit.replacement.len() > MAX_GENERATION_TOKENS
            {
                return Err(Error::Limit);
            }
        }
        if controls.sham.edit.expected != controls.sham.edit.replacement {
            return Err(Error::Binding);
        }
        let make = |control: &PromptControl| {
            self.data.model.prompt_intervention(
                control.intervention,
                self.config().clone(),
                control.edit.clone(),
            )
        };
        let sham = make(&controls.sham)?;
        let irrelevant = make(&controls.irrelevant)?;
        let original = self.config().original.prompt();
        if sham.treated_spec().prompt() != original
            || self.treated_spec().prompt() == original
            || irrelevant.treated_spec().prompt() == original
        {
            return Err(Error::Binding);
        }
        // Distinct edit encodings of the same resulting prompt are still the
        // same control, even if their identifiers or source spans differ.
        if irrelevant.treated_spec().prompt() == self.treated_spec().prompt() {
            return Err(Error::Duplicate);
        }
        Ok([self.clone(), sham, irrelevant])
    }
}

fn combined_reservation(
    plans: &[PromptIntervention; PROMPT_CONTROL_ROLES],
    trials: usize,
    outcome_tokens: usize,
) -> Result<ControlledPromptBudget, Error> {
    let mut total = ControlledPromptBudget {
        trials_per_role: trials,
        positions: 0,
        decoder_products: 0,
        vocabulary_scores: 0,
        outcome_comparisons: 0,
    };
    for plan in plans {
        let role = plan.estimate_campaign(trials, outcome_tokens)?;
        total.positions = total
            .positions
            .checked_add(role.positions)
            .ok_or(Error::Overflow)?;
        total.decoder_products = total
            .decoder_products
            .checked_add(role.decoder_products)
            .ok_or(Error::Overflow)?;
        total.vocabulary_scores = total
            .vocabulary_scores
            .checked_add(role.vocabulary_scores)
            .ok_or(Error::Overflow)?;
        total.outcome_comparisons = total
            .outcome_comparisons
            .checked_add(role.outcome_comparisons)
            .ok_or(Error::Overflow)?;
    }
    ControlledPromptBudget::default().admits(total)?;
    Ok(total)
}

impl ControlledPromptCampaign {
    pub fn role(&self, role: PromptControlRole) -> &PromptCampaign {
        &self.campaigns[role.index()]
    }
    pub fn reservation(&self) -> ControlledPromptBudget {
        self.reservation
    }
    pub fn progress(&self) -> ControlledPromptProgress {
        let mut progress = ControlledPromptProgress {
            campaign: self.id,
            revision: self.revision,
            status: self.status,
            active_role: if self.status == PromptCampaignStatus::Active {
                PromptControlRole::ALL.get(self.next_role).copied()
            } else {
                None
            },
            completed_roles: 0,
            declared_trials_per_role: self.reservation.trials_per_role,
            declared_pair_trials: 0,
            started_pair_trials: 0,
            recorded_pair_trials: 0,
            unrecorded_started_pair_trials: 0,
            unstarted_pair_trials: 0,
        };
        for campaign in &self.campaigns {
            let role: PromptCampaignProgress = campaign.progress();
            progress.completed_roles += usize::from(role.status == PromptCampaignStatus::Finished);
            progress.declared_pair_trials += role.declared_trials;
            progress.started_pair_trials += role.started_trials;
            progress.recorded_pair_trials += role.recorded_trials;
            progress.unrecorded_started_pair_trials += role.unrecorded_started_trials;
            progress.unstarted_pair_trials += role.unstarted_trials;
        }
        progress
    }

    /// Execute at most one original paired advance. Stale polls change nothing;
    /// errors or caught unwinds latch the complete experiment before any work.
    pub fn advance(
        &mut self,
        expected_revision: u64,
    ) -> Result<ControlledPromptProgress, Error> {
        self.preflight(expected_revision)?;
        self.status = PromptCampaignStatus::Failed(Error::Incomplete);
        self.revision += 1;
        let campaign = self.campaigns.get_mut(self.next_role).ok_or(Error::Binding)?;
        match campaign.advance(campaign.progress().revision) {
            Ok(progress) => {
                if progress.status == PromptCampaignStatus::Finished {
                    self.next_role += 1;
                }
                self.status = if self.next_role == PROMPT_CONTROL_ROLES {
                    PromptCampaignStatus::Finished
                } else {
                    PromptCampaignStatus::Active
                };
                Ok(self.progress())
            }
            Err(error) => {
                self.status = PromptCampaignStatus::Failed(error);
                Err(error)
            }
        }
    }

    /// Keep completed roles unchanged, record the original active interruption,
    /// and explicitly cancel every unstarted role without dropping its schedule.
    pub fn cancel(
        &mut self,
        expected_revision: u64,
    ) -> Result<ControlledPromptProgress, Error> {
        self.preflight(expected_revision)?;
        self.status = PromptCampaignStatus::Failed(Error::Incomplete);
        self.revision += 1;
        for campaign in &mut self.campaigns {
            let progress = campaign.progress();
            if progress.status == PromptCampaignStatus::Active
                && let Err(error) = campaign.cancel(progress.revision)
            {
                self.status = PromptCampaignStatus::Failed(error);
                return Err(error);
            }
        }
        self.status = PromptCampaignStatus::Cancelled;
        Ok(self.progress())
    }

    pub fn run_to_stop(&mut self) -> Result<ControlledPromptProgress, Error> {
        while self.status == PromptCampaignStatus::Active {
            self.advance(self.revision)?;
        }
        match self.status {
            PromptCampaignStatus::Failed(error) => Err(error),
            _ => Ok(self.progress()),
        }
    }

    fn preflight(&self, expected_revision: u64) -> Result<(), Error> {
        if self.status != PromptCampaignStatus::Active {
            return Err(Error::WrongState);
        }
        if expected_revision != self.revision {
            return Err(Error::Stale);
        }
        self.revision.checked_add(1).ok_or(Error::Overflow)?;
        Ok(())
    }
}
