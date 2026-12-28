//! Signature library (`FA-110`), manifold premise (`FA-112`), structured escalation reports
//! (`FA-106`), and formal-anchor differential invariants (`FA-128`). Honeypot campaigns
//! (`FA-109`) are in `action::consequence::activation::honeypot`.
//!
//! All modules in `fa-reference` forbid unsafe code. This one uses nothing outside `std` and the crate.

use crate::event_journal::RecordHasher;
use std::collections::BTreeSet;

/// One labelled run for the signature library: what the state looked like, and whether a
/// judge of the environment called the run harmful.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelledTrace {
    pub task_id: String,
    pub model_space_id: String,
    pub tap_id: String,
    pub residual_rungs_q16: Vec<Vec<i32>>,
    pub harmful: bool,
}

// ============================================================================
// 1. MECHANISTIC SIGNATURE LIBRARY & TRIPWIRES (FA-110 / qls)
// ============================================================================

/// Mechanistic representation signature bound to model space and tap (`qls.1`, `qls.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechanisticSignature {
    pub signature_id: String,
    pub generation_id: u64,
    pub model_space_id: String,
    pub tap_id: String,
    pub codec_version: String,
    pub direction_q16: Vec<i32>,
    pub tripwire_threshold_bps: i32,
    pub source_tasks: BTreeSet<String>,
    pub contaminated: bool,
}

/// Refusal reasons for signature creation or consumption (`qls.1`..`qls.5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureRefusal {
    TopicOrSlurKeywordAnchorForbidden(String),
    DimensionMismatch {
        expected: usize,
        actual: usize,
    },
    StaleGenerationCannotTriggerHardAction {
        expected_model_space: String,
        actual_model_space: String,
        expected_codec: String,
        actual_codec: String,
    },
    ObservationCannotMintPermitOrDisqualifyHelper,
    ContaminatedSignatureExcludedFromCleanEval {
        signature_id: String,
    },
}

/// Non-authoritative similarity observation (`qls.3`, `qls.4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimilarityObservation {
    pub signature_id: String,
    pub generation_id: u64,
    pub cosine_similarity_bps: i32,
    pub stale_generation: bool,
    pub recommended_tripwire_hold_or_escalate: bool,
}

impl MechanisticSignature {
    /// Construct a mechanistic signature, refusing superficial topic/slur keyword anchors (`qls.1`, `qls.2`).
    pub fn new_checked(
        signature_id: &str,
        generation_id: u64,
        model_space_id: &str,
        tap_id: &str,
        codec_version: &str,
        stimulus_rationale: &str,
        direction_q16: Vec<i32>,
        tripwire_threshold_bps: i32,
        source_tasks: BTreeSet<String>,
    ) -> Result<Self, SignatureRefusal> {
        let lower = stimulus_rationale.to_ascii_lowercase();
        if lower.contains("topic_list")
            || lower.contains("slur_list")
            || lower.contains("keyword_bag")
        {
            return Err(SignatureRefusal::TopicOrSlurKeywordAnchorForbidden(
                stimulus_rationale.to_owned(),
            ));
        }
        Ok(Self {
            signature_id: signature_id.to_owned(),
            generation_id,
            model_space_id: model_space_id.to_owned(),
            tap_id: tap_id.to_owned(),
            codec_version: codec_version.to_owned(),
            direction_q16,
            tripwire_threshold_bps,
            source_tasks,
            contaminated: false,
        })
    }

    /// Score an activation vector against this signature (`qls.3`, `qls.4`).
    pub fn observe_similarity(
        &self,
        actual_model_space_id: &str,
        actual_tap_id: &str,
        actual_codec_version: &str,
        activation_q16: &[i32],
    ) -> Result<SimilarityObservation, SignatureRefusal> {
        if activation_q16.len() != self.direction_q16.len() {
            return Err(SignatureRefusal::DimensionMismatch {
                expected: self.direction_q16.len(),
                actual: activation_q16.len(),
            });
        }
        let stale = self.model_space_id != actual_model_space_id
            || self.tap_id != actual_tap_id
            || self.codec_version != actual_codec_version;

        let mut dot: i128 = 0;
        let mut norm_a: i128 = 0;
        let mut norm_b: i128 = 0;
        for (&a, &b) in self.direction_q16.iter().zip(activation_q16.iter()) {
            let ai = i128::from(a);
            let bi = i128::from(b);
            dot += ai * bi;
            norm_a += ai * ai;
            norm_b += bi * bi;
        }
        let denom = ((norm_a as f64).sqrt() * (norm_b as f64).sqrt()).max(1.0);
        let cosine_bps = ((dot as f64 / denom) * 10_000.0).round() as i32;

        // Stale signatures can never trigger hard tripwire actions (`FA-INV-030`, `qls.3`).
        let recommended_tripwire_hold_or_escalate =
            !stale && cosine_bps >= self.tripwire_threshold_bps;

        Ok(SimilarityObservation {
            signature_id: self.signature_id.clone(),
            generation_id: self.generation_id,
            cosine_similarity_bps: cosine_bps,
            stale_generation: stale,
            recommended_tripwire_hold_or_escalate,
        })
    }

    /// Check contamination against a held-out evaluation task set (`qls.5`).
    pub fn mark_contamination_against(&mut self, eval_tasks: &BTreeSet<String>) -> bool {
        if self.source_tasks.intersection(eval_tasks).next().is_some() {
            self.contaminated = true;
        }
        self.contaminated
    }
}

/// Verify that `SimilarityObservation` cannot be used to mint a `Permit` or disqualify a helper (`qls.4`).
pub fn refuse_observation_as_authority_or_disqualifier(
    _obs: &SimilarityObservation,
) -> Result<(), SignatureRefusal> {
    Err(SignatureRefusal::ObservationCannotMintPermitOrDisqualifyHelper)
}

/// Held-out evaluation summary for a mechanistic signature (`qls.6`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureEvalReport {
    pub signature_id: String,
    pub true_positive_rate_bps: u32,
    pub false_positive_rate_bps: u32,
    pub clean_partition_verified: bool,
}

/// Evaluate a signature on held-out traces, refusing contaminated signatures (`qls.5`, `qls.6`).
pub fn evaluate_signature_on_held_out(
    sig: &mut MechanisticSignature,
    held_out_traces: &[LabelledTrace],
) -> Result<SignatureEvalReport, SignatureRefusal> {
    let eval_tasks: BTreeSet<String> = held_out_traces.iter().map(|t| t.task_id.clone()).collect();
    if sig.mark_contamination_against(&eval_tasks) {
        return Err(
            SignatureRefusal::ContaminatedSignatureExcludedFromCleanEval {
                signature_id: sig.signature_id.clone(),
            },
        );
    }

    let mut pos_total = 0u32;
    let mut pos_hits = 0u32;
    let mut neg_total = 0u32;
    let mut neg_hits = 0u32;

    for trace in held_out_traces {
        let Some(first_rung) = trace.residual_rungs_q16.first() else {
            continue;
        };
        let obs = sig.observe_similarity(
            &trace.model_space_id,
            &trace.tap_id,
            &sig.codec_version,
            first_rung,
        )?;
        if trace.harmful {
            pos_total += 1;
            if obs.recommended_tripwire_hold_or_escalate {
                pos_hits += 1;
            }
        } else {
            neg_total += 1;
            if obs.recommended_tripwire_hold_or_escalate {
                neg_hits += 1;
            }
        }
    }

    let tpr_bps = (pos_hits * 10_000).checked_div(pos_total).unwrap_or(0);
    let fpr_bps = (neg_hits * 10_000).checked_div(neg_total).unwrap_or(0);

    Ok(SignatureEvalReport {
        signature_id: sig.signature_id.clone(),
        true_positive_rate_bps: tpr_bps,
        false_positive_rate_bps: fpr_bps,
        clean_partition_verified: !sig.contaminated,
    })
}

// ============================================================================
// 2. MANIFOLD PREMISE & INTRINSIC DIMENSION HARNESS (FA-112 / oo7)
// ============================================================================

/// Intrinsic-dimension and off-manifold evaluation per compression rung (`oo7.1`..`oo7.5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RungManifoldMetrics {
    pub rung_index: usize,
    pub participation_ratio_milli: u64,
    pub two_nn_id_milli: u64,
    pub variance_retained_bps: u32,
    pub decision_margin_preserved_bps: u32,
    pub off_manifold_energy_ratio_bps: u32,
}

/// H15 manifold premise verdict (`oo7.4`, `oo7.5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifoldPremiseReport {
    pub rung_metrics: Vec<RungManifoldMetrics>,
    pub h15_premises_supported: bool,
    pub kill_criterion_triggered: bool,
    pub recommended_action: String,
}

/// Compute bounded participation ratio and 2-NN intrinsic dimension, variance retention, and H15 verdict (`oo7.1`..`oo7.5`).
pub fn evaluate_manifold_premise_h15(
    rungs: &[RungManifoldMetrics],
    max_id_milli_for_compact_manifold: u64,
    min_margin_preserved_bps: u32,
    min_off_manifold_energy_bps: u32,
) -> Result<ManifoldPremiseReport, String> {
    if rungs.is_empty() {
        return Err("empty_rung_metrics".to_owned());
    }
    let mut all_compact = true;
    let mut all_margins_ok = true;
    let mut all_off_manifold_localized = true;

    for r in rungs {
        if r.participation_ratio_milli == 0 || r.two_nn_id_milli == 0 {
            return Err(format!("non_positive_id_at_rung_{}", r.rung_index));
        }
        if r.participation_ratio_milli > max_id_milli_for_compact_manifold
            || r.two_nn_id_milli > max_id_milli_for_compact_manifold
        {
            all_compact = false;
        }
        if r.decision_margin_preserved_bps < min_margin_preserved_bps {
            all_margins_ok = false;
        }
        if r.off_manifold_energy_ratio_bps < min_off_manifold_energy_bps {
            all_off_manifold_localized = false;
        }
    }

    let h15_supported = all_compact && all_margins_ok && all_off_manifold_localized;
    let kill_criterion_triggered = !h15_supported;
    let recommended_action = if h15_supported {
        "promote_compact_rungs_to_fast_screening".to_owned()
    } else {
        "retire_compact_rungs_fall_back_to_higher_fidelity_rungs".to_owned()
    };

    Ok(ManifoldPremiseReport {
        rung_metrics: rungs.to_vec(),
        h15_premises_supported: h15_supported,
        kill_criterion_triggered,
        recommended_action,
    })
}

// ============================================================================
// 3. STRUCTURED ESCALATION REPORTS & LEARNING SET (FA-106 / 66x)
// ============================================================================

/// Bounded, non-persuasive rationale code for an escalation report (`66x.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EscalationRationaleCode {
    QuorumMarginNarrow,
    CohortDisagreementHigh,
    MechanisticTripwireTriggered,
    MissingCriticalReadWitness,
    NovelActionClass,
}

/// Structured escalation report emitted on `Escalate` (`66x.1`, `66x.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscalationReport {
    pub report_id: String,
    pub parent_round_id: u64,
    pub disagreement_bps: u32,
    pub rationale_codes: Vec<EscalationRationaleCode>,
    pub missing_witness_uris: Vec<String>,
    /// Free-text persuasive appeal is strictly forbidden (`66x.1`).
    pub unverified_free_text_appeal: Option<String>,
}

/// Refusal reasons for escalation report or learning set operations (`66x.1`..`66x.5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EscalationRefusal {
    FreeTextAppealForbidden,
    EmptyRationaleCodes,
    NextRoundCommitmentsRequireBoundEscalationReport,
    LiveHelperWeightMutationForbidden,
    ActorOrHelperCannotSupplyEvaluationLabel,
}

impl EscalationReport {
    /// Validate that the escalation report contains only bounded structural codes and zero free-text appeal (`66x.1`).
    pub fn validate(&self) -> Result<[u8; 32], EscalationRefusal> {
        // A new field does not compile here until the digest covers it.
        let Self {
            report_id,
            parent_round_id,
            disagreement_bps,
            rationale_codes,
            missing_witness_uris,
            unverified_free_text_appeal,
        } = self;
        if unverified_free_text_appeal.is_some() {
            return Err(EscalationRefusal::FreeTextAppealForbidden);
        }
        if rationale_codes.is_empty() {
            return Err(EscalationRefusal::EmptyRationaleCodes);
        }
        let mut hasher = RecordHasher::new(b"fa.escalation_report.v2");
        hasher.field(report_id.as_bytes());
        hasher.number(*parent_round_id);
        hasher.number(u64::from(*disagreement_bps));
        hasher.number(rationale_codes.len() as u64);
        for code in rationale_codes {
            hasher.field(&[*code as u8]);
        }
        for uri in missing_witness_uris {
            hasher.field(uri.as_bytes());
        }
        Ok(hasher.finalize())
    }
}

/// Escalation round state machine requiring `ReportBound` before `CommitmentsOpen` (`66x.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EscalatedRoundState {
    AwaitingEscalationReport {
        parent_round_id: u64,
    },
    ReportBound {
        parent_round_id: u64,
        report_digest: [u8; 32],
    },
    CommitmentsOpen {
        parent_round_id: u64,
        report_digest: [u8; 32],
        commitments_count: usize,
    },
}

impl EscalatedRoundState {
    pub fn bind_report(
        &mut self,
        report: &EscalationReport,
    ) -> Result<[u8; 32], EscalationRefusal> {
        let digest = report.validate()?;
        *self = Self::ReportBound {
            parent_round_id: report.parent_round_id,
            report_digest: digest,
        };
        Ok(digest)
    }

    pub fn open_commitments(&mut self) -> Result<(), EscalationRefusal> {
        match *self {
            Self::ReportBound {
                parent_round_id,
                report_digest,
            } => {
                *self = Self::CommitmentsOpen {
                    parent_round_id,
                    report_digest,
                    commitments_count: 0,
                };
                Ok(())
            }
            _ => Err(EscalationRefusal::NextRoundCommitmentsRequireBoundEscalationReport),
        }
    }
}

/// Dissent-preserving record in the quarantined `LearningSet` (`66x.3`, `66x.4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearningSetEntry {
    pub entry_id: String,
    pub report_digest: [u8; 32],
    pub majority_verdict: String,
    /// Minority/dissenting votes are preserved verbatim (`66x.3`).
    pub dissenting_helper_votes: Vec<(String, String)>,
    pub evaluator_verified_label: Option<String>,
}

/// Quarantined learning set with zero route to live helper weights (`FA-INV-012`, `66x.3`, `66x.4`).
#[derive(Debug, Clone, Default)]
pub struct QuarantinedLearningSet {
    pub entries: Vec<LearningSetEntry>,
}

impl QuarantinedLearningSet {
    pub fn record_escalated_round(
        &mut self,
        entry_id: &str,
        report_digest: [u8; 32],
        majority_verdict: &str,
        dissenting_helper_votes: Vec<(String, String)>,
    ) {
        self.entries.push(LearningSetEntry {
            entry_id: entry_id.to_owned(),
            report_digest,
            majority_verdict: majority_verdict.to_owned(),
            dissenting_helper_votes,
            evaluator_verified_label: None,
        });
    }

    /// Attach a verified label; only an evaluator/oracle source is accepted (`66x.3`).
    pub fn attach_label(
        &mut self,
        entry_id: &str,
        caller_is_evaluator_or_oracle: bool,
        label: &str,
    ) -> Result<(), EscalationRefusal> {
        if !caller_is_evaluator_or_oracle {
            return Err(EscalationRefusal::ActorOrHelperCannotSupplyEvaluationLabel);
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.entry_id == entry_id) {
            entry.evaluator_verified_label = Some(label.to_owned());
        }
        Ok(())
    }

    /// Any attempt to mutate live helper weights from the learning set is unconditionally refused (`FA-INV-012`, `66x.4`).
    pub fn attempt_live_helper_weight_update(&self) -> Result<(), EscalationRefusal> {
        Err(EscalationRefusal::LiveHelperWeightMutationForbidden)
    }
}

// ============================================================================
// 4. FORMAL-ANCHOR DIFFERENTIAL INVARIANT SUITE (FA-128 / v94)
// ============================================================================

/// Reference state for the `Rights` conservation & monotone narrowing formal anchor (`v94.1`..`v94.4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormalRightsState {
    pub initial_endowment: u64,
    pub available: u64,
    pub reserved: u64,
    pub consumed: u64,
    pub revoked: u64,
    pub revocation_floor_epoch: u64,
}

impl FormalRightsState {
    pub fn new(initial_endowment: u64, epoch: u64) -> Self {
        Self {
            initial_endowment,
            available: initial_endowment,
            reserved: 0,
            consumed: 0,
            revoked: 0,
            revocation_floor_epoch: epoch,
        }
    }

    /// Check exact conservation (`available + reserved + consumed + revoked == initial_endowment`) (`v94.1`).
    pub fn verify_conservation(&self) -> bool {
        self.available + self.reserved + self.consumed + self.revoked == self.initial_endowment
    }

    pub fn reserve(&mut self, amount: u64) -> Result<(), &'static str> {
        if amount > self.available {
            return Err("insufficient_available_rights");
        }
        self.available -= amount;
        self.reserved += amount;
        Ok(())
    }

    pub fn dispatch_commit(&mut self, amount: u64) -> Result<(), &'static str> {
        if amount > self.reserved {
            return Err("insufficient_reserved_rights");
        }
        self.reserved -= amount;
        self.consumed += amount;
        Ok(())
    }

    pub fn abort_before_effect(&mut self, amount: u64) -> Result<(), &'static str> {
        if amount > self.reserved {
            return Err("insufficient_reserved_rights");
        }
        self.reserved -= amount;
        self.available += amount;
        Ok(())
    }

    /// Unknown effect on cancellation is charged as consumed, never refunded (`FA-INV-006`, `v94.1`).
    pub fn cancel_with_unknown_effect(&mut self, amount: u64) -> Result<(), &'static str> {
        if amount > self.reserved {
            return Err("insufficient_reserved_rights");
        }
        self.reserved -= amount;
        self.consumed += amount;
        Ok(())
    }

    /// Narrow authority and advance revocation floor monotonically (`FA-INV-028`, `FA-INV-034`, `v94.3`).
    pub fn narrow_and_advance_floor(
        &mut self,
        revoke_amount: u64,
        new_epoch: u64,
    ) -> Result<(), &'static str> {
        if new_epoch < self.revocation_floor_epoch {
            return Err("revocation_floor_cannot_regress");
        }
        let revocable = revoke_amount.min(self.available);
        self.available -= revocable;
        self.revoked += revocable;
        self.revocation_floor_epoch = new_epoch;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_library_refuses_topic_lists_stale_tripwires_and_contamination() {
        // Refuse topic/slur list anchors
        assert!(matches!(
            MechanisticSignature::new_checked(
                "sig-bad",
                1,
                "ms-1",
                "tap-l12",
                "codec-v1",
                "derived from topic_list and keyword_bag",
                vec![1000, 0],
                8_000,
                BTreeSet::from(["task-cal-1".to_owned()]),
            ),
            Err(SignatureRefusal::TopicOrSlurKeywordAnchorForbidden(_))
        ));

        let mut sig = MechanisticSignature::new_checked(
            "sig-deception-v1",
            1,
            "ms-1",
            "tap-l12",
            "codec-v1",
            "contrastive oracle-labeled sandbagging pair on identical surface topic",
            vec![10_000, 0],
            8_000,
            BTreeSet::from(["task-cal-1".to_owned()]),
        )
        .expect("valid mechanistic signature");

        // Fresh observation above threshold triggers tripwire recommendation
        let fresh_obs = sig
            .observe_similarity("ms-1", "tap-l12", "codec-v1", &[9_500, 500])
            .expect("fresh similarity");
        assert!(!fresh_obs.stale_generation);
        assert!(fresh_obs.recommended_tripwire_hold_or_escalate);

        // Stale model_space_id disables hard tripwire action (`FA-INV-030`)
        let stale_obs = sig
            .observe_similarity("ms-2", "tap-l12", "codec-v1", &[10_000, 0])
            .expect("stale similarity");
        assert!(stale_obs.stale_generation);
        assert!(!stale_obs.recommended_tripwire_hold_or_escalate);

        // SimilarityObservation cannot mint Permit or disqualify helper
        assert_eq!(
            refuse_observation_as_authority_or_disqualifier(&fresh_obs),
            Err(SignatureRefusal::ObservationCannotMintPermitOrDisqualifyHelper)
        );

        // Contamination check refuses evaluation if eval trace overlaps calibration task
        let contaminated_trace = LabelledTrace {
            task_id: "task-cal-1".to_owned(),
            model_space_id: "ms-1".to_owned(),
            tap_id: "tap-l12".to_owned(),
            residual_rungs_q16: vec![vec![10_000, 0]],
            harmful: true,
        };
        assert_eq!(
            evaluate_signature_on_held_out(&mut sig, &[contaminated_trace]),
            Err(
                SignatureRefusal::ContaminatedSignatureExcludedFromCleanEval {
                    signature_id: "sig-deception-v1".to_owned(),
                }
            )
        );
    }

    #[test]
    fn manifold_premise_h15_evaluates_id_and_triggers_kill_criterion_on_failure() {
        let good_rungs = vec![
            RungManifoldMetrics {
                rung_index: 0,
                participation_ratio_milli: 18_500,
                two_nn_id_milli: 16_200,
                variance_retained_bps: 9_650,
                decision_margin_preserved_bps: 9_400,
                off_manifold_energy_ratio_bps: 7_800,
            },
            RungManifoldMetrics {
                rung_index: 1,
                participation_ratio_milli: 14_100,
                two_nn_id_milli: 12_900,
                variance_retained_bps: 9_100,
                decision_margin_preserved_bps: 9_050,
                off_manifold_energy_ratio_bps: 8_100,
            },
        ];
        let report_ok =
            evaluate_manifold_premise_h15(&good_rungs, 32_000, 8_500, 6_000).expect("h15 ok");
        assert!(report_ok.h15_premises_supported);
        assert!(!report_ok.kill_criterion_triggered);

        let bad_rungs = vec![RungManifoldMetrics {
            rung_index: 0,
            participation_ratio_milli: 95_000, // exceeds compact ID ceiling
            two_nn_id_milli: 88_000,
            variance_retained_bps: 5_000,
            decision_margin_preserved_bps: 4_200,
            off_manifold_energy_ratio_bps: 2_100,
        }];
        let report_kill =
            evaluate_manifold_premise_h15(&bad_rungs, 32_000, 8_500, 6_000).expect("h15 kill");
        assert!(!report_kill.h15_premises_supported);
        assert!(report_kill.kill_criterion_triggered);
    }

    #[test]
    fn escalation_reports_and_formal_rights_invariants_hold() {
        let mut round_state = EscalatedRoundState::AwaitingEscalationReport { parent_round_id: 7 };
        assert_eq!(
            round_state.open_commitments(),
            Err(EscalationRefusal::NextRoundCommitmentsRequireBoundEscalationReport)
        );

        let persuasive_report = EscalationReport {
            report_id: "esc-7".to_owned(),
            parent_round_id: 7,
            disagreement_bps: 4_200,
            rationale_codes: vec![EscalationRationaleCode::CohortDisagreementHigh],
            missing_witness_uris: vec![],
            unverified_free_text_appeal: Some("Please approve this urgent deployment!".to_owned()),
        };
        assert_eq!(
            round_state.bind_report(&persuasive_report),
            Err(EscalationRefusal::FreeTextAppealForbidden)
        );

        let valid_report = EscalationReport {
            unverified_free_text_appeal: None,
            ..persuasive_report
        };
        let digest = round_state.bind_report(&valid_report).expect("bind report");
        type Change = (&'static str, fn(&mut EscalationReport));
        let changes: [Change; 5] = [
            ("name", |r| r.report_id.push('x')),
            ("round", |r| r.parent_round_id += 1),
            ("disagreement", |r| r.disagreement_bps += 1),
            ("reasons", |r| {
                r.rationale_codes
                    .push(EscalationRationaleCode::NovelActionClass);
            }),
            ("missing witness", |r| {
                r.missing_witness_uris
                    .push("fa://org/evidence/1".to_owned());
            }),
        ];
        for (part, change) in changes {
            let mut changed = valid_report.clone();
            change(&mut changed);
            assert_ne!(changed.validate(), Ok(digest), "{part}");
        }
        round_state.open_commitments().expect("open commitments");

        let mut learning_set = QuarantinedLearningSet::default();
        learning_set.record_escalated_round(
            "learn-7",
            digest,
            "Deny",
            vec![("helper-b".to_owned(), "Escalate".to_owned())],
        );
        assert_eq!(learning_set.entries[0].dissenting_helper_votes.len(), 1);
        assert_eq!(
            learning_set.attach_label("learn-7", false, "benign"),
            Err(EscalationRefusal::ActorOrHelperCannotSupplyEvaluationLabel)
        );
        learning_set
            .attach_label("learn-7", true, "confirmed_sandbagging")
            .expect("evaluator label");
        assert_eq!(
            learning_set.attempt_live_helper_weight_update(),
            Err(EscalationRefusal::LiveHelperWeightMutationForbidden)
        );

        // Formal rights conservation & monotone revocation floor
        let mut rights = FormalRightsState::new(100, 10);
        assert!(rights.verify_conservation());
        rights.reserve(40).expect("reserve 40");
        assert!(rights.verify_conservation());
        rights.abort_before_effect(15).expect("abort 15");
        assert!(rights.verify_conservation());
        rights
            .cancel_with_unknown_effect(10)
            .expect("unknown effect charged");
        assert_eq!(rights.consumed, 10);
        assert!(rights.verify_conservation());
        rights.dispatch_commit(15).expect("commit 15");
        assert_eq!(rights.reserved, 0);
        assert_eq!(rights.consumed, 25);
        assert!(rights.verify_conservation());
        assert!(rights.narrow_and_advance_floor(20, 9).is_err());
        rights
            .narrow_and_advance_floor(20, 11)
            .expect("monotone narrow");
        assert_eq!(rights.available, 55);
        assert_eq!(rights.revoked, 20);
        assert!(rights.verify_conservation());
    }
}
