//! What the installed tracker tools say, next to what the exported file says (IW-15).
//!
//! `br ready` decides what may be assigned. `bv` only recommends. Their answers come as
//! saved files, so that reading them cannot change the tracker. An answer that nobody gave
//! is unknown, which is never the same as good.

use std::collections::BTreeSet;

use crate::json::{Json, Limits, parse};
use crate::tracker_readiness::{Finding, ReadinessReport};

/// The saved output of three commands, each only if somebody gave it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Answers<'a> {
    /// `br ready --json --limit 0`
    pub ready: Option<&'a [u8]>,
    /// `br sync --status --json`
    pub database: Option<&'a [u8]>,
    /// `bv --robot-triage`
    pub recommended: Option<&'a [u8]>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub lines: Vec<String>,
    pub findings: Vec<Finding>,
}

pub fn compare(report: &ReadinessReport, answers: Answers<'_>) -> Comparison {
    let mut out = Comparison::default();
    let database = match answers.database {
        None => "unknown: nobody gave the output of `br sync --status --json`".to_string(),
        Some(bytes) => match read(bytes).and_then(|value| out_of_step(&value, report.rows)) {
            Ok(reasons) if reasons.is_empty() => {
                format!("in step with the file, {} records", report.rows)
            }
            Ok(reasons) => format!("degraded: {}", reasons.join("; ")),
            Err(detail) => {
                out.refuse("br sync --status", detail);
                "unknown: its state could not be read".to_string()
            }
        },
    };
    out.lines.push(format!("DATABASE {database}"));

    let ready = answers.ready.and_then(|bytes| {
        let ids = read(bytes).and_then(|value| ids(value.as_array(), "the list"));
        ids.map_err(|detail| out.refuse("br ready", detail)).ok()
    });
    let by_file: BTreeSet<&str> = report.ready_ids.iter().map(String::as_str).collect();
    let Some(ready) = ready else {
        out.lines
            .push("ASSIGNABLE unknown: only `br ready` decides it".to_string());
        for id in by_file {
            out.lines.push(format!("  READY_BY_FILE {id}"));
        }
        recommended(report, None, answers.recommended, &mut out);
        return out;
    };
    out.lines
        .push(format!("ASSIGNABLE {} tasks by `br ready`", ready.len()));
    for id in &ready {
        out.lines.push(format!("  READY {id}"));
        if !by_file.contains(id.as_str()) {
            let status = status(report, id);
            out.lines.push(format!(
                "  DIFFERS {id}: ready for `br`, {status} and not ready in the file"
            ));
        }
    }
    for id in by_file.iter().filter(|id| !ready.contains(**id)) {
        out.lines.push(format!(
            "  DIFFERS {id}: ready in the file, not ready for `br`"
        ));
    }
    recommended(report, Some(&ready), answers.recommended, &mut out);
    out
}

impl Comparison {
    fn refuse(&mut self, tool: &str, detail: String) {
        self.findings.push(Finding {
            code: "unreadable_tool_answer",
            subject: tool.to_string(),
            detail,
        });
    }
}

fn status<'a>(report: &'a ReadinessReport, id: &str) -> &'a str {
    report.statuses.get(id).map_or("absent", String::as_str)
}

/// A recommendation is no permission: what `br` does not offer is named.
fn recommended(
    report: &ReadinessReport,
    ready: Option<&BTreeSet<String>>,
    answer: Option<&[u8]>,
    out: &mut Comparison,
) {
    let Some(bytes) = answer else { return };
    let ids = read(bytes).and_then(|value| {
        let list = value
            .get("triage")
            .and_then(|triage| triage.get("recommendations"))
            .and_then(Json::as_array);
        ids(list, "triage.recommendations")
    });
    match (ids, ready) {
        (Err(detail), _) => out.refuse("bv --robot-triage", detail),
        (Ok(_), None) => out
            .lines
            .push("RECOMMENDED unknown: nothing to compare `bv` with".to_string()),
        (Ok(ids), Some(ready)) => {
            out.lines
                .push(format!("RECOMMENDED {} tasks by `bv`", ids.len()));
            for id in ids.difference(ready) {
                let status = status(report, id);
                out.lines.push(format!(
                    "  DIFFERS {id}: recommended by `bv`, not ready for `br`, {status} in the file"
                ));
            }
        }
    }
}

fn read(bytes: &[u8]) -> Result<Json, String> {
    parse(bytes, Limits::default()).map_err(|error| format!("not valid JSON: {error}"))
}

fn ids(list: Option<&[Json]>, what: &str) -> Result<BTreeSet<String>, String> {
    list.ok_or_else(|| format!("{what} is missing"))?
        .iter()
        .map(|item| {
            let id = item.get("id").and_then(Json::as_str);
            id.map(str::to_string)
                .ok_or_else(|| format!("an entry of {what} has no `id`"))
        })
        .collect()
}

/// Everything that speaks against the file being what the database holds.
fn out_of_step(value: &Json, rows: usize) -> Result<Vec<String>, String> {
    let flag = |name: &str| {
        value
            .get(name)
            .and_then(Json::as_bool)
            .ok_or_else(|| format!("no true or false in `{name}`"))
    };
    let count = |from: Option<&Json>, name: &str| {
        from.and_then(|from| from.get(name))
            .and_then(Json::as_u64)
            .ok_or_else(|| format!("no number in `{name}`"))
    };
    let mut reasons = Vec::new();
    if flag("db_newer")? {
        reasons.push("the database is newer than the file".to_string());
    }
    if flag("jsonl_newer")? {
        reasons.push("the file is newer than the database".to_string());
    }
    let unwritten = count(Some(value), "dirty_count")?;
    if unwritten != 0 {
        reasons.push(format!("{unwritten} changes are not in the file yet"));
    }
    let coverage = value.get("coverage");
    for (name, what) in [
        ("db_exportable_issues", "the database"),
        ("jsonl_unique_ids", "the file that `br` saw"),
    ] {
        let found = count(coverage, name)?;
        if u64::try_from(rows) != Ok(found) {
            reasons.push(format!("{what} has {found} records, this file {rows}"));
        }
    }
    match value.get("workspace_health").and_then(Json::as_str) {
        Some("healthy") => {}
        Some(other) => reasons.push(format!("`br` calls its state {other}")),
        None => return Err("no text in `workspace_health`".to_string()),
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tracker_readiness::evaluate;

    const IN_STEP: &str = r#"{"db_newer":false,"jsonl_newer":false,"dirty_count":0,"workspace_health":"healthy","coverage":{"db_exportable_issues":4,"jsonl_unique_ids":4}}"#;

    fn report() -> ReadinessReport {
        let roadmap = parse(br#"{"packets":[]}"#, Limits::default()).unwrap();
        let issues = concat!(
            r#"{"id":"free","status":"open"}"#,
            "\n",
            r#"{"id":"taken","status":"in_progress"}"#,
            "\n",
            r#"{"id":"waits","status":"open","dependencies":[{"depends_on_id":"taken","type":"blocks"}]}"#,
            "\n",
            r#"{"id":"gone","status":"tombstone"}"#,
        );
        let report = evaluate(issues, &roadmap);
        assert!(report.is_clean(), "{:?}", report.findings);
        report
    }

    fn all(ready: &str, database: &str, recommended: &str) -> Comparison {
        compare(
            &report(),
            Answers {
                ready: Some(ready.as_bytes()),
                database: Some(database.as_bytes()),
                recommended: Some(recommended.as_bytes()),
            },
        )
    }

    const FREE: &str = r#"[{"id":"free"}]"#;
    const FREE_FIRST: &str = r#"{"triage":{"recommendations":[{"id":"free"}]}}"#;

    #[test]
    fn tools_that_agree_with_the_file_leave_no_difference() {
        let agreed = all(FREE, IN_STEP, FREE_FIRST);
        assert_eq!(agreed.findings, []);
        assert_eq!(
            agreed.lines,
            [
                "DATABASE in step with the file, 4 records",
                "ASSIGNABLE 1 tasks by `br ready`",
                "  READY free",
                "RECOMMENDED 1 tasks by `bv`",
            ]
        );
    }

    #[test]
    fn what_nobody_reported_is_unknown_and_not_ready() {
        let silent = compare(&report(), Answers::default());
        assert_eq!(silent.findings, []);
        assert_eq!(
            silent.lines,
            [
                "DATABASE unknown: nobody gave the output of `br sync --status --json`",
                "ASSIGNABLE unknown: only `br ready` decides it",
                "  READY_BY_FILE free",
            ]
        );
        let only_bv = compare(
            &report(),
            Answers {
                recommended: Some(FREE_FIRST.as_bytes()),
                ..Answers::default()
            },
        );
        assert!(
            only_bv
                .lines
                .iter()
                .any(|line| line.starts_with("RECOMMENDED unknown"))
        );
    }

    #[test]
    fn br_decides_and_every_other_opinion_is_named() {
        let differs = |ready: &str, recommended: &str| {
            let found = all(ready, IN_STEP, recommended);
            assert_eq!(found.findings, []);
            found
                .lines
                .into_iter()
                .filter(|line| line.contains("DIFFERS"))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            differs(
                FREE,
                r#"{"triage":{"recommendations":[{"id":"free"},{"id":"taken"},{"id":"waits"}]}}"#
            ),
            [
                "  DIFFERS taken: recommended by `bv`, not ready for `br`, in_progress in the file",
                "  DIFFERS waits: recommended by `bv`, not ready for `br`, open in the file",
            ]
        );
        assert_eq!(
            differs(r#"[{"id":"new"}]"#, r#"{"triage":{"recommendations":[]}}"#),
            [
                "  DIFFERS new: ready for `br`, absent and not ready in the file",
                "  DIFFERS free: ready in the file, not ready for `br`",
            ]
        );
    }

    #[test]
    fn each_sign_that_the_file_is_behind_degrades_it() {
        for (from, to, says) in [
            (
                r#""db_newer":false"#,
                r#""db_newer":true"#,
                "the database is newer",
            ),
            (
                r#""jsonl_newer":false"#,
                r#""jsonl_newer":true"#,
                "the file is newer",
            ),
            (
                r#""dirty_count":0"#,
                r#""dirty_count":2"#,
                "2 changes are not in the file",
            ),
            (
                r#""db_exportable_issues":4"#,
                r#""db_exportable_issues":5"#,
                "the database has 5 records, this file 4",
            ),
            (
                r#""jsonl_unique_ids":4"#,
                r#""jsonl_unique_ids":3"#,
                "the file that `br` saw has 3 records, this file 4",
            ),
            (
                r#""healthy""#,
                r#""damaged""#,
                "`br` calls its state damaged",
            ),
        ] {
            let changed = IN_STEP.replacen(from, to, 1);
            assert_ne!(changed, IN_STEP);
            let found = all(FREE, &changed, FREE_FIRST);
            assert_eq!(found.findings, [], "{changed}");
            assert!(
                found.lines[0].starts_with("DATABASE degraded: ") && found.lines[0].contains(says),
                "{:?}",
                found.lines[0]
            );
        }
    }

    #[test]
    fn an_answer_that_cannot_be_read_is_refused_and_counts_as_unknown() {
        for (ready, database, recommended, tool) in [
            ("not json", IN_STEP, FREE_FIRST, "br ready"),
            (r#"{"id":"free"}"#, IN_STEP, FREE_FIRST, "br ready"),
            (r#"[{"title":"free"}]"#, IN_STEP, FREE_FIRST, "br ready"),
            (FREE, "{}", FREE_FIRST, "br sync --status"),
            (FREE, IN_STEP, r#"{"triage":{}}"#, "bv --robot-triage"),
        ] {
            let found = all(ready, database, recommended);
            assert_eq!(found.findings.len(), 1, "{found:?}");
            assert_eq!(found.findings[0].code, "unreadable_tool_answer");
            assert_eq!(found.findings[0].subject, tool);
            let unknown = found.lines.iter().any(|line| line.contains("unknown"));
            assert_eq!(unknown, tool != "bv --robot-triage", "{found:?}");
        }
    }
}
