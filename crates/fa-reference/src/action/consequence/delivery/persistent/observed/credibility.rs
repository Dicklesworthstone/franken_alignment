//! Independent evaluation labels and weight-only promotion in the original journal.
//! Native credibility accounting remains authoritative; no saved score is imported.
pub mod andon;
mod cases;
pub use cases::{
    FileEvaluationCasePage, FileEvaluationCaseStatus, FileEvaluationCaseSummary,
    FileEvaluationCasesBasis, MAX_EVALUATION_CASE_PAGE,
};
mod codec;
pub mod held_out_joint;
pub mod joint;
pub(super) use codec::{read, write};

use super::super::credibility::{
    CredibilityActivation, CredibilityWithdrawalRequest, SelectionRefusal,
};
use super::{Event, FileOversight, JournalError, Transition};
use crate::Error;
use crate::action::consequence::congress::influence::Influence;
use crate::action::consequence::oversight::credibility::{
    Assessment, CredibilityPromotion, CredibilityReport, EvaluationCase, EvaluationProtocol,
};
pub use crate::action::consequence::oversight::credibility::{
    MAX_PENDING_EVALUATION_PAGE, PendingEvaluationCase, PendingEvaluationPage,
    PendingEvaluationStatus,
};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileCredibilityUpdate {
    pub operation: u64,
    pub expected_control_sequence: u64,
    pub expected_authority_epoch: u64,
    pub expected_evaluation_revision: u64,
}
impl FileCredibilityUpdate {
    pub(super) fn validate(&self) -> Result<(), Error> {
        if self.operation == 0 {
            Err(Error::InvalidInput)
        } else {
            Ok(())
        }
    }
}

/// One original applied review, not a supplied verdict or a ground-truth label.
/// Recovery requires a new owner-branded ticket even for the same historical case.
#[derive(Clone, Debug)]
pub struct FileEvaluationTicket {
    issuer: Rc<()>,
    case: EvaluationCase,
}
impl FileEvaluationTicket {
    pub fn case(&self) -> &EvaluationCase {
        &self.case
    }
}

/// Assign this role to the independent evaluator, never the actor or its helper.
/// Process-local custody models role separation; it is not authentication.
///
/// ```compile_fail,E0599
/// use fa_reference::action::consequence::delivery::persistent::observed::credibility::FileIndependentEvaluator;
/// fn duplicate(evaluator: FileIndependentEvaluator) { let _ = evaluator.clone(); }
/// ```
#[derive(Debug)]
pub struct FileIndependentEvaluator {
    pub(super) issuer: Rc<()>,
}

#[derive(Clone)]
pub(super) enum CredibilityEvent {
    Enable(EvaluationProtocol),
    EnableAndon(andon::FileAndonConfig),
    AndonWindow(crate::round::review::andon::AndonBudget),
    EnableJoint(
        EvaluationProtocol,
        crate::action::consequence::oversight::joint_credibility::JointPromotionPolicy,
    ),
    EnableHeldOutJoint(held_out_joint::HeldOutJointPolicy),
    Assess(u64, Assessment),
    Promote(FileCredibilityUpdate),
    ActivateHeldOut(Box<CredibilityActivation>),
    WithdrawHeldOut(CredibilityWithdrawalRequest),
    /// A change of helpers that its evidence did not carry.
    RefuseHeldOut(Box<SelectionRefusal>),
}

impl FileIndependentEvaluator {
    /// Check this role's original owner before disclosing evidence or starting
    /// assessment work. Numeric scope equality cannot replace live custody,
    /// and recovery never restores an old evaluator role.
    pub fn check_owner(&self, host: &FileOversight) -> Result<(), JournalError> {
        if host.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if !Rc::ptr_eq(&self.issuer, &host.issuer) {
            return Err(Error::Binding.into());
        }
        Ok(())
    }

    /// Read one original applied case through this owner's separately held
    /// evaluator role. Matching numeric scope or round IDs do not transfer
    /// custody between owners, including after recovery. The ticket is only
    /// descriptive evidence; this read changes no journal, clock or authority.
    pub fn evaluation_case(
        &self,
        host: &FileOversight,
        round: u64,
    ) -> Result<FileEvaluationTicket, JournalError> {
        self.check_owner(host)?;
        host.evaluation_ticket(round)
    }

    /// Discover pending and censored original applied cases without knowing
    /// round IDs in advance. The initial query uses None; an explicit next page
    /// uses the prior page's `(evaluation_revision, next_after_round)`.
    ///
    /// Every read checks this exact original evaluator brand before observing
    /// any owner state. A changed evaluation revision refuses continuation
    /// rather than silently skipping a newly applied or changed earlier case.
    /// This copies only minimal evidence, not native tickets or evaluator,
    /// helper, human, clock, source, replay or effect authority. It writes no
    /// journal event and does not refresh eligibility.
    pub fn pending_evaluation_cases(
        &self,
        host: &FileOversight,
        continuation: Option<(u64, u64)>,
    ) -> Result<PendingEvaluationPage, JournalError> {
        self.check_owner(host)?;
        host.machine
            .broker
            .pending_evaluation_cases(continuation)
            .map_err(Into::into)
    }

    /// Exact repeats return false without another journal record. A censored
    /// label can resolve once through the original evaluator; final labels and
    /// origin identities cannot be overwritten. No consensus becomes truth.
    pub fn assess(
        &self,
        host: &mut FileOversight,
        revision: u64,
        ticket: &FileEvaluationTicket,
        assessment: Assessment,
    ) -> Result<bool, JournalError> {
        if host.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        if !Rc::ptr_eq(&self.issuer, &host.issuer) || !Rc::ptr_eq(&ticket.issuer, &host.issuer) {
            return Err(Error::Binding.into());
        }
        let round = ticket.case.round;
        if host.machine.broker.evaluation_ticket(round)?.case() != &ticket.case {
            return Err(Error::Binding.into());
        }
        if host.machine.broker.evaluation_history(round)?.last() == Some(&assessment) {
            return Ok(false);
        }
        match host.transact(
            revision,
            Event::Credibility(CredibilityEvent::Assess(round, assessment)),
        )? {
            Transition::EvaluationRecorded(changed) => Ok(changed),
            _ => unreachable!("native independent assessment"),
        }
    }
}

impl FileOversight {
    /// Original congress/evaluation coordinates for a sealed supervisor port.
    /// No full-input report or candidate replay is performed by this read.
    pub(in crate::action::consequence::delivery::persistent) fn credibility_promotion_identity(
        &self,
    ) -> Result<(u64, u64), JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        self.machine
            .broker
            .credibility_promotion_identity()
            .map_err(Into::into)
    }

    /// Freeze the native protocol before ANY proposal/request and return the
    /// sole external labeling role only after canonical acknowledgment. First
    /// publication is guarded; there is no disable or protocol replacement API.
    pub fn enable_credibility(
        &mut self,
        revision: u64,
        protocol: EvaluationProtocol,
    ) -> Result<FileIndependentEvaluator, JournalError> {
        self.transact(
            revision,
            Event::Credibility(CredibilityEvent::Enable(protocol)),
        )?;
        Ok(FileIndependentEvaluator {
            issuer: Rc::clone(&self.issuer),
        })
    }
    pub fn credibility_protocol(&self) -> Result<Option<&EvaluationProtocol>, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(self.machine.credibility_contract())
    }
    pub fn evaluation_ticket(&self, round: u64) -> Result<FileEvaluationTicket, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        let case = self.machine.broker.evaluation_ticket(round)?.case().clone();
        Ok(FileEvaluationTicket {
            issuer: Rc::clone(&self.issuer),
            case,
        })
    }
    pub fn evaluation_history(&self, round: u64) -> Result<&[Assessment], JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(self.machine.broker.evaluation_history(round)?)
    }
    pub fn credibility_report(&self) -> Result<CredibilityReport, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        self.machine.broker.credibility_report().map_err(Into::into)
    }
    /// What each helper earned, and how much of it the caps let count.
    pub fn influence(&self) -> Result<Influence, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(self.machine.broker.influence()?)
    }
    pub fn credibility_promotion(
        &self,
        operation: u64,
    ) -> Result<&CredibilityPromotion, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        Ok(self.machine.credibility_promotion(operation)?)
    }

    /// Supervisor-only native deterministic weight rule, not a roster, threshold
    /// or policy setter. Every started current-policy round and independent label
    /// participates. Exact retries return the ORIGINAL receipt, never new rights.
    ///
    /// ```compile_fail,E0308
    /// use fa_reference::action::consequence::oversight::credibility::CredibilityPromotion;
    /// use fa_reference::action::consequence::delivery::persistent::FilePermit;
    /// fn authorize(report: CredibilityPromotion) -> FilePermit { report }
    /// ```
    pub fn promote_credibility(
        &mut self,
        revision: u64,
        update: &FileCredibilityUpdate,
    ) -> Result<CredibilityPromotion, JournalError> {
        if self.fault.is_some() {
            return Err(JournalError::Unavailable);
        }
        update.validate()?;
        if let Some(receipt) = self.machine.credibility_retry(update)? {
            return Ok(receipt.clone());
        }
        self.transact(
            revision,
            Event::Credibility(CredibilityEvent::Promote(update.clone())),
        )?;
        Ok(self.credibility_promotion(update.operation)?.clone())
    }
}
