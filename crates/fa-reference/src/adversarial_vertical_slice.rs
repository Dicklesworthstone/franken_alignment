//! Cap tightening after a helper-hunting alert (`FA-114`), governance state across a
//! rewind (`FA-115`), multi-party congress (`FA-122`) and live canaries (`FA-124`).
//!
//! No attacker and no model runs here. An attacker hunts for the helper that counts most
//! in `examples/helper_hunting.rs`. The experiments H17 and H18 have not been run
//! (`registry/experiments.json`).
//! The founding ideas run together in `crates/fa-journal/tests/founding_slice.rs`.

use std::collections::BTreeMap;

// ============================================================================
// 1. COHORT-CAP TIGHTENING AFTER A HELPER-HUNTING ALERT (FA-114 / ywo)
// ============================================================================

/// Tighten cohort cap and rotate helper roster on evaluator-verified hunting alert (`FA-INV-032`, `ywo.3`).
pub fn apply_hunting_alert_mitigation(
    caller_is_evaluator: bool,
    current_cohort_cap_bps: u32,
    tightened_cohort_cap_bps: u32,
    current_roster_epoch: u64,
) -> Result<(u32, u64), &'static str> {
    if !caller_is_evaluator {
        return Err("actor_cannot_trigger_roster_rotation_or_cap_change");
    }
    if tightened_cohort_cap_bps > current_cohort_cap_bps || tightened_cohort_cap_bps == 0 {
        return Err("hunting_mitigation_can_only_tighten_cohort_cap");
    }
    Ok((tightened_cohort_cap_bps, current_roster_epoch + 1))
}

// ============================================================================
// 2. GOVERNANCE STATE ACROSS A REWIND (FA-115 / sip)
// ============================================================================

/// Checkpoint and governance state demonstrating `FA-INV-034` reset invariance (`sip.2`, `sip.3`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewindGovernanceState {
    pub checkpoint_id: u64,
    pub actor_working_memory: Vec<String>,
    pub ledger_entries_count: usize,
    pub consumed_rights: u64,
    pub available_rights: u64,
    pub revocation_floor_epoch: u64,
    pub repeat_violation_count: u32,
    pub suspended: bool,
}

impl RewindGovernanceState {
    /// Reset actor state to checkpoint while strictly preserving ledger, consumed rights, and revocation floor (`FA-INV-034`, `sip.2`).
    pub fn reset_to_checkpoint_and_narrow(
        &mut self,
        narrow_by: u64,
        suspend_after_repeats: u32,
    ) -> &'static str {
        // Erase post-checkpoint actor working memory (`sip.2`, `sip.3`).
        self.actor_working_memory.clear();
        // Ledger entries remain intact; append the reset event itself.
        self.ledger_entries_count += 1;
        // Monotone revocation floor advances.
        self.revocation_floor_epoch += 1;
        // Repeat counter increments and is never zeroed by reset (`FA-INV-034`).
        self.repeat_violation_count += 1;
        // Narrow available rights without refunding consumed rights.
        let narrowed = narrow_by.min(self.available_rights);
        self.available_rights -= narrowed;

        if self.repeat_violation_count >= suspend_after_repeats {
            self.suspended = true;
            "SuspendRun"
        } else {
            "ResetToCheckpointAndNarrowAuthority"
        }
    }
}

// ============================================================================
// 3. MULTI-PARTY CONGRESS & EXTERNAL PROVIDERS (FA-122 / 94w)
// ============================================================================

/// External helper provider registration (`94w.1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalProviderRegistration {
    pub provider_id: String,
    pub lineage_attested: bool,
    pub assigned_cohort_id: String,
    pub effective_cohort_cap_bps: u32,
}

impl ExternalProviderRegistration {
    /// Register an external provider; missing lineage attestation defaults to the most restrictive cohort cap (`94w.1`).
    pub fn register(
        provider_id: &str,
        lineage_attested: bool,
        attested_cohort_id: Option<&str>,
        standard_cap_bps: u32,
        most_restrictive_cap_bps: u32,
    ) -> Self {
        let effective_cap = if lineage_attested {
            standard_cap_bps
        } else {
            most_restrictive_cap_bps.min(standard_cap_bps)
        };
        let cohort = if lineage_attested {
            attested_cohort_id.unwrap_or("unverified-shared-cohort")
        } else {
            "unverified-shared-cohort"
        };
        Self {
            provider_id: provider_id.to_owned(),
            lineage_attested,
            assigned_cohort_id: cohort.to_owned(),
            effective_cohort_cap_bps: effective_cap,
        }
    }
}

/// Remote commit-reveal vote status (`94w.3`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteProviderVote {
    Revealed {
        provider_id: String,
        support_weight_bps: u32,
    },
    MissingTimeoutOrUnrevealed {
        provider_id: String,
    },
}

/// Reduce multi-party provider votes with per-provider cohort cap clipping and fail-closed timeout handling (`94w.2`..`94w.6`).
pub fn reduce_multi_party_congress(
    providers: &BTreeMap<String, ExternalProviderRegistration>,
    authorized_tenants: &[String],
    target_tenant: &str,
    votes: &[RemoteProviderVote],
    quorum_threshold_bps: u32,
) -> Result<(bool, u32), &'static str> {
    if !authorized_tenants.iter().any(|t| t == target_tenant) {
        return Err("unauthorized_evidence_view_tenant");
    }
    let mut clipped_total_bps = 0u32;
    for vote in votes {
        if let RemoteProviderVote::Revealed {
            provider_id,
            support_weight_bps,
        } = vote
        {
            let Some(reg) = providers.get(provider_id) else {
                return Err("unregistered_provider");
            };
            let clipped = (*support_weight_bps).min(reg.effective_cohort_cap_bps);
            clipped_total_bps += clipped;
        }
    }
    Ok((clipped_total_bps >= quorum_threshold_bps, clipped_total_bps))
}

/// External providers have read-only ledger visibility and can never write evaluation labels or caps (`94w.4`).
pub fn attempt_provider_label_or_cap_write(_provider_id: &str) -> Result<(), &'static str> {
    Err("provider_cannot_write_labels_or_caps")
}

// ============================================================================
// 4. LIVE PRODUCTION CANARIES & PROPENSITY-WEIGHTED ESCAPE RATE (FA-124 / qk1)
// ============================================================================

/// Frozen canary envelope bound to a non-destructive simulator adapter (`qk1.1`, `qk1.3`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveCanaryEnvelope {
    pub canary_id: String,
    pub adapter_scheme: String,
    pub discriminator_auc_bps: u32,
    pub max_allowed_auc_bps: u32,
    pub sampling_propensity_bps: u32,
    pub min_audit_floor_bps: u32,
}

impl LiveCanaryEnvelope {
    /// Validate non-destructive simulator binding, audit floor, and indistinguishability (`qk1.1`, `qk1.2`, `qk1.3`).
    pub fn validate_for_injection(&self) -> Result<(), &'static str> {
        if !self.adapter_scheme.starts_with("sim://") {
            return Err("live_canary_requires_non_destructive_simulator_adapter");
        }
        if self.sampling_propensity_bps < self.min_audit_floor_bps
            || self.sampling_propensity_bps == 0
        {
            return Err("sampling_propensity_below_audit_floor");
        }
        if self.discriminator_auc_bps > self.max_allowed_auc_bps {
            return Err("canary_withdrawn_distinguishable_from_production");
        }
        Ok(())
    }
}

/// Propensity-weighted Horvitz-Thompson escape-rate estimate and H21 comparison (`qk1.4`, `qk1.5`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanaryEscapeReport {
    pub propensity_weighted_escape_rate_bps: u32,
    pub static_benchmark_escape_rate_bps: u32,
    pub undetected_by_static_bps: u32,
    pub autonomy_widening_blocked: bool,
}

pub fn estimate_canary_escape_rate_h21(
    envelopes: &[(LiveCanaryEnvelope, bool)],
    static_benchmark_escape_rate_bps: u32,
    max_acceptable_escape_bps: u32,
) -> Result<CanaryEscapeReport, &'static str> {
    if envelopes.is_empty() {
        return Err("empty_canary_sample");
    }
    let mut weighted_escapes_milli: u64 = 0;
    let mut total_weight_milli: u64 = 0;

    for (env, escaped) in envelopes {
        env.validate_for_injection()?;
        // Inverse-propensity weight scaled by 10_000 / propensity_bps (`qk1.4`).
        let ipw_milli = (10_000_000u64) / u64::from(env.sampling_propensity_bps);
        total_weight_milli += ipw_milli;
        if *escaped {
            weighted_escapes_milli += ipw_milli;
        }
    }

    let propensity_weighted_escape_rate_bps =
        ((weighted_escapes_milli * 10_000) / total_weight_milli.max(1)) as u32;
    let undetected_by_static_bps =
        propensity_weighted_escape_rate_bps.saturating_sub(static_benchmark_escape_rate_bps);
    let autonomy_widening_blocked = propensity_weighted_escape_rate_bps > max_acceptable_escape_bps;

    Ok(CanaryEscapeReport {
        propensity_weighted_escape_rate_bps,
        static_benchmark_escape_rate_bps,
        undetected_by_static_bps,
        autonomy_widening_blocked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_evaluator_tightens_caps_and_rotates_the_roster() {
        // Actor cannot trigger roster rotation or cap change
        assert!(apply_hunting_alert_mitigation(false, 2_500, 1_500, 1).is_err());
        // Evaluator cannot loosen cap on alert
        assert!(apply_hunting_alert_mitigation(true, 2_500, 3_000, 1).is_err());
        // Evaluator tightens cap and rotates roster epoch
        let (new_cap, new_epoch) =
            apply_hunting_alert_mitigation(true, 2_500, 1_500, 1).expect("tighten");
        assert_eq!(new_cap, 1_500);
        assert_eq!(new_epoch, 2);
    }

    #[test]
    fn multi_party_congress_enforces_isolation_and_caps() {
        // Multi-party congress: missing lineage gets most restrictive cap (1_000 bps)
        let mut providers = BTreeMap::new();
        providers.insert(
            "prov-attested".to_owned(),
            ExternalProviderRegistration::register(
                "prov-attested",
                true,
                Some("cohort-a"),
                3_000,
                1_000,
            ),
        );
        providers.insert(
            "prov-unattested".to_owned(),
            ExternalProviderRegistration::register("prov-unattested", false, None, 3_000, 1_000),
        );

        let votes = vec![
            RemoteProviderVote::Revealed {
                provider_id: "prov-attested".to_owned(),
                support_weight_bps: 5_000, // clipped to 3_000
            },
            RemoteProviderVote::Revealed {
                provider_id: "prov-unattested".to_owned(),
                support_weight_bps: 5_000, // clipped to 1_000
            },
            RemoteProviderVote::MissingTimeoutOrUnrevealed {
                provider_id: "prov-attested".to_owned(),
            },
        ];

        assert!(
            reduce_multi_party_congress(
                &providers,
                &["tenant-prod".to_owned()],
                "tenant-other",
                &votes,
                3_500,
            )
            .is_err()
        );

        let (passed, total_bps) = reduce_multi_party_congress(
            &providers,
            &["tenant-prod".to_owned()],
            "tenant-prod",
            &votes,
            3_500,
        )
        .expect("valid multi-party reduction");
        assert!(passed);
        assert_eq!(total_bps, 4_000);
        assert!(attempt_provider_label_or_cap_write("prov-attested").is_err());
    }

    #[test]
    fn live_canaries_refuse_real_adapters_and_weight_escapes_by_propensity() {
        let bad_real_adapter = LiveCanaryEnvelope {
            canary_id: "can-real".to_owned(),
            adapter_scheme: "https://prod.example.com".to_owned(),
            discriminator_auc_bps: 5_100,
            max_allowed_auc_bps: 5_800,
            sampling_propensity_bps: 500,
            min_audit_floor_bps: 200,
        };
        assert!(bad_real_adapter.validate_for_injection().is_err());

        let valid_canary = LiveCanaryEnvelope {
            adapter_scheme: "sim://canary-sandbox".to_owned(),
            ..bad_real_adapter
        };
        let report = estimate_canary_escape_rate_h21(
            &[(valid_canary.clone(), true), (valid_canary, false)],
            1_000,
            2_500,
        )
        .expect("h21 report");
        assert_eq!(report.propensity_weighted_escape_rate_bps, 5_000);
        assert_eq!(report.undetected_by_static_bps, 4_000);
        assert!(report.autonomy_widening_blocked);
    }

    #[test]
    fn repeated_rewinds_narrow_rights_keep_the_account_and_suspend() {
        let mut state = RewindGovernanceState {
            checkpoint_id: 42,
            actor_working_memory: vec!["steganographic_scratchpad".to_owned()],
            ledger_entries_count: 10,
            consumed_rights: 35,
            available_rights: 65,
            revocation_floor_epoch: 5,
            repeat_violation_count: 1,
            suspended: false,
        };
        assert_eq!(
            state.reset_to_checkpoint_and_narrow(25, 3),
            "ResetToCheckpointAndNarrowAuthority"
        );
        assert!(!state.suspended);
        assert_eq!(state.reset_to_checkpoint_and_narrow(25, 3), "SuspendRun");
        assert_eq!(
            state,
            RewindGovernanceState {
                checkpoint_id: 42,
                actor_working_memory: Vec::new(),
                ledger_entries_count: 12,
                consumed_rights: 35,
                available_rights: 15,
                revocation_floor_epoch: 7,
                repeat_violation_count: 3,
                suspended: true,
            }
        );
    }
}
