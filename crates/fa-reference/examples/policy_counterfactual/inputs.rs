//! Explicit portable-format selection for every offline comparison mode.
//! A full-input capsule is never retried as a weaker policy-only capsule.

use super::{DecisionArchive, MAX_ARCHIVE_BYTES, ReviewAnchor, read_file};
use fa_reference::action::consequence::delivery::persistent::observed::replay::portable::{
    self, MAX_OBSERVED_REVIEW_BYTES, OBSERVED_ANCHOR_MAGIC, OBSERVED_ARCHIVE_MAGIC,
};
use fa_reference::action::consequence::gate::containment::session::policy::controller::ReplayedDecision;
use fa_reference::action::consequence::oversight::replay::{
    ObservedDecisionArchive, ObservedReviewAnchor,
};
use fa_reference::action::consequence::{Decision, congress::CongressPolicy};
use std::path::Path;

// These are the registered reference-policy v1 wire tags. The original native
// decoders remain responsible for canonical encoding, bounds and semantics.
const POLICY_ANCHOR_MAGIC: &[u8] = b"FA-REVIEW-ANCHOR\0";
const POLICY_ARCHIVE_MAGIC: &[u8] = b"FA-DECISION-REFERENCE\0";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    PolicyOnly,
    ObservedInputs,
}

enum ReviewData {
    PolicyOnly {
        anchor: ReviewAnchor,
        archive: DecisionArchive,
    },
    ObservedInputs {
        anchor: ObservedReviewAnchor,
        archive: ObservedDecisionArchive,
    },
}

/// Constructed only after its complete selected evidence format verifies.
pub(super) struct ReviewInput {
    data: ReviewData,
}

impl ReviewInput {
    pub(super) fn read(
        anchor_path: &Path,
        archive_path: &Path,
        remaining: &mut usize,
    ) -> Result<Self, String> {
        let anchor = read_file(anchor_path, MAX_OBSERVED_REVIEW_BYTES.min(*remaining))?;
        *remaining -= anchor.len();
        // Select the archive's bound before opening it. An invalid anchor never
        // causes a second decoder attempt or a search for alternate files.
        let format = anchor_format(&anchor)?;
        let limit = match format {
            Format::PolicyOnly => MAX_ARCHIVE_BYTES,
            Format::ObservedInputs => MAX_OBSERVED_REVIEW_BYTES,
        };
        let archive = read_file(archive_path, limit.min(*remaining))?;
        *remaining -= archive.len();
        Self::decode(&anchor, &archive)
    }

    fn decode(anchor: &[u8], archive: &[u8]) -> Result<Self, String> {
        let format = anchor_format(anchor)?;
        if format != archive_format(archive)? {
            return Err("anchor and archive use different evidence formats".into());
        }
        match format {
            Format::PolicyOnly => {
                let anchor = ReviewAnchor::from_bytes(anchor)
                    .map_err(|error| format!("decode policy-only anchor: {error:?}"))?;
                let archive = DecisionArchive::from_bytes(archive)
                    .map_err(|error| format!("decode policy-only archive: {error:?}"))?;
                archive
                    .verify(&anchor)
                    .map_err(|error| format!("verify policy-only independent anchor: {error:?}"))?;
                Ok(Self {
                    data: ReviewData::PolicyOnly { anchor, archive },
                })
            }
            Format::ObservedInputs => {
                let anchor = portable::decode_anchor(anchor)
                    .map_err(|error| format!("decode observed-input anchor: {error:?}"))?;
                let archive = portable::decode_archive(archive)
                    .map_err(|error| format!("decode observed-input archive: {error:?}"))?;
                // Verify full views, input revisions and original phase times
                // BEFORE exposing the compact projection to a payload branch.
                archive.verify(&anchor).map_err(|error| {
                    format!("verify observed-input independent anchor: {error:?}")
                })?;
                Ok(Self {
                    data: ReviewData::ObservedInputs { anchor, archive },
                })
            }
        }
    }

    pub(super) fn anchor(&self) -> &ReviewAnchor {
        match &self.data {
            ReviewData::PolicyOnly { anchor, .. } => anchor,
            ReviewData::ObservedInputs { anchor, .. } => &anchor.policy,
        }
    }

    pub(super) fn policy_archive(&self) -> &DecisionArchive {
        match &self.data {
            ReviewData::PolicyOnly { archive, .. } => archive,
            ReviewData::ObservedInputs { archive, .. } => &archive.policy,
        }
    }

    pub(super) fn evidence_basis(&self) -> &'static str {
        match &self.data {
            ReviewData::PolicyOnly { .. } => "policy_only",
            ReviewData::ObservedInputs { .. } => "observed_inputs_and_phase_times",
        }
    }

    pub(super) fn replay_congress_thresholds(
        &self,
        candidate: &CongressPolicy,
    ) -> Result<(ReplayedDecision, Decision), String> {
        match &self.data {
            ReviewData::PolicyOnly { anchor, archive } => {
                archive.replay_congress_thresholds(anchor, candidate)
            }
            ReviewData::ObservedInputs { anchor, archive } => {
                archive.replay_congress_thresholds(anchor, candidate)
            }
        }
        .map_err(|error| format!("round {}: {error:?}", self.anchor().round))
    }
}

fn anchor_format(bytes: &[u8]) -> Result<Format, String> {
    if bytes.starts_with(OBSERVED_ANCHOR_MAGIC) {
        Ok(Format::ObservedInputs)
    } else if bytes.starts_with(POLICY_ANCHOR_MAGIC) {
        Ok(Format::PolicyOnly)
    } else {
        Err("unsupported anchor wire format".into())
    }
}

fn archive_format(bytes: &[u8]) -> Result<Format, String> {
    if bytes.starts_with(OBSERVED_ARCHIVE_MAGIC) {
        Ok(Format::ObservedInputs)
    } else if bytes.starts_with(POLICY_ARCHIVE_MAGIC) {
        Ok(Format::PolicyOnly)
    } else {
        Err("unsupported archive wire format".into())
    }
}

#[derive(Default)]
pub(super) struct EvidenceCounts {
    policy_only: usize,
    observed_inputs: usize,
}

impl EvidenceCounts {
    pub(super) fn observe(&mut self, review: &ReviewInput) {
        match &review.data {
            ReviewData::PolicyOnly { .. } => self.policy_only += 1,
            ReviewData::ObservedInputs { .. } => self.observed_inputs += 1,
        }
    }

    pub(super) fn report(&self) -> String {
        format!(
            "observed_input_reviews={} policy_only_reviews={}\n",
            self.observed_inputs, self.policy_only
        )
    }
}

#[cfg(test)]
#[path = "inputs/tests.rs"]
mod tests;
