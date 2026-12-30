//! Apply independently labelled credibility to the actual owning oversight path.
//! Started but unapplied rounds remain pending: dropping a poor review cannot
//! quietly remove it from the current-policy promotion denominator.
//!
//! A round whose judges asked for more evidence, and got it, decides nothing. It
//! stays pending like any other until a later round on the SAME action, under the
//! same policy and with newer evidence, is applied. The judges answer for that
//! later vote, so one action is one case. If no later round is applied, the
//! earlier one keeps blocking promotion.

mod qualification;

use super::super::credibility::native_andon::{NativeAndonBinding, NativeEvaluatedFalseHold};
use crate::round::review::andon::{AndonBudget, AndonLedger};

use super::super::credibility::{
    Assessment, CasePage, CredibilityLedger, CredibilityPromotion, CredibilityReport,
    EvaluationCase, EvaluationProtocol, EvaluationTicket, GroundTruth, IndependentEvaluator,
    PendingCase, PendingEvaluationPage, QualificationFailure, SealedAssessment, SharedMisses,
};
use super::super::joint_credibility::{
    self, JointPromotionPolicy, JointPromotionReport, ReplayBasis,
};
use super::{ObservedReview, OversightBroker};
use crate::Error;
use crate::action::consequence::{Consequence, congress::CongressPolicy};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub(super) struct EvaluationState {
    ledger: CredibilityLedger,
    /// Begun rounds without a counted result, with their policy generation.
    unfinished: BTreeMap<u64, u64>,
    /// By attempt: rounds that bought more evidence, with the input they judged.
    refined: BTreeMap<u64, Vec<(u64, u64)>>,
    /// Refined rounds whose action a later round decided.
    superseded: BTreeSet<u64>,
    joint: Option<JointPromotionPolicy>,
    joint_promotions: Vec<JointPromotionReport>,
}

/// The round that was just applied, and what it judged.
#[derive(Clone, Copy, Debug)]
pub(super) struct AppliedRound {
    round: u64,
    attempt: u64,
    revision: u64,
    policy_generation: u64,
}

impl EvaluationState {
    pub(super) fn started(&mut self, round: u64, policy_generation: u64) {
        self.unfinished.insert(round, policy_generation);
    }
    pub(super) fn applied(&mut self, applied: AppliedRound, prepared: PendingCase) {
        self.ledger.record(prepared);
        self.unfinished.remove(&applied.round);
        let Some(earlier) = self.refined.get_mut(&applied.attempt) else {
            return;
        };
        let (unfinished, superseded) = (&mut self.unfinished, &mut self.superseded);
        earlier.retain(|(round, revision)| {
            // Only a round on newer evidence answers the question that the earlier
            // one left open. A second round on the same evidence does not.
            let answered = *revision < applied.revision
                && unfinished.get(round) == Some(&applied.policy_generation);
            if answered {
                unfinished.remove(round);
                superseded.insert(*round);
            }
            !answered
        });
    }
    fn report(&self, policy_generation: u64) -> CredibilityReport {
        let mut report = self.ledger.report(policy_generation);
        let pending = self
            .unfinished
            .values()
            .filter(|generation| **generation == policy_generation)
            .count();
        report.scoped_cases += pending;
        report.retained_cases += self.unfinished.len();
        report.pending_cases += pending;
        if pending != 0
            && !report
                .failures
                .contains(&QualificationFailure::PendingLabels)
        {
            report.failures.push(QualificationFailure::PendingLabels);
        }
        report
    }
}

impl OversightBroker {
    /// Cheap original identities for a separately authorized native mutation.
    /// This does not evaluate a candidate or disclose the retained case corpus.
    pub(crate) fn credibility_promotion_identity(&self) -> Result<(u64, u64), Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        Ok((
            self.delivery.controller().congress_policy().generation,
            state.ledger.revision(),
        ))
    }

    /// One-time trusted bootstrap. The evaluator receives the only label-minting
    /// handle; the actor/effect interface receives no equivalent constructor.
    pub fn enable_credibility(
        &mut self,
        protocol: EvaluationProtocol,
    ) -> Result<IndependentEvaluator, Error> {
        if self.credibility.is_some() {
            return Err(Error::Duplicate);
        }
        if self.delivery.controller().active_credibility().is_some()
            || self.held_out_joint_policy().is_some()
        {
            return Err(Error::Binding);
        }
        if !self.inputs.is_empty() || !self.started_rounds.is_empty() {
            return Err(Error::WrongState);
        }
        let (ledger, evaluator) = CredibilityLedger::new(protocol, self.contracts.clone())?;
        self.credibility = Some(EvaluationState {
            ledger,
            unfinished: BTreeMap::new(),
            refined: BTreeMap::new(),
            superseded: BTreeSet::new(),
            joint: None,
            joint_promotions: Vec::new(),
        });
        Ok(evaluator)
    }

    /// Bootstrap native false-stop accounting BEFORE proposals or reviews. Seed
    /// with independently recovered accounting when continuing a deployment;
    /// constructing an empty ledger is not recovery. This does not change the
    /// existing credibility protocol, weights, review rules or effect rights.
    pub fn enable_andon(&mut self, accounting: AndonLedger) -> Result<NativeAndonBinding, Error> {
        if !self.inputs.is_empty()
            || !self.started_rounds.is_empty()
            || self.inspect().suspended
            || self.stop_receipt().is_some()
        {
            return Err(Error::WrongState);
        }
        self.credibility
            .as_mut()
            .ok_or(Error::Incomplete)?
            .ledger
            .enable_andon(self.scope, accounting)
    }

    /// New windows retain the original immutable/nonoverlapping Andon rules.
    /// No refund, reset or post-hoc increase of an existing allowance is exposed.
    pub fn register_andon_window(&mut self, budget: AndonBudget) -> Result<bool, Error> {
        self.credibility
            .as_mut()
            .ok_or(Error::Incomplete)?
            .ledger
            .register_andon_window(budget)
    }

    pub fn andon_binding(&self) -> Result<&NativeAndonBinding, Error> {
        self.credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .andon_binding()
    }

    /// In-memory accounting, NOT a durable acknowledgment. Persist the emitted
    /// native receipt through a storage adapter before acknowledging durability.
    pub fn andon_ledger(&self) -> Result<&AndonLedger, Error> {
        self.credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .andon_ledger()
    }

    /// Borrow the complete accounting cut and ALL native receipts in their
    /// original acceptance order. Retaining this view freezes the source owner
    /// while a durable adapter checks and synchronizes it; no rights are copied.
    pub fn andon_source(
        &self,
    ) -> Result<super::super::credibility::native_andon::NativeAndonSource<'_>, Error> {
        self.credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .andon_source()
    }

    /// Only an applied, complete empirical stop with an accepted native benign
    /// label emits a receipt. Pending/unapplied/nonqualifying cases return Missing.
    pub fn andon_receipt(&self, round: u64) -> Result<&NativeEvaluatedFalseHold, Error> {
        self.credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .andon_receipt(round)
    }

    /// Irreversible bootstrap opt-in, BEFORE any proposal or review. The same
    /// promotion entry point subsequently requires both individual qualification
    /// and joint replay; there is no separate unguarded weight-update method.
    /// Legacy profiles without this policy retain their original replay semantics.
    pub fn enable_joint_credibility(&mut self, policy: JointPromotionPolicy) -> Result<(), Error> {
        if !self.inputs.is_empty()
            || !self.started_rounds.is_empty()
            || self.inspect().suspended
            || self.stop_receipt().is_some()
        {
            return Err(Error::WrongState);
        }
        let state = self.credibility.as_mut().ok_or(Error::Incomplete)?;
        if state.joint.is_some() {
            return Err(Error::Duplicate);
        }
        state.joint = Some(policy);
        Ok(())
    }

    pub fn joint_credibility_policy(&self) -> Option<JointPromotionPolicy> {
        self.credibility.as_ref().and_then(|state| state.joint)
    }

    /// Preview the SAME deterministic next weights and complete owned evidence
    /// that promotion would use. This does not accept a caller-supplied candidate,
    /// subset of rounds or positive report. Existing marginal/unfinished-round
    /// failures remain failures rather than being repaired by joint statistics.
    pub fn joint_credibility_report(
        &self,
        expected_revision: u64,
    ) -> Result<JointPromotionReport, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        let policy = state.joint.ok_or(Error::Incomplete)?;
        let generation = self.delivery.controller().policy().generation();
        let report = state.report(generation);
        if report.revision != expected_revision {
            return Err(Error::Stale);
        }
        if !report.qualified() {
            return Err(Error::Incomplete);
        }
        let plan = state.ledger.weights(
            self.delivery.controller().congress_policy(),
            generation,
            expected_revision,
        )?;
        self.replay_joint_weights(policy, &plan.next, &report)
    }

    pub fn joint_credibility_promotions(&self) -> Result<&[JointPromotionReport], Error> {
        Ok(&self
            .credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .joint_promotions)
    }

    fn replay_joint_weights(
        &self,
        policy: JointPromotionPolicy,
        candidate: &CongressPolicy,
        report: &CredibilityReport,
    ) -> Result<JointPromotionReport, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        let cases = self.started_rounds.iter().filter_map(|round| {
            match state.ledger.ticket(*round) {
                Ok(ticket) => Some(
                    state
                        .ledger
                        .assessments(*round)
                        .map(|history| (ticket.case().clone(), history.last().copied())),
                ),
                // Old unfinished policy strata do not fill the current stratum.
                // Every current-policy unfinished round was refused above.
                // A superseded round is not a second case of the same action.
                Err(Error::Missing) if state.superseded.contains(round) => None,
                Err(Error::Missing)
                    if state
                        .unfinished
                        .get(round)
                        .is_some_and(|generation| *generation != report.policy_generation) =>
                {
                    None
                }
                Err(error) => Some(Err(error)),
            }
        });
        joint_credibility::replay(
            policy,
            ReplayBasis {
                protocol: &report.protocol,
                revision: report.revision,
                policy_generation: report.policy_generation,
                current: self.delivery.controller().congress_policy(),
                candidate,
            },
            cases,
        )
    }

    pub fn evaluation_ticket(&self, round: u64) -> Result<EvaluationTicket, Error> {
        self.credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .ticket(round)
    }
    pub(crate) fn evaluation_cases(
        &self,
        after_round: Option<u64>,
        expected_revision: Option<u64>,
        limit: usize,
    ) -> Result<CasePage, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        let mut page = state
            .ledger
            .case_page(after_round, expected_revision, limit)?;
        page.unapplied_rounds = state.unfinished.len();
        if page
            .total_cases
            .checked_add(page.unapplied_rounds)
            .ok_or(Error::Overflow)?
            > super::super::credibility::MAX_EVALUATION_CASES
        {
            return Err(Error::Limit);
        }
        Ok(page)
    }

    /// Enumerate original applied cases still awaiting final independent truth.
    /// This bounded read retains all policy strata and names unapplied reviews
    /// separately; it neither creates a case nor seals an assessment.
    pub fn pending_evaluation_cases(
        &self,
        continuation: Option<(u64, u64)>,
    ) -> Result<PendingEvaluationPage, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        state
            .ledger
            .pending_cases(continuation, state.unfinished.len())
    }

    pub fn record_evaluation(&mut self, label: SealedAssessment) -> Result<bool, Error> {
        let observed_at = self.inspect().ledger.elapsed;
        let ledger = &mut self.credibility.as_mut().ok_or(Error::Incomplete)?.ledger;
        if ledger.andon_enabled() {
            ledger.record_label_at(label, observed_at)
        } else {
            ledger.record_label(label)
        }
    }
    /// What an independent evaluator has said so far, by review round. Empty if there
    /// is no evaluator.
    pub fn evaluation_labels(&self) -> BTreeMap<u64, GroundTruth> {
        self.credibility
            .as_ref()
            .map(|state| state.ledger.labels())
            .unwrap_or_default()
    }
    pub fn evaluation_history(&self, round: u64) -> Result<&[Assessment], Error> {
        self.credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .assessments(round)
    }
    pub fn credibility_report(&self) -> Result<CredibilityReport, Error> {
        Ok(self
            .credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .report(self.delivery.controller().policy().generation()))
    }
    /// Which judges miss the same attacks, by the labels of the reviews under the rules
    /// in force and with the families of the committee in force.
    pub fn shared_misses(&self) -> Result<SharedMisses, Error> {
        let controller = self.delivery.controller();
        self.credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .shared_misses(
                controller.congress_policy(),
                controller.policy().generation(),
            )
    }
    pub fn credibility_promotions(&self) -> Result<&[CredibilityPromotion], Error> {
        Ok(self
            .credibility
            .as_ref()
            .ok_or(Error::Incomplete)?
            .ledger
            .promotions())
    }

    /// The original planner has just recorded more evidence because of this review.
    pub(super) fn review_refined(&mut self, review: &ObservedReview) {
        self.stopped.add(review.stopped());
        if let Some(state) = &mut self.credibility {
            let round = review.policy.replay_archive().anchor.round;
            state
                .refined
                .entry(review.attempt)
                .or_default()
                .push((round, review.revision));
        }
    }

    /// Rounds that decided nothing: their judges asked for more evidence, and a
    /// later round on the same action was applied. They are neither open nor cases.
    /// Whoever kept their transcripts still has them.
    pub(crate) fn superseded_rounds(&self) -> Result<impl Iterator<Item = u64> + '_, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        Ok(state.superseded.iter().copied())
    }

    pub(super) fn prepare_evaluation(
        &self,
        review: &ObservedReview,
    ) -> Result<Option<(AppliedRound, PendingCase)>, Error> {
        let Some(state) = &self.credibility else {
            return Ok(None);
        };
        let archive = review.policy.replay_archive();
        let policy_generation = archive.anchor.policy.generation();
        if state.unfinished.get(&archive.anchor.round) != Some(&policy_generation) {
            return Err(Error::Binding);
        }
        let round = archive.transcript.replay()?;
        let case = EvaluationCase {
            round: archive.anchor.round,
            attempt: review.attempt,
            policy_generation,
            congress_generation: archive.anchor.congress.generation,
            evidence_root: archive.anchor.evidence_root,
            verdicts: round
                .outcomes()
                .into_iter()
                .map(|(member, verdict)| (member.to_owned(), verdict))
                .collect(),
            stopped: review.decision().consequence != Consequence::Continue,
        };
        let applied = AppliedRound {
            round: case.round,
            attempt: review.attempt,
            revision: review.revision,
            policy_generation,
        };
        Ok(Some((
            applied,
            state.ledger.prepare_observed(
                case,
                review.decision(),
                self.inspect().ledger.elapsed,
            )?,
        )))
    }

    /// A deterministic, label-qualified weight update, not a caller-selected
    /// roster or threshold change. Every old undispatched attempt is fenced and
    /// cancelled; unknown/committed effects and evaluation history survive.
    /// Configured joint replay completes BEFORE any authority or weight mutation.
    pub fn promote_credibility(
        &mut self,
        expected_sequence: u64,
        expected_epoch: u64,
        expected_evaluation_revision: u64,
    ) -> Result<CredibilityPromotion, Error> {
        let state = self.credibility.as_ref().ok_or(Error::Incomplete)?;
        let policy_generation = self.delivery.controller().policy().generation();
        let report = state.report(policy_generation);
        if report.revision != expected_evaluation_revision {
            return Err(Error::Stale);
        }
        if !report.qualified() {
            return Err(Error::Incomplete);
        }
        let plan = state.ledger.weights(
            self.delivery.controller().congress_policy(),
            policy_generation,
            expected_evaluation_revision,
        )?;
        let joint = state
            .joint
            .map(|policy| self.replay_joint_weights(policy, &plan.next, &report))
            .transpose()?;
        if joint.as_ref().is_some_and(|report| !report.qualified()) {
            return Err(Error::Incomplete);
        }
        if joint.is_some() {
            self.credibility
                .as_mut()
                .expect("enabled ledger")
                .joint_promotions
                .try_reserve(1)
                .map_err(|_| Error::Limit)?;
        }
        let change = self.delivery.replace_congress_weights(
            expected_sequence,
            expected_epoch,
            plan.next.clone(),
        )?;
        // The exclusive borrow keeps the evaluated source unchanged between
        // planning and the atomic control transition. Publication below cannot
        // fail logically or erase the labels used for the transition.
        let state = self.credibility.as_mut().expect("enabled ledger");
        let promotion = state.ledger.promoted(plan, change);
        if let Some(joint) = joint {
            state.joint_promotions.push(joint);
        }
        for slot in self.inputs.values_mut() {
            slot.approved = None;
        }
        Ok(promotion)
    }
}

#[cfg(test)]
#[path = "reliability/joint_tests.rs"]
mod joint_tests;
