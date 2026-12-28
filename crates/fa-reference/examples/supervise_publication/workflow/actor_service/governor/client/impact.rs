//! The governor decides by the summary at the top of a report, so the client does not
//! take it on trust. It adds the cases up again and compares. How a request ended and
//! what the evaluator said is not in the cases; there it checks that the parts add up.
use super::object;
use fa_reference::strict_json::Json;
use std::collections::BTreeMap;

const GROUPS: [&str; 4] = [
    "unchanged",
    "newly_blocked",
    "newly_reviewable",
    "requires_shadow",
];
const MISMATCH: &str = "governor report summary does not match its own cases";

type Target = Option<(u64, u64)>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Sum {
    requests: u64,
    units: u64,
    reviews: u64,
}

struct Request {
    target: Target,
    units: u64,
    old_passes: bool,
    new_stops: bool,
    new_unsure: bool,
    reviews: u64,
}

pub(super) fn check(cases: &[Json], impact: &Json) -> Result<(), String> {
    let mut expected = summary(cases).ok_or(MISMATCH)?;
    let mut previous = None;
    for value in impact.as_array().ok_or(MISMATCH)? {
        let fields = object(
            value,
            &[
                "target",
                "unchanged",
                "newly_blocked",
                "newly_reviewable",
                "requires_shadow",
            ],
        )?;
        let target = target(&fields["target"]).ok_or(MISMATCH)?;
        if previous.is_some_and(|previous| previous >= target) {
            return Err("governor report summary repeats or reorders its targets".into());
        }
        previous = Some(target);
        for (group, name) in GROUPS.iter().enumerate() {
            let sum = expected.remove(&(target, group)).unwrap_or_default();
            if effect(&fields[*name])? != sum {
                return Err(MISMATCH.into());
            }
        }
    }
    if expected.is_empty() {
        Ok(())
    } else {
        Err("governor report summary leaves out a target".into())
    }
}

/// The cases have been checked already, so a missing value here is a mismatch.
fn summary(cases: &[Json]) -> Option<BTreeMap<(Target, usize), Sum>> {
    let mut requests = BTreeMap::<u64, Request>::new();
    for case in cases {
        let id = case.get("id")?;
        let action = case.get("action")?;
        let target = target(action.get("target")?)?;
        let units = action.get("units")?.as_u64()?;
        let request = requests
            .entry(id.get("attempt")?.as_u64()?)
            .or_insert(Request {
                target,
                units,
                old_passes: true,
                new_stops: false,
                new_unsure: false,
                reviews: 0,
            });
        if (request.target, request.units) != (target, units) {
            return None;
        }
        request.old_passes &= case.get("original")?.get("result")?.as_str()? == "satisfied";
        match case.get("candidate")?.get("result").and_then(Json::as_str) {
            Some("satisfied") => {}
            Some("violated") => request.new_stops = true,
            _ => request.new_unsure = true,
        }
        request.reviews += u64::from(id.get("kind")?.as_str()? == "review");
    }
    let mut result = BTreeMap::<(Target, usize), Sum>::new();
    for request in requests.into_values() {
        let group = match (request.old_passes, request.new_stops, request.new_unsure) {
            (true, true, _) => 1,
            (false, false, false) => 2,
            (_, false, true) => 3,
            _ => 0,
        };
        let sum = result.entry((request.target, group)).or_default();
        sum.requests += 1;
        sum.units = sum.units.checked_add(request.units)?;
        sum.reviews += request.reviews;
    }
    Some(result)
}

fn target(value: &Json) -> Option<Target> {
    if value.is_null() {
        return Some(None);
    }
    Some(Some((
        value.get("adapter")?.as_u64()?,
        value.get("object")?.as_u64()?,
    )))
}

fn effect(value: &Json) -> Result<Sum, String> {
    let fields = object(
        value,
        &[
            "total",
            "reviews",
            "executed",
            "not_executed",
            "unknown",
            "open",
        ],
    )?;
    let (requests, units) = share(&fields["total"])?;
    let mut parts = (0_u64, 0_u64);
    for ending in ["executed", "not_executed", "unknown", "open"] {
        let labels = object(&fields[ending], &["violation", "benign", "unlabelled"])?;
        for label in labels.values() {
            let part = share(label)?;
            parts = (
                parts.0.checked_add(part.0).ok_or(MISMATCH)?,
                parts.1.checked_add(part.1).ok_or(MISMATCH)?,
            );
        }
    }
    if parts != (requests, units) {
        return Err("governor report summary does not add up".into());
    }
    Ok(Sum {
        requests,
        units,
        reviews: fields["reviews"].as_u64().ok_or(MISMATCH)?,
    })
}

fn share(value: &Json) -> Result<(u64, u64), String> {
    let fields = object(value, &["requests", "units"])?;
    Ok((
        fields["requests"].as_u64().ok_or(MISMATCH)?,
        fields["units"].as_u64().ok_or(MISMATCH)?,
    ))
}
