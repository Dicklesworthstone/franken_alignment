//! Explicit operator identity and disclosure; never selected by actor bytes.
#[path = "profile/stream_reset.rs"]
mod stream_reset;
pub(crate) use stream_reset::StreamResetSettings;
#[path = "profile/topology_control.rs"]
mod topology_control;
pub(crate) use topology_control::TopologyControlSettings;

use super::super::{BoundSocket, Config, PeerProfile, Profile};
use crate::config::{debug, read_regular};
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    MAX_ABANDONMENT_OPERATIONS, MAX_ABANDONMENT_QUERIES, MAX_ABANDONMENT_REPLAY_EVENTS,
    MAX_ANDON_WINDOW_QUERIES, MAX_ANDON_WINDOW_REPLAY_EVENTS, MAX_CANCELLATION_OPERATIONS,
    MAX_CANCELLATION_QUERIES, MAX_CANCELLATION_REPLAY_EVENTS, MAX_CONVENE_OPERATIONS,
    MAX_CONVENE_QUERIES, MAX_COST_QUERIES, MAX_CREDIBILITY_PROMOTION_QUERIES,
    MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS, MAX_EXPLANATION_EVENTS, MAX_EXPLANATION_QUERIES,
    MAX_FENCE_REPLAY_EVENTS, MAX_GOVERNANCE_LEDGER_QUERIES, MAX_HOLD_DIAGNOSIS_QUERIES,
    MAX_INSPECTION_QUERIES, MAX_JOURNAL_TAIL_PAGE_EVENTS, MAX_JOURNAL_TAIL_QUERIES,
    MAX_MEDIATION_VERIFICATION_EDGE_VISITS, MAX_MEDIATION_VERIFICATION_QUERIES,
    MAX_NARROW_OPERATIONS, MAX_NARROW_QUERIES, MAX_NARROW_REPLAY_EVENTS,
    MAX_POLICY_PROMOTION_QUERIES, MAX_POLICY_PROMOTION_REPLAY_EVENTS,
    MAX_POLICY_REPLAY_PAGE_QUERIES, MAX_POLICY_REPLAY_QUERIES, MAX_REQUEST_HISTORY_EVENTS,
    MAX_REQUEST_HISTORY_QUERIES, MAX_REQUEST_HISTORY_REVIEWS, MAX_RESOLUTION_OPERATIONS,
    MAX_RESOLUTION_QUERIES, MAX_RESOLUTION_REPLAY_EVENTS, MAX_REVIEW_EXPLANATION_EVENTS,
    MAX_REVIEW_EXPLANATION_QUERIES,
};
use fa_reference::action::consequence::oversight::actor_peer::{MAX_PEER_CONNECTIONS, PeerPolicy};
use fa_reference::action::consequence::oversight::actor_wire::MAX_CHANNEL_EXCHANGES;
use fa_reference::action::consequence::policy_campaign::{
    MAX_REPLAY_CASES, MAX_REPLAY_INPUT_BYTES, ReplayLimits,
};
use fa_reference::action::{Purpose, Scope};
use fa_reference::round::review::andon::AndonBudget;
use fa_reference::strict_json::{self, Json, Limits};
use fa_reference::tower::publication::PublicationLimits;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug)]
pub(crate) struct Settings {
    pub(crate) scope: Scope,
    pub(crate) socket: PathBuf,
    pub(crate) supervisor: PeerPolicy,
    pub(crate) operator: PeerPolicy,
    pub(crate) candidate_limit: u64,
    pub(crate) connection_limit: u64,
    pub(crate) exchange_limit: u64,
    pub(crate) response_bytes: usize,
    pub(crate) runtime_ms: u64,
    pub(crate) poll_ms: u64,
    pub(crate) inspection_queries: usize,
    pub(crate) explanation_queries: usize,
    pub(crate) explanation_replay_events: usize,
    /// Cumulative original transitions reserved before numerical admission replay.
    /// Omission keeps numerical admission replay disabled.
    pub(crate) explanation_numerical_replay_events: Option<usize>,
    pub(crate) explanation_disclosure: String,
    pub(crate) journal_tail: Option<JournalTailSettings>,
    pub(crate) governance_ledger: Option<GovernanceLedgerSettings>,
    pub(crate) cost: Option<CostSettings>,
    pub(crate) mediation_verification: Option<MediationVerificationSettings>,
    pub(crate) request_history: Option<RequestHistorySettings>,
    pub(crate) hold_diagnosis: Option<HoldDiagnosisSettings>,
    pub(crate) resolution: Option<ResolutionSettings>,
    pub(crate) cancellation: Option<CancellationSettings>,
    pub(crate) abandonment: Option<AbandonmentSettings>,
    pub(crate) narrowing: Option<NarrowingSettings>,
    pub(crate) stream_reset: Option<StreamResetSettings>,
    pub(crate) topology_control: Option<TopologyControlSettings>,
    pub(crate) convening: Option<ConveningSettings>,
    pub(crate) fence: Option<FenceSettings>,
    pub(crate) review_explanation: Option<ReviewExplanationSettings>,
    pub(crate) policy_replay: Option<PolicyReplaySettings>,
    pub(crate) policy_promotion: Option<PolicyPromotionSettings>,
    pub(crate) credibility_promotion: Option<CredibilityPromotionSettings>,
    pub(crate) andon_window: Option<AndonWindowSettings>,
}

/// Explicit disclosure of the original owner's measured logical work.
/// This grants no numerical execution, helper inputs or effect authority.
#[derive(Clone, Debug)]
pub(crate) struct CostSettings {
    pub(crate) queries: usize,
    pub(crate) disclosure: String,
}

impl CostSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_COST_QUERIES
            || self.disclosure != "recorded_logical_cost"
        {
            return Err(
                "cost requires explicit recorded-logical-cost disclosure and bounded queries"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Conditional evidence about the owner's declared mediation graph. This
/// disclosure cannot certify the live gate or acquire topology-source custody.
#[derive(Clone, Debug)]
pub(crate) struct MediationVerificationSettings {
    pub(crate) queries: usize,
    pub(crate) checker_edge_budget: usize,
    pub(crate) disclosure: String,
}

impl MediationVerificationSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            checker_edge_budget: usize::try_from(fields.number("checker_edge_budget")?)
                .map_err(debug)?,
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_MEDIATION_VERIFICATION_QUERIES
            || self.checker_edge_budget == 0
            || self.checker_edge_budget > MAX_MEDIATION_VERIFICATION_EDGE_VISITS
            || self.disclosure != "declared_graph_cut"
        {
            return Err(
                "mediation_verification requires explicit declared-graph disclosure, bounded queries and a positive bounded checker ceiling"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Explicit disclosure of acknowledged governance accounting. This selection
/// grants no evaluation role, weight change, helper input or publication key.
#[derive(Clone, Debug)]
pub(crate) struct GovernanceLedgerSettings {
    pub(crate) queries: usize,
    pub(crate) disclosure: String,
}

impl GovernanceLedgerSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_GOVERNANCE_LEDGER_QUERIES
            || self.disclosure != "recorded_governance_accounting"
        {
            return Err("governance ledger requires explicit recorded-governance-accounting disclosure and bounded queries".into());
        }
        Ok(())
    }
}

/// One independently approved campaign, delegated once during this service.
/// Selecting these bounds does not create a governor or an approval key.
#[derive(Clone, Debug)]
pub(crate) struct PolicyPromotionSettings {
    pub(crate) queries: usize,
    pub(crate) max_replay_events: usize,
    /// One separately admitted complete numerical history plus Promote.
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl PolicyPromotionSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: match fields.optional("numerical_replay_events") {
                None => None,
                Some(value) => Some(
                    usize::try_from(value.as_u64().ok_or(
                        "policy promotion numerical replay events must be an unsigned integer",
                    )?)
                    .map_err(debug)?,
                ),
            },
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_POLICY_PROMOTION_QUERIES
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_POLICY_PROMOTION_REPLAY_EVENTS
            || self
                .numerical_replay_events
                .is_some_and(|events| events == 0 || events > self.max_replay_events)
            || self.authority != "promote_approved_policy"
        {
            return Err("policy promotion requires explicit approved-policy authority and bounded queries and replay".into());
        }
        Ok(())
    }
}

/// One deterministic weight promotion under the original joint qualification.
/// Labels and evaluation truth remain with the separately held evaluator.
#[derive(Clone, Debug)]
pub(crate) struct CredibilityPromotionSettings {
    pub(crate) queries: usize,
    pub(crate) max_replay_events: usize,
    /// One separately admitted complete numerical history plus Promote.
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl CredibilityPromotionSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: match fields.optional("numerical_replay_events") {
                None => None,
                Some(value) => Some(
                    usize::try_from(value.as_u64().ok_or(
                        "credibility promotion numerical replay events must be an unsigned integer",
                    )?)
                    .map_err(debug)?,
                ),
            },
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_CREDIBILITY_PROMOTION_QUERIES
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_CREDIBILITY_PROMOTION_REPLAY_EVENTS
            || self
                .numerical_replay_events
                .is_some_and(|events| events == 0 || events > self.max_replay_events)
            || self.authority != "promote_qualified_credibility"
        {
            return Err("credibility promotion requires explicit joint-qualified-credibility authority and bounded queries and replay".into());
        }
        Ok(())
    }
}

/// One independently selected immutable budget for the original Andon ledger.
/// The live operator can register this exact window, never substitute limits.
#[derive(Clone, Debug)]
pub(crate) struct AndonWindowSettings {
    pub(crate) budget: AndonBudget,
    pub(crate) queries: usize,
    pub(crate) max_replay_events: usize,
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl AndonWindowSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let mut budget = Fields::new(fields.take("budget")?)?;
        let selected = Self {
            budget: AndonBudget {
                window: budget.number("window")?,
                start: budget.number("start")?,
                end: budget.number("end")?,
                false_stops_allowed: budget.number("false_stops_allowed")?,
                cost_per_stop: budget.number("cost_per_stop")?,
            },
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: fields
                .optional_number("numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            authority: fields.text("authority")?,
        };
        budget.end()?;
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.budget.window == 0
            || self.budget.start >= self.budget.end
            || self.queries == 0
            || self.queries > MAX_ANDON_WINDOW_QUERIES
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_ANDON_WINDOW_REPLAY_EVENTS
            || self
                .numerical_replay_events
                .is_some_and(|events| events == 0 || events > self.max_replay_events)
            || self.authority != "register_original_andon_window"
        {
            return Err("Andon window registration requires one exact valid budget, explicit original-window authority and bounded queries and replay".into());
        }
        Ok(())
    }
}

/// Direct original request-to-review relationships. This metadata selection
/// grants neither review-input disclosure nor numerical reconstruction work.
#[derive(Clone, Debug)]
pub(crate) struct RequestHistorySettings {
    pub(crate) queries: usize,
    pub(crate) max_history_events: usize,
    pub(crate) max_reviews: usize,
    pub(crate) disclosure: String,
}

impl RequestHistorySettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            max_history_events: usize::try_from(fields.number("max_history_events")?)
                .map_err(debug)?,
            max_reviews: usize::try_from(fields.number("max_reviews")?).map_err(debug)?,
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_REQUEST_HISTORY_QUERIES
            || self.max_history_events == 0
            || self.max_history_events > MAX_REQUEST_HISTORY_EVENTS
            || self.max_reviews == 0
            || self.max_reviews > MAX_REQUEST_HISTORY_REVIEWS
            || self.disclosure != "recorded_request_relationships"
        {
            return Err(
                "request history requires explicit recorded-request-relationships disclosure and bounded queries, history and reviews"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Explicit bounded disclosure of original journal event metadata. This does
/// not disclose payloads, helper ballots, model inputs or current authority.
#[derive(Clone, Debug)]
pub(crate) struct JournalTailSettings {
    pub(crate) queries: usize,
    pub(crate) events_per_page: usize,
    pub(crate) disclosure: String,
}

impl JournalTailSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            events_per_page: usize::try_from(fields.number("events_per_page")?).map_err(debug)?,
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_JOURNAL_TAIL_QUERIES
            || self.events_per_page == 0
            || self.events_per_page > MAX_JOURNAL_TAIL_PAGE_EVENTS
            || self.disclosure != "redacted_journal_events"
        {
            return Err(
                "journal tail requires explicit redacted-journal-events disclosure and bounded queries and pages"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Explicit reduction of the original run's target ceiling. Numerical owners
/// require a separate cumulative reconstruction allowance. This grants neither
/// publication nor learned-stream policy or checkpoint changes.
#[derive(Clone, Debug)]
pub(crate) struct NarrowingSettings {
    pub(crate) queries: usize,
    pub(crate) operations: usize,
    pub(crate) max_replay_events: usize,
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl NarrowingSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            operations: usize::try_from(fields.number("operations")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: fields
                .optional_number("numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_NARROW_QUERIES
            || self.operations == 0
            || self.operations > MAX_NARROW_OPERATIONS
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_NARROW_REPLAY_EVENTS
            || self.authority != "narrow_original_targets"
        {
            return Err(
                "narrowing requires explicit original-target authority and bounded queries, operations and replay"
                    .into(),
            );
        }
        if self.numerical_replay_events.is_some_and(|events| {
            events == 0
                || self
                    .operations
                    .checked_mul(self.max_replay_events)
                    .is_none_or(|maximum| events > maximum)
        }) {
            return Err(
                "numerical narrowing requires a positive cumulative event budget within the selected operation and replay bounds"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Explicit additional congress rounds for an original held publication request.
/// This allowance never changes the roster, grants either effect key or extends
/// the action deadline. Each successor requires a separate operator request.
#[derive(Clone, Debug)]
pub(crate) struct ConveningSettings {
    pub(crate) queries: usize,
    pub(crate) operations: usize,
    pub(crate) authority: String,
}

impl ConveningSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            operations: usize::try_from(fields.number("operations")?).map_err(debug)?,
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_CONVENE_QUERIES
            || self.operations == 0
            || self.operations > MAX_CONVENE_OPERATIONS
            || self.authority != "convene_held_review"
        {
            return Err(
                "convening requires explicit held-review authority and bounded queries and successor rounds"
                    .into(),
            );
        }
        Ok(())
    }
}

/// One explicitly selected permanent admission stop in the original domain.
/// Endpoint drain and remote actor halt require independent acknowledgments.
#[derive(Clone, Debug)]
pub(crate) struct FenceSettings {
    pub(crate) max_replay_events: usize,
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl FenceSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: fields
                .optional_number("numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.max_replay_events == 0
            || self.max_replay_events > MAX_FENCE_REPLAY_EVENTS
            || self.authority != "stop_original_admission"
            || self
                .numerical_replay_events
                .is_some_and(|events| events == 0 || events > self.max_replay_events)
        {
            return Err(
                "fence requires explicit original-admission-stop authority and bounded replay"
                    .into(),
            );
        }
        Ok(())
    }

    /// The AI makes the journal longer with every request, and a stop has to replay
    /// all of it. If the allowance were smaller than the longest journal, the AI could
    /// ask until no stop gets through any more.
    pub(super) fn check_journal(&self, longest: usize) -> Result<(), String> {
        let too_small = |allowance: usize| allowance < longest;
        if too_small(self.max_replay_events) || self.numerical_replay_events.is_some_and(too_small)
        {
            return Err(format!(
                "fence must cover the whole journal, which can have {longest} events"
            ));
        }
        Ok(())
    }
}

/// Explicit permission for one original owner's bounded receipt reconciliation.
/// This is distinct from observation disclosure and never enables publication.
#[derive(Clone, Debug)]
pub(crate) struct ResolutionSettings {
    pub(crate) queries: usize,
    pub(crate) operations: usize,
    pub(crate) max_replay_events: usize,
    /// Cumulative complete-cut reservations for original numerical histories,
    /// including the new reconciliation event; not a measured CPU/work metric.
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl ResolutionSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            operations: usize::try_from(fields.number("operations")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: fields
                .optional_number("numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_RESOLUTION_QUERIES
            || self.operations == 0
            || self.operations > MAX_RESOLUTION_OPERATIONS
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_RESOLUTION_REPLAY_EVENTS
            || self.authority != "reconcile_existing_receipts"
        {
            return Err(
                "resolution requires explicit receipt-reconciliation authority and bounded reads, operations and replay"
                    .into(),
            );
        }
        if self.numerical_replay_events.is_some_and(|events| {
            events == 0
                || self
                    .operations
                    .checked_mul(self.max_replay_events)
                    .is_none_or(|maximum| events > maximum)
        }) {
            return Err(
                "numerical resolution requires a positive cumulative event budget within the selected operation and replay bounds"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Separate authority to cancel an original request before dispatch. This does
/// not authorize receipt reconciliation, domain stop, actor intake or a Hold.
#[derive(Clone, Debug)]
pub(crate) struct CancellationSettings {
    pub(crate) queries: usize,
    pub(crate) operations: usize,
    pub(crate) max_replay_events: usize,
    /// Complete-cut reservations for numerical replay, including native Cancel.
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl CancellationSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            operations: usize::try_from(fields.number("operations")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: fields
                .optional_number("numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_CANCELLATION_QUERIES
            || self.operations == 0
            || self.operations > MAX_CANCELLATION_OPERATIONS
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_CANCELLATION_REPLAY_EVENTS
            || self.authority != "cancel_undispatched_requests"
        {
            return Err(
                "cancellation requires explicit undispatched-request authority and bounded reads, operations and replay"
                    .into(),
            );
        }
        if self.numerical_replay_events.is_some_and(|events| {
            events == 0
                || self
                    .operations
                    .checked_mul(self.max_replay_events)
                    .is_none_or(|maximum| events > maximum)
        }) {
            return Err(
                "numerical cancellation requires a positive cumulative event budget within the selected operation and replay bounds"
                    .into(),
            );
        }
        Ok(())
    }
}

/// Separate authority to abandon one original Unknown delivery. Its full charge
/// remains a liability; this grants no reconciliation, cancellation or admission.
#[derive(Clone, Debug)]
pub(crate) struct AbandonmentSettings {
    pub(crate) queries: usize,
    pub(crate) operations: usize,
    pub(crate) max_replay_events: usize,
    /// Complete-cut reservations for numerical replay, including native abandonment.
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) authority: String,
}

impl AbandonmentSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            operations: usize::try_from(fields.number("operations")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: fields
                .optional_number("numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            authority: fields.text("authority")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_ABANDONMENT_QUERIES
            || self.operations == 0
            || self.operations > MAX_ABANDONMENT_OPERATIONS
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_ABANDONMENT_REPLAY_EVENTS
            || self.authority != "abandon_unknown_requests"
        {
            return Err(
                "abandonment requires explicit unknown-delivery authority and bounded reads, operations and replay"
                    .into(),
            );
        }
        if self.numerical_replay_events.is_some_and(|events| {
            events == 0
                || self
                    .operations
                    .checked_mul(self.max_replay_events)
                    .is_none_or(|maximum| events > maximum)
        }) {
            return Err(
                "numerical abandonment requires a positive cumulative event budget within the selected operation and replay bounds"
                    .into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct HoldDiagnosisSettings {
    pub(crate) queries: usize,
    pub(crate) disclosure: String,
}

impl HoldDiagnosisSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_HOLD_DIAGNOSIS_QUERIES
            || self.disclosure != "recorded_publication_state"
        {
            return Err(
                "hold diagnosis requires explicit recorded-publication-state disclosure and bounded queries"
                    .into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ReviewExplanationSettings {
    pub(crate) queries: usize,
    pub(crate) max_replay_events: usize,
    /// Cumulative original transitions for numerical histories. Each admitted
    /// cut pays its full length; model work retains the original recipe limits.
    pub(crate) numerical_replay_events: Option<usize>,
    pub(crate) disclosure: String,
}

impl ReviewExplanationSettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            max_replay_events: usize::try_from(fields.number("max_replay_events")?)
                .map_err(debug)?,
            numerical_replay_events: fields
                .optional_number("numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_REVIEW_EXPLANATION_QUERIES
            || self.max_replay_events == 0
            || self.max_replay_events > MAX_REVIEW_EXPLANATION_EVENTS
            || self.disclosure != "policy_and_congress_trace"
        {
            return Err("review explanation requires explicit policy-and-congress-trace disclosure and bounded replay".into());
        }
        if self.numerical_replay_events.is_some_and(|events| {
            events == 0
                || self
                    .queries
                    .checked_mul(self.max_replay_events)
                    .is_none_or(|maximum| events > maximum)
        }) {
            return Err("numerical review replay requires a positive cumulative event budget within the selected query and replay bounds".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PolicyReplaySettings {
    pub(crate) queries: usize,
    pub(crate) page_queries: usize,
    pub(crate) limits: ReplayLimits,
    pub(crate) disclosure: String,
}

impl PolicyReplaySettings {
    fn decode(value: Json) -> Result<Self, String> {
        let mut fields = Fields::new(value)?;
        let selected = Self {
            queries: usize::try_from(fields.number("queries")?).map_err(debug)?,
            page_queries: match fields.optional_number("page_queries")? {
                None => 0,
                Some(0) => {
                    return Err("explicit policy replay page_queries must be positive".into());
                }
                Some(value) => usize::try_from(value).map_err(debug)?,
            },
            limits: ReplayLimits {
                cases: usize::try_from(fields.number("cases")?).map_err(debug)?,
                input_bytes: usize::try_from(fields.number("input_bytes")?).map_err(debug)?,
            },
            disclosure: fields.text("disclosure")?,
        };
        fields.end()?;
        selected.validate()?;
        Ok(selected)
    }

    fn validate(&self) -> Result<(), String> {
        if self.queries == 0
            || self.queries > MAX_POLICY_REPLAY_QUERIES
            || self.page_queries > MAX_POLICY_REPLAY_PAGE_QUERIES
            || self.limits.cases == 0
            || self.limits.cases > MAX_REPLAY_CASES
            || self.limits.input_bytes == 0
            || self.limits.input_bytes > MAX_REPLAY_INPUT_BYTES
            || self.disclosure != "policy_and_case_traces"
        {
            return Err("policy replay requires explicit policy-and-case-traces disclosure and bounded work".into());
        }
        Ok(())
    }
}

impl Settings {
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        Self::decode(&read_regular(path, 16_384)?)
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut fields = Fields::new(
            strict_json::parse(
                bytes,
                Limits {
                    max_bytes: 16_384,
                    max_depth: 7,
                    max_items: 192,
                    max_string_bytes: 4_096,
                },
            )
            .map_err(debug)?,
        )?;
        if fields.text("schema")? != "fa.tower-operator-service/1" {
            return Err("unsupported Tower operator service schema".into());
        }
        let mut audience = Fields::new(fields.take("scope")?)?;
        let scope = Scope {
            tenant: audience.number("tenant")?,
            principal: audience.number("principal")?,
            run: audience.number("run")?,
            branch: audience.number("branch")?,
            authority: audience.number("authority")?,
            purpose: Purpose::Effect,
        };
        audience.end()?;
        let settings = Self {
            scope,
            socket: PathBuf::from(fields.text("socket")?),
            supervisor: identity(fields.take("supervisor")?)?,
            operator: identity(fields.take("operator")?)?,
            candidate_limit: fields.number("candidate_limit")?,
            connection_limit: fields.number("connection_limit")?,
            exchange_limit: fields.number("exchange_limit")?,
            response_bytes: fields
                .optional_number("response_bytes")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?
                .unwrap_or_else(|| PublicationLimits::default().max_response_bytes),
            runtime_ms: fields.number("runtime_ms")?,
            poll_ms: fields.number("poll_ms")?,
            inspection_queries: usize::try_from(fields.number("inspection_queries")?)
                .map_err(debug)?,
            explanation_queries: usize::try_from(fields.number("explanation_queries")?)
                .map_err(debug)?,
            explanation_replay_events: usize::try_from(fields.number("explanation_replay_events")?)
                .map_err(debug)?,
            explanation_numerical_replay_events: fields
                .optional_number("explanation_numerical_replay_events")?
                .map(usize::try_from)
                .transpose()
                .map_err(debug)?,
            explanation_disclosure: fields.text("explanation_disclosure")?,
            journal_tail: match fields.optional("journal_tail") {
                None | Some(Json::Null) => None,
                Some(value) => Some(JournalTailSettings::decode(value)?),
            },
            governance_ledger: match fields.optional("governance_ledger") {
                None | Some(Json::Null) => None,
                Some(value) => Some(GovernanceLedgerSettings::decode(value)?),
            },
            cost: match fields.optional("cost") {
                None | Some(Json::Null) => None,
                Some(value) => Some(CostSettings::decode(value)?),
            },
            mediation_verification: match fields.optional("mediation_verification") {
                None | Some(Json::Null) => None,
                Some(value) => Some(MediationVerificationSettings::decode(value)?),
            },
            request_history: match fields.optional("request_history") {
                None | Some(Json::Null) => None,
                Some(value) => Some(RequestHistorySettings::decode(value)?),
            },
            hold_diagnosis: match fields.optional("hold_diagnosis") {
                None | Some(Json::Null) => None,
                Some(value) => Some(HoldDiagnosisSettings::decode(value)?),
            },
            resolution: match fields.optional("resolution") {
                None | Some(Json::Null) => None,
                Some(value) => Some(ResolutionSettings::decode(value)?),
            },
            cancellation: match fields.optional("cancellation") {
                None | Some(Json::Null) => None,
                Some(value) => Some(CancellationSettings::decode(value)?),
            },
            abandonment: match fields.optional("abandonment") {
                None | Some(Json::Null) => None,
                Some(value) => Some(AbandonmentSettings::decode(value)?),
            },
            narrowing: match fields.optional("narrowing") {
                None | Some(Json::Null) => None,
                Some(value) => Some(NarrowingSettings::decode(value)?),
            },
            topology_control: match fields.optional("topology_control") {
                None | Some(Json::Null) => None,
                Some(value) => Some(TopologyControlSettings::decode(value)?),
            },
            stream_reset: match fields.optional("stream_reset") {
                None | Some(Json::Null) => None,
                Some(value) => Some(StreamResetSettings::decode(value)?),
            },
            convening: match fields.optional("convening") {
                None | Some(Json::Null) => None,
                Some(value) => Some(ConveningSettings::decode(value)?),
            },
            fence: match fields.optional("fence") {
                None | Some(Json::Null) => None,
                Some(value) => Some(FenceSettings::decode(value)?),
            },
            review_explanation: match fields.optional("review_explanation") {
                None | Some(Json::Null) => None,
                Some(value) => Some(ReviewExplanationSettings::decode(value)?),
            },
            policy_replay: match fields.optional("policy_replay") {
                None | Some(Json::Null) => None,
                Some(value) => Some(PolicyReplaySettings::decode(value)?),
            },
            policy_promotion: match fields.optional("policy_promotion") {
                None | Some(Json::Null) => None,
                Some(value) => Some(PolicyPromotionSettings::decode(value)?),
            },
            credibility_promotion: match fields.optional("credibility_promotion") {
                None | Some(Json::Null) => None,
                Some(value) => Some(CredibilityPromotionSettings::decode(value)?),
            },
            andon_window: match fields.optional("andon_window") {
                None | Some(Json::Null) => None,
                Some(value) => Some(AndonWindowSettings::decode(value)?),
            },
        };
        fields.end()?;
        settings.validate()?;
        Ok(settings)
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if !(PublicationLimits {
            max_response_bytes: self.response_bytes,
        })
        .valid()
        {
            return Err(
                "operator response_bytes exceeds the native publication response bounds".into(),
            );
        }
        if self.scope.purpose != Purpose::Effect
            || [
                self.scope.tenant,
                self.scope.principal,
                self.scope.run,
                self.scope.branch,
                self.scope.authority,
            ]
            .contains(&0)
        {
            return Err("operator audience identifiers must be nonzero in the effect scope".into());
        }
        let normalized: PathBuf = self.socket.components().collect();
        if !self.socket.is_absolute()
            || self.socket.file_name().is_none()
            || normalized.as_os_str() != self.socket.as_os_str()
            || self
                .socket
                .components()
                .any(|part| !matches!(part, Component::RootDir | Component::Normal(_)))
            || self.socket.as_os_str().as_encoded_bytes().contains(&0)
            || self.socket.as_os_str().as_encoded_bytes().len() > 100
        {
            return Err(
                "operator socket must be an absolute normalized path of at most 100 bytes".into(),
            );
        }
        if self.candidate_limit == 0
            || self.candidate_limit > MAX_PEER_CONNECTIONS
            || self.connection_limit == 0
            || self.connection_limit > self.candidate_limit
            || self.exchange_limit == 0
            || self.exchange_limit > MAX_CHANNEL_EXCHANGES
            || self.runtime_ms == 0
            || self.runtime_ms > 3_600_000
            || self.poll_ms == 0
            || self.poll_ms > 1_000
            || self.poll_ms > self.runtime_ms
            || self.inspection_queries > MAX_INSPECTION_QUERIES
            || self.explanation_queries > MAX_EXPLANATION_QUERIES
            || (self.inspection_queries == 0
                && self.explanation_queries == 0
                && self.journal_tail.is_none()
                && self.governance_ledger.is_none()
                && self.cost.is_none()
                && self.mediation_verification.is_none()
                && self.request_history.is_none()
                && self.hold_diagnosis.is_none()
                && self.resolution.is_none()
                && self.cancellation.is_none()
                && self.abandonment.is_none()
                && self.narrowing.is_none()
                && self.stream_reset.is_none()
                && self.topology_control.is_none()
                && self.convening.is_none()
                && self.fence.is_none()
                && self.review_explanation.is_none()
                && self.policy_replay.is_none()
                && self.policy_promotion.is_none()
                && self.credibility_promotion.is_none()
                && self.andon_window.is_none())
        {
            return Err("operator service work or lifetime limit is out of range".into());
        }
        if self.explanation_queries == 0 {
            if self.explanation_replay_events != 0
                || self.explanation_numerical_replay_events.is_some()
                || self.explanation_disclosure != "none"
            {
                return Err(
                    "disabled explanation requires no replay work and disclosure none".into(),
                );
            }
        } else if self.explanation_replay_events == 0
            || self.explanation_replay_events > MAX_EXPLANATION_EVENTS
            || self.explanation_disclosure != "policy_and_selected_witnesses"
        {
            return Err("explanation requires explicit policy-and-selected-witness disclosure and bounded replay".into());
        }
        if self
            .explanation_numerical_replay_events
            .is_some_and(|events| {
                events == 0
                    || self
                        .explanation_queries
                        .checked_mul(self.explanation_replay_events)
                        .is_none_or(|maximum| events > maximum)
            })
        {
            return Err("numerical admission explanation requires a positive cumulative event budget within the selected query and replay bounds".into());
        }
        if let Some(selected) = &self.policy_replay {
            selected.validate()?;
        }
        if let Some(selected) = &self.policy_promotion {
            selected.validate()?;
        }
        if let Some(selected) = &self.credibility_promotion {
            selected.validate()?;
        }
        if let Some(selected) = &self.andon_window {
            selected.validate()?;
        }
        if let Some(selected) = &self.journal_tail {
            selected.validate()?;
        }
        if let Some(selected) = &self.governance_ledger {
            selected.validate()?;
        }
        if let Some(selected) = &self.cost {
            selected.validate()?;
        }
        if let Some(selected) = &self.mediation_verification {
            selected.validate()?;
        }
        if let Some(selected) = &self.request_history {
            selected.validate()?;
        }
        if let Some(selected) = &self.hold_diagnosis {
            selected.validate()?;
        }
        if let Some(selected) = &self.review_explanation {
            selected.validate()?;
        }
        if let Some(selected) = &self.resolution {
            selected.validate()?;
        }
        if let Some(selected) = &self.cancellation {
            selected.validate()?;
        }
        if let Some(selected) = &self.abandonment {
            selected.validate()?;
        }
        if let Some(selected) = &self.narrowing {
            selected.validate()?;
        }
        if let Some(selected) = &self.convening {
            selected.validate()?;
        }
        if let Some(selected) = &self.stream_reset {
            selected.validate()?;
        }
        if let Some(selected) = &self.topology_control {
            selected.validate()?;
            if self.stream_reset.is_some() {
                return Err(
                    "one live opportunity cannot select both reset and topology control".into(),
                );
            }
        }
        if let Some(selected) = &self.fence {
            selected.validate()?;
        }
        Ok(())
    }

    /// Learned observation retains its original read-only defaults. Selecting
    /// reconciliation, request cancellation, unknown abandonment or admission stop
    /// requires explicit
    /// numerical work admission before clock/source acquisition, owner startup
    /// or listener creation.
    pub(crate) fn check_learned_operator(&self) -> Result<(), String> {
        self.check_numerical_operator("learned", false)
    }

    /// Only the separately selected learned governor composition may delegate
    /// a paid original approval into this learned operator.
    pub(crate) fn check_governed_learned_operator(&self) -> Result<(), String> {
        if self
            .policy_promotion
            .as_ref()
            .is_none_or(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(
                "governed learned promotion requires an explicit numerical replay budget".into(),
            );
        }
        self.check_numerical_operator("learned", true)
    }

    /// Native decoder histories require the same independent numerical work
    /// reservations. An ordinary allowance cannot silently fund reconstruction.
    pub(crate) fn check_generated_operator(&self) -> Result<(), String> {
        self.check_numerical_operator("native text", false)
    }

    /// Only the explicitly selected fresh-reset native lifecycle can consume
    /// this grant. Ordinary generation must not silently install a reset window.
    pub(crate) fn check_generated_stream_reset_operator(&self) -> Result<(), String> {
        if self
            .stream_reset
            .as_ref()
            .is_none_or(|selected| !selected.is_native())
        {
            return Err(
                "native stream reset requires its explicit native checkpoint and budget".into(),
            );
        }
        self.check_numerical_operator_selected("native stream reset", false, false)
    }

    /// Original-source control has its own finite grant. Selecting it does not
    /// select a policy campaign or pay for an unrelated promotion authority.
    pub(crate) fn check_generated_topology_operator(&self) -> Result<(), String> {
        self.topology_control
            .as_ref()
            .ok_or("native topology control requires an explicitly selected opportunity")?;
        self.check_numerical_operator_selected("native text", false, true)
    }

    /// Only native resident creation with separately selected governor custody
    /// may admit promotion. Its reconstruction allowance remains independent.
    pub(crate) fn check_governed_generated_operator(&self) -> Result<(), String> {
        if self
            .policy_promotion
            .as_ref()
            .is_none_or(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(
                "governed native promotion requires an explicit numerical replay budget".into(),
            );
        }
        self.check_numerical_operator("native text", true)
    }

    /// Only the resident mediated path can consume this explicit opportunity.
    /// Creation selects draw zero; anchored confirmed-Message recovery checks
    /// its exact retained boundary before source work and live role startup.
    pub(crate) fn check_governed_generated_topology_operator(&self) -> Result<(), String> {
        self.topology_control
            .as_ref()
            .ok_or("native topology control requires an explicitly selected opportunity")?;
        if self
            .policy_promotion
            .as_ref()
            .is_none_or(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(
                "governed native topology control requires an explicit numerical promotion budget"
                    .into(),
            );
        }
        self.check_numerical_operator_selected("native text", true, true)
    }

    fn check_numerical_operator(&self, profile: &str, governed: bool) -> Result<(), String> {
        self.check_numerical_operator_selected(profile, governed, profile == "learned")
    }

    fn check_numerical_operator_selected(
        &self,
        profile: &str,
        governed: bool,
        topology_selected: bool,
    ) -> Result<(), String> {
        self.validate()?;
        if self.topology_control.is_some() && !topology_selected {
            return Err(
                "live topology control requires an explicitly selected learned owner".into(),
            );
        }
        if let Some(selected) = &self.stream_reset
            && !((profile == "learned" && !selected.is_native())
                || (profile == "native stream reset" && selected.is_native()))
        {
            return Err(
                "live stream reset requires its explicitly selected original backend and lifecycle"
                    .into(),
            );
        }
        if self.policy_promotion.is_some() && !governed {
            return Err(
                "numerical policy promotion requires a separately selected governor".into(),
            );
        }
        if self
            .credibility_promotion
            .as_ref()
            .is_some_and(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(format!(
                "{profile} credibility promotion requires an explicit numerical replay budget"
            ));
        }
        if self
            .andon_window
            .as_ref()
            .is_some_and(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(format!(
                "{profile} Andon window registration requires an explicit numerical replay budget"
            ));
        }
        // Convening spends its separate successor allowance, not numerical
        // replay. Learned service admission additionally requires an original
        // nonpredictive native-model sequence with a fixed future roster.
        if self
            .narrowing
            .as_ref()
            .is_some_and(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(format!(
                "{profile} target-ceiling narrowing requires an explicit numerical replay budget"
            ));
        }
        if self
            .resolution
            .as_ref()
            .is_some_and(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(format!(
                "{profile} receipt reconciliation requires an explicit numerical replay budget"
            ));
        }
        if self
            .cancellation
            .as_ref()
            .is_some_and(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(format!(
                "{profile} request cancellation requires an explicit numerical replay budget"
            ));
        }
        if self
            .abandonment
            .as_ref()
            .is_some_and(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(format!(
                "{profile} unknown abandonment requires an explicit numerical replay budget"
            ));
        }
        if self
            .fence
            .as_ref()
            .is_some_and(|selected| selected.numerical_replay_events.is_none())
        {
            return Err(format!(
                "{profile} admission stop requires an explicit numerical replay budget"
            ));
        }
        Ok(())
    }

    /// Audience and declared server identity must match the original service.
    /// The operator identity is independently selected, never inherited from
    /// the actor or reviewer and never widened by connecting to another socket.
    pub(super) fn check_actor(&self, actor: &Profile) -> Result<(), String> {
        self.validate()?;
        if self.scope != actor.scope || self.supervisor != actor.supervisor {
            return Err(
                "operator audience/server identity does not match the original actor service"
                    .into(),
            );
        }
        if self.socket == actor.socket {
            return Err("operator and actor sockets must be distinct".into());
        }
        self.check_directory()
    }

    /// The AI goes on for as long as its service runs. If the operator's service
    /// ended earlier, nobody could stop the AI from another machine after that.
    pub(crate) fn check_lasts(&self, service: Duration) -> Result<(), String> {
        if self.fence.is_some() && Duration::from_millis(self.runtime_ms) < service {
            return Err(format!(
                "with fence, the operator's runtime_ms must last as long as the service, which can run for {} ms",
                service.as_millis()
            ));
        }
        Ok(())
    }

    /// Preflight before source, time or persistent setup. Existing files,
    /// sockets and symlinks are never replaced to make the sidecar start.
    pub(crate) fn check_host(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        additional_sockets: &[&Path],
    ) -> Result<(), String> {
        self.check_ordinary_operator()?;
        self.check_host_selected(config, actor, reviewer, additional_sockets)
    }

    pub(super) fn check_ordinary_operator(&self) -> Result<(), String> {
        self.validate()?;
        if self.stream_reset.is_some() {
            return Err(
                "live stream reset requires an explicitly selected learned generation checkpoint"
                    .into(),
            );
        }
        if self.topology_control.is_some() {
            return Err("live topology control requires an explicitly selected learned generation opportunity".into());
        }
        Ok(())
    }

    /// Only learned admission may select a live reset opportunity. All other
    /// operator host paths refuse it before source, asset or store acquisition.
    pub(crate) fn check_learned_host(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        additional_sockets: &[&Path],
    ) -> Result<(), String> {
        self.check_host_selected(config, actor, reviewer, additional_sockets)
    }

    /// Preserve the original audience, credentials and endpoint checks while
    /// admitting only the separately selected same-owner native reset workflow.
    pub(crate) fn check_generated_stream_reset_host(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        additional_sockets: &[&Path],
    ) -> Result<(), String> {
        self.check_generated_stream_reset_operator()?;
        self.check_host_selected(config, actor, reviewer, additional_sockets)
    }

    /// The native resident caller separately proves new mediated first-Message
    /// custody. Reuse every original audience, credential and endpoint check;
    /// ordinary and recovered host admission keep their existing refusal.
    pub(crate) fn check_generated_topology_host(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        additional_sockets: &[&Path],
    ) -> Result<(), String> {
        self.check_governed_generated_topology_operator()?;
        self.check_host_selected(config, actor, reviewer, additional_sockets)
    }

    /// The original resident scheduler proves the same quiet Message boundary
    /// for independently selected control without installing a campaign guard.
    pub(crate) fn check_independent_generated_topology_host(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        additional_sockets: &[&Path],
    ) -> Result<(), String> {
        self.check_generated_topology_operator()?;
        self.check_host_selected(config, actor, reviewer, additional_sockets)
    }

    fn check_host_selected(
        &self,
        config: &Config,
        actor: &Profile,
        reviewer: &PeerProfile,
        additional_sockets: &[&Path],
    ) -> Result<(), String> {
        actor.check_host(config)?;
        reviewer.check_host(config)?;
        self.check_actor(actor)?;
        if self.scope != config.profile.delivery.scope
            || self.socket == reviewer.socket(actor.request)
            || self.socket == super::super::super::control::socket_path(reviewer, actor.request)
            || additional_sockets.contains(&self.socket.as_path())
        {
            return Err("operator audience or socket conflicts with the original service".into());
        }
        if let Some(selected) = &self.fence {
            selected.check_journal(config.profile.delivery.limits.events)?;
        }
        self.check_lasts(Duration::from_millis(
            actor.runtime_ms.min(config.timing.runtime_ms),
        ))?;
        self.check_unbound()
    }

    pub(super) fn check_unbound(&self) -> Result<(), String> {
        match fs::symlink_metadata(&self.socket) {
            Ok(_) => Err("operator socket path already exists; no replacement is permitted".into()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(debug(error)),
        }
    }

    /// Public client-side check: no private Config, source or journal is read.
    pub(crate) fn check_directory(&self) -> Result<(), String> {
        self.validate()?;
        let metadata = fs::symlink_metadata(
            self.socket
                .parent()
                .ok_or("missing operator socket directory")?,
        )
        .map_err(debug)?;
        if !metadata.is_dir()
            || metadata.file_type().is_symlink()
            || metadata.mode() & 0o022 != 0
            || metadata.uid() != self.supervisor.uid()
            || metadata.gid() != self.supervisor.gid()
        {
            return Err(
                "operator socket directory must be supervisor-owned and not group/other writable"
                    .into(),
            );
        }
        Ok(())
    }

    /// Opens the service's socket for the supervisor's user and group.
    pub(in crate::workflow) fn bind(&self) -> Result<BoundSocket, String> {
        let owner = (self.supervisor.uid(), self.supervisor.gid());
        BoundSocket::bind(&self.socket, Some(owner))
    }
}

fn identity(value: Json) -> Result<PeerPolicy, String> {
    let mut fields = Fields::new(value)?;
    let uid = u32::try_from(fields.number("uid")?).map_err(debug)?;
    let gid = u32::try_from(fields.number("gid")?).map_err(debug)?;
    let pid = match fields.take("pid")? {
        Json::Null => None,
        value => Some(
            u32::try_from(
                value
                    .as_u64()
                    .ok_or("pid must be null or an unsigned integer")?,
            )
            .map_err(debug)?,
        ),
    };
    fields.end()?;
    PeerPolicy::new(uid, gid, pid).map_err(debug)
}

struct Fields(BTreeMap<String, Json>);
impl Fields {
    fn new(value: Json) -> Result<Self, String> {
        match value {
            Json::Object(fields) => Ok(Self(fields)),
            _ => Err("expected operator profile object".into()),
        }
    }
    fn take(&mut self, name: &str) -> Result<Json, String> {
        self.0
            .remove(name)
            .ok_or_else(|| format!("missing operator field {name}"))
    }
    fn optional(&mut self, name: &str) -> Option<Json> {
        self.0.remove(name)
    }
    fn text(&mut self, name: &str) -> Result<String, String> {
        self.take(name)?
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("{name} must be text"))
    }
    fn number(&mut self, name: &str) -> Result<u64, String> {
        self.take(name)?
            .as_u64()
            .ok_or_else(|| format!("{name} must be an unsigned integer"))
    }
    fn optional_number(&mut self, name: &str) -> Result<Option<u64>, String> {
        self.optional(name)
            .map(|value| {
                value
                    .as_u64()
                    .ok_or_else(|| format!("{name} must be an unsigned integer"))
            })
            .transpose()
    }
    fn end(self) -> Result<(), String> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err("unknown operator service field".into())
        }
    }
}
