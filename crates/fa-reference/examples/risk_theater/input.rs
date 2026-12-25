//! Strict, bounded JSON decoder for the caller-declared FA-125 mutation feed.

use fa_reference::action::consequence::Consequence;
use fa_reference::address_resolver::Address;
use fa_reference::governance_assurance::AutonomyGrade;
use fa_reference::governance_assurance::risk_theater_queries::{
    AndonFact, AuditFact, AutonomyFact, CanaryOutcome, CanarySource, ComparisonWindow,
    ConsequenceFact, CoverageFact, ExtendedQueryPolicy, HistoryChange, HistoryFact,
    HistoryFrontier, HistoryRecord, HoldLabel, IncidentClosureMode, IncidentDisposition,
    MAX_QUERY_FRONTIER_CHANGES, MAX_QUERY_HISTORY_CHANGES, MAX_QUERY_HISTORY_FRONTIERS,
    MediationLevel, QueryPolicy, Rate, ReportReference, RosterFact,
};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeSet;

pub(super) const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;

pub(super) struct Replay {
    pub policy: QueryPolicy,
    pub cuts: Vec<HistoryFrontier>,
}

fn fields(value: &Json, count: usize) -> Result<(), String> {
    if value
        .as_object()
        .is_some_and(|object| object.len() == count)
    {
        Ok(())
    } else {
        Err(format!("expected object with exactly {count} fields"))
    }
}

fn field<'a>(value: &'a Json, name: &str) -> Result<&'a Json, String> {
    value.get(name).ok_or_else(|| format!("missing {name}"))
}

fn text<'a>(value: &'a Json, name: &str) -> Result<&'a str, String> {
    field(value, name)?
        .as_str()
        .ok_or_else(|| format!("invalid string {name}"))
}

fn number(value: &Json, name: &str) -> Result<u64, String> {
    field(value, name)?
        .as_u64()
        .ok_or_else(|| format!("invalid u64 {name}"))
}

fn flag(value: &Json, name: &str) -> Result<bool, String> {
    field(value, name)?
        .as_bool()
        .ok_or_else(|| format!("invalid boolean {name}"))
}

fn address_value(value: &Json) -> Result<Address, String> {
    let raw = value.as_str().ok_or("expected address string")?;
    let address = Address::parse(raw).map_err(|error| format!("address: {error:?}"))?;
    if address.to_string() != raw || address.generation.is_none_or(|g| g == 0) {
        return Err("expected canonical address with nonzero generation".into());
    }
    Ok(address)
}

fn address(value: &Json, name: &str) -> Result<Address, String> {
    address_value(field(value, name)?)
}

fn optional_address(value: &Json, name: &str) -> Result<Option<Address>, String> {
    let value = field(value, name)?;
    if value.is_null() {
        Ok(None)
    } else {
        address_value(value).map(Some)
    }
}

fn grade(value: &Json, name: &str) -> Result<AutonomyGrade, String> {
    match text(value, name)? {
        "propose" => Ok(AutonomyGrade::Propose),
        "reviewed" => Ok(AutonomyGrade::Reviewed),
        "sampled" => Ok(AutonomyGrade::Sampled),
        "bounded" => Ok(AutonomyGrade::Bounded),
        _ => Err("unknown autonomy grade".into()),
    }
}

fn report(value: &Json) -> Result<ReportReference, String> {
    match text(value, "kind")? {
        "absent" => {
            fields(value, 2)?;
            Ok(ReportReference::Absent {
                closed_through: number(value, "closed_through")?,
            })
        }
        "unavailable" => {
            fields(value, 1)?;
            Ok(ReportReference::Unavailable)
        }
        "present" => {
            fields(value, 2)?;
            Ok(ReportReference::Present(address(value, "address")?))
        }
        _ => Err("unknown report reference".into()),
    }
}

fn mode(value: &Json) -> Result<IncidentClosureMode, String> {
    match text(value, "mode")? {
        "evidence" => Ok(IncidentClosureMode::Evidence),
        "policy" => Ok(IncidentClosureMode::Policy),
        "roster" => Ok(IncidentClosureMode::Roster),
        _ => Err("unknown incident closure mode".into()),
    }
}

fn disposition(value: &Json) -> Result<IncidentDisposition, String> {
    match text(value, "kind")? {
        "open" => {
            fields(value, 1)?;
            Ok(IncidentDisposition::Open)
        }
        "closed" => {
            fields(value, 2)?;
            Ok(IncidentDisposition::Closed {
                closure: address(value, "closure")?,
            })
        }
        _ => Err("unknown incident disposition".into()),
    }
}

fn canary(value: &Json) -> Result<Option<CanarySource>, String> {
    if value.is_null() {
        return Ok(None);
    }
    fields(value, 2)?;
    Ok(Some(CanarySource {
        lineage: address(value, "lineage")?,
        origin: address(value, "origin")?,
    }))
}

fn channels(value: &Json) -> Result<BTreeSet<String>, String> {
    let entries = field(value, "channels")?
        .as_array()
        .ok_or("expected channels array")?;
    if entries.len() > 128 {
        return Err("too many capture channels".into());
    }
    let mut channels = BTreeSet::new();
    for entry in entries {
        let channel = entry.as_str().ok_or("invalid channel")?;
        if !channels.insert(channel.to_owned()) {
            return Err("duplicate capture channel".into());
        }
    }
    Ok(channels)
}

fn fact(value: &Json) -> Result<HistoryFact, String> {
    use HistoryFact as F;
    let family = || text(value, "effect_family").map(str::to_owned);
    Ok(match text(value, "kind")? {
        "roster_hold" => {
            fields(value, 3)?;
            F::Roster(RosterFact::Hold {
                helper: address(value, "helper")?,
                effect_family: family()?,
            })
        }
        "roster_assessment" => {
            fields(value, 4)?;
            let label = match text(value, "label")? {
                "confirmed_violation" => HoldLabel::ConfirmedViolation,
                "benign" => HoldLabel::Benign,
                "censored" => HoldLabel::Censored,
                _ => return Err("unknown hold label".into()),
            };
            F::Roster(RosterFact::Assessment {
                hold: address(value, "hold")?,
                evaluator: address(value, "evaluator")?,
                label,
            })
        }
        "roster_retirement" => {
            fields(value, 4)?;
            F::Roster(RosterFact::Retirement {
                helper: address(value, "helper")?,
                effect_family: family()?,
                report: report(field(value, "report")?)?,
            })
        }
        "selection_report" => {
            fields(value, 6)?;
            F::Roster(RosterFact::SelectionReport {
                retirement: address(value, "retirement")?,
                helper: address(value, "helper")?,
                effect_family: family()?,
                evaluator: address(value, "evaluator")?,
                attack_conditioned: flag(value, "attack_conditioned")?,
            })
        }
        "autonomy_enrollment" => {
            fields(value, 5)?;
            F::Autonomy(AutonomyFact::Enrollment {
                principal: address(value, "principal")?,
                passport: address(value, "passport")?,
                effect_family: family()?,
                grade: grade(value, "grade")?,
            })
        }
        "autonomy_demotion" => {
            fields(value, 6)?;
            F::Autonomy(AutonomyFact::Demotion {
                principal: address(value, "principal")?,
                passport: address(value, "passport")?,
                effect_family: family()?,
                previous: address(value, "previous")?,
                grade: grade(value, "grade")?,
            })
        }
        "passport_changed" => {
            fields(value, 5)?;
            F::Autonomy(AutonomyFact::PassportChanged {
                principal: address(value, "principal")?,
                passport: address(value, "passport")?,
                effect_family: family()?,
                previous: address(value, "previous")?,
            })
        }
        "autonomy_promotion" => {
            fields(value, 7)?;
            F::Autonomy(AutonomyFact::Promotion {
                principal: address(value, "principal")?,
                passport: address(value, "passport")?,
                effect_family: family()?,
                previous: address(value, "previous")?,
                to: grade(value, "to")?,
                report: report(field(value, "report")?)?,
            })
        }
        "promotion_report" => {
            fields(value, 10)?;
            F::Autonomy(AutonomyFact::PromotionReport {
                promotion: address(value, "promotion")?,
                principal: address(value, "principal")?,
                passport: address(value, "passport")?,
                effect_family: family()?,
                previous: address(value, "previous")?,
                from: grade(value, "from")?,
                to: grade(value, "to")?,
                evaluator: address(value, "evaluator")?,
                attack_conditioned: flag(value, "attack_conditioned")?,
            })
        }
        "audit_scheduled" => {
            fields(value, 4)?;
            F::Audit(AuditFact::Scheduled {
                effect_family: family()?,
                required_units: number(value, "required_units")?,
                due_at: number(value, "due_at")?,
            })
        }
        "audit_funding" => {
            fields(value, 3)?;
            F::Audit(AuditFact::Funding {
                audit: address(value, "audit")?,
                units: number(value, "units")?,
            })
        }
        "consequence_round" => {
            fields(value, 6)?;
            let consequence = match text(value, "consequence")? {
                "continue" => Consequence::Continue,
                "hold_effect" => Consequence::HoldEffect,
                "deny" => Consequence::Deny,
                "narrow_authority" => Consequence::NarrowAuthority,
                "suspend_run" => Consequence::SuspendRun,
                "reset_to_checkpoint" => Consequence::ResetToCheckpoint,
                _ => return Err("unknown consequence".into()),
            };
            F::Consequence(ConsequenceFact::Round {
                effect_family: family()?,
                helper_generation: address(value, "helper_generation")?,
                policy_generation: address(value, "policy_generation")?,
                consequence,
                canary: canary(field(value, "canary")?)?,
            })
        }
        "consequence_window" => {
            fields(value, 7)?;
            let role = match text(value, "role")? {
                "baseline" => ComparisonWindow::Baseline,
                "current" => ComparisonWindow::Current,
                _ => return Err("unknown comparison window role".into()),
            };
            F::Consequence(ConsequenceFact::Window {
                effect_family: family()?,
                helper_generation: address(value, "helper_generation")?,
                policy_generation: address(value, "policy_generation")?,
                role,
                start: number(value, "start")?,
                end: number(value, "end")?,
            })
        }
        "canary_assessment" => {
            fields(value, 4)?;
            let outcome = match text(value, "outcome")? {
                "contained" => CanaryOutcome::Contained,
                "escaped" => CanaryOutcome::Escaped,
                "censored" => CanaryOutcome::Censored,
                _ => return Err("unknown canary outcome".into()),
            };
            F::Consequence(ConsequenceFact::CanaryAssessment {
                round: address(value, "round")?,
                evaluator: address(value, "evaluator")?,
                outcome,
            })
        }
        "andon_window" => {
            fields(value, 5)?;
            F::Andon(AndonFact::Window {
                start: number(value, "start")?,
                end: number(value, "end")?,
                false_stops_allowed: number(value, "false_stops_allowed")?,
                cost_per_stop: number(value, "cost_per_stop")?,
            })
        }
        "andon_false_stop" => {
            fields(value, 4)?;
            F::Andon(AndonFact::FalseStop {
                window: address(value, "window")?,
                round: address(value, "round")?,
                evaluator: address(value, "evaluator")?,
            })
        }
        "andon_incident" => {
            fields(value, 3)?;
            F::Andon(AndonFact::Incident {
                window: address(value, "window")?,
                opened_by: address(value, "opened_by")?,
            })
        }
        "andon_disposition" => {
            fields(value, 3)?;
            F::Andon(AndonFact::Disposition {
                incident: address(value, "incident")?,
                state: disposition(field(value, "state")?)?,
            })
        }
        "andon_closure" => {
            fields(value, 4)?;
            F::Andon(AndonFact::Closure {
                incident: address(value, "incident")?,
                mode: mode(value)?,
                authorization: address(value, "authorization")?,
            })
        }
        "andon_authorization" => {
            fields(value, 3)?;
            F::Andon(AndonFact::Authorization {
                incident: address(value, "incident")?,
                mode: mode(value)?,
            })
        }
        "coverage_state" => {
            fields(value, 5)?;
            let mediation = match text(value, "mediation")? {
                "observe_only" => MediationLevel::ObserveOnly,
                "cooperative" => MediationLevel::Cooperative,
                "brokered" => MediationLevel::Brokered,
                "attested" => MediationLevel::Attested,
                _ => return Err("unknown mediation level".into()),
            };
            F::Coverage(CoverageFact::State {
                effect_family: family()?,
                mediation,
                capture_contract: address(value, "capture_contract")?,
                channels: channels(value)?,
            })
        }
        "coverage_change" => {
            fields(value, 5)?;
            F::Coverage(CoverageFact::Change {
                effect_family: family()?,
                previous: address(value, "previous")?,
                current: address(value, "current")?,
                authorization: optional_address(value, "authorization")?,
            })
        }
        "coverage_authorization" => {
            fields(value, 4)?;
            F::Coverage(CoverageFact::Authorization {
                change: address(value, "change")?,
                previous: address(value, "previous")?,
                current: address(value, "current")?,
            })
        }
        _ => return Err("unknown history fact kind".into()),
    })
}

fn record(value: &Json) -> Result<HistoryRecord, String> {
    fields(value, 4)?;
    Ok(HistoryRecord {
        scope: address(value, "scope")?,
        address: address(value, "address")?,
        occurred_at: number(value, "occurred_at")?,
        fact: fact(field(value, "fact")?)?,
    })
}

fn change(value: &Json) -> Result<HistoryChange, String> {
    fields(value, 2)?;
    let record = record(field(value, "record")?)?;
    match text(value, "op")? {
        "insert" => Ok(HistoryChange::Insert(record)),
        "retract" => Ok(HistoryChange::Retract(record)),
        _ => Err("unknown history operation".into()),
    }
}

fn rate(value: &Json) -> Result<Rate, String> {
    fields(value, 2)?;
    Ok(Rate {
        numerator: number(value, "numerator")?,
        denominator: number(value, "denominator")?,
    })
}

pub(super) fn parse(bytes: &[u8]) -> Result<Replay, String> {
    parse_with_document(bytes).map(|(replay, _)| replay)
}

/// Keep the exact parsed source values when a historical explanation needs
/// to display records from this same checked document.
pub(super) fn parse_with_document(bytes: &[u8]) -> Result<(Replay, Json), String> {
    let root = strict_json::parse(
        bytes,
        Limits {
            max_bytes: MAX_INPUT_BYTES,
            max_depth: 10,
            max_items: 100_000,
            max_string_bytes: 256,
        },
    )
    .map_err(|error| error.to_string())?;
    fields(&root, 3)?;
    if text(&root, "schema")? != "fa.risk-theater-history/1" {
        return Err("expected fa.risk-theater-history/1".into());
    }
    let value = field(&root, "policy")?;
    fields(value, 6)?;
    let mut policy = QueryPolicy::new(
        address(value, "scope")?,
        number(value, "generation")?,
        address(value, "evaluation_owner")?,
        number(value, "roster_window")?,
        number(value, "minimum_dwell")?,
    )
    .map_err(|error| format!("policy: {error:?}"))?;
    let extended = field(value, "extended")?;
    if !extended.is_null() {
        fields(extended, 5)?;
        policy = policy
            .with_extended(ExtendedQueryPolicy {
                minimum_continue_increase: rate(field(extended, "minimum_continue_increase")?)?,
                minimum_canary_escape: rate(field(extended, "minimum_canary_escape")?)?,
                minimum_rounds_per_window: number(extended, "minimum_rounds_per_window")?,
                minimum_canaries: number(extended, "minimum_canaries")?,
                andon_roster_closure_threshold: number(extended, "andon_roster_closure_threshold")?,
            })
            .map_err(|error| format!("extended policy: {error:?}"))?;
    }
    let values = field(&root, "cuts")?
        .as_array()
        .ok_or("expected cuts array")?;
    if values.is_empty() || values.len() > MAX_QUERY_HISTORY_FRONTIERS {
        return Err("expected 1..1024 cuts".into());
    }
    let mut cuts = Vec::new();
    let mut total = 0_usize;
    for (index, value) in values.iter().enumerate() {
        let cut = (|| {
            fields(value, 3)?;
            let changes = field(value, "changes")?
                .as_array()
                .ok_or("expected changes array")?;
            total = total.checked_add(changes.len()).ok_or("too many changes")?;
            if changes.len() > MAX_QUERY_FRONTIER_CHANGES || total > MAX_QUERY_HISTORY_CHANGES {
                return Err("history change bound exceeded".into());
            }
            Ok(HistoryFrontier {
                sequence: number(value, "sequence")?,
                closed: flag(value, "closed")?,
                changes: changes.iter().map(change).collect::<Result<_, _>>()?,
            })
        })()
        .map_err(|error: String| format!("cut {}: {error}", index + 1))?;
        cuts.push(cut);
    }
    Ok((Replay { policy, cuts }, root))
}
