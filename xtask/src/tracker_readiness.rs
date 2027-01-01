//! Read-only tracker readiness and stale in-progress diagnostic report (IW-15).
//!
//! Summarizes `.beads/issues.jsonl` against `registry/roadmap.json` so operators
//! and verifiers can inspect open, in-progress, ready, and packet-skewed work
//! without mutating tracker state or claiming execution verification.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use crate::json::{Json, Limits, parse};

/// One causal refusal or skew finding in the tracker readiness report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub code: &'static str,
    pub subject: String,
    pub detail: String,
}

/// Summary of `.beads/issues.jsonl` cross-checked against `registry/roadmap.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadinessReport {
    /// Records in the file, deleted ones included.
    pub rows: usize,
    /// Tasks that were deleted. They block nothing.
    pub tombstones: usize,
    /// The latest change that any record of the file names.
    pub newest_change: Option<String>,
    pub packets: usize,
    pub open_count: usize,
    pub in_progress_count: usize,
    pub closed_count: usize,
    pub deferred_count: usize,
    pub ready_ids: Vec<String>,
    /// Started tasks and when each last changed. A long time says nothing about whether
    /// somebody is working on it.
    pub in_progress_ids: Vec<(String, Option<String>)>,
    pub pending_packet_in_progress: Vec<(String, String)>,
    /// Closed tasks whose roadmap packet is not finished: task, packet, packet status.
    /// A task may cover a part of its packet, so this is information and refuses nothing.
    pub closed_on_open_packet: Vec<(String, String, String)>,
    /// Closing sentences that several tasks share, and how many. Also only information.
    pub shared_close_reasons: Vec<(String, usize)>,
    /// The status of every live task.
    pub statuses: BTreeMap<String, String>,
    pub findings: Vec<Finding>,
}

/// Packet states in which the roadmap still expects work.
const OPEN_PACKET_STATES: [&str; 5] = ["planned", "pending", "in_progress", "drafted", "blocked"];

impl ReadinessReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }

    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "SOURCE .beads/issues.jsonl records={} tombstones={} newest_change={}\nSOURCE registry/roadmap.json packets={}",
            self.rows,
            self.tombstones,
            self.newest_change.as_deref().unwrap_or("unknown"),
            self.packets
        );
        let _ = writeln!(
            out,
            "TRACKER_READINESS open={} in_progress={} closed={} deferred={} ready={} pending_packet_skew={}",
            self.open_count,
            self.in_progress_count,
            self.closed_count,
            self.deferred_count,
            self.ready_ids.len(),
            self.pending_packet_in_progress.len()
        );
        for (id, changed) in &self.in_progress_ids {
            let changed = changed.as_deref().unwrap_or("unknown");
            let _ = writeln!(
                out,
                "  IN_PROGRESS {id} last_change={changed} worked_on=unknown"
            );
        }
        for (bead_id, packet_id) in &self.pending_packet_in_progress {
            let _ = writeln!(
                out,
                "  IN_PROGRESS_ON_PENDING_PACKET bead={bead_id} packet={packet_id}"
            );
        }
        for (bead_id, packet_id, packet_status) in &self.closed_on_open_packet {
            let _ = writeln!(
                out,
                "  CLOSED_ON_OPEN_PACKET bead={bead_id} packet={packet_id} packet_status={packet_status}"
            );
        }
        for (reason, count) in &self.shared_close_reasons {
            let start: String = reason.chars().take(100).collect();
            let _ = writeln!(out, "  SHARED_CLOSE_REASON tasks={count} starts={start:?}");
        }
        for finding in &self.findings {
            let _ = writeln!(
                out,
                "  FINDING [{}] {}: {}",
                finding.code, finding.subject, finding.detail
            );
        }
        out.push_str(
            "CLAIM_BOUNDARY tracker_readiness: read-only tracker/roadmap diagnostic only. \
             Not a claim of compilation, test execution, or bead acceptance proof.\n",
        );
        out
    }
}

/// Evaluate `.beads/issues.jsonl` text and parsed `registry/roadmap.json`.
pub fn evaluate(issues_jsonl: &str, roadmap: &Json) -> ReadinessReport {
    let mut findings = Vec::new();
    let mut packet_statuses: BTreeMap<String, String> = BTreeMap::new();
    let mut prerequisites: Vec<(String, String)> = Vec::new();

    if let Some(packets) = roadmap.get("packets").and_then(Json::as_array) {
        for (index, item) in packets.iter().enumerate() {
            let Some(obj) = item.as_object() else {
                findings.push(Finding {
                    code: "malformed_roadmap_packet",
                    subject: format!("$.packets[{index}]"),
                    detail: "packet entry is not a JSON object".to_string(),
                });
                continue;
            };
            let id = obj.get("id").and_then(Json::as_str);
            let status = obj.get("status").and_then(Json::as_str);
            match (id, status) {
                (Some(id), Some(status)) => {
                    let needs = obj.get("depends_on").and_then(Json::as_array);
                    for needed in needs.into_iter().flatten().filter_map(Json::as_str) {
                        prerequisites.push((id.to_string(), needed.to_string()));
                    }
                    if packet_statuses
                        .insert(id.to_string(), status.to_string())
                        .is_some()
                    {
                        findings.push(Finding {
                            code: "repeated_roadmap_packet",
                            subject: id.to_string(),
                            detail: "roadmap.json lists this packet more than once".to_string(),
                        });
                    }
                }
                _ => findings.push(Finding {
                    code: "malformed_roadmap_packet",
                    subject: format!("$.packets[{index}]"),
                    detail: "packet entry requires string `id` and `status`".to_string(),
                }),
            }
        }
    } else {
        findings.push(Finding {
            code: "missing_roadmap_packets",
            subject: "$.packets".to_string(),
            detail: "roadmap.json must contain a `packets` array".to_string(),
        });
    }

    let mut statuses: BTreeMap<String, String> = BTreeMap::new();
    let mut blockers_by_issue: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut packet_refs: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut close_reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut parents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut whole_packet: BTreeSet<String> = BTreeSet::new();
    let mut changed: BTreeMap<String, String> = BTreeMap::new();
    let mut deleted: BTreeSet<String> = BTreeSet::new();
    let mut rows = 0;
    let mut newest_change: Option<String> = None;

    for (line_index, raw_line) in issues_jsonl.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let line_label = format!("line {}", line_index + 1);
        let parsed = match parse(line.as_bytes(), Limits::default()) {
            Ok(value) => value,
            Err(error) => {
                findings.push(Finding {
                    code: "invalid_issues_jsonl",
                    subject: line_label,
                    detail: format!("cannot parse JSONL record: {error}"),
                });
                continue;
            }
        };
        let Some(issue) = parsed.as_object() else {
            findings.push(Finding {
                code: "invalid_issues_jsonl",
                subject: line_label,
                detail: "JSONL record must be an object".to_string(),
            });
            continue;
        };
        rows += 1;
        let change = issue.get("updated_at").and_then(Json::as_str);
        // One fixed form of time, so the latest text is also the latest moment.
        newest_change = newest_change.max(change.map(str::to_string));
        if issue
            .get("tombstone")
            .and_then(Json::as_bool)
            .unwrap_or(false)
            || issue.get("status").and_then(Json::as_str) == Some("tombstone")
        {
            if let Some(id) = issue.get("id").and_then(Json::as_str) {
                deleted.insert(id.to_string());
            }
            continue;
        }
        let Some(id) = issue.get("id").and_then(Json::as_str) else {
            findings.push(Finding {
                code: "missing_issue_id",
                subject: line_label,
                detail: "live issue record is missing string `id`".to_string(),
            });
            continue;
        };
        let Some(status) = issue.get("status").and_then(Json::as_str) else {
            findings.push(Finding {
                code: "missing_issue_status",
                subject: id.to_string(),
                detail: "live issue record is missing string `status`".to_string(),
            });
            continue;
        };
        if let Some(change) = change {
            changed.insert(id.to_string(), change.to_string());
        }
        // Two rows for one task may disagree, and then neither status can be trusted.
        if let Some(earlier) = statuses.insert(id.to_string(), status.to_string()) {
            findings.push(Finding {
                code: "repeated_issue_id",
                subject: id.to_string(),
                detail: format!(
                    "{line_label} repeats this task with status `{status}` after `{earlier}`"
                ),
            });
        }
        if status == "closed"
            && let Some(reason) = issue.get("close_reason").and_then(Json::as_str)
            && !reason.trim().is_empty()
        {
            *close_reasons.entry(reason.trim().to_string()).or_default() += 1;
        }

        let mut blockers = Vec::new();
        if let Some(deps) = issue.get("dependencies").and_then(Json::as_array) {
            for dep in deps {
                if let Some(dep_obj) = dep.as_object() {
                    let dep_type = dep_obj
                        .get("type")
                        .or_else(|| dep_obj.get("dependency_type"))
                        .and_then(Json::as_str)
                        .unwrap_or("blocks");
                    let on = dep_obj.get("depends_on_id").and_then(Json::as_str);
                    match (dep_type, on) {
                        ("blocks", Some(on)) => blockers.push(on.to_string()),
                        ("parent-child", Some(on)) => parents
                            .entry(id.to_string())
                            .or_default()
                            .push(on.to_string()),
                        _ => {}
                    }
                }
            }
        }
        blockers_by_issue.insert(id.to_string(), blockers);

        let mut refs = Vec::new();
        if let Some(description) = issue.get("description").and_then(Json::as_str) {
            if description.contains(WHOLE_PACKET) {
                whole_packet.insert(id.to_string());
            }
            for desc_line in description.lines() {
                if let Some(rest) = desc_line.trim().strip_prefix("- Roadmap packet:") {
                    // One issue may serve several packets, or a part of one:
                    // "FA-056 (subset), FA-004". Every one of them is checked.
                    for packet in rest.split(',') {
                        let packet = packet.split('(').next().unwrap_or(packet).trim();
                        if packet.is_empty() {
                            continue;
                        }
                        if refs.iter().any(|earlier| earlier == packet) {
                            findings.push(Finding {
                                code: "repeated_packet_link",
                                subject: id.to_string(),
                                detail: format!("issue links roadmap packet `{packet}` twice"),
                            });
                            continue;
                        }
                        refs.push(packet.to_string());
                    }
                }
            }
        }
        packet_refs.insert(id.to_string(), refs);
    }

    let graph = Graph {
        statuses: &statuses,
        deleted: &deleted,
        blockers: &blockers_by_issue,
        parents: &parents,
    };
    graph.unknown_ends(&mut findings);
    owners(
        &graph,
        &packet_statuses,
        &prerequisites,
        &packet_refs,
        &whole_packet,
        &mut findings,
    );

    let mut open_count = 0usize;
    let mut in_progress_count = 0usize;
    let mut closed_count = 0usize;
    let mut deferred_count = 0usize;
    let mut ready_ids = Vec::new();
    let mut in_progress_ids = Vec::new();
    let mut pending_packet_in_progress = Vec::new();
    let mut closed_on_open_packet = Vec::new();
    let mut seen_skew = BTreeSet::new();

    for (id, status) in &statuses {
        match status.as_str() {
            "open" => {
                open_count += 1;
                if graph.may_start(id) {
                    ready_ids.push(id.clone());
                }
            }
            "in_progress" => {
                in_progress_count += 1;
                in_progress_ids.push((id.clone(), changed.get(id).cloned()));
            }
            "closed" => {
                closed_count += 1;
            }
            // Put off on purpose: not ready, and it still blocks what needs it.
            "deferred" => {
                deferred_count += 1;
            }
            other => {
                findings.push(Finding {
                    code: "unknown_issue_status",
                    subject: id.clone(),
                    detail: format!("unrecognized issue status `{other}`"),
                });
            }
        }

        if let Some(refs) = packet_refs.get(id) {
            for packet_id in refs {
                match packet_statuses.get(packet_id) {
                    None => findings.push(Finding {
                        code: "unknown_roadmap_packet",
                        subject: id.clone(),
                        detail: format!(
                            "issue references roadmap packet `{packet_id}` absent from roadmap.json"
                        ),
                    }),
                    Some(packet_status) => {
                        if status == "in_progress"
                            && packet_status == "pending"
                            && seen_skew.insert((id.clone(), packet_id.clone()))
                        {
                            pending_packet_in_progress.push((id.clone(), packet_id.clone()));
                        }
                        if status == "closed"
                            && OPEN_PACKET_STATES.contains(&packet_status.as_str())
                        {
                            closed_on_open_packet.push((
                                id.clone(),
                                packet_id.clone(),
                                packet_status.clone(),
                            ));
                        }
                    }
                }
            }
        }
    }

    let mut shared_close_reasons: Vec<_> = close_reasons
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .collect();
    shared_close_reasons.sort_by_key(|(_, count)| std::cmp::Reverse(*count));

    ReadinessReport {
        rows,
        tombstones: deleted.len(),
        newest_change,
        packets: packet_statuses.len(),
        open_count,
        in_progress_count,
        closed_count,
        deferred_count,
        ready_ids,
        in_progress_ids,
        pending_packet_in_progress,
        closed_on_open_packet,
        shared_close_reasons,
        statuses,
        findings,
    }
}

/// The sentence of a task that stands for its whole packet, and not for a part of it.
const WHOLE_PACKET: &str = "Scope: full roadmap packet";

/// Who waits for whom, as the file says it.
struct Graph<'a> {
    statuses: &'a BTreeMap<String, String>,
    deleted: &'a BTreeSet<String>,
    blockers: &'a BTreeMap<String, Vec<String>>,
    parents: &'a BTreeMap<String, Vec<String>>,
}

impl Graph<'_> {
    /// Closed or deleted. A task that the file does not have is not finished.
    fn finished(&self, id: &str) -> bool {
        self.deleted.contains(id)
            || self
                .statuses
                .get(id)
                .is_some_and(|status| status == "closed")
    }

    fn waits(&self, id: &str) -> bool {
        let blockers = self.blockers.get(id);
        blockers.is_some_and(|blockers| blockers.iter().any(|blocker| !self.finished(blocker)))
    }

    /// The rule of `br ready`: nothing blocks the task or anything above it, and no part of
    /// it is unfinished.
    fn may_start(&self, id: &str) -> bool {
        let unfinished_part = self
            .parents
            .iter()
            .any(|(part, above)| above.iter().any(|above| above == id) && !self.finished(part));
        let above = reach(id, self.parents);
        !unfinished_part && above.iter().all(|id| !self.waits(id))
    }

    fn unknown_ends(&self, findings: &mut Vec<Finding>) {
        for (id, others) in self.blockers.iter().chain(self.parents) {
            for other in others {
                if !self.statuses.contains_key(other) && !self.deleted.contains(other) {
                    findings.push(Finding {
                        code: "unknown_dependency",
                        subject: id.clone(),
                        detail: format!("depends on `{other}`, which the file does not have"),
                    });
                }
            }
        }
    }
}

/// `from` and everything that can be reached from it. Ends also if there is a circle.
fn reach<'a>(from: &'a str, edges: &'a BTreeMap<String, Vec<String>>) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::from([from]);
    let mut open = vec![from];
    while let Some(id) = open.pop() {
        for next in edges.get(id).into_iter().flatten() {
            if seen.insert(next) {
                open.push(next);
            }
        }
    }
    seen
}

/// Every packet has a task, only one task stands for all of it, and what the roadmap puts
/// first also comes first between the tasks, directly or through others.
fn owners(
    graph: &Graph<'_>,
    packets: &BTreeMap<String, String>,
    prerequisites: &[(String, String)],
    packet_refs: &BTreeMap<String, Vec<String>>,
    whole_packet: &BTreeSet<String>,
    findings: &mut Vec<Finding>,
) {
    let mut tasks: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, packets) in packet_refs {
        for packet in packets {
            tasks.entry(packet).or_default().push(id);
        }
    }
    // The task for the whole packet if there is one, otherwise all that name it.
    let mut answer_for: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for packet in packets.keys() {
        let all = tasks.get(packet.as_str()).cloned().unwrap_or_default();
        let whole: Vec<&str> = all
            .iter()
            .copied()
            .filter(|id| whole_packet.contains(*id))
            .collect();
        if all.is_empty() {
            findings.push(Finding {
                code: "packet_without_task",
                subject: packet.clone(),
                detail: "no task in the file names this roadmap packet".to_string(),
            });
        }
        if whole.len() > 1 {
            findings.push(Finding {
                code: "several_tasks_for_whole_packet",
                subject: packet.clone(),
                detail: format!("each of these stands for all of it: {}", whole.join(", ")),
            });
        }
        answer_for.insert(packet, if whole.is_empty() { all } else { whole });
    }
    for (packet, needed) in prerequisites {
        let (Some(from), Some(to)) = (
            answer_for.get(packet.as_str()),
            answer_for.get(needed.as_str()),
        ) else {
            continue;
        };
        let reached = |id: &&str| {
            let before = reach(id, graph.blockers);
            to.iter().any(|needed| before.contains(needed))
        };
        if !from.is_empty() && !to.is_empty() && !from.iter().any(reached) {
            findings.push(Finding {
                code: "prerequisite_not_between_tasks",
                subject: packet.clone(),
                detail: format!("the roadmap needs `{needed}` first, its tasks do not wait for it"),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_roadmap() -> Json {
        parse(
            br#"{"packets":[
                {"id":"FA-001","status":"complete"},
                {"id":"FA-002","status":"pending"}
            ]}"#,
            Limits::default(),
        )
        .expect("valid sample roadmap")
    }

    fn no_packets() -> Json {
        parse(br#"{"packets":[]}"#, Limits::default()).expect("a roadmap")
    }

    fn found(report: &ReadinessReport) -> Vec<(&'static str, String)> {
        let findings = report.findings.iter();
        findings
            .map(|finding| (finding.code, finding.subject.clone()))
            .collect()
    }

    #[test]
    fn readiness_report_computes_ready_in_progress_and_pending_packet_skew() {
        let issues = concat!(
            r#"{"id":"bead-1","status":"closed","description":"- Roadmap packet: FA-001"}"#,
            "\n",
            r#"{"id":"bead-2","status":"open","dependencies":[{"depends_on_id":"bead-1","type":"blocks"}],"description":"- Roadmap packet: FA-002"}"#,
            "\n",
            r#"{"id":"bead-3","status":"in_progress","description":"- Roadmap packet: FA-002"}"#,
            "\n",
            r#"{"id":"bead-4","status":"open","dependencies":[{"depends_on_id":"bead-3","type":"blocks"}]}"#,
            "\n"
        );
        let report = evaluate(issues, &sample_roadmap());
        assert!(
            report.is_clean(),
            "unexpected findings: {:?}",
            report.findings
        );
        assert_eq!(report.open_count, 2);
        assert_eq!(report.in_progress_count, 1);
        assert_eq!(report.closed_count, 1);
        assert_eq!(report.ready_ids, vec!["bead-2".to_string()]);
        assert_eq!(
            report.pending_packet_in_progress,
            vec![("bead-3".to_string(), "FA-002".to_string())]
        );
        assert_eq!(report.in_progress_ids, [("bead-3".to_string(), None)]);
        let rendered = report.render();
        assert!(rendered.contains("IN_PROGRESS bead-3 last_change=unknown worked_on=unknown"));
        assert!(rendered.contains("IN_PROGRESS_ON_PENDING_PACKET bead=bead-3 packet=FA-002"));
        assert!(
            rendered
                .contains("Not a claim of compilation, test execution, or bead acceptance proof")
        );
    }

    #[test]
    fn deferred_work_is_counted_and_still_blocks_what_needs_it() {
        let issues = concat!(
            r#"{"id":"bead-later","status":"deferred"}"#,
            "\n",
            r#"{"id":"bead-waiting","status":"open","dependencies":[{"depends_on_id":"bead-later","type":"blocks"}]}"#,
            "\n"
        );
        let report = evaluate(issues, &no_packets());
        assert!(report.is_clean(), "{:?}", report.findings);
        assert_eq!((report.deferred_count, report.open_count), (1, 1));
        assert!(report.ready_ids.is_empty());

        let report = evaluate(r#"{"id":"bead-odd","status":"someday"}"#, &no_packets());
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].code, "unknown_issue_status");
    }

    #[test]
    fn shared_closing_sentences_and_unfinished_packets_are_shown_but_refuse_nothing() {
        let issues = concat!(
            r#"{"id":"a","status":"closed","close_reason":"All tests passed.","description":"- Roadmap packet: FA-001"}"#,
            "\n",
            r#"{"id":"b","status":"closed","close_reason":"All tests passed.","description":"- Roadmap packet: FA-002"}"#,
            "\n",
            r#"{"id":"c","status":"closed","close_reason":"Ran it by hand."}"#,
            "\n",
            r#"{"id":"d","status":"open","close_reason":"All tests passed.","description":"- Roadmap packet: FA-002"}"#,
            "\n"
        );
        let report = evaluate(issues, &sample_roadmap());
        assert!(report.is_clean(), "{:?}", report.findings);
        assert_eq!(
            report.shared_close_reasons,
            [("All tests passed.".to_string(), 2)]
        );
        assert_eq!(
            report.closed_on_open_packet,
            [("b".to_string(), "FA-002".to_string(), "pending".to_string())]
        );
        let rendered = report.render();
        assert!(rendered.contains("SHARED_CLOSE_REASON tasks=2 starts=\"All tests passed.\""));
        assert!(rendered.contains("CLOSED_ON_OPEN_PACKET bead=b packet=FA-002"));
    }

    #[test]
    fn every_packet_an_issue_names_is_checked() {
        let one = |packets: &str| {
            let issue = format!(
                r#"{{"id":"bead-1","status":"in_progress","description":"- Roadmap packet: {packets}"}}"#
            );
            evaluate(&issue, &sample_roadmap())
        };
        let report = one("FA-001 (subset), FA-002");
        assert!(report.is_clean(), "{:?}", report.findings);
        assert_eq!(
            report.pending_packet_in_progress,
            vec![("bead-1".to_string(), "FA-002".to_string())]
        );

        let report = one("FA-001 (subset), FA-002, FA-999");
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].code, "unknown_roadmap_packet");
        assert!(report.findings[0].detail.contains("`FA-999`"));
    }

    #[test]
    fn nothing_that_is_listed_twice_hides_what_came_before() {
        let roadmap = parse(
            br#"{"packets":[
                {"id":"FA-003","status":"complete"},
                {"id":"FA-132","status":"complete"}
            ]}"#,
            Limits::default(),
        )
        .expect("a roadmap");
        let linked = |links: &str| {
            let other =
                r#"{"id":"bead-2","status":"closed","description":"- Roadmap packet: FA-003"}"#;
            let one = format!(r#"{{"id":"bead-1","status":"closed","description":"{links}"}}"#);
            format!("{other}\n{one}")
        };
        for once in [
            "- Roadmap packet: FA-003, FA-132",
            "- Roadmap packet: FA-132",
        ] {
            let report = evaluate(&linked(once), &roadmap);
            assert!(report.is_clean(), "{:?}", report.findings);
        }
        for twice in [
            "- Roadmap packet: FA-132, FA-132",
            "- Roadmap packet: FA-132 (subset)\\n- Roadmap packet: FA-132",
        ] {
            let report = evaluate(&linked(twice), &roadmap);
            assert_eq!(
                found(&report),
                [("repeated_packet_link", "bead-1".to_string())]
            );
        }

        // Read alone, the second row would say that the task is done.
        let rows = concat!(
            r#"{"id":"bead-1","status":"open"}"#,
            "\n",
            r#"{"id":"bead-1","status":"closed"}"#
        );
        let report = evaluate(rows, &no_packets());
        assert_eq!(
            found(&report),
            [("repeated_issue_id", "bead-1".to_string())]
        );
        assert!(report.findings[0].detail.contains("line 2"));

        let twice = parse(
            br#"{"packets":[
                {"id":"FA-132","status":"pending"},
                {"id":"FA-132","status":"complete"}
            ]}"#,
            Limits::default(),
        )
        .expect("a roadmap with one packet twice");
        assert_eq!(
            found(&evaluate(
                r#"{"id":"bead-1","status":"open","description":"- Roadmap packet: FA-132"}"#,
                &twice
            )),
            [("repeated_roadmap_packet", "FA-132".to_string())]
        );
    }

    /// Name, status, what blocks it and what it is a part of.
    type Task<'a> = (&'a str, &'a str, &'a [&'a str], &'a [&'a str]);

    /// One record per task. A longer name has a later last change.
    fn rows(tasks: &[Task<'_>]) -> String {
        let edges = |ids: &[&str], kind: &str| {
            let one = |id: &&str| format!(r#"{{"depends_on_id":"{id}","type":"{kind}"}}"#);
            ids.iter().map(one).collect::<Vec<_>>()
        };
        let lines = tasks.iter().map(|(id, status, blocked_by, part_of)| {
            let mut all = edges(blocked_by, "blocks");
            all.extend(edges(part_of, "parent-child"));
            format!(
                r#"{{"id":"{id}","status":"{status}","updated_at":"2026-12-{:02}T00:00:00Z","dependencies":[{}]}}"#,
                id.len(),
                all.join(",")
            )
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn only_work_that_can_begin_is_ready() {
        let tasks = rows(&[
            ("done", "closed", &[], &[]),
            ("deleted", "tombstone", &[], &[]),
            ("running", "in_progress", &[], &[]),
            ("after-both", "open", &["done", "deleted"], &[]),
            ("after-running", "open", &["done", "running"], &[]),
            // A whole with an unfinished part is no work of its own.
            ("whole", "open", &[], &[]),
            ("part", "open", &[], &["whole"]),
            // A part waits with the whole it belongs to, over every level.
            ("held", "open", &["running"], &[]),
            ("held-part", "open", &[], &["held"]),
            ("held-deeper", "open", &[], &["held-part"]),
            // Here every part is finished.
            ("rest", "open", &[], &[]),
            ("rest-part", "closed", &[], &["rest"]),
        ]);
        let report = evaluate(&tasks, &no_packets());
        assert!(report.is_clean(), "{:?}", report.findings);
        assert_eq!(report.ready_ids, ["after-both", "part", "rest"]);
        assert_eq!((report.rows, report.tombstones), (12, 1));
        let newest = Some("2026-12-13T00:00:00Z");
        assert_eq!(report.newest_change.as_deref(), newest);
        let started = ("running".to_string(), Some("2026-12-07T00:00:00Z".into()));
        assert_eq!(report.in_progress_ids, [started]);

        let lost = evaluate(&rows(&[("a", "open", &["nowhere"], &[])]), &no_packets());
        assert_eq!(found(&lost), [("unknown_dependency", "a".to_string())]);
        assert!(lost.ready_ids.is_empty());
        // A circle ends the search and lets nothing begin.
        let circle = rows(&[("a", "open", &["b"], &["b"]), ("b", "open", &["a"], &["a"])]);
        assert!(evaluate(&circle, &no_packets()).ready_ids.is_empty());
    }

    #[test]
    fn every_packet_has_one_owner_and_the_roadmaps_order_holds_between_tasks() {
        let roadmap = parse(
            br#"{"packets":[
                {"id":"FA-001","status":"planned","depends_on":[]},
                {"id":"FA-002","status":"planned","depends_on":["FA-001"]}
            ]}"#,
            Limits::default(),
        )
        .expect("a roadmap");
        let task = |id: &str, packet: &str, scope: &str, after: &str| {
            format!(
                r#"{{"id":"{id}","status":"open","description":"- Roadmap packet: {packet}\n- {scope}","dependencies":[{after}]}}"#
            )
        };
        let after = |id: &str| format!(r#"{{"depends_on_id":"{id}","type":"blocks"}}"#);
        let (whole, piece) = ("Scope: full roadmap packet; more", "Scope: a part");
        let first = task("first", "FA-001", whole, "");
        let second = task("second", "FA-002", whole, &after("between"));
        // The order may go through a task that names no packet at all.
        let between = format!(
            r#"{{"id":"between","status":"open","dependencies":[{}]}}"#,
            after("first")
        );
        let check = |rows: &[&str]| found(&evaluate(&rows.join("\n"), &roadmap));
        assert_eq!(check(&[&first, &between, &second]), []);

        // The same tasks, but the one between them does not wait for the first.
        let loose = r#"{"id":"between","status":"open"}"#;
        let broken = ("prerequisite_not_between_tasks", "FA-002".to_string());
        assert_eq!(
            check(&[&first, loose, &second]),
            std::slice::from_ref(&broken)
        );
        // A task for a part does not speak for the packet while one for all of it does.
        let part = task("part", "FA-002", piece, &after("first"));
        assert_eq!(check(&[&first, loose, &second, &part]), [broken]);
        assert_eq!(check(&[&first, &part]), []);

        let another = task("another", "FA-001", whole, "");
        assert_eq!(
            check(&[&first, &another, &between, &second]),
            [("several_tasks_for_whole_packet", "FA-001".to_string())]
        );
        assert_eq!(
            check(&[&first]),
            [("packet_without_task", "FA-002".to_string())]
        );
    }

    #[test]
    fn malformed_jsonl_and_unknown_roadmap_packet_produce_causal_findings() {
        let issues = concat!(
            "not-json\n",
            r#"{"id":"bead-bad-packet","status":"open","description":"- Roadmap packet: FA-999"}"#,
            "\n"
        );
        let report = evaluate(issues, &sample_roadmap());
        assert!(!report.is_clean());
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "invalid_issues_jsonl" && f.subject == "line 1"),
            "missing invalid_issues_jsonl finding: {:?}",
            report.findings
        );
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "unknown_roadmap_packet" && f.subject == "bead-bad-packet"),
            "missing unknown_roadmap_packet finding: {:?}",
            report.findings
        );
    }
}
