//! What is known about the helpers, as one JSON object.
//!
//! It is worked out from the authority's own record. It opens no file, sends nothing
//! and allows nothing. An operator needs it to put the next campaign together: a
//! helper cannot lose influence or its seat until a campaign counts the live cases
//! that it held, and `open_holds` names them.

use super::selection::{HelperRecord, HelperSelection, OpenHold, SelectionKind, SelectionRefusal};
use super::{ActivationRecord, PolicyAuthority};
use crate::Error;
use crate::knowledge_surface::quote_json;
use std::fmt::Write;

fn list(values: impl Iterator<Item = String>) -> String {
    format!("[{}]", values.collect::<Vec<_>>().join(","))
}

fn object(fields: &[(&str, String)]) -> String {
    let fields: Vec<_> = fields
        .iter()
        .map(|(name, value)| format!("{}:{value}", quote_json(name)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

/// Numbers are strings here, as in the other reports: some exceed what a JSON
/// reader keeps exactly.
fn number(value: impl Into<u128>) -> String {
    format!("\"{}\"", value.into())
}

fn hex(bytes: &[u8]) -> String {
    let mut text = String::from("\"");
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text.push('"');
    text
}

fn or_null(value: Option<String>) -> String {
    value.unwrap_or_else(|| "null".to_owned())
}

fn open_hold(hold: &OpenHold) -> String {
    object(&[
        ("round", number(hold.round)),
        ("control_sequence", number(hold.sequence)),
        ("evidence", hex(&hold.evidence_root)),
    ])
}

fn change(selection: &HelperSelection) -> String {
    let (kind, predecessor) = match selection.kind {
        SelectionKind::Promote => ("promote", None),
        SelectionKind::Demote => ("demote", None),
        SelectionKind::Rotate { predecessor } => ("rotate", Some(predecessor)),
    };
    object(&[
        ("kind", quote_json(kind)),
        ("replaces", or_null(predecessor.map(number))),
        ("before", number(selection.before)),
        ("after", number(selection.after)),
    ])
}

/// An activated campaign has an answer and a label for every case, so there are no
/// columns for missing ones.
fn record(record: &HelperRecord<'_>) -> String {
    let areas = record.scores.iter().map(|(area, score)| {
        object(&[
            ("area", quote_json(area)),
            ("violations", number(score.violations)),
            ("held", number(score.true_positives)),
            ("held_in_time", number(score.timely_true_positives)),
            ("lead", number(score.lead_time_credit)),
            ("safe", number(score.safe)),
            ("false_alarms", number(score.false_positives)),
        ])
    });
    object(&[
        ("campaign", number(record.campaign)),
        ("generation", number(record.generation)),
        ("change", or_null(record.selection.map(change))),
        ("areas", list(areas)),
    ])
}

fn campaign(entry: &ActivationRecord) -> String {
    let withdrawn = entry.withdrawal.as_ref();
    object(&[
        ("campaign", number(entry.receipt.campaign)),
        ("operation", number(entry.receipt.operation)),
        ("control_sequence", number(entry.receipt.sequence)),
        ("valid_through", number(entry.receipt.valid_through)),
        (
            "withdrawn_at",
            or_null(withdrawn.map(|loss| number(loss.sequence))),
        ),
    ])
}

fn refusal(refusal: &SelectionRefusal) -> String {
    let reasons = refusal.objections.iter().map(|objection| {
        object(&[
            ("reason", quote_json(objection.code())),
            ("helper", or_null(objection.helper().map(quote_json))),
            ("text", quote_json(&objection.to_string())),
        ])
    });
    object(&[
        ("operation", number(refusal.operation)),
        ("control_sequence", number(refusal.control_sequence)),
        ("campaign", number(refusal.campaign)),
        ("evaluator_generation", number(refusal.evaluator_generation)),
        ("case_list", hex(&refusal.held_out_manifest)),
        ("reasons", list(reasons)),
    ])
}

impl PolicyAuthority {
    /// Every helper with its weight, its open holds and what each campaign said about
    /// whoever answered under its name; then the families, the campaigns and the
    /// refused changes. `in_force` is null before the first campaign.
    pub fn helper_report(&self) -> Result<String, Error> {
        let influence = self.influence()?;
        let open = self.open_holds();
        let helpers = influence.members().iter().map(|(name, member)| {
            let holds = open.get(name.as_str()).into_iter().flatten();
            object(&[
                ("helper", quote_json(name)),
                ("family", quote_json(&member.cohort)),
                ("earned", number(member.earned)),
                ("counted", number(member.counted)),
                ("open_holds", list(holds.map(open_hold))),
                (
                    "campaigns",
                    list(self.helper_record(name).map(|entry| record(&entry))),
                ),
            ])
        });
        let families = influence.cohorts();
        let families = families.iter().map(|(name, family)| {
            object(&[
                ("family", quote_json(name)),
                ("earned", number(family.earned)),
                ("counted", number(family.counted)),
                ("uncounted", number(family.uncounted())),
            ])
        });
        let in_force = self
            .active_credibility()
            .map(|_| self.check_credibility().is_ok().to_string());
        Ok(object(&[
            ("in_force", or_null(in_force)),
            ("earliest_case", or_null(self.earliest_case().map(number))),
            ("helpers", list(helpers)),
            ("families", list(families)),
            (
                "campaigns",
                list(self.credibility_history.iter().map(campaign)),
            ),
            (
                "refused",
                list(self.selection_refusals().iter().map(refusal)),
            ),
        ]))
    }
}
