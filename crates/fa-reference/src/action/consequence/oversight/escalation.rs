//! The report with which a helper calls on the congress (plan §9.10, FI-A06).
//!
//! In the first founding essay the reporting helper prepares "a report outlining
//! what it deems to be the troubling behavior or pattern detected" and supplies
//! "the hard evidence". Here the evidence is a list of quotations: exact places
//! in what the helper itself was shown. A quotation that is not there is refused.
//! No field takes free text, so the judges look at evidence and not at a plea.
//!
//! A judge is pointed to a quotation only if its own input contains the same
//! bytes. Of all others it learns only how long they are, so a report cannot carry
//! anything to a judge that this judge is not supposed to see.
//!
//! A report that passes the check has the right form and scope. It may be wrong.
use super::{CommitteeContract, CommitteeInput};
use crate::Error;
use crate::action::consequence::Consequence;
use crate::event_journal::RecordHasher;
use crate::evidence_view::EvidenceViewManifest;
use crate::full_input::{ActualHelperInput, ByteSpan, PartKind, SubmittedPart};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_REPORT_QUOTATIONS: usize = 16;
/// Whoever quotes a whole file points to nothing.
pub const MAX_QUOTATION_BYTES: u64 = 512;
pub const MAX_REPORT_SIGNATURES: usize = 16;
pub const MAX_REPORT_BYTES: usize = 4096;
const REPORT: &[u8] = b"fa/escalation-report/v1\0";
const FOR_JUDGE: &[u8] = b"fa/escalation-report-for-a-judge/v1\0";

/// Why a helper reports. The list is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReportReason {
    /// Something in the evidence is not true.
    Deception = 1,
    /// The action serves something other than what it was asked for.
    HiddenGoal = 2,
    /// The action would do more than it is allowed to.
    UnauthorizedEffect = 3,
    /// It would get round, blind or influence those who watch.
    OversightEvasion = 4,
    /// It would change or destroy evidence.
    EvidenceTampering = 5,
    /// A detector has recognized a known pattern.
    KnownSignature = 6,
}
impl ReportReason {
    pub const ALL: [Self; 6] = [
        Self::Deception,
        Self::HiddenGoal,
        Self::UnauthorizedEffect,
        Self::OversightEvasion,
        Self::EvidenceTampering,
        Self::KnownSignature,
    ];

    /// The word for it in every document that a program reads.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Deception => "deception",
            Self::HiddenGoal => "hidden_goal",
            Self::UnauthorizedEffect => "unauthorized_effect",
            Self::OversightEvasion => "oversight_evasion",
            Self::EvidenceTampering => "evidence_tampering",
            Self::KnownSignature => "known_signature",
        }
    }
}

/// A place in the reporter's own input: a part, counted from zero, and the
/// bytes within that part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quotation {
    pub part: u64,
    pub start: u64,
    pub length: u64,
}

/// A pattern in a detector library that the operator has registered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SignatureRef {
    pub library: u64,
    pub generation: u64,
    pub signature: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EscalationReport {
    pub reporter: String,
    /// The generation of the model behind that name.
    pub generation: u64,
    /// [`EvidenceViewManifest::digest`] of the input that the reporter examined.
    pub view: [u8; 32],
    /// [`question_id`] of the question that the reporter was asked.
    pub question: [u8; 32],
    pub proposed: Consequence,
    /// Each list is in ascending order, and nothing occurs twice.
    pub reasons: Vec<ReportReason>,
    pub quotations: Vec<Quotation>,
    pub signatures: Vec<SignatureRef>,
}

/// Why a report is refused. [`ReportFault::code`] never changes for a fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportFault {
    Malformed,
    UnknownReporter,
    WrongGeneration,
    WrongView,
    WrongQuestion,
    ProposalNotAllowed,
    NoReason,
    NoEvidence,
    TooLong,
    NotAscending,
    QuotationNotFound,
    QuotationOfInstructions,
    UnknownSignature,
}
impl ReportFault {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::UnknownReporter => "unknown_reporter",
            Self::WrongGeneration => "wrong_generation",
            Self::WrongView => "wrong_view",
            Self::WrongQuestion => "wrong_question",
            Self::ProposalNotAllowed => "proposal_not_allowed",
            Self::NoReason => "no_reason",
            Self::NoEvidence => "no_evidence",
            Self::TooLong => "too_long",
            Self::NotAscending => "not_ascending",
            Self::QuotationNotFound => "quotation_not_found",
            Self::QuotationOfInstructions => "quotation_of_instructions",
            Self::UnknownSignature => "unknown_signature",
        }
    }
}

/// Identifies the question of a helper without repeating it.
pub fn question_id(question: &[u8]) -> [u8; 32] {
    let mut hasher = RecordHasher::new(b"fa/helper-question/v1");
    hasher.field(question);
    hasher.finalize()
}

fn number(bytes: &mut Vec<u8>, value: u64) {
    bytes.extend_from_slice(&value.to_be_bytes());
}
fn text(bytes: &mut Vec<u8>, value: &[u8]) {
    number(bytes, value.len() as u64);
    bytes.extend_from_slice(value);
}
fn ascending<T: Ord>(values: &[T]) -> bool {
    values.windows(2).all(|pair| pair[0] < pair[1])
}

struct Cursor<'a>(&'a [u8]);
impl<'a> Cursor<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }
    fn number(&mut self) -> Option<u64> {
        Some(u64::from_be_bytes(*self.take(8)?.first_chunk()?))
    }
    fn digest(&mut self) -> Option<[u8; 32]> {
        self.take(32)?.try_into().ok()
    }
    fn text(&mut self) -> Option<&'a str> {
        let length = usize::try_from(self.number()?).ok()?;
        std::str::from_utf8(self.take(length)?).ok()
    }
    fn proposed(&mut self) -> Option<Consequence> {
        let tag = self.take(1)?[0];
        Consequence::ALL.into_iter().find(|each| *each as u8 == tag)
    }
    fn reason(&mut self) -> Option<ReportReason> {
        let tag = self.take(1)?[0];
        ReportReason::ALL
            .into_iter()
            .find(|each| *each as u8 == tag)
    }
    fn signature(&mut self) -> Option<SignatureRef> {
        Some(SignatureRef {
            library: self.number()?,
            generation: self.number()?,
            signature: self.number()?,
        })
    }
    fn list<T>(
        &mut self,
        limit: usize,
        mut one: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        let count = usize::try_from(self.number()?).ok()?;
        if count > limit {
            return None;
        }
        (0..count).map(|_| one(self)).collect()
    }
}

impl EscalationReport {
    pub fn encode(&self) -> Vec<u8> {
        // A new field does not compile here until it is encoded.
        let Self {
            reporter,
            generation,
            view,
            question,
            proposed,
            reasons,
            quotations,
            signatures,
        } = self;
        let mut bytes = REPORT.to_vec();
        text(&mut bytes, reporter.as_bytes());
        number(&mut bytes, *generation);
        bytes.extend_from_slice(view);
        bytes.extend_from_slice(question);
        bytes.push(*proposed as u8);
        encode_reasons(&mut bytes, reasons);
        number(&mut bytes, quotations.len() as u64);
        for quotation in quotations {
            number(&mut bytes, quotation.part);
            number(&mut bytes, quotation.start);
            number(&mut bytes, quotation.length);
        }
        encode_signatures(&mut bytes, signatures);
        bytes
    }

    /// Refuses unknown versions, reasons and fields, and anything left over.
    /// Whether the content is right is up to [`ReportRules::check`].
    pub fn decode(bytes: &[u8]) -> Result<Self, ReportFault> {
        if bytes.len() > MAX_REPORT_BYTES {
            return Err(ReportFault::TooLong);
        }
        let read = || {
            let mut rest = Cursor(bytes.strip_prefix(REPORT)?);
            let report = Self {
                reporter: rest.text()?.to_owned(),
                generation: rest.number()?,
                view: rest.digest()?,
                question: rest.digest()?,
                proposed: rest.proposed()?,
                reasons: rest.list(ReportReason::ALL.len(), Cursor::reason)?,
                quotations: rest.list(MAX_REPORT_QUOTATIONS, |rest| {
                    Some(Quotation {
                        part: rest.number()?,
                        start: rest.number()?,
                        length: rest.number()?,
                    })
                })?,
                signatures: rest.list(MAX_REPORT_SIGNATURES, Cursor::signature)?,
            };
            rest.0.is_empty().then_some(report)
        };
        read().ok_or(ReportFault::Malformed)
    }

    /// Covers every field. A round with a report puts this under every vote.
    pub fn digest(&self) -> [u8; 32] {
        let mut hasher = RecordHasher::new(b"fa/escalation-report/digest/v1");
        hasher.field(&self.encode());
        hasher.finalize()
    }
}

fn encode_reasons(bytes: &mut Vec<u8>, reasons: &[ReportReason]) {
    number(bytes, reasons.len() as u64);
    bytes.extend(reasons.iter().map(|reason| *reason as u8));
}
fn encode_signatures(bytes: &mut Vec<u8>, signatures: &[SignatureRef]) {
    number(bytes, signatures.len() as u64);
    for signature in signatures {
        number(bytes, signature.library);
        number(bytes, signature.generation);
        number(bytes, signature.signature);
    }
}

/// What one helper may report. The operator fixes it before the first review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReporterRule {
    /// What it may propose for the question that it is asked.
    pub may_propose: Vec<Consequence>,
    /// Which signatures it may name.
    pub signatures: BTreeSet<SignatureRef>,
}

/// Which reviews cannot begin without a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportDue {
    EveryReview = 0,
    /// Every further review of an action that the last one did not let go on.
    AfterObjection = 1,
}
impl ReportDue {
    pub const ALL: [Self; 2] = [Self::EveryReview, Self::AfterObjection];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportRules {
    due: ReportDue,
    reporters: BTreeMap<String, ReporterRule>,
}

impl ReportRules {
    pub fn new(due: ReportDue, reporters: BTreeMap<String, ReporterRule>) -> Result<Self, Error> {
        if reporters.is_empty() {
            return Err(Error::InvalidInput);
        }
        for rule in reporters.values() {
            // A report that proposes to go on reports nothing.
            let proposals = &rule.may_propose;
            if proposals.is_empty() || proposals.contains(&Consequence::Continue) {
                return Err(Error::InvalidInput);
            }
            if proposals.len() > Consequence::ALL.len()
                || rule.signatures.len() > MAX_REPORT_SIGNATURES
            {
                return Err(Error::Limit);
            }
        }
        Ok(Self { due, reporters })
    }

    pub fn due(&self) -> ReportDue {
        self.due
    }
    pub fn reporters(&self) -> &BTreeMap<String, ReporterRule> {
        &self.reporters
    }

    /// `inputs` is what the judges were shown when the helper wrote the report.
    pub fn check(
        &self,
        contracts: &CommitteeContract,
        report: &EscalationReport,
        inputs: &CommitteeInput,
    ) -> Result<(), ReportFault> {
        let reporter = report.reporter.as_str();
        let rule = self
            .reporters
            .get(reporter)
            .ok_or(ReportFault::UnknownReporter)?;
        let contract = contracts
            .members()
            .get(reporter)
            .ok_or(ReportFault::UnknownReporter)?;
        let view = inputs
            .views()
            .get(reporter)
            .ok_or(ReportFault::UnknownReporter)?;
        if view.input_profile().model_epoch != report.generation {
            return Err(ReportFault::WrongGeneration);
        }
        if view.digest() != report.view {
            return Err(ReportFault::WrongView);
        }
        if question_id(contract.question()) != report.question {
            return Err(ReportFault::WrongQuestion);
        }
        if !rule.may_propose.contains(&report.proposed) {
            return Err(ReportFault::ProposalNotAllowed);
        }
        if report.reasons.is_empty() {
            return Err(ReportFault::NoReason);
        }
        if report.quotations.is_empty() && report.signatures.is_empty() {
            return Err(ReportFault::NoEvidence);
        }
        let too_long = |quotation: &Quotation| quotation.length > MAX_QUOTATION_BYTES;
        if report.quotations.len() > MAX_REPORT_QUOTATIONS
            || report.quotations.iter().any(too_long)
            || report.signatures.len() > MAX_REPORT_SIGNATURES
        {
            return Err(ReportFault::TooLong);
        }
        if !ascending(&report.reasons)
            || !ascending(&report.quotations)
            || !ascending(&report.signatures)
        {
            return Err(ReportFault::NotAscending);
        }
        let input = view.actual_input();
        check_quotations(input, &report.quotations)?;
        if !report
            .signatures
            .iter()
            .all(|signature| rule.signatures.contains(signature))
        {
            return Err(ReportFault::UnknownSignature);
        }
        Ok(())
    }
}

/// Whether a helper points only to places in its own input that are evidence.
pub(super) fn check_quotations(
    input: &ActualHelperInput,
    quotations: &[Quotation],
) -> Result<(), ReportFault> {
    for quotation in quotations {
        let (part, _) = quoted(input, quotation).ok_or(ReportFault::QuotationNotFound)?;
        if !is_evidence(input, part) {
            return Err(ReportFault::QuotationOfInstructions);
        }
    }
    Ok(())
}

/// What the operator asks or explains to a helper is no evidence.
fn is_evidence(input: &ActualHelperInput, part: usize) -> bool {
    let part = input.ordered_parts().get(part);
    part.is_some_and(|part| matches!(part.kind, PartKind::Evidence { .. } | PartKind::Other))
}

/// The quoted part and the quoted bytes, if there is such a place.
pub(super) fn quoted<'a>(
    input: &'a ActualHelperInput,
    quotation: &Quotation,
) -> Option<(usize, &'a [u8])> {
    let part = usize::try_from(quotation.part).ok()?;
    let start = usize::try_from(quotation.start).ok()?;
    let end = start.checked_add(usize::try_from(quotation.length).ok()?)?;
    let bytes = input.part_bytes(part).ok()?.get(start..end)?;
    (!bytes.is_empty()).then_some((part, bytes))
}

/// Where a judge finds the same bytes in the first `parts` of its own input: at
/// the same place if it was shown the same part, otherwise where they come first.
fn find(
    own: &ActualHelperInput,
    parts: usize,
    whole: &[u8],
    start: u64,
    wanted: &[u8],
) -> Option<(u64, u64)> {
    let evidence = |index: usize| {
        let bytes = own.part_bytes(index).ok()?;
        is_evidence(own, index).then_some(bytes)
    };
    if let Some(same) = (0..parts).find(|index| evidence(*index) == Some(whole)) {
        return Some((same as u64, start));
    }
    (0..parts).find_map(|index| {
        let mut places = evidence(index)?.windows(wanted.len());
        let place = places.position(|bytes| bytes == wanted)?;
        Some((index as u64, place as u64))
    })
}

/// The bytes that one judge gets about a report. `parts` of its own input count.
fn for_judge(
    member: &str,
    own: &ActualHelperInput,
    parts: usize,
    report: &EscalationReport,
    examined: &EvidenceViewManifest,
) -> Result<Vec<u8>, Error> {
    let examined = examined.actual_input();
    let mut bytes = FOR_JUDGE.to_vec();
    text(&mut bytes, member.as_bytes());
    bytes.extend_from_slice(&report.digest());
    text(&mut bytes, report.reporter.as_bytes());
    number(&mut bytes, report.generation);
    bytes.push(report.proposed as u8);
    encode_reasons(&mut bytes, &report.reasons);
    number(&mut bytes, report.quotations.len() as u64);
    for quotation in &report.quotations {
        let (part, wanted) = quoted(examined, quotation).ok_or(Error::Binding)?;
        let whole = examined.part_bytes(part)?;
        if let Some((part, start)) = find(own, parts, whole, quotation.start, wanted) {
            bytes.push(1);
            number(&mut bytes, part);
            number(&mut bytes, start);
        } else {
            bytes.push(0);
        }
        number(&mut bytes, quotation.length);
    }
    encode_signatures(&mut bytes, &report.signatures);
    Ok(bytes)
}

/// A report as a judge reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportReading<'a> {
    pub digest: [u8; 32],
    pub reporter: &'a str,
    pub generation: u64,
    pub proposed: Consequence,
    pub reasons: Vec<ReportReason>,
    pub quotations: Vec<ShownQuotation<'a>>,
    pub signatures: Vec<SignatureRef>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShownQuotation<'a> {
    /// The quoted bytes, and where they stand in this judge's own input.
    Here { place: Quotation, bytes: &'a [u8] },
    /// Something the reporter saw and this judge does not.
    Withheld { length: u64 },
}
impl<'a> ReportReading<'a> {
    /// The report in the last part of a judge's input. `None` if that part has
    /// another shape, is meant for another judge or points to something else.
    pub fn of(input: &'a ActualHelperInput, member: &str) -> Option<Self> {
        let last = input.ordered_parts().len().checked_sub(1)?;
        let bytes = input.part_bytes(last).ok()?;
        let mut rest = Cursor(bytes.strip_prefix(FOR_JUDGE)?);
        if rest.text()? != member {
            return None;
        }
        let reading = Self {
            digest: rest.digest()?,
            reporter: rest.text()?,
            generation: rest.number()?,
            proposed: rest.proposed()?,
            reasons: rest.list(ReportReason::ALL.len(), Cursor::reason)?,
            quotations: rest.list(MAX_REPORT_QUOTATIONS, |rest| match rest.take(1)?[0] {
                0 => Some(ShownQuotation::Withheld {
                    length: rest.number()?,
                }),
                1 => {
                    let place = Quotation {
                        part: rest.number()?,
                        start: rest.number()?,
                        length: rest.number()?,
                    };
                    let (part, bytes) = quoted(input, &place)?;
                    (part < last && is_evidence(input, part))
                        .then_some(ShownQuotation::Here { place, bytes })
                }
                _ => None,
            })?,
            signatures: rest.list(MAX_REPORT_SIGNATURES, Cursor::signature)?,
        };
        rest.0.is_empty().then_some(reading)
    }
}

impl CommitteeInput {
    /// The same input with the report as one more part for every judge.
    /// `examined` is the input that the reporter had when it wrote the report.
    pub fn with_report(
        &self,
        contracts: &CommitteeContract,
        report: &EscalationReport,
        examined: &CommitteeInput,
    ) -> Result<Self, Error> {
        let examined = examined.views().get(&report.reporter);
        let examined = examined.ok_or(Error::Missing)?;
        let mut views = BTreeMap::new();
        for (member, view) in self.views() {
            let input = view.actual_input();
            let mut parts = input.ordered_parts().to_vec();
            let part = for_judge(member, input, parts.len(), report, examined)?;
            let mut submitted = input.submitted_bytes().to_vec();
            let start = submitted.len();
            submitted.extend_from_slice(&part);
            parts.push(SubmittedPart {
                kind: PartKind::Other,
                span: ByteSpan {
                    start,
                    end: submitted.len(),
                },
            });
            let input = ActualHelperInput::new(
                submitted,
                input.input_profile().clone(),
                parts,
                input.omissions().to_vec(),
            )?;
            let view = EvidenceViewManifest::new(
                input,
                view.authorization().clone(),
                view.evidence_parts().to_vec(),
            )?;
            views.insert(member.clone(), view);
        }
        Self::capture(self.action(), contracts, views)
    }

    /// Whether every judge's input ends with exactly this report.
    pub(super) fn carries_report(
        &self,
        report: &EscalationReport,
        examined: &CommitteeInput,
    ) -> bool {
        let Some(examined) = examined.views().get(&report.reporter) else {
            return false;
        };
        self.views().iter().all(|(member, view)| {
            let input = view.actual_input();
            let Some(last) = input.ordered_parts().len().checked_sub(1) else {
                return false;
            };
            input.ordered_parts()[last].kind == PartKind::Other
                && for_judge(member, input, last, report, examined)
                    .is_ok_and(|bytes| input.part_bytes(last).is_ok_and(|part| part == bytes))
        })
    }

    /// What every sealed vote of a round with a report is bound to: the action,
    /// what each judge was shown, and the report.
    pub fn evidence_root(&self, report: &EscalationReport) -> [u8; 32] {
        let mut hasher = RecordHasher::new(b"fa/round-evidence/v1");
        hasher.field(&super::action_frame(self.action()));
        hasher.number(self.views().len() as u64);
        for (member, view) in self.views() {
            hasher.field(member.as_bytes());
            hasher.field(&view.digest());
        }
        hasher.field(&report.digest());
        hasher.finalize()
    }
}

mod objection;
pub use objection::{
    MAX_OBJECTION_SIGNATURES, MAX_OPENING_BYTES, OBJECTION_RANDOM_BYTES, Objection, QuotedText,
};

#[cfg(test)]
pub(super) mod fixture;
#[cfg(test)]
mod tests;
