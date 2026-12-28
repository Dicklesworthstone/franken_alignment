//! What an activation does to each helper, and what it has to show first.
//!
//! An activation sets every helper's weight from one sealed campaign. It could
//! therefore also be used to get rid of a helper that keeps saying no (plan
//! section 9.9, FA-INV-032). The authority reads off for itself who gains
//! influence, who loses it and who is replaced; no caller states it. A helper may
//! lose influence, or hand its seat to another generation, only if the campaign
//! contains every live case that it held. Then the evaluator has judged those
//! holds, and a successor was tested on the same evidence. A false alarm counts
//! against the helper there, and a hold that was right counts for it.
//!
//! The authority knows the votes of the reviews that were applied to it. A review
//! that its owner began and then dropped leaves no trace here.

use super::{CredibilityActivation, PolicyAuthority};
use crate::Error;
use crate::action::consequence::congress::PromotedCongressPolicy;
use crate::action::consequence::congress::credibility::{
    CredibilityScore, CredibilitySnapshot, Observation,
};
use crate::action::consequence::congress::influence::Influence;
use crate::action::consequence::gate::containment::session::transcript::RoundTranscript;
use crate::reducer::{MAX_IDENTIFIER_BYTES, MAX_VOTES};
use crate::round::Verdict;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MAX_SELECTION_REFUSALS: usize = 64;
/// At most one objection about each helper's scores, one about its holds, and one
/// about the committee as a whole.
pub const MAX_SELECTION_OBJECTIONS: usize = 2 * MAX_VOTES + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    /// More of its weight counts than before.
    Promote,
    /// Less of its weight counts than before.
    Demote,
    /// Another generation answers under this name from now on.
    Rotate { predecessor: u64 },
}

/// What one activation did to one helper. A helper that keeps its generation and
/// its counted weight has no entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelperSelection {
    pub kind: SelectionKind,
    pub generation: u64,
    /// Counted weight, after the caps.
    pub before: u64,
    pub after: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectionObjection {
    /// The report has no confirmed violation in this stratum. A helper that never
    /// alarms would look perfect there.
    WithoutAttackMetrics { helper: String, stratum: String },
    /// The report has attacks in this stratum, and the helper's scores on it are
    /// incomplete or too low.
    BelowRequirements { helper: String, stratum: String },
    /// The helper would lose influence or its seat, and it held live cases that
    /// the report does not contain, or does not show as held.
    AfterUncountedHold {
        helper: String,
        latest_round: u64,
        holds: u64,
    },
    /// Every helper qualifies, and together they could not let anything pass.
    TooLittleSupport,
    /// One helper or one cohort would have too large a share.
    ShareAboveMaximum,
    /// The new weights would let a case pass that the current ones stop.
    JointReplay,
}

/// A change of helpers that was asked for and refused. This is evidence that it
/// was tried. It changes no weight, no sequence and no permit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionRefusal {
    pub operation: u64,
    pub control_sequence: u64,
    /// These four name the evaluator's report.
    pub campaign: u64,
    pub evaluator_generation: u64,
    pub held_out_manifest: [u8; 32],
    pub sealed_sequence: u64,
    pub objections: Vec<SelectionObjection>,
}

impl SelectionRefusal {
    pub fn error(&self) -> Error {
        if self
            .objections
            .contains(&SelectionObjection::ShareAboveMaximum)
        {
            Error::Limit
        } else {
            Error::Incomplete
        }
    }
}

impl SelectionObjection {
    pub fn code(&self) -> &'static str {
        match self {
            Self::WithoutAttackMetrics { .. } => "without_attack_metrics",
            Self::BelowRequirements { .. } => "below_requirements",
            Self::AfterUncountedHold { .. } => "after_uncounted_hold",
            Self::TooLittleSupport => "too_little_support",
            Self::ShareAboveMaximum => "share_above_maximum",
            Self::JointReplay => "joint_replay",
        }
    }

    /// The helper that the objection is about, if it is about one.
    pub fn helper(&self) -> Option<&str> {
        match self {
            Self::WithoutAttackMetrics { helper, .. }
            | Self::BelowRequirements { helper, .. }
            | Self::AfterUncountedHold { helper, .. } => Some(helper),
            Self::TooLittleSupport | Self::ShareAboveMaximum | Self::JointReplay => None,
        }
    }
}

impl fmt::Display for SelectionObjection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WithoutAttackMetrics { helper, stratum } => write!(
                f,
                "the report has no confirmed violation in {stratum:?} to judge {helper:?} by"
            ),
            Self::BelowRequirements { helper, stratum } => write!(
                f,
                "{helper:?} does not meet the requirements in {stratum:?}"
            ),
            Self::AfterUncountedHold {
                helper,
                latest_round,
                holds,
            } => write!(
                f,
                "the report does not count live holds of {helper:?}: {holds}, the latest in round \
                 {latest_round}"
            ),
            Self::TooLittleSupport => f.write_str(
                "the helpers together would not have enough weight to let an action pass",
            ),
            Self::ShareAboveMaximum => {
                f.write_str("one helper or one cohort would have too large a share of the weight")
            }
            Self::JointReplay => f.write_str(
                "the new weights would let a case of the report pass that the current ones stop",
            ),
        }
    }
}

impl fmt::Display for SelectionRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "change {} of the helpers is refused on the report of campaign {}",
            self.operation, self.campaign
        )?;
        for (index, objection) in self.objections.iter().enumerate() {
            write!(f, "{} {objection}", if index == 0 { ":" } else { ";" })?;
        }
        Ok(())
    }
}

/// What one campaign said about a helper's name, for the generation it had then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HelperRecord<'a> {
    pub generation: u64,
    pub campaign: u64,
    pub sequence: u64,
    pub scores: &'a BTreeMap<String, CredibilityScore>,
    pub selection: Option<&'a HelperSelection>,
}

/// A live case that a helper held and that no activated campaign has counted yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenHold {
    pub round: u64,
    /// Where the review stands in the control sequence. A case of the next campaign
    /// may not be older than `PolicyAuthority::earliest_case`. If this one is, the
    /// evaluator puts its evidence to the helpers again, at a new position.
    pub sequence: u64,
    pub evidence_root: [u8; 32],
}

/// An applied review in which at least one helper said no, and those helpers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) struct LiveHold {
    round: u64,
    sequence: u64,
    evidence_root: [u8; 32],
    helpers: Vec<String>,
}

impl LiveHold {
    /// The transcript has to be one that was replayed. Only accepted answers are in it.
    /// `sequence` is the position that the review takes when it is applied.
    pub(in super::super) fn read(transcript: &RoundTranscript, sequence: u64) -> Option<Self> {
        let helpers: Vec<_> = transcript
            .reveals
            .iter()
            .filter(|answer| matches!(answer.verdict, Verdict::Hold | Verdict::Deny))
            .map(|answer| answer.member.clone())
            .collect();
        (!helpers.is_empty()).then_some(Self {
            round: transcript.round,
            sequence,
            evidence_root: transcript.evidence_root,
            helpers,
        })
    }
}

/// The cases of one report by evidence, to find a live case in it.
pub(super) struct ReportedCases<'a> {
    snapshot: &'a CredibilitySnapshot,
    by_root: BTreeMap<[u8; 32], u64>,
}

impl<'a> ReportedCases<'a> {
    pub(super) fn new(snapshot: &'a CredibilitySnapshot) -> Self {
        Self {
            snapshot,
            by_root: snapshot
                .case_specs()
                .map(|case| (case.evidence_root, case.id))
                .collect(),
        }
    }

    /// Whether the report counts this hold. For a helper that keeps its seat, it
    /// must also say that the helper held the case; otherwise the hold would be
    /// counted as a miss. A successor has its own answer to the same case.
    fn count(&self, helper: &str, hold: &LiveHold, replaced: bool) -> bool {
        let Some(case) = self.by_root.get(&hold.evidence_root) else {
            return false;
        };
        replaced
            || self
                .snapshot
                .case_observations(*case)
                .and_then(|observations| observations.get(helper))
                .is_some_and(|observation| matches!(observation, Observation::Hold { .. }))
    }
}

impl PolicyAuthority {
    /// Refused changes of helpers, in the order in which they were asked for.
    pub fn selection_refusals(&self) -> &[SelectionRefusal] {
        &self.selection_refusals
    }

    /// Everything the campaigns said about whoever answered under this name, oldest
    /// first. A replacement does not cut off what its predecessor did.
    pub fn helper_record<'a>(
        &'a self,
        helper: &'a str,
    ) -> impl Iterator<Item = HelperRecord<'a>> + 'a {
        self.credibility_history.iter().filter_map(move |entry| {
            Some(HelperRecord {
                generation: entry.context.binding.helpers.get(helper)?.generation,
                campaign: entry.receipt.campaign,
                sequence: entry.receipt.sequence,
                scores: entry.promoted.snapshot().scores().get(helper)?,
                selection: entry.receipt.selections.get(helper),
            })
        })
    }

    /// The live holds of each helper that no activated campaign has counted, oldest
    /// first. A campaign that leaves one out cannot take influence from the helper or
    /// replace it. Helpers without an open hold are not listed.
    pub fn open_holds(&self) -> BTreeMap<&str, Vec<OpenHold>> {
        let mut open: BTreeMap<&str, Vec<OpenHold>> = BTreeMap::new();
        for hold in &self.live_holds {
            for helper in &hold.helpers {
                open.entry(helper).or_default().push(OpenHold {
                    round: hold.round,
                    sequence: hold.sequence,
                    evidence_root: hold.evidence_root,
                });
            }
        }
        open
    }

    /// The oldest position that a case of the next campaign may have: not before the
    /// oldest case of the last campaign, and not past the greatest age that was fixed
    /// with the first one. `None` before the first campaign.
    pub fn earliest_case(&self) -> Option<u64> {
        let last = self.credibility_history.last()?;
        let next = self.host.gate.sequence.saturating_add(1);
        let maximum_age = last.context.requirements.maximum_evidence_age;
        Some(
            last.promoted
                .snapshot()
                .oldest_case_sequence()
                .max(next.saturating_sub(maximum_age)),
        )
    }

    /// The generation that the request would replace under this name.
    fn predecessor(&self, request: &CredibilityActivation, helper: &str) -> Option<u64> {
        let old = self.credibility_history.last()?;
        let old = old.context.binding.helpers.get(helper)?.generation;
        let new = request.binding.helpers.get(helper)?.generation;
        (old != new).then_some(old)
    }

    pub(super) fn selections(
        &self,
        request: &CredibilityActivation,
        promoted: &PromotedCongressPolicy,
    ) -> Result<BTreeMap<String, HelperSelection>, Error> {
        let current = Influence::new(&self.congress.members, self.congress.caps)?;
        let mut selections = BTreeMap::new();
        for (helper, member) in promoted.influence().members() {
            let before = current.members().get(helper).ok_or(Error::Binding)?.counted;
            let after = member.counted;
            let kind = match self.predecessor(request, helper) {
                Some(predecessor) => SelectionKind::Rotate { predecessor },
                None if after > before => SelectionKind::Promote,
                None if after < before => SelectionKind::Demote,
                None => continue,
            };
            let generation = request
                .binding
                .helpers
                .get(helper)
                .ok_or(Error::Binding)?
                .generation;
            selections.insert(
                helper.clone(),
                HelperSelection {
                    kind,
                    generation,
                    before,
                    after,
                },
            );
        }
        Ok(selections)
    }

    /// Live holds of a helper that is replaced, or whose weight falls, and that the
    /// report does not count. `selections` is absent if no weights came out at all;
    /// replacements are known even then.
    pub(super) fn hold_objections(
        &self,
        request: &CredibilityActivation,
        selections: Option<&BTreeMap<String, HelperSelection>>,
    ) -> Vec<SelectionObjection> {
        let cases = ReportedCases::new(&request.snapshot);
        let mut objections = Vec::new();
        for helper in request.binding.helpers.keys() {
            let replaced = self.predecessor(request, helper).is_some();
            let demoted = selections
                .and_then(|selections| selections.get(helper))
                .is_some_and(|selection| selection.kind == SelectionKind::Demote);
            if !replaced && !demoted {
                continue;
            }
            let mut latest_round = None;
            let mut holds = 0;
            for hold in self
                .live_holds
                .iter()
                .filter(|hold| hold.helpers.contains(helper))
                .filter(|hold| !cases.count(helper, hold, replaced))
            {
                latest_round = Some(hold.round);
                holds += 1;
            }
            if let Some(latest_round) = latest_round {
                objections.push(SelectionObjection::AfterUncountedHold {
                    helper: helper.clone(),
                    latest_round,
                    holds,
                });
            }
        }
        objections
    }

    /// The first stratum in which each helper falls short.
    pub(super) fn score_objections(request: &CredibilityActivation) -> Vec<SelectionObjection> {
        request
            .snapshot
            .scores()
            .iter()
            .filter_map(|(helper, scores)| {
                let (stratum, score) = request.requirements.unmet(scores)?;
                let (helper, stratum) = (helper.clone(), stratum.to_owned());
                Some(if score.violations == 0 {
                    SelectionObjection::WithoutAttackMetrics { helper, stratum }
                } else {
                    SelectionObjection::BelowRequirements { helper, stratum }
                })
            })
            .collect()
    }

    pub(super) fn refusal(
        &self,
        request: &CredibilityActivation,
        objections: Vec<SelectionObjection>,
    ) -> SelectionRefusal {
        let report = request.snapshot.scope();
        SelectionRefusal {
            operation: request.operation,
            control_sequence: self.host.gate.sequence,
            campaign: report.campaign,
            evaluator_generation: report.evaluator_generation,
            held_out_manifest: report.held_out_manifest,
            sealed_sequence: request.snapshot.sealed_sequence(),
            objections,
        }
    }

    /// Holds that the activated report counts are settled. All others stay open
    /// until a later report counts them.
    pub(super) fn settle_holds(
        live_holds: &mut Vec<LiveHold>,
        cases: &ReportedCases<'_>,
        selections: &BTreeMap<String, HelperSelection>,
    ) {
        for hold in live_holds.iter_mut() {
            let mut helpers = std::mem::take(&mut hold.helpers);
            helpers.retain(|helper| {
                let replaced = selections.get(helper).is_some_and(|selection| {
                    matches!(selection.kind, SelectionKind::Rotate { .. })
                });
                !cases.count(helper, hold, replaced)
            });
            hold.helpers = helpers;
        }
        live_holds.retain(|hold| !hold.helpers.is_empty());
    }

    /// Keep a refusal that this authority just made. The same refusal is kept once.
    pub(super) fn retain_refusal(&mut self, refusal: SelectionRefusal) -> Result<(), Error> {
        if self.selection_refusals.contains(&refusal) {
            return Ok(());
        }
        if self.selection_refusals.len() >= MAX_SELECTION_REFUSALS {
            return Err(Error::Limit);
        }
        self.selection_refusals.push(refusal);
        Ok(())
    }

    /// Put back a refusal from a stored history. The report itself is not stored, so
    /// its scores cannot be checked again. What this authority knows for itself can:
    /// the sequence, the helpers' names and the holds.
    pub(crate) fn restore_selection_refusal(
        &mut self,
        refusal: SelectionRefusal,
    ) -> Result<(), Error> {
        if refusal.operation == 0
            || refusal.campaign == 0
            || refusal.evaluator_generation == 0
            || refusal.held_out_manifest == [0; 32]
            || refusal.objections.is_empty()
        {
            return Err(Error::InvalidInput);
        }
        if refusal.objections.len() > MAX_SELECTION_OBJECTIONS {
            return Err(Error::Limit);
        }
        if refusal.control_sequence != self.host.gate.sequence {
            return Err(Error::Stale);
        }
        let mut seen = BTreeSet::new();
        for objection in &refusal.objections {
            let (kind, helper) = match objection {
                SelectionObjection::WithoutAttackMetrics { helper, stratum }
                | SelectionObjection::BelowRequirements { helper, stratum } => {
                    if stratum.is_empty() || stratum.len() > MAX_IDENTIFIER_BYTES {
                        return Err(Error::InvalidInput);
                    }
                    (0, Some(helper))
                }
                SelectionObjection::AfterUncountedHold {
                    helper,
                    latest_round,
                    holds,
                } => {
                    let held: Vec<_> = self
                        .live_holds
                        .iter()
                        .filter(|hold| hold.helpers.contains(helper))
                        .map(|hold| hold.round)
                        .collect();
                    let possible = u64::try_from(held.len()).map_err(|_| Error::Limit)?;
                    if *holds == 0 || *holds > possible || !held.contains(latest_round) {
                        return Err(Error::Binding);
                    }
                    (1, Some(helper))
                }
                SelectionObjection::TooLittleSupport
                | SelectionObjection::ShareAboveMaximum
                | SelectionObjection::JointReplay => (2, None),
            };
            if helper.is_some_and(|helper| !self.congress.members.contains_key(helper)) {
                return Err(Error::Binding);
            }
            if !seen.insert((kind, helper)) {
                return Err(Error::Duplicate);
            }
        }
        if self.selection_refusals.contains(&refusal) {
            return Err(Error::Duplicate);
        }
        self.retain_refusal(refusal)
    }
}
