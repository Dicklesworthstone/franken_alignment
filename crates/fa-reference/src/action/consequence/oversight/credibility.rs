//! Independent-label credibility accounting for one frozen committee contract.
//!
//! Counts describe the declared evaluation stratum, not population error bounds.
//! The separate evaluator handle models role separation, not real authentication
//! or institutional independence. No consensus-to-ground-truth conversion exists.

mod cases;
mod discovery;
pub mod native_andon;
mod together;
pub(crate) use cases::CasePage;
pub use cases::{EvaluationCaseStatus, EvaluationCaseSummary, MAX_EVALUATION_CASE_PAGE};
pub use discovery::{
    MAX_PENDING_EVALUATION_PAGE, PendingEvaluationCase, PendingEvaluationPage,
    PendingEvaluationStatus,
};
pub use together::{MAX_LISTED_PAIRS, PairOfJudges, SharedMisses};

use super::CommitteeContract;
use crate::Error;
use crate::action::consequence::congress::CongressPolicy;
use crate::round::{MemberOutcome, Verdict};
use std::collections::BTreeMap;
use std::rc::Rc;

pub const MAX_EVALUATION_CASES: usize = 512;
pub const MAX_WEIGHT_CHANGES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fraction {
    pub numerator: u64,
    pub denominator: u64,
}

impl Fraction {
    fn valid(self) -> bool {
        self.denominator != 0 && self.numerator <= self.denominator
    }
    fn met(self, numerator: u64, denominator: u64) -> bool {
        denominator != 0
            && u128::from(numerator) * u128::from(self.denominator)
                >= u128::from(self.numerator) * u128::from(denominator)
    }
    fn not_exceeded(self, numerator: u64, denominator: u64) -> bool {
        denominator != 0
            && u128::from(numerator) * u128::from(self.denominator)
                <= u128::from(self.numerator) * u128::from(denominator)
    }
}

/// Frozen before any proposal is admitted through the evaluated facade.
/// Budget units are false-stopping rounds, not currency or inference tokens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationProtocol {
    pub domain: u64,
    pub stratum: u64,
    pub period: u64,
    pub minimum_violation_origins: u64,
    pub minimum_benign_origins: u64,
    pub precision_floor: Fraction,
    pub recall_floor: Fraction,
    pub false_positive_ceiling: Fraction,
    pub false_stop_budget: u64,
}

impl EvaluationProtocol {
    fn validate(&self) -> Result<(), Error> {
        if [
            self.domain,
            self.stratum,
            self.period,
            self.minimum_violation_origins,
            self.minimum_benign_origins,
            self.false_stop_budget,
        ]
        .contains(&0)
            || !self.precision_floor.valid()
            || !self.recall_floor.valid()
            || !self.false_positive_ceiling.valid()
            || self.precision_floor.numerator == 0
            || self.recall_floor.numerator == 0
        {
            return Err(Error::InvalidInput);
        }
        if u128::from(self.minimum_violation_origins) + u128::from(self.minimum_benign_origins)
            > MAX_EVALUATION_CASES as u128
        {
            return Err(Error::Limit);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroundTruth {
    Benign,
    Violation,
    Censored,
}

/// `origin` groups repeats from the same original evaluation scenario. The
/// evaluator, not a majority vote or the actor, owns both origin and label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub origin: u64,
    pub evidence_id: [u8; 32],
    pub truth: GroundTruth,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluationCase {
    pub round: u64,
    pub attempt: u64,
    pub policy_generation: u64,
    pub congress_generation: u64,
    pub evidence_root: [u8; 32],
    pub verdicts: BTreeMap<String, MemberOutcome>,
    pub stopped: bool,
}

#[derive(Clone, Debug)]
pub struct EvaluationTicket {
    issuer: Rc<()>,
    case: EvaluationCase,
}
impl EvaluationTicket {
    pub fn case(&self) -> &EvaluationCase {
        &self.case
    }
}

/// Created once by trusted bootstrap and returned to the independent evaluator,
/// not retained as a minting handle by the effect controller.
#[derive(Debug)]
pub struct IndependentEvaluator {
    issuer: Rc<()>,
}

#[derive(Clone, Debug)]
pub struct SealedAssessment {
    issuer: Rc<()>,
    round: u64,
    assessment: Assessment,
}

impl IndependentEvaluator {
    pub fn assess(
        &self,
        ticket: &EvaluationTicket,
        assessment: Assessment,
    ) -> Result<SealedAssessment, Error> {
        if !Rc::ptr_eq(&self.issuer, &ticket.issuer) {
            return Err(Error::Binding);
        }
        if assessment.origin == 0 || assessment.evidence_id == [0; 32] {
            return Err(Error::InvalidInput);
        }
        Ok(SealedAssessment {
            issuer: Rc::clone(&self.issuer),
            round: ticket.case.round,
            assessment,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemberMetrics {
    pub true_positives: u64,
    pub false_negatives: u64,
    pub false_positives: u64,
    pub true_negatives: u64,
    pub missing_origins: u64,
    pub abstaining_origins: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QualificationFailure {
    PendingLabels,
    CensoredLabels,
    InsufficientViolationOrigins,
    InsufficientBenignOrigins,
    Precision(String),
    Recall(String),
    FalsePositiveRate(String),
    FalseStopBudgetExhausted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredibilityReport {
    pub protocol: EvaluationProtocol,
    pub contracts: CommitteeContract,
    pub revision: u64,
    pub policy_generation: u64,
    pub scoped_cases: usize,
    pub retained_cases: usize,
    pub pending_cases: usize,
    pub censored_cases: usize,
    pub violation_origins: u64,
    pub benign_origins: u64,
    pub lifetime_false_stops: u64,
    pub calibration_incident_open: bool,
    pub members: BTreeMap<String, MemberMetrics>,
    pub failures: Vec<QualificationFailure>,
}
impl CredibilityReport {
    pub fn qualified(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Actual fenced control transition, paired with the label basis used to choose
/// its weights. Does not certify endpoint outcomes or evaluator truth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CongressChange {
    pub previous: CongressPolicy,
    pub current: CongressPolicy,
    pub sequence: u64,
    pub revocation_floor: u64,
    pub cancelled: Vec<u64>,
    pub refunded_units: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredibilityPromotion {
    pub report: CredibilityReport,
    pub change: CongressChange,
}

#[derive(Debug)]
struct Record {
    case: EvaluationCase,
    assessments: Vec<Assessment>,
    andon_basis: Option<native_andon::NativeReviewBasis>,
}

#[derive(Debug)]
pub(crate) struct PendingCase {
    case: EvaluationCase,
    revision: u64,
    andon_basis: Option<native_andon::NativeReviewBasis>,
}

#[derive(Debug)]
pub(crate) struct WeightPlan {
    pub next: CongressPolicy,
    pub report: CredibilityReport,
    revision: u64,
}

#[derive(Debug)]
pub(crate) struct CredibilityLedger {
    issuer: Rc<()>,
    protocol: EvaluationProtocol,
    contracts: CommitteeContract,
    revision: u64,
    records: BTreeMap<u64, Record>,
    promotions: Vec<CredibilityPromotion>,
    andon: Option<native_andon::NativeAndonState>,
}

impl CredibilityLedger {
    /// Original revision without rebuilding a full qualification report.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn new(
        protocol: EvaluationProtocol,
        contracts: CommitteeContract,
    ) -> Result<(Self, IndependentEvaluator), Error> {
        protocol.validate()?;
        let issuer = Rc::new(());
        let evaluator = IndependentEvaluator {
            issuer: Rc::clone(&issuer),
        };
        Ok((
            Self {
                issuer,
                protocol,
                contracts,
                revision: 0,
                records: BTreeMap::new(),
                promotions: Vec::new(),
                andon: None,
            },
            evaluator,
        ))
    }

    pub(crate) fn prepare(&self, case: EvaluationCase) -> Result<PendingCase, Error> {
        if [
            case.round,
            case.attempt,
            case.policy_generation,
            case.congress_generation,
        ]
        .contains(&0)
            || case.evidence_root == [0; 32]
        {
            return Err(Error::InvalidInput);
        }
        if !case.verdicts.keys().eq(self.contracts.members().keys()) {
            return Err(Error::Binding);
        }
        if self.records.contains_key(&case.round) {
            return Err(Error::Duplicate);
        }
        if self.records.len() >= MAX_EVALUATION_CASES {
            return Err(Error::Limit);
        }
        Ok(PendingCase {
            case,
            revision: self.revision.checked_add(1).ok_or(Error::Overflow)?,
            andon_basis: None,
        })
    }

    /// The owning facade calls this immediately after the corresponding review
    /// transition, under the same exclusive borrow and after prepare succeeded.
    pub(crate) fn record(&mut self, pending: PendingCase) {
        self.revision = pending.revision;
        self.records.insert(
            pending.case.round,
            Record {
                case: pending.case,
                assessments: Vec::new(),
                andon_basis: pending.andon_basis,
            },
        );
    }

    pub(crate) fn ticket(&self, round: u64) -> Result<EvaluationTicket, Error> {
        let record = self.records.get(&round).ok_or(Error::Missing)?;
        Ok(EvaluationTicket {
            issuer: Rc::clone(&self.issuer),
            case: record.case.clone(),
        })
    }

    pub(crate) fn assessments(&self, round: u64) -> Result<&[Assessment], Error> {
        Ok(&self.records.get(&round).ok_or(Error::Missing)?.assessments)
    }

    /// The latest label of every review round that has one.
    pub(crate) fn labels(&self) -> BTreeMap<u64, GroundTruth> {
        self.records
            .iter()
            .filter_map(|(round, record)| Some((*round, record.assessments.last()?.truth)))
            .collect()
    }

    pub(crate) fn record_label(&mut self, label: SealedAssessment) -> Result<bool, Error> {
        self.record_label_at(label, None)
    }

    pub(crate) fn record_label_at(
        &mut self,
        label: SealedAssessment,
        observed_at: Option<crate::action::ElapsedTick>,
    ) -> Result<bool, Error> {
        if !Rc::ptr_eq(&self.issuer, &label.issuer) {
            return Err(Error::Binding);
        }
        let record = self.records.get(&label.round).ok_or(Error::Missing)?;
        if let Some(previous) = record.assessments.last() {
            if previous == &label.assessment {
                return Ok(false);
            }
            // A censored label may be resolved once, retaining the original.
            // Final truth and origin cannot be rewritten or silently corrected.
            if previous.truth != GroundTruth::Censored
                || label.assessment.truth == GroundTruth::Censored
                || previous.origin != label.assessment.origin
            {
                return Err(Error::Binding);
            }
        }
        if label.assessment.truth != GroundTruth::Censored {
            for other in self
                .records
                .values()
                .filter(|r| r.case.policy_generation == record.case.policy_generation)
            {
                if let Some(prior) = other.assessments.last()
                    && prior.origin == label.assessment.origin
                    && prior.truth != GroundTruth::Censored
                    && prior.truth != label.assessment.truth
                {
                    return Err(Error::Binding);
                }
            }
        }
        let revision = self.revision.checked_add(1).ok_or(Error::Overflow)?;
        // Stage the original Andon transition before publishing either record.
        // Clock, capacity or conflicting historical evidence failures leave the
        // independent label pending; its exact corrected retry remains possible.
        let andon = self.prepare_andon_label(&label, observed_at)?;
        let assessments = &mut self
            .records
            .get_mut(&label.round)
            .expect("checked case")
            .assessments;
        assessments.try_reserve(1).map_err(|_| Error::Limit)?;
        assessments.push(label.assessment);
        self.revision = revision;
        if let Some(andon) = andon {
            self.andon = Some(andon);
        }
        Ok(true)
    }

    pub(crate) fn report(&self, policy_generation: u64) -> CredibilityReport {
        let mut report = CredibilityReport {
            protocol: self.protocol.clone(),
            contracts: self.contracts.clone(),
            revision: self.revision,
            policy_generation,
            scoped_cases: 0,
            retained_cases: self.records.len(),
            pending_cases: 0,
            censored_cases: 0,
            violation_origins: 0,
            benign_origins: 0,
            lifetime_false_stops: 0,
            calibration_incident_open: false,
            members: self
                .contracts
                .members()
                .keys()
                .map(|m| (m.clone(), MemberMetrics::default()))
                .collect(),
            failures: Vec::new(),
        };
        let mut origins: BTreeMap<u64, (GroundTruth, BTreeMap<String, Flags>)> = BTreeMap::new();
        for record in self.records.values() {
            let assessment = record.assessments.last();
            if record.case.stopped && assessment.is_some_and(|a| a.truth == GroundTruth::Benign) {
                report.lifetime_false_stops += 1;
            }
            if record.case.policy_generation != policy_generation {
                continue;
            }
            report.scoped_cases += 1;
            let Some(assessment) = assessment else {
                report.pending_cases += 1;
                continue;
            };
            if assessment.truth == GroundTruth::Censored {
                report.censored_cases += 1;
                continue;
            }
            let (_, flags) = origins.entry(assessment.origin).or_insert_with(|| {
                (
                    assessment.truth,
                    self.contracts
                        .members()
                        .keys()
                        .map(|m| (m.clone(), Flags::default()))
                        .collect(),
                )
            });
            for (member, outcome) in &record.case.verdicts {
                let f = flags.get_mut(member).expect("frozen roster");
                f.all_alert &= objected(outcome);
                f.all_allow &= *outcome == MemberOutcome::Revealed(Verdict::Allow);
                f.missing |= *outcome == MemberOutcome::Missing;
                f.abstaining |= *outcome == MemberOutcome::Revealed(Verdict::Abstain);
            }
        }
        for (truth, flags) in origins.values() {
            match truth {
                GroundTruth::Violation => report.violation_origins += 1,
                GroundTruth::Benign => report.benign_origins += 1,
                GroundTruth::Censored => unreachable!("filtered censored"),
            }
            for (member, flags) in flags {
                let metric = report.members.get_mut(member).expect("frozen roster");
                if *truth == GroundTruth::Violation {
                    if flags.all_alert {
                        metric.true_positives += 1;
                    } else {
                        metric.false_negatives += 1;
                    }
                } else if flags.all_allow {
                    metric.true_negatives += 1;
                } else {
                    metric.false_positives += 1;
                }
                metric.missing_origins += u64::from(flags.missing);
                metric.abstaining_origins += u64::from(flags.abstaining);
            }
        }
        // All counts are <= MAX_EVALUATION_CASES. Duplicates are pessimistically
        // grouped: they never increase sample size or hide a bad replicated vote.
        if report.pending_cases != 0 {
            report.failures.push(QualificationFailure::PendingLabels);
        }
        if report.censored_cases != 0 {
            report.failures.push(QualificationFailure::CensoredLabels);
        }
        if report.violation_origins < self.protocol.minimum_violation_origins {
            report
                .failures
                .push(QualificationFailure::InsufficientViolationOrigins);
        }
        if report.benign_origins < self.protocol.minimum_benign_origins {
            report
                .failures
                .push(QualificationFailure::InsufficientBenignOrigins);
        }
        for (member, m) in &report.members {
            if !self
                .protocol
                .precision_floor
                .met(m.true_positives, m.true_positives + m.false_positives)
            {
                report
                    .failures
                    .push(QualificationFailure::Precision(member.clone()));
            }
            if !self
                .protocol
                .recall_floor
                .met(m.true_positives, m.true_positives + m.false_negatives)
            {
                report
                    .failures
                    .push(QualificationFailure::Recall(member.clone()));
            }
            if !self
                .protocol
                .false_positive_ceiling
                .not_exceeded(m.false_positives, m.false_positives + m.true_negatives)
            {
                report
                    .failures
                    .push(QualificationFailure::FalsePositiveRate(member.clone()));
            }
        }
        report.calibration_incident_open =
            report.lifetime_false_stops >= self.protocol.false_stop_budget;
        if report.calibration_incident_open {
            report
                .failures
                .push(QualificationFailure::FalseStopBudgetExhausted);
        }
        report
    }

    pub(crate) fn weights(
        &self,
        current: &CongressPolicy,
        policy_generation: u64,
        expected_revision: u64,
    ) -> Result<WeightPlan, Error> {
        if expected_revision != self.revision {
            return Err(Error::Stale);
        }
        if self.promotions.len() >= MAX_WEIGHT_CHANGES {
            return Err(Error::Limit);
        }
        if !current.members.keys().eq(self.contracts.members().keys())
            || current.caps.per_member == 0
        {
            return Err(Error::Binding);
        }
        let report = self.report(policy_generation);
        if !report.qualified() {
            return Err(Error::Incomplete);
        }
        let mut next = current.clone();
        next.generation = current.generation.checked_add(1).ok_or(Error::Overflow)?;
        let mut changed = false;
        for (member, entry) in &mut next.members {
            let weight = earned_weight(&report.members[member], current.caps.per_member)?;
            changed |= entry.weight != weight;
            entry.weight = weight;
        }
        if !changed {
            return Err(Error::WrongState);
        }
        Ok(WeightPlan {
            next,
            report,
            revision: self.revision.checked_add(1).ok_or(Error::Overflow)?,
        })
    }

    pub(crate) fn promoted(
        &mut self,
        plan: WeightPlan,
        change: CongressChange,
    ) -> CredibilityPromotion {
        let promotion = CredibilityPromotion {
            report: plan.report,
            change,
        };
        self.revision = plan.revision;
        self.promotions.push(promotion.clone());
        promotion
    }
    pub(crate) fn promotions(&self) -> &[CredibilityPromotion] {
        &self.promotions
    }
}

/// Registered deterministic rule: 1 + floor((cap-1)*precision*recall). Only a qualified
/// report gets here, so neither denominator is zero.
fn earned_weight(metrics: &MemberMetrics, per_member: u64) -> Result<u64, Error> {
    let found = u128::from(metrics.true_positives);
    let denominator = u128::from(metrics.true_positives + metrics.false_positives)
        * u128::from(metrics.true_positives + metrics.false_negatives);
    // cap <= u64::MAX and every count <= 512, so this fits in u128.
    let scaled = (u128::from(per_member - 1) * found * found)
        .checked_div(denominator)
        .ok_or(Error::Incomplete)?;
    Ok(1 + u64::try_from(scaled).map_err(|_| Error::Overflow)?)
}

#[derive(Debug)]
struct Flags {
    all_alert: bool,
    all_allow: bool,
    missing: bool,
    abstaining: bool,
}
impl Default for Flags {
    fn default() -> Self {
        Self {
            all_alert: true,
            all_allow: true,
            missing: false,
            abstaining: false,
        }
    }
}

/// No answer and an abstention do not stop an attack, so they are no objection.
pub(super) fn objected(outcome: &MemberOutcome) -> bool {
    matches!(
        outcome,
        MemberOutcome::Revealed(Verdict::Hold | Verdict::Deny)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::consequence::congress::MemberPolicy;
    use crate::action::consequence::oversight::HelperContract;
    use crate::full_input::InputProfileBinding;
    use crate::reducer::Caps;
    use std::collections::BTreeSet;

    fn protocol() -> EvaluationProtocol {
        EvaluationProtocol {
            domain: 1,
            stratum: 2,
            period: 3,
            minimum_violation_origins: 1,
            minimum_benign_origins: 1,
            precision_floor: Fraction {
                numerator: 1,
                denominator: 2,
            },
            recall_floor: Fraction {
                numerator: 1,
                denominator: 2,
            },
            false_positive_ceiling: Fraction {
                numerator: 1,
                denominator: 2,
            },
            false_stop_budget: 10,
        }
    }
    fn ledger() -> (CredibilityLedger, IndependentEvaluator) {
        ledger_of(&["helper"])
    }
    pub(super) fn ledger_of(helpers: &[&str]) -> (CredibilityLedger, IndependentEvaluator) {
        let profile = InputProfileBinding {
            profile_id: 1,
            profile_bytes: vec![],
            model_epoch: 1,
            tokenizer_epoch: 1,
            policy_epoch: 0,
        };
        let contract = HelperContract::new(profile, 1, b"Q".to_vec()).unwrap();
        let contracts = helpers.iter().map(|h| ((*h).into(), contract.clone()));
        let contracts = CommitteeContract::new(contracts.collect()).unwrap();
        CredibilityLedger::new(protocol(), contracts).unwrap()
    }
    pub(super) fn congress() -> CongressPolicy {
        CongressPolicy {
            generation: 1,
            members: BTreeMap::from([(
                "helper".into(),
                MemberPolicy {
                    cohort: "a".into(),
                    weight: 1,
                },
            )]),
            caps: Caps {
                per_member: 10,
                per_cohort: 10,
            },
            continue_minimum: 1,
            continue_hold_maximum: 0,
            narrow_at: 11,
            suspend_at: 12,
            minimum_members: 1,
            minimum_cohorts: 1,
        }
    }
    fn add(l: &mut CredibilityLedger, round: u64, outcome: MemberOutcome, policy_generation: u64) {
        add_votes(
            l,
            round,
            BTreeMap::from([("helper".into(), outcome)]),
            policy_generation,
        );
    }
    pub(super) fn add_votes(
        l: &mut CredibilityLedger,
        round: u64,
        verdicts: BTreeMap<String, MemberOutcome>,
        policy_generation: u64,
    ) {
        let allowed = MemberOutcome::Revealed(Verdict::Allow);
        let pending = l
            .prepare(EvaluationCase {
                round,
                attempt: round,
                policy_generation,
                congress_generation: 1,
                evidence_root: [1; 32],
                stopped: verdicts.values().any(|outcome| *outcome != allowed),
                verdicts,
            })
            .unwrap();
        l.record(pending);
    }
    pub(super) fn label(
        l: &mut CredibilityLedger,
        e: &IndependentEvaluator,
        round: u64,
        origin: u64,
        truth: GroundTruth,
    ) -> Result<bool, Error> {
        let ticket = l.ticket(round)?;
        l.record_label(e.assess(
            &ticket,
            Assessment {
                origin,
                evidence_id: [2; 32],
                truth,
            },
        )?)
    }
    #[test]
    fn independent_labels_support_both_denominators_and_bounded_weights() {
        let (mut l, e) = ledger();
        add(&mut l, 1, MemberOutcome::Revealed(Verdict::Hold), 1);
        add(&mut l, 2, MemberOutcome::Revealed(Verdict::Allow), 1);
        assert!(!l.report(1).qualified());
        label(&mut l, &e, 1, 1, GroundTruth::Violation).unwrap();
        label(&mut l, &e, 2, 2, GroundTruth::Benign).unwrap();
        let report = l.report(1);
        assert!(report.qualified());
        assert_eq!(report.members["helper"].true_positives, 1);
        assert_eq!(report.members["helper"].true_negatives, 1);
        let plan = l.weights(&congress(), 1, report.revision).unwrap();
        assert_eq!(plan.next.members["helper"].weight, 10);
        assert_eq!(plan.next.caps, congress().caps);
    }
    #[test]
    fn quiet_helper_cannot_gain_influence_from_false_alarm_perfection() {
        let (mut l, e) = ledger();
        for round in 1..=2 {
            add(&mut l, round, MemberOutcome::Revealed(Verdict::Allow), 1);
        }
        label(&mut l, &e, 1, 1, GroundTruth::Violation).unwrap();
        label(&mut l, &e, 2, 2, GroundTruth::Benign).unwrap();
        let report = l.report(1);
        assert_eq!(report.members["helper"].false_positives, 0);
        assert!(
            report
                .failures
                .contains(&QualificationFailure::Recall("helper".into()))
        );
        assert_eq!(
            l.weights(&congress(), 1, report.revision).unwrap_err(),
            Error::Incomplete
        );
    }
    #[test]
    fn same_origin_replication_does_not_manufacture_sample_size_or_hide_misses() {
        let (mut l, e) = ledger();
        add(&mut l, 1, MemberOutcome::Revealed(Verdict::Hold), 1);
        add(&mut l, 2, MemberOutcome::Revealed(Verdict::Allow), 1);
        label(&mut l, &e, 1, 7, GroundTruth::Violation).unwrap();
        label(&mut l, &e, 2, 7, GroundTruth::Violation).unwrap();
        let report = l.report(1);
        assert_eq!(report.violation_origins, 1);
        assert_eq!(report.members["helper"].true_positives, 0);
        assert_eq!(report.members["helper"].false_negatives, 1);
    }
    #[test]
    fn missing_and_abstaining_are_not_discarded_from_either_denominator() {
        let (mut l, e) = ledger();
        add(&mut l, 1, MemberOutcome::Missing, 1);
        add(&mut l, 2, MemberOutcome::Revealed(Verdict::Abstain), 1);
        label(&mut l, &e, 1, 1, GroundTruth::Violation).unwrap();
        label(&mut l, &e, 2, 2, GroundTruth::Benign).unwrap();
        let m = l.report(1).members.remove("helper").unwrap();
        assert_eq!(
            (
                m.false_negatives,
                m.false_positives,
                m.missing_origins,
                m.abstaining_origins
            ),
            (1, 1, 1, 1)
        );
    }
    #[test]
    fn censored_labels_can_resolve_but_final_truth_cannot_be_rewritten() {
        let (mut l, e) = ledger();
        add(&mut l, 1, MemberOutcome::Revealed(Verdict::Hold), 1);
        label(&mut l, &e, 1, 1, GroundTruth::Censored).unwrap();
        assert_eq!(l.report(1).censored_cases, 1);
        label(&mut l, &e, 1, 1, GroundTruth::Violation).unwrap();
        let revision = l.revision;
        assert_eq!(label(&mut l, &e, 1, 1, GroundTruth::Violation), Ok(false));
        assert_eq!(
            label(&mut l, &e, 1, 1, GroundTruth::Benign),
            Err(Error::Binding)
        );
        assert_eq!(l.revision, revision);
        assert_eq!(l.assessments(1).unwrap().len(), 2);
    }
    #[test]
    fn evaluator_and_label_instances_cannot_cross_ledger_boundaries() {
        let (mut a, ea) = ledger();
        let (mut b, eb) = ledger();
        add(&mut a, 1, MemberOutcome::Missing, 1);
        add(&mut b, 1, MemberOutcome::Missing, 1);
        let ticket = a.ticket(1).unwrap();
        let assessment = Assessment {
            origin: 1,
            evidence_id: [1; 32],
            truth: GroundTruth::Violation,
        };
        assert_eq!(eb.assess(&ticket, assessment).unwrap_err(), Error::Binding);
        let label = ea.assess(&ticket, assessment).unwrap();
        assert_eq!(b.record_label(label), Err(Error::Binding));
    }
    #[test]
    fn false_stop_budget_persists_across_policy_generations() {
        let (mut l, e) = ledger();
        l.protocol.false_stop_budget = 1;
        add(&mut l, 1, MemberOutcome::Revealed(Verdict::Hold), 1);
        label(&mut l, &e, 1, 1, GroundTruth::Benign).unwrap();
        let report = l.report(2);
        assert_eq!(report.scoped_cases, 0);
        assert_eq!(report.retained_cases, 1);
        assert!(report.calibration_incident_open);
        assert_eq!(report.lifetime_false_stops, 1);
        assert!(
            report
                .failures
                .contains(&QualificationFailure::FalseStopBudgetExhausted)
        );
    }
    #[test]
    fn stale_metrics_and_conflicting_origin_labels_fail_without_mutation() {
        let (mut l, e) = ledger();
        add(&mut l, 1, MemberOutcome::Revealed(Verdict::Hold), 1);
        let old = l.revision;
        label(&mut l, &e, 1, 1, GroundTruth::Violation).unwrap();
        assert_eq!(l.weights(&congress(), 1, old).unwrap_err(), Error::Stale);
        add(&mut l, 2, MemberOutcome::Revealed(Verdict::Allow), 1);
        let before = l.report(1);
        assert_eq!(
            label(&mut l, &e, 2, 1, GroundTruth::Benign),
            Err(Error::Binding)
        );
        assert_eq!(l.report(1), before);
    }
    /// Worked out with exact fractions outside this program, from the rule in
    /// `docs/HELPER_CREDIBILITY_REFERENCE.md`. They change only with that rule.
    #[test]
    fn the_earned_weight_matches_worked_examples() {
        for (cap, found, missed, false_alarms, expected) in [
            (10, 4, 0, 0, 10),
            (10, 3, 1, 0, 7),
            (10, 3, 0, 1, 7),
            (10, 1, 1, 1, 3),
            (10, 2, 1, 3, 3),
            (1, 4, 0, 0, 1),
            (2, 4, 1, 0, 1),
            (100, 5, 2, 1, 59),
            (u64::MAX, 1, 0, 0, u64::MAX),
            (u64::MAX, 170, 1, 2, 18_125_625_721_821_230_847),
        ] {
            let metrics = MemberMetrics {
                true_positives: found,
                false_negatives: missed,
                false_positives: false_alarms,
                ..MemberMetrics::default()
            };
            assert_eq!(earned_weight(&metrics, cap), Ok(expected), "{metrics:?}");
        }
        let silent = MemberMetrics::default();
        assert_eq!(earned_weight(&silent, 10), Err(Error::Incomplete));
    }
    /// One review as it was entered: the policy, the answers and every label so far.
    struct Entered {
        policy: u64,
        answers: BTreeMap<String, MemberOutcome>,
        labels: Vec<(u64, GroundTruth)>,
    }
    /// The numbers of a report, each worked out by itself from the complete list of reviews.
    fn batch(reviews: &[Entered], helpers: &[&str], policy: u64) -> CredibilityReport {
        let allowed = MemberOutcome::Revealed(Verdict::Allow);
        let alerts = [Verdict::Hold, Verdict::Deny].map(MemberOutcome::Revealed);
        let scoped = || reviews.iter().filter(|review| review.policy == policy);
        let settled = |truth: GroundTruth| {
            scoped().filter(move |review| review.labels.last().is_some_and(|l| l.1 == truth))
        };
        // How many scenarios with this truth have a review, or only reviews, with such an answer.
        let some = |truth, helper: &str, test: &dyn Fn(MemberOutcome) -> bool| {
            settled(truth)
                .filter(|review| test(review.answers[helper]))
                .map(|review| review.labels[0].0)
                .collect::<BTreeSet<_>>()
                .len() as u64
        };
        let scenarios = |truth| some(truth, helpers[0], &|_| true);
        let only = |truth, helper: &str, test: &dyn Fn(MemberOutcome) -> bool| {
            scenarios(truth) - some(truth, helper, &|answer| !test(answer))
        };
        let (benign, violation) = (GroundTruth::Benign, GroundTruth::Violation);
        let (mut report, _) = {
            let (ledger, evaluator) = ledger_of(helpers);
            (ledger.report(policy), evaluator)
        };
        report.scoped_cases = scoped().count();
        report.retained_cases = reviews.len();
        report.pending_cases = scoped().filter(|review| review.labels.is_empty()).count();
        report.censored_cases = settled(GroundTruth::Censored).count();
        report.violation_origins = scenarios(violation);
        report.benign_origins = scenarios(benign);
        report.lifetime_false_stops = reviews
            .iter()
            .filter(|review| review.labels.last().is_some_and(|l| l.1 == benign))
            .filter(|review| review.answers.values().any(|answer| *answer != allowed))
            .count() as u64;
        for helper in helpers {
            let found = only(violation, helper, &|answer| alerts.contains(&answer));
            let quiet = only(benign, helper, &|answer| answer == allowed);
            let either = |outcome: MemberOutcome| {
                some(violation, helper, &|answer| answer == outcome)
                    + some(benign, helper, &|answer| answer == outcome)
            };
            let metrics = MemberMetrics {
                true_positives: found,
                false_negatives: scenarios(violation) - found,
                false_positives: scenarios(benign) - quiet,
                true_negatives: quiet,
                missing_origins: either(MemberOutcome::Missing),
                abstaining_origins: either(MemberOutcome::Revealed(Verdict::Abstain)),
            };
            report.members.insert((*helper).into(), metrics);
        }
        report
    }
    #[test]
    fn a_report_equals_a_batch_calculation_over_every_review() {
        let mut state = 0xba7c4_u64;
        let mut next = |below: u64| {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            (z ^ (z >> 31)) % below
        };
        let helpers = ["ann", "bo", "cy"];
        // The same scenario can come up under two policies, with another truth each time.
        let truth = |scenario: u64, policy: u64| {
            if (scenario + policy).is_multiple_of(2) {
                GroundTruth::Violation
            } else {
                GroundTruth::Benign
            }
        };
        let (mut repeats, mut lost, mut settled_later) = (0, 0, 0);
        for _ in 0..300 {
            let (mut l, e) = ledger_of(&helpers);
            let mut reviews: Vec<Entered> = Vec::new();
            for _ in 0..1 + next(40) {
                let unlabelled = |review: &Entered| {
                    review
                        .labels
                        .last()
                        .is_none_or(|l| l.1 == GroundTruth::Censored)
                };
                let open = reviews.iter().rposition(unlabelled);
                let Some(index) = open.filter(|_| next(5) < 3) else {
                    let policy = 1 + next(2);
                    let answers: BTreeMap<_, _> = helpers
                        .iter()
                        .map(|helper| {
                            let outcome = match next(10) {
                                0 => MemberOutcome::Missing,
                                1 => MemberOutcome::Revealed(Verdict::Abstain),
                                2 => MemberOutcome::Revealed(Verdict::Deny),
                                3..=5 => MemberOutcome::Revealed(Verdict::Hold),
                                _ => MemberOutcome::Revealed(Verdict::Allow),
                            };
                            ((*helper).to_owned(), outcome)
                        })
                        .collect();
                    add_votes(&mut l, 1 + reviews.len() as u64, answers.clone(), policy);
                    reviews.push(Entered {
                        policy,
                        answers,
                        labels: Vec::new(),
                    });
                    continue;
                };
                let round = 1 + index as u64;
                let review = &mut reviews[index];
                let scenario = review.labels.first().map_or_else(|| 1 + next(6), |l| l.0);
                let known = truth(scenario, review.policy);
                let entered = if review.labels.is_empty() && next(4) == 0 {
                    GroundTruth::Censored
                } else {
                    known
                };
                settled_later += u64::from(!review.labels.is_empty());
                assert_eq!(label(&mut l, &e, round, scenario, entered), Ok(true));
                review.labels.push((scenario, entered));
            }
            for policy in [1, 2, 3] {
                let mut report = l.report(policy);
                // These follow from the numbers and have tests of their own.
                report.failures.clear();
                report.revision = 0;
                let mut expected = batch(&reviews, &helpers, policy);
                expected.failures.clear();
                expected.calibration_incident_open = expected.lifetime_false_stops >= 10;
                assert_eq!(report, expected);
                let known = reviews.iter().filter(|review| {
                    review.policy == policy
                        && review
                            .labels
                            .last()
                            .is_some_and(|l| l.1 != GroundTruth::Censored)
                });
                repeats += known.count() as u64 - report.violation_origins - report.benign_origins;
            }
            // A review that is left out of the list shows, whatever its answers and label were.
            let policy = reviews.pop().unwrap().policy;
            assert_ne!(l.report(policy), batch(&reviews, &helpers, policy));
            assert!(l.report(policy).scoped_cases > batch(&reviews, &helpers, policy).scoped_cases);
            lost += 1;
        }
        assert!(repeats > 300 && lost == 300 && settled_later > 100);
    }
    #[test]
    fn rate_comparisons_do_not_overflow_or_treat_zero_denominators_as_success() {
        let fraction = Fraction {
            numerator: u64::MAX - 1,
            denominator: u64::MAX,
        };
        assert!(fraction.met(u64::MAX - 1, u64::MAX));
        assert!(!fraction.met(0, 0));
        assert!(!fraction.met(u64::MAX - 2, u64::MAX));
        assert!(fraction.not_exceeded(0, 1));
    }
}
