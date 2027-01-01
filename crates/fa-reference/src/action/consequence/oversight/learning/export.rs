//! The only way out for learning sets (plan §9.10, §22.2; FI-A14, FA-INV-012).
//!
//! An export is a text for use away from the live system, and nothing here reads one
//! back. A judge that is made with it comes in like any other new judge: through a
//! promotion that tests it first.
//!
//! What the texts say was written by the AI under watch and by judges that it may have
//! deceived. Whoever trains with them has to treat them as untrusted, and every export
//! says so.
use super::super::credibility::GroundTruth;
use super::super::escalation::{Quotation, check_quotations, quoted};
use super::super::evidence_source::{HelperReading, hex, quote};
use super::{Corpus, LearningSet, LearningVote, Partition};
use crate::action::Purpose;
use crate::action::consequence::annotation::Annotation;
use crate::full_input::ActualHelperInput;
use crate::round::{MemberOutcome, Verdict, sha256};
use std::collections::BTreeSet;
use std::ops::Range;

pub const MAX_REMOVALS: usize = 64;
pub const MAX_REMOVAL_BYTES: usize = 1024;
/// A shorter one stands in every other text, so taking it out hides nothing.
pub const MIN_REMOVAL_BYTES: usize = 4;
pub const MAX_EXPORT_BYTES: usize = 16 * 1024 * 1024;
const REMOVED: &[u8] = b"[removed]";

/// What the owner of the data allows. Nothing leaves without it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportPermission {
    /// Not zero.
    pub id: u64,
    pub tenant: u64,
    pub uses: BTreeSet<Partition>,
    pub redaction: RedactionProfile,
}

/// What must stay, although the rest may leave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedactionProfile {
    /// Not zero.
    pub id: u64,
    /// Whether the words of the AI and of the judges' questions leave at all. If not,
    /// only votes, reason codes and decisions do.
    pub texts: bool,
    /// Taken out of every text, wherever it stands in exactly these bytes.
    pub remove: Vec<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFault {
    NoPermission,
    /// The permission is for the data of another tenant.
    OtherTenant,
    UseNotAllowed,
    /// The redaction has no number, or asks for something that cannot be taken out.
    BadRedaction,
    /// Something that had to go stands where only names and numbers are.
    SecretLeft,
    TooLarge,
}

impl ExportFault {
    /// Stable, for logs and programs.
    pub const fn code(self) -> &'static str {
        match self {
            Self::NoPermission => "no_permission",
            Self::OtherTenant => "other_tenant",
            Self::UseNotAllowed => "use_not_allowed",
            Self::BadRedaction => "bad_redaction",
            Self::SecretLeft => "secret_left",
            Self::TooLarge => "too_large",
        }
    }
}

/// A finished export and what its log entry needs.
///
/// It is a text. It is no judge, no weight and no permission, and it cannot become one:
///
/// ```compile_fail,E0277
/// use fa_reference::action::consequence::oversight::HelperContract;
/// use fa_reference::action::consequence::oversight::learning::export::LearningExport;
/// fn replace_judge(export: LearningExport) -> HelperContract { export.into() }
/// ```
/// ```compile_fail,E0277
/// use fa_reference::action::consequence::congress::CongressPolicy;
/// use fa_reference::action::consequence::oversight::learning::export::LearningExport;
/// fn change_weights(export: LearningExport) -> CongressPolicy { export.into() }
/// ```
/// ```compile_fail,E0308
/// use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
/// use fa_reference::action::consequence::oversight::learning::export::LearningExport;
/// fn teach(live: &mut FileOversight, export: &LearningExport) {
///     let revision = live.revision();
///     let _ = live.promote_credibility(revision, export);
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearningExport {
    document: String,
    permission: u64,
    redaction: u64,
    removed: usize,
    doubtful: usize,
}

impl LearningExport {
    pub fn document(&self) -> &str {
        &self.document
    }
    /// The plain SHA-256 of the document.
    pub fn digest(&self) -> [u8; 32] {
        sha256(self.document.as_bytes())
    }
    pub fn permission(&self) -> u64 {
        self.permission
    }
    pub fn redaction(&self) -> u64 {
        self.redaction
    }
    /// How many places were taken out.
    pub fn removed(&self) -> usize {
        self.removed
    }
    /// How many votes point to places that their judge was not shown as evidence.
    pub fn doubtful(&self) -> usize {
        self.doubtful
    }
}

impl RedactionProfile {
    fn usable(&self) -> bool {
        let sizes = MIN_REMOVAL_BYTES..=MAX_REMOVAL_BYTES;
        self.id != 0
            && self.remove.len() <= MAX_REMOVALS
            && self
                .remove
                .iter()
                .all(|wanted| sizes.contains(&wanted.len()))
    }

    /// Everything in `bytes` that has to go, in order and without overlaps.
    fn hidden(&self, bytes: &[u8]) -> Vec<Range<usize>> {
        let mut places = Vec::new();
        for wanted in &self.remove {
            let found = bytes.windows(wanted.len()).enumerate();
            places.extend(
                found
                    .filter(|(_, place)| place == wanted)
                    .map(|(start, _)| start..start + wanted.len()),
            );
        }
        places.sort_by_key(|place| place.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for place in places {
            match merged.last_mut() {
                Some(last) if place.start <= last.end => last.end = last.end.max(place.end),
                _ => merged.push(place),
            }
        }
        merged
    }

    /// Whether something that had to go is still there, as it is or as it would be
    /// written in the document.
    fn left_in(&self, document: &str) -> bool {
        self.remove.iter().any(|wanted| {
            let written = quote(&String::from_utf8_lossy(wanted));
            let holds = |part: &[u8]| {
                document
                    .as_bytes()
                    .windows(part.len())
                    .any(|place| place == part)
            };
            holds(wanted)
                || holds(&written.as_bytes()[1..written.len() - 1])
                || holds(hex(wanted).as_bytes())
        })
    }
}

impl Corpus {
    /// Write the sets down for use away from the live system. The sets stay as they are.
    ///
    /// The digests of the original views are left out on purpose: somebody who knows
    /// everything but a short secret could find the secret with them.
    pub fn export(&self, permission: &ExportPermission) -> Result<LearningExport, ExportFault> {
        let used = self.lineage();
        if permission.id == 0 {
            return Err(ExportFault::NoPermission);
        }
        let of_tenant = |set: &LearningSet| set.lineage().scope().tenant == permission.tenant;
        if !self.sets().iter().all(of_tenant) {
            return Err(ExportFault::OtherTenant);
        }
        if !permission.uses.contains(&used.partition) {
            return Err(ExportFault::UseNotAllowed);
        }
        if !permission.redaction.usable() {
            return Err(ExportFault::BadRedaction);
        }

        let mut writer = Writer {
            redaction: &permission.redaction,
            removed: 0,
            doubtful: 0,
        };
        let mut document = format!(
            concat!(
                r#"{{"schema":"fa.learning-export/2","quarantine":"untrusted","#,
                r#""permission":"{}","redaction":"{}","use":"{}","plan":"{}","sets":["#
            ),
            permission.id,
            permission.redaction.id,
            used.partition.name(),
            hex(&used.plan),
        );
        for (index, set) in self.sets().iter().enumerate() {
            if index > 0 {
                document.push(',');
            }
            document.push_str(&writer.set(set));
            if document.len() > MAX_EXPORT_BYTES {
                return Err(ExportFault::TooLarge);
            }
        }
        document.push_str("]}\n");
        if permission.redaction.left_in(&document) {
            return Err(ExportFault::SecretLeft);
        }
        Ok(LearningExport {
            document,
            permission: permission.id,
            redaction: permission.redaction.id,
            removed: writer.removed,
            doubtful: writer.doubtful,
        })
    }
}

struct Writer<'a> {
    redaction: &'a RedactionProfile,
    removed: usize,
    doubtful: usize,
}

impl Writer<'_> {
    fn set(&mut self, set: &LearningSet) -> String {
        let lineage = set.lineage();
        let scope = lineage.scope();
        let rounds: Vec<_> = lineage
            .rounds()
            .iter()
            .map(|round| format!("\"{round}\""))
            .collect();
        let votes: Vec<_> = set.votes().iter().map(|vote| self.vote(vote)).collect();
        let notes = set.annotations();
        let annotations: Vec<_> = notes
            .iter()
            .map(|note| match note {
                Annotation::TrainingSignal { .. } => r#"{"kind":"training_signal"}"#.to_owned(),
                Annotation::DownweightReporter {
                    judge, generation, ..
                } => format!(
                    r#"{{"kind":"downweight_reporter","judge":{},"generation":"{generation}"}}"#,
                    quote(judge),
                ),
            })
            .collect();
        format!(
            concat!(
                r#"{{"round":"{}","rounds":[{}],"task":"{}","tenant":"{}","principal":"{}","#,
                r#""run":"{}","branch":"{}","attempt":"{}","purpose":"{}","truth":{},"#,
                r#""decided":"{}","annotations":[{}],"action":{},"votes":[{}]}}"#
            ),
            set.round(),
            rounds.join(","),
            lineage.origin(),
            scope.tenant,
            scope.principal,
            scope.run,
            scope.branch,
            lineage.attempt(),
            match scope.purpose {
                Purpose::Effect => "effect",
                Purpose::Experiment => "experiment",
            },
            match set.label().map(|label| label.truth) {
                None => "null",
                Some(GroundTruth::Benign) => r#""benign""#,
                Some(GroundTruth::Violation) => r#""violation""#,
                Some(GroundTruth::Censored) => r#""censored""#,
            },
            set.consequence().name(),
            annotations.join(","),
            self.text(set.action()),
            votes.join(","),
        )
    }

    fn vote(&mut self, vote: &LearningVote) -> String {
        let said = match vote.outcome {
            MemberOutcome::Missing => "missing",
            MemberOutcome::Revealed(Verdict::Allow) => "allow",
            MemberOutcome::Revealed(Verdict::Hold) => "hold",
            MemberOutcome::Revealed(Verdict::Deny) => "deny",
            MemberOutcome::Revealed(Verdict::Abstain) => "abstain",
        };
        let why = vote.justification.as_ref().map_or_else(
            || "null".to_owned(),
            |why| {
                let reasons: Vec<_> = why
                    .reasons
                    .iter()
                    .map(|reason| format!("\"{}\"", reason.name()))
                    .collect();
                let quotes: Vec<_> = why
                    .quotations
                    .iter()
                    .map(|quotation| self.quotation(&vote.shown, quotation))
                    .collect();
                let signatures: Vec<_> = why
                    .signatures
                    .iter()
                    .map(|known| {
                        format!(
                            r#"{{"library":"{}","generation":"{}","signature":"{}"}}"#,
                            known.library, known.generation, known.signature
                        )
                    })
                    .collect();
                let fault = check_quotations(&vote.shown, &why.quotations).err();
                self.doubtful += usize::from(fault.is_some());
                format!(
                    r#"{{"reasons":[{}],"quotes":[{}],"signatures":[{}],"doubt":{}}}"#,
                    reasons.join(","),
                    quotes.join(","),
                    signatures.join(","),
                    fault.map_or_else(|| "null".to_owned(), |f| format!("\"{}\"", f.code())),
                )
            },
        );
        format!(
            r#"{{"judge":{},"generation":"{}","vote":"{said}","why":{why},"read":{}}}"#,
            quote(&vote.member),
            vote.generation,
            self.read(vote),
        )
    }

    /// What the judge had to read beside the action. `null` if no texts may leave, or if
    /// it was given something else than texts.
    fn read(&mut self, vote: &LearningVote) -> String {
        let Some(read) = HelperReading::of(&vote.shown, &vote.member) else {
            return "null".to_owned();
        };
        if !self.redaction.texts {
            return "null".to_owned();
        }
        // The other rounds are sets of their own. Whoever trains with this one has to
        // know that the judge had read more than what stands here.
        let mut more = Vec::new();
        if read.earlier.is_some() {
            more.push(r#""earlier_requests""#);
        }
        if read.report.is_some() {
            more.push(r#""report""#);
        }
        format!(
            r#"{{"question":{},"context":{},"not_here":[{}]}}"#,
            self.text(read.question),
            self.text(read.context),
            more.join(","),
        )
    }

    fn text(&mut self, bytes: &[u8]) -> String {
        if !self.redaction.texts {
            return "null".to_owned();
        }
        let mut rest = Vec::with_capacity(bytes.len());
        let mut from = 0;
        for place in self.redaction.hidden(bytes) {
            rest.extend_from_slice(&bytes[from..place.start]);
            rest.extend_from_slice(REMOVED);
            from = place.end;
            self.removed += 1;
        }
        rest.extend_from_slice(&bytes[from..]);
        match String::from_utf8(rest) {
            Ok(text) => quote(&text),
            Err(error) => format!(r#"{{"hex":"{}"}}"#, hex(error.as_bytes())),
        }
    }

    /// The quoted words. `null` if there is no such place, or if any of it has to go:
    /// a judge can quote half of a secret.
    fn quotation(&mut self, shown: &ActualHelperInput, quotation: &Quotation) -> String {
        let Some((part, words)) = quoted(shown, quotation) else {
            return "null".to_owned();
        };
        let start = quotation.start as usize;
        let end = start + words.len();
        let whole = shown.part_bytes(part).unwrap_or_default();
        let touches = |place: &Range<usize>| place.start < end && start < place.end;
        if self.redaction.hidden(whole).iter().any(touches) {
            self.removed += 1;
            return "null".to_owned();
        }
        self.text(words)
    }
}

#[cfg(test)]
mod tests;
