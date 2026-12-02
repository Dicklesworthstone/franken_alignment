//! Evaluate all six FA-125 queries over an explicit, replayable mutation feed.
#![forbid(unsafe_code)]

#[path = "risk_theater/input.rs"]
mod input;
#[path = "risk_theater/audit_oracle.rs"]
mod audit_oracle;

use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    QueryPolicy, Rate,
    incidents::{IncidentChange, IncidentEvent, IncidentMonitor, IncidentSupportState},
};
use std::fmt::{self, Write};
use std::io::{self, Read, Write as IoWrite};
use std::process::ExitCode;

const MAX_REPORT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Default)]
struct Report(String);

impl Write for Report {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if text.len() > MAX_REPORT_BYTES - self.0.len() {
            return Err(fmt::Error);
        }
        self.0.push_str(text);
        Ok(())
    }
}

fn quoted(out: &mut Report, text: &str) -> fmt::Result {
    out.write_char('"')?;
    for c in text.chars() {
        match c {
            '"' => out.write_str("\\\"")?,
            '\\' => out.write_str("\\\\")?,
            c if c <= '\u{001f}' => write!(out, "\\u{:04x}", c as u32)?,
            c => out.write_char(c)?,
        }
    }
    out.write_char('"')
}

fn family_name(family: RiskTheaterFamily) -> &'static str {
    match family {
        RiskTheaterFamily::ConsequenceDrift => "consequence_drift",
        RiskTheaterFamily::AndonClosureMode => "andon_closure_mode",
        RiskTheaterFamily::RosterChurnNearHolds => "roster_churn_near_holds",
        RiskTheaterFamily::CoverageErosion => "coverage_erosion",
        RiskTheaterFamily::AutonomyInflation => "autonomy_inflation",
        RiskTheaterFamily::AuditFloorStarvation => "audit_floor_starvation",
    }
}

fn rate(out: &mut Report, value: Rate) -> fmt::Result {
    write!(out, r#"{{"numerator":{},"denominator":{}}}"#, value.numerator, value.denominator)
}

fn profile(out: &mut Report, policy: &QueryPolicy) -> fmt::Result {
    out.write_str(r#"{"row":"profile","schema":"fa.risk-theater-report/1","source_basis":"caller_declared","effect_authority":false,"native_incident_authority":false,"policy":{"scope":"#)?;
    quoted(out, &policy.scope().to_string())?;
    write!(out, r#","generation":{},"evaluation_owner":"#, policy.generation())?;
    quoted(out, &policy.evaluation_owner().to_string())?;
    write!(out, r#","roster_window":{},"minimum_dwell":{},"extended":"#,
        policy.roster_window(), policy.minimum_dwell())?;
    if let Some(extended) = policy.extended() {
        out.write_str(r#"{"minimum_continue_increase":"#)?;
        rate(out, extended.minimum_continue_increase)?;
        out.write_str(r#","minimum_canary_escape":"#)?;
        rate(out, extended.minimum_canary_escape)?;
        write!(out, r#","minimum_rounds_per_window":{},"minimum_canaries":{},"andon_roster_closure_threshold":{}}}"#,
            extended.minimum_rounds_per_window, extended.minimum_canaries,
            extended.andon_roster_closure_threshold)?;
    } else {
        out.write_str("null")?;
    }
    out.write_str("}}\n")
}

fn event(out: &mut Report, event: &IncidentEvent) -> fmt::Result {
    let change = match event.change {
        IncidentChange::Opened => "opened",
        IncidentChange::SupportChanged => "support_changed",
        IncidentChange::Withdrawn => "withdrawn",
        IncidentChange::Reopened => "reopened",
        IncidentChange::CompletenessChanged => "completeness_changed",
    };
    let incident = &event.incident;
    let state = match incident.state {
        IncidentSupportState::Supported => "supported",
        IncidentSupportState::Unsupported => "unsupported",
    };
    write!(out, r#"{{"row":"incident","sequence":{},"ordinal":{},"change":"{change}","state":"{state}","address":"#,
        event.sequence, event.ordinal)?;
    quoted(out, &incident.address.to_string())?;
    write!(out, r#","family":"{}","subject":"#, family_name(incident.family))?;
    quoted(out, &incident.subject.to_string())?;
    out.write_str(r#","reason":"#)?;
    quoted(out, incident.reason)?;
    write!(out, r#","opened_at":{},"episode":{},"family_complete":{},"evidence_sequence":{},"proof_sets":["#,
        incident.opened_at, incident.episode, incident.family_complete,
        incident.last_supported_sequence)?;
    for (index, finding) in incident.last_supported_findings.iter().enumerate() {
        if index != 0 { out.write_char(',')?; }
        out.write_char('[')?;
        for (index, address) in finding.support.iter().enumerate() {
            if index != 0 { out.write_char(',')?; }
            quoted(out, &address.to_string())?;
        }
        out.write_char(']')?;
    }
    out.write_str("]}\n")
}

/// Stage the entire report before writing stdout. A malformed or incomplete
/// final boundary cannot leave behind a successful-looking output prefix.
fn replay(bytes: &[u8]) -> Result<String, String> {
    let input = input::parse(bytes)?;
    let mut monitor = IncidentMonitor::new(input.policy).map_err(|e| format!("policy: {e:?}"))?;
    let mut out = Report::default();
    let oversized = |_: fmt::Error| "report exceeds 4 MiB";
    profile(&mut out, monitor.policy()).map_err(oversized)?;
    for (index, cut) in input.cuts.iter().enumerate() {
        let update = monitor.apply_frontier(cut)
            .map_err(|e| format!("cut {}: {e:?}", cut.sequence))?;
        audit_oracle::verify(
            &input.cuts[..=index],
            update.query.family(RiskTheaterFamily::AuditFloorStarvation),
        ).map_err(|e| format!("audit verification at cut {}: {e}", cut.sequence))?;
        for family in update.query.families() {
            let knowledge = if family.complete { "known" } else { "unknown" };
            write!(out, r#"{{"row":"family","sequence":{},"family":"{}","knowledge":"{knowledge}","complete":{},"positive_findings":{},"unknown_reason":"#,
                cut.sequence, family_name(family.family), family.complete, update.query.kernel().scores[&family.family])
                .map_err(oversized)?;
            out.write_str(if family.complete { "null" } else { r#""incomplete_declared_history""# })
                .map_err(oversized)?;
            out.write_str("}\n").map_err(oversized)?;
        }
        for change in &update.events {
            event(&mut out, change).map_err(oversized)?;
        }
    }
    monitor.verify_kernel().map_err(|e| format!("weighted relation verification: {e:?}"))?;
    let supported = monitor.incidents()
        .filter(|i| i.state == IncidentSupportState::Supported).count();
    writeln!(out, r#"{{"row":"complete","boundaries":{},"retained_incidents":{},"supported_incidents":{supported},"incident_events":{},"weighted_relation_verified":true,"semantic_oracle_verified":false,"semantic_oracle_verified_families":["audit_floor_starvation"],"source_authenticated":false}}"#,
        monitor.source_history().len(), monitor.incidents().count(), monitor.events().len())
        .map_err(oversized)?;
    Ok(out.0)
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().ok_or("usage: risk_theater HISTORY.json")?;
    if args.next().is_some() {
        return Err("usage: risk_theater HISTORY.json".into());
    }
    if !std::fs::metadata(&path).map_err(|e| e.to_string())?.is_file() {
        return Err("expected a regular history file".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("expected a regular history file".into());
    }
    let mut bytes = Vec::new();
    file.take(input::MAX_INPUT_BYTES as u64 + 1).read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let report = replay(&bytes)?;
    io::stdout().lock().write_all(report.as_bytes()).map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("risk_theater: {error}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
#[path = "risk_theater/tests.rs"]
mod tests;
