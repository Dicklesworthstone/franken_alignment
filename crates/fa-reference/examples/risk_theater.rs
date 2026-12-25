//! Evaluate all six FA-125 queries over an explicit, replayable mutation feed.
#![forbid(unsafe_code)]

#[path = "risk_theater/andon_oracle.rs"]
mod andon_oracle;
#[path = "risk_theater/audit_oracle.rs"]
mod audit_oracle;
#[path = "risk_theater/autonomy_oracle.rs"]
mod autonomy_oracle;
#[path = "risk_theater/consequence_oracle.rs"]
mod consequence_oracle;
#[path = "risk_theater/coverage_oracle.rs"]
mod coverage_oracle;
#[path = "risk_theater/explain.rs"]
mod explain;
#[path = "risk_theater/input.rs"]
mod input;
#[path = "risk_theater/roster_oracle.rs"]
mod roster_oracle;

use fa_reference::governance_assurance::RiskTheaterFamily;
use fa_reference::governance_assurance::risk_theater_queries::{
    HistoryFrontier, QueryPolicy, Rate,
    incidents::{
        IncidentChange, IncidentEvent, IncidentMonitor, IncidentSupportState, IncidentUpdate,
        RiskIncident,
    },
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
    write!(
        out,
        r#"{{"numerator":{},"denominator":{}}}"#,
        value.numerator, value.denominator
    )
}

fn profile(out: &mut Report, policy: &QueryPolicy, schema: &str) -> fmt::Result {
    out.write_str(r#"{"row":"profile","schema":"#)?;
    quoted(out, schema)?;
    out.write_str(r#","source_basis":"caller_declared","effect_authority":false,"native_incident_authority":false,"policy":{"scope":"#)?;
    quoted(out, &policy.scope().to_string())?;
    write!(
        out,
        r#","generation":{},"evaluation_owner":"#,
        policy.generation()
    )?;
    quoted(out, &policy.evaluation_owner().to_string())?;
    write!(
        out,
        r#","roster_window":{},"minimum_dwell":{},"extended":"#,
        policy.roster_window(),
        policy.minimum_dwell()
    )?;
    if let Some(extended) = policy.extended() {
        out.write_str(r#"{"minimum_continue_increase":"#)?;
        rate(out, extended.minimum_continue_increase)?;
        out.write_str(r#","minimum_canary_escape":"#)?;
        rate(out, extended.minimum_canary_escape)?;
        write!(
            out,
            r#","minimum_rounds_per_window":{},"minimum_canaries":{},"andon_roster_closure_threshold":{}}}"#,
            extended.minimum_rounds_per_window,
            extended.minimum_canaries,
            extended.andon_roster_closure_threshold
        )?;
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
    write!(
        out,
        r#"{{"row":"incident","sequence":{},"ordinal":{},"change":"{change}","#,
        event.sequence, event.ordinal
    )?;
    incident_fields(out, &event.incident)
}

fn incident_fields(out: &mut Report, incident: &RiskIncident) -> fmt::Result {
    let state = match incident.state {
        IncidentSupportState::Supported => "supported",
        IncidentSupportState::Unsupported => "unsupported",
    };
    write!(out, r#""state":"{state}","address":"#)?;
    quoted(out, &incident.address.to_string())?;
    write!(
        out,
        r#","family":"{}","subject":"#,
        family_name(incident.family)
    )?;
    quoted(out, &incident.subject.to_string())?;
    out.write_str(r#","reason":"#)?;
    quoted(out, incident.reason)?;
    write!(
        out,
        r#","opened_at":{},"episode":{},"family_complete":{},"evidence_sequence":{},"proof_sets":["#,
        incident.opened_at,
        incident.episode,
        incident.family_complete,
        incident.last_supported_sequence
    )?;
    for (index, finding) in incident.last_supported_findings.iter().enumerate() {
        if index != 0 {
            out.write_char(',')?;
        }
        out.write_char('[')?;
        for (index, address) in finding.support.iter().enumerate() {
            if index != 0 {
                out.write_char(',')?;
            }
            quoted(out, &address.to_string())?;
        }
        out.write_char(']')?;
    }
    out.write_str("]}\n")
}

/// Stage the entire report before writing stdout. A malformed or incomplete
/// final boundary cannot leave behind a successful-looking output prefix.
fn replay(bytes: &[u8]) -> Result<String, String> {
    render(input::parse(bytes)?, None)
}

fn replay_since(baseline: &[u8], current: &[u8]) -> Result<String, String> {
    let baseline = input::parse(baseline).map_err(|e| format!("baseline: {e}"))?;
    let current = input::parse(current)?;
    if current.policy != baseline.policy {
        return Err("current policy differs from retained baseline".into());
    }
    if !current.cuts.starts_with(&baseline.cuts) {
        return Err("current history does not extend the retained baseline".into());
    }
    // The exact typed prefix will be evaluated as part of the original
    // lifetime, including cuts which do not generate any incident event.
    render(current, Some(baseline.cuts.len()))
}

fn apply_verified(
    monitor: &mut IncidentMonitor,
    prefix: &[HistoryFrontier],
) -> Result<IncidentUpdate, String> {
    let cut = prefix.last().ok_or("missing history cut")?;
    let update = monitor
        .apply_frontier(cut)
        .map_err(|e| format!("cut {}: {e:?}", cut.sequence))?;
    audit_oracle::verify(
        prefix,
        update.query.family(RiskTheaterFamily::AuditFloorStarvation),
    )
    .map_err(|e| format!("audit verification at cut {}: {e}", cut.sequence))?;
    roster_oracle::verify(
        prefix,
        monitor.policy(),
        update.query.family(RiskTheaterFamily::RosterChurnNearHolds),
    )
    .map_err(|e| format!("roster verification at cut {}: {e}", cut.sequence))?;
    coverage_oracle::verify(
        prefix,
        monitor.policy(),
        update.query.family(RiskTheaterFamily::CoverageErosion),
    )
    .map_err(|e| format!("coverage verification at cut {}: {e}", cut.sequence))?;
    consequence_oracle::verify(
        prefix,
        monitor.policy(),
        update.query.family(RiskTheaterFamily::ConsequenceDrift),
    )
    .map_err(|e| format!("consequence verification at cut {}: {e}", cut.sequence))?;
    andon_oracle::verify(
        prefix,
        monitor.policy(),
        update.query.family(RiskTheaterFamily::AndonClosureMode),
    )
    .map_err(|e| format!("Andon verification at cut {}: {e}", cut.sequence))?;
    autonomy_oracle::verify(
        prefix,
        monitor.policy(),
        update.query.family(RiskTheaterFamily::AutonomyInflation),
    )
    .map_err(|e| format!("autonomy verification at cut {}: {e}", cut.sequence))?;
    Ok(update)
}

fn render(input: input::Replay, baseline_len: Option<usize>) -> Result<String, String> {
    let mut monitor = IncidentMonitor::new(input.policy).map_err(|e| format!("policy: {e:?}"))?;
    let mut out = Report::default();
    let oversized = |_: fmt::Error| "report exceeds 4 MiB";
    let schema = if baseline_len.is_some() {
        "fa.risk-theater-changes/1"
    } else {
        "fa.risk-theater-report/1"
    };
    profile(&mut out, monitor.policy(), schema).map_err(oversized)?;
    for (index, cut) in input.cuts.iter().enumerate() {
        let update = apply_verified(&mut monitor, &input.cuts[..=index])?;
        if let Some(count) = baseline_len {
            if index + 1 == count {
                let supported = monitor
                    .incidents()
                    .filter(|incident| incident.state == IncidentSupportState::Supported)
                    .count();
                writeln!(out, r#"{{"row":"baseline","sequence":{},"retained_incidents":{},"supported_incidents":{supported},"incident_events":{}}}"#,
                    cut.sequence, monitor.incidents().count(), monitor.events().len())
                    .map_err(oversized)?;
            }
            if index < count {
                continue;
            }
        }
        for family in update.query.families() {
            let knowledge = if family.complete { "known" } else { "unknown" };
            write!(out, r#"{{"row":"family","sequence":{},"family":"{}","knowledge":"{knowledge}","complete":{},"positive_findings":{},"unknown_reason":"#,
                cut.sequence, family_name(family.family), family.complete, update.query.kernel().scores[&family.family])
                .map_err(oversized)?;
            out.write_str(if family.complete {
                "null"
            } else {
                r#""incomplete_declared_history""#
            })
            .map_err(oversized)?;
            out.write_str("}\n").map_err(oversized)?;
        }
        for change in &update.events {
            event(&mut out, change).map_err(oversized)?;
        }
    }
    monitor
        .verify_kernel()
        .map_err(|e| format!("weighted relation verification: {e:?}"))?;
    let supported = monitor
        .incidents()
        .filter(|i| i.state == IncidentSupportState::Supported)
        .count();
    writeln!(out, r#"{{"row":"complete","boundaries":{},"retained_incidents":{},"supported_incidents":{supported},"incident_events":{},"weighted_relation_verified":true,"semantic_oracle_verified":true,"semantic_oracle_verified_families":["audit_floor_starvation","roster_churn_near_holds","coverage_erosion","consequence_drift","andon_closure_mode","autonomy_inflation"],"source_authenticated":false}}"#,
        monitor.source_history().len(), monitor.incidents().count(), monitor.events().len())
        .map_err(oversized)?;
    Ok(out.0)
}

fn read_history(path: &std::ffi::OsStr) -> Result<Vec<u8>, String> {
    if !std::fs::metadata(path)
        .map_err(|e| e.to_string())?
        .is_file()
    {
        return Err("expected a regular history file".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("expected a regular history file".into());
    }
    let mut bytes = Vec::new();
    file.take(input::MAX_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn command(args: &[std::ffi::OsString]) -> Result<String, String> {
    match args {
        [path] if path != "--since" && path != "--explain" => replay(&read_history(path)?),
        [flag, baseline, current] if flag == "--since" => {
            replay_since(&read_history(baseline)?, &read_history(current)?)
        }
        [flag, incident, cut, path] if flag == "--explain" => {
            let incident = incident.to_str().ok_or("expected a UTF-8 incident address")?;
            let cut = cut.to_str().ok_or("expected a positive cut number")?;
            explain::inspect(&read_history(path)?, incident, cut)
        }
        _ => Err("usage: risk_theater HISTORY.json | risk_theater --since BASELINE.json CURRENT.json | risk_theater --explain INCIDENT CUT HISTORY.json".into()),
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).take(5).collect();
    let report = command(&args)?;
    io::stdout()
        .lock()
        .write_all(report.as_bytes())
        .map_err(|e| e.to_string())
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
