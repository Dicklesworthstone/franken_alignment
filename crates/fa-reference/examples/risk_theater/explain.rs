//! Explain one incident from the supplied reference history as of a closed cut.

use super::{Report, apply_verified, incident_fields, input, profile, quoted};
use fa_reference::address_resolver::{Address, Noun};
use fa_reference::governance_assurance::risk_theater_queries::incidents::{
    IncidentMonitor, RiskIncident,
};
use fa_reference::strict_json::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write};

pub(super) fn inspect(bytes: &[u8], address: &str, cut: &str) -> Result<String, String> {
    let target = Address::parse(address).map_err(|_| "invalid incident address")?;
    if target.to_string() != address || target.kind != Noun::Incident || target.generation.is_none()
    {
        return Err("expected a canonical generation-qualified incident address".into());
    }
    let sequence: usize = cut.parse().map_err(|_| "expected a positive cut number")?;
    if sequence == 0 || sequence.to_string() != cut {
        return Err("expected a canonical positive cut number".into());
    }
    let (history, document) = input::parse_with_document(bytes)?;
    if target.tenant != history.policy.scope().tenant
        || target.generation != Some(history.policy.generation())
    {
        return Err("incident address is outside the selected tenant or policy generation".into());
    }
    let mut monitor = IncidentMonitor::new(history.policy).map_err(|e| format!("policy: {e:?}"))?;
    let mut at_cut = None;
    for index in 0..history.cuts.len() {
        apply_verified(&mut monitor, &history.cuts[..=index])?;
        if index + 1 == sequence {
            at_cut = monitor
                .incidents()
                .find(|incident| incident.address == target)
                .cloned();
        }
    }
    monitor
        .verify_kernel()
        .map_err(|e| format!("weighted relation verification: {e:?}"))?;
    if sequence > history.cuts.len() {
        return Err(format!("cut {sequence} is outside the supplied history"));
    }
    let incident = at_cut.ok_or_else(|| format!("incident absent at closed cut {sequence}"))?;
    let mut out = Report::default();
    let oversized = |_: fmt::Error| "report exceeds 4 MiB";
    profile(&mut out, monitor.policy(), "fa.risk-theater-explanation/1").map_err(oversized)?;
    write!(out, r#"{{"row":"explanation","sequence":{sequence},"#).map_err(oversized)?;
    incident_fields(&mut out, &incident).map_err(oversized)?;
    for (_, (record, active)) in sources(&document, &incident, sequence)? {
        write!(
            out,
            r#"{{"row":"source","active_at_cut":{active},"record":"#
        )
        .map_err(oversized)?;
        json(&mut out, record).map_err(oversized)?;
        out.write_str("}\n").map_err(oversized)?;
    }
    Ok(out.0)
}

// Index only the selected proof addresses. A restoration may have equivalent
// typed fields in a different lexical order; retain the original insertion.
fn sources<'a>(
    document: &'a Json,
    incident: &RiskIncident,
    sequence: usize,
) -> Result<BTreeMap<&'a str, (&'a Json, bool)>, String> {
    let required: BTreeSet<_> = incident
        .last_supported_findings
        .iter()
        .flat_map(|finding| finding.support.iter().map(ToString::to_string))
        .collect();
    let mut records = BTreeMap::new();
    let cuts = document
        .get("cuts")
        .and_then(Json::as_array)
        .ok_or("missing source cuts")?;
    for cut in &cuts[..sequence] {
        let changes = cut
            .get("changes")
            .and_then(Json::as_array)
            .ok_or("missing source changes")?;
        for change in changes {
            let record = change.get("record").ok_or("missing source record")?;
            let id = record
                .get("address")
                .and_then(Json::as_str)
                .ok_or("missing source address")?;
            if required.contains(id) {
                let active = change.get("op").and_then(Json::as_str) == Some("insert");
                records.entry(id).or_insert((record, active)).1 = active;
            }
        }
    }
    if records.len() != required.len() {
        return Err("incident proof is missing an original source record".into());
    }
    Ok(records)
}

// Write the strictly parsed source record without narrowing numbers or
// allowing an unbounded intermediate copy of the explanation.
fn json(out: &mut Report, value: &Json) -> fmt::Result {
    match value {
        Json::Null => out.write_str("null"),
        Json::Bool(flag) => write!(out, "{flag}"),
        Json::Number(number) => out.write_str(number.lexeme()),
        Json::String(text) => quoted(out, text),
        Json::Array(values) => {
            out.write_char('[')?;
            for (index, value) in values.iter().enumerate() {
                if index != 0 {
                    out.write_char(',')?;
                }
                json(out, value)?;
            }
            out.write_char(']')
        }
        Json::Object(fields) => {
            out.write_char('{')?;
            for (index, (key, value)) in fields.iter().enumerate() {
                if index != 0 {
                    out.write_char(',')?;
                }
                quoted(out, key)?;
                out.write_char(':')?;
                json(out, value)?;
            }
            out.write_char('}')
        }
    }
}
