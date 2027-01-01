//! Tasks that ask for a measured result, and the result each may be closed with.
//!
//! On 2026-10-26 experiments were closed in the tracker with a sentence about passing code tests,
//! while the registries said that nothing had been measured. Nothing noticed for two months (bead
//! `control-proof-4i1u.14`). `registry/experiments.json` therefore names these tasks under
//! `measurement_tasks`, and a closed one must name a result file that exists, still has its
//! recorded digest and is recorded for the task's own hypotheses.
//!
//! A pass does not say that a result is right, nor that every task asking for one is listed.
//! Remove this when experiments are no longer tracked as tasks.

use std::collections::{BTreeMap, BTreeSet};

use crate::experiments_ledger::is_sha256_hex;
use crate::json::Json;
use crate::tracker_readiness::Finding;

/// One listed task whose row is well formed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeasurementTask {
    pub task: String,
    /// `whole`: closing it says that its hypotheses were tested.
    /// `part`: closing it says only that something about them was measured.
    pub whole: bool,
    pub hypotheses: Vec<String>,
    pub result_artifact: Option<String>,
}

/// What the experiment rows record for one hypothesis.
struct Recorded {
    executed: bool,
    files: BTreeSet<String>,
}

fn recorded(experiments: &Json) -> BTreeMap<String, Recorded> {
    let mut all = BTreeMap::new();
    for row in experiments
        .get("experiments")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
    {
        let Some(hypothesis) = row.get("hypothesis").and_then(Json::as_str) else {
            continue;
        };
        let parts = row
            .get("component_results")
            .and_then(Json::as_array)
            .into_iter()
            .flatten();
        let files = std::iter::once(row)
            .chain(parts)
            .filter_map(|holder| holder.get("result_artifact").and_then(Json::as_str))
            .map(str::to_string)
            .collect();
        let executed = row.get("status").and_then(Json::as_str) == Some("executed");
        all.insert(hypothesis.to_string(), Recorded { executed, files });
    }
    all
}

/// Read `measurement_tasks` and check every named result. This needs no tracker.
///
/// `file_digest` returns the lowercase SHA-256 of a file in the repository.
pub fn read<F>(experiments: &Json, file_digest: F) -> (Vec<MeasurementTask>, Vec<Finding>)
where
    F: Fn(&str) -> Result<String, String>,
{
    let mut tasks = Vec::new();
    let mut findings = Vec::new();
    let Some(rows) = experiments
        .get("measurement_tasks")
        .and_then(Json::as_array)
    else {
        findings.push(Finding {
            code: "missing_measurement_tasks",
            subject: "$.measurement_tasks".to_string(),
            detail: "registry/experiments.json must name the tasks that ask for a measurement"
                .to_string(),
        });
        return (tasks, findings);
    };
    let ledger = recorded(experiments);
    let mut seen = BTreeSet::new();

    for (index, row) in rows.iter().enumerate() {
        let text = |key| {
            row.get(key)
                .and_then(Json::as_str)
                .filter(|text| !text.trim().is_empty())
        };
        let hypotheses = row
            .get("hypotheses")
            .and_then(Json::as_array)
            .and_then(|list| {
                list.iter()
                    .map(|item| item.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            });
        let whole = match text("scope") {
            Some("whole") => Some(true),
            Some("part") => Some(false),
            _ => None,
        };
        let (Some(task), Some(_), Some(whole), Some(hypotheses)) =
            (text("task"), text("asks_for"), whole, hypotheses)
        else {
            findings.push(Finding {
                code: "invalid_measurement_task",
                subject: format!("$.measurement_tasks[{index}]"),
                detail: "a row needs `task`, `asks_for`, `scope` (`whole` or `part`) and a list `hypotheses`"
                    .to_string(),
            });
            continue;
        };
        let mut add = |code, detail| {
            findings.push(Finding {
                code,
                subject: task.to_string(),
                detail,
            });
        };
        if !seen.insert(task) {
            add(
                "duplicate_measurement_task",
                "the task is listed twice".to_string(),
            );
            continue;
        }
        if whole && hypotheses.is_empty() {
            add(
                "invalid_measurement_task",
                "scope `whole` needs the hypotheses that the task tests".to_string(),
            );
        }
        for hypothesis in hypotheses.iter().filter(|id| !ledger.contains_key(*id)) {
            add(
                "unknown_measurement_hypothesis",
                format!("`{hypothesis}` has no row in registry/experiments.json"),
            );
        }

        let named = |key| row.get(key).is_some_and(|value| *value != Json::Null);
        let artifact = text("result_artifact");
        let digest = text("result_digest").filter(|digest| is_sha256_hex(digest));
        match (artifact, digest) {
            (Some(artifact), Some(digest)) => {
                match file_digest(artifact) {
                    Ok(actual) if actual == digest => {}
                    Ok(actual) => add(
                        "measurement_result_changed",
                        format!("`{artifact}` hashed to `{actual}`, the row records `{digest}`"),
                    ),
                    Err(error) => add(
                        "missing_measurement_result",
                        format!("cannot read `{artifact}`: {error}"),
                    ),
                }
                let belongs = hypotheses.is_empty()
                    || hypotheses
                        .iter()
                        .filter_map(|id| ledger.get(id))
                        .any(|row| row.files.contains(artifact));
                if !belongs {
                    add(
                        "foreign_measurement_result",
                        format!(
                            "`{artifact}` is not recorded as a result of {}",
                            hypotheses.join(", ")
                        ),
                    );
                }
            }
            (None, None) if !named("result_artifact") && !named("result_digest") => {}
            _ => add(
                "incomplete_measurement_result",
                "a result needs both `result_artifact` and `result_digest` (SHA-256), or both null"
                    .to_string(),
            ),
        }
        tasks.push(MeasurementTask {
            task: task.to_string(),
            whole,
            hypotheses,
            result_artifact: artifact.map(str::to_string),
        });
    }
    (tasks, findings)
}

/// Compare the listed tasks with the tracker: which are closed although nothing was measured?
///
/// `statuses` maps every live tracker task to its status.
pub fn closed_without_result(
    tasks: &[MeasurementTask],
    experiments: &Json,
    statuses: &BTreeMap<String, String>,
) -> Vec<Finding> {
    let ledger = recorded(experiments);
    let mut findings = Vec::new();
    for task in tasks {
        let mut add = |code, detail| {
            findings.push(Finding {
                code,
                subject: task.task.clone(),
                detail,
            });
        };
        match statuses.get(&task.task).map(String::as_str) {
            Some("closed") => {}
            Some(_) => continue,
            None => {
                add(
                    "unknown_measurement_task",
                    "registry/experiments.json names a task that the tracker does not have"
                        .to_string(),
                );
                continue;
            }
        }
        if task.result_artifact.is_none() {
            add(
                "closed_without_result",
                "the task asks for a measurement and is closed, but no result is recorded for it"
                    .to_string(),
            );
        } else if task.whole {
            let untested: Vec<_> = task
                .hypotheses
                .iter()
                .filter(|id| !ledger.get(*id).is_some_and(|row| row.executed))
                .cloned()
                .collect();
            if !untested.is_empty() {
                add(
                    "closed_before_execution",
                    format!(
                        "the task says that {} was tested, but registry/experiments.json does not",
                        untested.join(", ")
                    ),
                );
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::json::{Limits, parse};
    use crate::source_snapshot::operator_file_digest;
    use crate::tracker_readiness;

    const GOOD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const OTHER: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    /// Four experiments and one finished coding task as the tracker held them at `ad99f23a`,
    /// shortened to the fields that are read here.
    const CLOSED_TOGETHER: &str = concat!(
        r#"{"id":"franken_alignment-fa-028-full-4wpu","status":"closed","description":"- Roadmap packet: FA-028","close_reason":"Verified reference and workspace implementation across crates/fa-reference, crates/fa-journal, and xtask with all 40 invariants (FA-INV-001..040) backed by verified reference_checks; RCH cargo test (task-7273, task-7289, task-7355, task-7359) and clippy -D warnings passed 0 failed."}"#,
        "\n",
        r#"{"id":"franken_alignment-fa-033-full-j3sd","status":"closed","description":"- Roadmap packet: FA-033","close_reason":"Verified reference and workspace implementation across crates/fa-reference, crates/fa-journal, and xtask with all 40 invariants (FA-INV-001..040) backed by verified reference_checks; RCH cargo test (task-7273, task-7289, task-7355, task-7359) and clippy -D warnings passed 0 failed."}"#,
        "\n",
        r#"{"id":"franken_alignment-fa-043-full-sc41","status":"closed","description":"- Roadmap packet: FA-043","close_reason":"Verified reference and workspace implementation across crates/fa-reference, crates/fa-journal, and xtask with all 40 invariants (FA-INV-001..040) backed by verified reference_checks; RCH cargo test (task-7273, task-7289, task-7355, task-7359) and clippy -D warnings passed 0 failed."}"#,
        "\n",
        r#"{"id":"franken_alignment-rewind-evaluation-sip.2","status":"closed","close_reason":"Implemented and verified in crates/fa-reference/src/{governance_assurance,elicitation_signatures_manifold,adversarial_vertical_slice}.rs and wired into registry/invariants.json; RCH cargo test (task-7273, task-7289) and clippy -D warnings passed 0 failed."}"#,
        "\n",
        r#"{"id":"finished-coding-task","status":"closed","close_reason":"Verified reference and workspace implementation across crates/fa-reference, crates/fa-journal, and xtask with all 40 invariants (FA-INV-001..040) backed by verified reference_checks; RCH cargo test (task-7273, task-7289, task-7355, task-7359) and clippy -D warnings passed 0 failed."}"#,
        "\n",
    );

    fn repository() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root")
    }

    fn registry(name: &str) -> Json {
        let bytes = fs::read(repository().join("registry").join(name)).expect(name);
        parse(&bytes, Limits::default()).expect(name)
    }

    fn codes(findings: &[Finding]) -> Vec<&'static str> {
        findings.iter().map(|finding| finding.code).collect()
    }

    /// H1 was tested and its result is `h1.json`; one part of H2 was measured in `h2-part.json`.
    fn document(row: &str) -> Json {
        let text = format!(
            r#"{{"experiments":[
                {{"hypothesis":"H1","status":"executed","result_artifact":"h1.json"}},
                {{"hypothesis":"H2","status":"preregistered","result_artifact":null,
                  "component_results":[{{"result_artifact":"h2-part.json"}}]}}],
              "measurement_tasks":[{row}]}}"#
        );
        parse(text.as_bytes(), Limits::default()).expect("test document")
    }

    fn row(scope: &str, hypothesis: &str, artifact: &str, digest: &str) -> String {
        format!(
            r#"{{"task":"t","asks_for":"a number","scope":"{scope}","hypotheses":["{hypothesis}"],
                "result_artifact":{artifact},"result_digest":{digest}}}"#
        )
    }

    fn check(row: &str, status: &str) -> Vec<&'static str> {
        let document = document(row);
        let (tasks, mut findings) = read(&document, |path| match path {
            "h1.json" | "h2-part.json" => Ok(GOOD.to_string()),
            _ => Err("no such file".to_string()),
        });
        let statuses = BTreeMap::from([("t".to_string(), status.to_string())]);
        findings.extend(closed_without_result(&tasks, &document, &statuses));
        codes(&findings)
    }

    #[test]
    fn the_experiments_closed_on_2026_10_26_are_refused_and_the_coding_task_is_not() {
        let experiments = registry("experiments.json");
        let tracker = tracker_readiness::evaluate(CLOSED_TOGETHER, &registry("roadmap.json"));
        // Only five tasks are here, so nearly every packet has none. All else is in order.
        for finding in &tracker.findings {
            assert_eq!(finding.code, "packet_without_task", "{finding:?}");
        }
        assert_eq!(tracker.closed_count, 5);

        let (tasks, findings) = read(&experiments, |path| {
            operator_file_digest(repository(), path)
        });
        assert!(findings.is_empty(), "{findings:?}");
        let listed: Vec<_> = tasks
            .into_iter()
            .filter(|task| tracker.statuses.contains_key(&task.task))
            .collect();
        let refused = closed_without_result(&listed, &experiments, &tracker.statuses);
        let subjects: BTreeSet<_> = refused.iter().map(|f| f.subject.as_str()).collect();
        assert_eq!(
            subjects,
            BTreeSet::from([
                "franken_alignment-fa-028-full-4wpu",
                "franken_alignment-fa-033-full-j3sd",
                "franken_alignment-fa-043-full-sc41",
                "franken_alignment-rewind-evaluation-sip.2",
            ])
        );
        assert_eq!(codes(&refused), ["closed_without_result"; 4]);
    }

    #[test]
    fn a_closed_experiment_needs_its_own_existing_unchanged_result() {
        let digest = format!("\"{GOOD}\"");
        let ours = row("whole", "H1", "\"h1.json\"", &digest);
        assert!(check(&ours, "closed").is_empty());

        let misspelled = row("whole", "H1", "\"h1.jsn\"", &digest);
        assert_eq!(
            check(&misspelled, "closed"),
            ["missing_measurement_result", "foreign_measurement_result"]
        );
        let changed = row("whole", "H1", "\"h1.json\"", &format!("\"{OTHER}\""));
        assert_eq!(check(&changed, "closed"), ["measurement_result_changed"]);
        let foreign = row("part", "H1", "\"h2-part.json\"", &digest);
        assert_eq!(check(&foreign, "closed"), ["foreign_measurement_result"]);
        let absent = row("whole", "H1", "null", "null");
        assert_eq!(check(&absent, "closed"), ["closed_without_result"]);
        // The same row is fine while the task is open.
        assert!(check(&absent, "open").is_empty());
    }

    #[test]
    fn a_measured_part_closes_a_part_but_not_the_whole_experiment() {
        let digest = format!("\"{GOOD}\"");
        let part = row("part", "H2", "\"h2-part.json\"", &digest);
        assert!(check(&part, "closed").is_empty());
        let whole = row("whole", "H2", "\"h2-part.json\"", &digest);
        assert_eq!(check(&whole, "closed"), ["closed_before_execution"]);
        assert!(check(&whole, "in_progress").is_empty());
    }

    #[test]
    fn malformed_rows_and_unknown_names_are_refused() {
        let good = row("part", "H2", "null", "null");
        assert!(check(&good, "open").is_empty());
        assert_eq!(
            check(&good.replace("part", "some"), "open"),
            ["invalid_measurement_task"]
        );
        assert_eq!(
            check(&good.replace("\"H2\"", ""), "open"),
            [] as [&str; 0],
            "a part may stand without a hypothesis"
        );
        assert_eq!(
            check(&good.replace("part", "whole").replace("\"H2\"", ""), "open"),
            ["invalid_measurement_task"]
        );
        assert_eq!(
            check(&good.replace("H2", "H9"), "open"),
            ["unknown_measurement_hypothesis"]
        );
        assert_eq!(
            check(&format!("{good},{good}"), "open"),
            ["duplicate_measurement_task"]
        );
        assert_eq!(
            check(&row("part", "H2", "\"h2-part.json\"", "null"), "open"),
            ["incomplete_measurement_result"]
        );
        assert_eq!(
            check(&row("part", "H2", "null", "\"abc\""), "open"),
            ["incomplete_measurement_result"]
        );

        let document = document(&good);
        let (tasks, _) = read(&document, |_| Err("unused".to_string()));
        let findings = closed_without_result(&tasks, &document, &BTreeMap::new());
        assert_eq!(codes(&findings), ["unknown_measurement_task"]);

        let empty = parse(br#"{"experiments":[]}"#, Limits::default()).expect("document");
        let (_, findings) = read(&empty, |_| Err("unused".to_string()));
        assert_eq!(codes(&findings), ["missing_measurement_tasks"]);
    }
}
