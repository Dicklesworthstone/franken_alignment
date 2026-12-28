//! Preregistration ledger validator for `registry/experiments.json` and `registry/claims.json` (FA-129).
//!
//! Enforces plan §§2.4, 20, and 25.7:
//! - Every hypothesis in `registry/claims.json` (`class == "hypothesis"`) has one row in
//!   `registry/experiments.json`.
//! - Preregistered and executed rows bind a protocol file `docs/experiments/H<n>.md` with
//!   all required sections, a matching SHA-256 `protocol_digest`, a valid `frozen_on` date,
//!   and non-empty `bound_identities`.
//! - Executed rows bind a `result_artifact`, a matching `result_digest`, and a
//!   `result_collected_on` date satisfying `frozen_on <= result_collected_on`.
//! - A result whose protocol freeze date postdates data collection (`frozen_on > result_collected_on`)
//!   is exploratory and cannot be marked `executed` or promoted in `registry/claims.json`.
//! - A frozen protocol is never edited. A correction is a new file, `docs/experiments/H<n>.v<k>.md`,
//!   and its row lists every earlier version in `supersedes`, oldest first, each still bound by digest.
//! - `component_results` binds measurements of a part of an experiment. They never count as the
//!   hypothesis having been tested.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::json::Json;
use crate::source_snapshot;

pub const EXPERIMENTS_SCHEMA: &str = "fa.experiments/0.4";

pub const REQUIRED_PROTOCOL_HEADINGS: [&str; 8] = [
    "## Question",
    "## Treatments",
    "## Outcomes",
    "## Controls",
    "## Sample Size",
    "## Confidence Method",
    "## Kill Criterion",
    "## Bound Identities",
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub hypothesis: String,
    pub code: &'static str,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LedgerReport {
    pub total_hypotheses: usize,
    pub not_preregistered: usize,
    pub preregistered: usize,
    pub executed: usize,
    pub exploratory: usize,
    pub component_results: usize,
    pub findings: Vec<Finding>,
}

impl LedgerReport {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.findings.is_empty()
    }

    #[must_use]
    pub fn render_json(&self) -> String {
        let mut out = String::new();
        let _ = write!(
            out,
            "{{\"total_hypotheses\":{},\"not_preregistered\":{},\"preregistered\":{},\"executed\":{},\"exploratory\":{},\"component_results\":{},\"findings\":[",
            self.total_hypotheses,
            self.not_preregistered,
            self.preregistered,
            self.executed,
            self.exploratory,
            self.component_results
        );
        for (idx, finding) in self.findings.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"hypothesis\":\"{}\",\"code\":\"{}\",\"detail\":\"{}\"}}",
                escape_json(&finding.hypothesis),
                finding.code,
                escape_json(&finding.detail)
            );
        }
        out.push_str("]}");
        out
    }
}

fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

#[derive(Clone, Debug)]
struct ClaimHypothesis {
    status: String,
    result_artifacts: Vec<String>,
}

pub fn check_repository(root: &Path, experiments: &Json, claims: &Json) -> LedgerReport {
    check_with_resolver(experiments, claims, |relative| {
        let digest = source_snapshot::operator_file_digest(root, relative)?;
        let text = fs::read_to_string(root.join(relative)).ok();
        Ok((digest, text))
    })
}

pub fn check_with_resolver<F>(experiments: &Json, claims: &Json, resolve_file: F) -> LedgerReport
where
    F: Fn(&str) -> Result<(String, Option<String>), String>,
{
    let mut report = LedgerReport::default();

    let Some(exp_obj) = experiments.as_object() else {
        report.findings.push(Finding {
            hypothesis: "<document>".to_string(),
            code: "invalid_schema",
            detail: "registry/experiments.json root must be a JSON object".to_string(),
        });
        return report;
    };

    if exp_obj.get("schema_version").and_then(Json::as_str) != Some(EXPERIMENTS_SCHEMA) {
        report.findings.push(Finding {
            hypothesis: "<document>".to_string(),
            code: "invalid_schema",
            detail: format!("expected schema_version `{EXPERIMENTS_SCHEMA}`"),
        });
    }

    if exp_obj
        .get("rule")
        .and_then(Json::as_str)
        .is_none_or(|rule| rule.trim().is_empty())
    {
        report.findings.push(Finding {
            hypothesis: "<document>".to_string(),
            code: "missing_rule",
            detail: "registry/experiments.json must declare a non-empty `rule` string".to_string(),
        });
    }

    let mut claim_hypotheses: BTreeMap<String, ClaimHypothesis> = BTreeMap::new();
    if let Some(claim_rows) = claims.get("claims").and_then(Json::as_array) {
        for row in claim_rows {
            let Some(obj) = row.as_object() else {
                continue;
            };
            if obj.get("class").and_then(Json::as_str) != Some("hypothesis") {
                continue;
            }
            let Some(id) = obj.get("id").and_then(Json::as_str) else {
                continue;
            };
            let status = obj
                .get("status")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let mut result_artifacts = Vec::new();
            if let Some(arr) = obj.get("result_artifacts").and_then(Json::as_array) {
                for item in arr {
                    if let Some(path) = item.as_str() {
                        result_artifacts.push(path.to_string());
                    }
                }
            }
            claim_hypotheses.insert(
                id.to_string(),
                ClaimHypothesis {
                    status,
                    result_artifacts,
                },
            );
        }
    } else {
        report.findings.push(Finding {
            hypothesis: "<claims>".to_string(),
            code: "invalid_claims",
            detail: "registry/claims.json must contain a `claims` array".to_string(),
        });
    }

    let Some(rows) = exp_obj.get("experiments").and_then(Json::as_array) else {
        report.findings.push(Finding {
            hypothesis: "<document>".to_string(),
            code: "missing_experiments",
            detail: "registry/experiments.json must contain an `experiments` array".to_string(),
        });
        return report;
    };

    let mut seen_hypotheses = BTreeSet::new();
    for (index, row) in rows.iter().enumerate() {
        let Some(obj) = row.as_object() else {
            report.findings.push(Finding {
                hypothesis: format!("$.experiments[{index}]"),
                code: "malformed_row",
                detail: "experiment row must be a JSON object".to_string(),
            });
            continue;
        };

        let Some(hypothesis) = obj.get("hypothesis").and_then(Json::as_str) else {
            report.findings.push(Finding {
                hypothesis: format!("$.experiments[{index}]"),
                code: "missing_hypothesis_id",
                detail: "experiment row requires string `hypothesis`".to_string(),
            });
            continue;
        };

        if !seen_hypotheses.insert(hypothesis.to_string()) {
            report.findings.push(Finding {
                hypothesis: hypothesis.to_string(),
                code: "duplicate_hypothesis",
                detail: "duplicate hypothesis row in registry/experiments.json".to_string(),
            });
            continue;
        }

        if !claim_hypotheses.contains_key(hypothesis) {
            report.findings.push(Finding {
                hypothesis: hypothesis.to_string(),
                code: "unknown_hypothesis",
                detail: "hypothesis is absent from registry/claims.json".to_string(),
            });
        }

        let status = obj
            .get("hypothesis")
            .and_then(|_| obj.get("status"))
            .and_then(Json::as_str);
        let protocol_path = obj.get("protocol_path");
        let protocol_digest = obj.get("protocol_digest");
        let frozen_on = obj.get("frozen_on");
        let bound_identities = obj.get("bound_identities").and_then(Json::as_array);
        let result_artifact = obj.get("result_artifact");
        let result_digest = obj.get("result_digest");
        let result_collected_on = obj.get("result_collected_on");

        let Some(bound_identities) = bound_identities else {
            report.findings.push(Finding {
                hypothesis: hypothesis.to_string(),
                code: "invalid_bound_identities",
                detail: "`bound_identities` must be an array".to_string(),
            });
            continue;
        };

        check_component_results(
            hypothesis,
            obj.get("component_results"),
            &resolve_file,
            &mut report,
        );
        let supersedes: &[Json] = match obj.get("supersedes") {
            None | Some(Json::Null) => &[],
            Some(value) => match value.as_array() {
                Some(earlier) => earlier,
                None => {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "invalid_supersedes",
                        detail: "`supersedes` must be an array, oldest version first".to_string(),
                    });
                    &[]
                }
            },
        };

        match status {
            Some("not_preregistered") => {
                report.not_preregistered += 1;
                if !is_json_null(protocol_path)
                    || !is_json_null(protocol_digest)
                    || !is_json_null(frozen_on)
                    || !is_json_null(result_artifact)
                    || !is_json_null(result_digest)
                    || !bound_identities.is_empty()
                    || !supersedes.is_empty()
                {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "inconsistent_not_preregistered",
                        detail: "not_preregistered row must keep protocol/result fields null and bound_identities and supersedes empty".to_string(),
                    });
                }
            }
            Some("preregistered") | Some("executed") | Some("exploratory") => {
                let status_str = status.unwrap_or_default();
                match status_str {
                    "preregistered" => report.preregistered += 1,
                    "executed" => report.executed += 1,
                    "exploratory" => report.exploratory += 1,
                    _ => {}
                }

                let expected_protocol_path =
                    versioned_protocol_path(hypothesis, supersedes.len() + 1);
                let actual_protocol_path = protocol_path.and_then(Json::as_str);
                if actual_protocol_path != Some(expected_protocol_path.as_str()) {
                    let is_other_version = actual_protocol_path
                        .and_then(|path| protocol_version(hypothesis, path))
                        .is_some();
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: if is_other_version {
                            "protocol_version_gap"
                        } else {
                            "invalid_protocol_path"
                        },
                        detail: format!(
                            "`supersedes` lists {} earlier version(s), so protocol_path must be `{expected_protocol_path}`; found {actual_protocol_path:?}",
                            supersedes.len()
                        ),
                    });
                }

                let digest_str = protocol_digest.and_then(Json::as_str);
                if !digest_str.is_some_and(is_sha256_hex) {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "invalid_protocol_digest",
                        detail:
                            "protocol_digest must be a 64-character lowercase hex SHA-256 string"
                                .to_string(),
                    });
                }

                let frozen_str = frozen_on.and_then(Json::as_str);
                if !frozen_str.is_some_and(is_iso_date) {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "invalid_frozen_date",
                        detail: "frozen_on must be a valid YYYY-MM-DD date".to_string(),
                    });
                }

                check_superseded_versions(
                    hypothesis,
                    supersedes,
                    frozen_str,
                    &resolve_file,
                    &mut report.findings,
                );

                if bound_identities.is_empty()
                    || !bound_identities.iter().all(|item| {
                        item.as_str()
                            .is_some_and(|s| !s.trim().is_empty() && s.contains(':'))
                    })
                {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "invalid_bound_identities",
                        detail: "preregistered/executed row requires non-empty `key:value` strings in bound_identities".to_string(),
                    });
                }

                if let (Some(path), Some(expected_digest)) = (actual_protocol_path, digest_str)
                    && is_sha256_hex(expected_digest)
                {
                    match resolve_file(path) {
                        Ok((actual_digest, maybe_text)) => {
                            if actual_digest != expected_digest {
                                report.findings.push(Finding {
                                    hypothesis: hypothesis.to_string(),
                                    code: "protocol_digest_mismatch",
                                    detail: format!(
                                        "protocol file `{path}` hashed to `{actual_digest}`, ledger records `{expected_digest}`"
                                    ),
                                });
                            }
                            if let Some(text) = maybe_text {
                                check_protocol_sections(
                                    hypothesis,
                                    path,
                                    &text,
                                    &mut report.findings,
                                );
                            }
                        }
                        Err(err) => {
                            report.findings.push(Finding {
                                hypothesis: hypothesis.to_string(),
                                code: "missing_protocol_file",
                                detail: format!("cannot verify protocol file `{path}`: {err}"),
                            });
                        }
                    }
                }

                if status_str == "preregistered"
                    && (!is_json_null(result_artifact) || !is_json_null(result_digest))
                {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "inconsistent_preregistered_result",
                        detail: "preregistered row without completed execution must keep result_artifact and result_digest null".to_string(),
                    });
                }

                if status_str == "executed" {
                    let artifact_str = result_artifact.and_then(Json::as_str);
                    let res_digest_str = result_digest.and_then(Json::as_str);
                    let collected_str = result_collected_on.and_then(Json::as_str);

                    if artifact_str.is_none_or(|s| s.trim().is_empty()) {
                        report.findings.push(Finding {
                            hypothesis: hypothesis.to_string(),
                            code: "missing_result_artifact",
                            detail: "executed row requires non-empty string `result_artifact`"
                                .to_string(),
                        });
                    }
                    if !res_digest_str.is_some_and(is_sha256_hex) {
                        report.findings.push(Finding {
                            hypothesis: hypothesis.to_string(),
                            code: "invalid_result_digest",
                            detail:
                                "executed row requires 64-character lowercase hex `result_digest`"
                                    .to_string(),
                        });
                    }
                    if !collected_str.is_some_and(is_iso_date) {
                        report.findings.push(Finding {
                            hypothesis: hypothesis.to_string(),
                            code: "missing_result_collected_date",
                            detail:
                                "executed row requires valid YYYY-MM-DD `result_collected_on` date"
                                    .to_string(),
                        });
                    }
                    if let (Some(frozen), Some(collected)) = (frozen_str, collected_str)
                        && is_iso_date(frozen)
                        && is_iso_date(collected)
                        && frozen > collected
                    {
                        report.findings.push(Finding {
                            hypothesis: hypothesis.to_string(),
                            code: "late_protocol_freeze",
                            detail: format!(
                                "protocol frozen_on ({frozen}) postdates result_collected_on ({collected}); result is exploratory and cannot be marked executed"
                            ),
                        });
                    }
                    if let (Some(art_path), Some(expected_res_digest)) =
                        (artifact_str, res_digest_str)
                        && is_sha256_hex(expected_res_digest)
                    {
                        match resolve_file(art_path) {
                            Ok((actual_res_digest, _)) => {
                                if actual_res_digest != expected_res_digest {
                                    report.findings.push(Finding {
                                        hypothesis: hypothesis.to_string(),
                                        code: "result_digest_mismatch",
                                        detail: format!(
                                            "result artifact `{art_path}` hashed to `{actual_res_digest}`, ledger records `{expected_res_digest}`"
                                        ),
                                    });
                                }
                            }
                            Err(err) => {
                                report.findings.push(Finding {
                                    hypothesis: hypothesis.to_string(),
                                    code: "missing_result_artifact",
                                    detail: format!(
                                        "cannot verify result artifact `{art_path}`: {err}"
                                    ),
                                });
                            }
                        }
                    }
                }
            }
            other => {
                report.findings.push(Finding {
                    hypothesis: hypothesis.to_string(),
                    code: "invalid_status",
                    detail: format!(
                        "unsupported experiment status {:?}; expected not_preregistered, preregistered, executed, or exploratory",
                        other
                    ),
                });
            }
        }

        if let Some(claim) = claim_hypotheses.get(hypothesis) {
            let claim_promoted = claim.status != "unmeasured" || !claim.result_artifacts.is_empty();
            if claim_promoted {
                if status != Some("executed") {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "unqualified_claim_promotion",
                        detail: format!(
                            "claims.json promotes `{hypothesis}` (status `{}`, artifacts {:?}) while experiments.json status is `{}`",
                            claim.status,
                            claim.result_artifacts,
                            status.unwrap_or("<missing>")
                        ),
                    });
                } else if let Some(ledger_art) = result_artifact.and_then(Json::as_str)
                    && (claim.result_artifacts.is_empty()
                        || claim.result_artifacts.iter().any(|a| a != ledger_art))
                {
                    report.findings.push(Finding {
                        hypothesis: hypothesis.to_string(),
                        code: "claim_result_artifact_mismatch",
                        detail: format!(
                            "claims.json result_artifacts {:?} do not match executed ledger result_artifact `{ledger_art}`",
                            claim.result_artifacts
                        ),
                    });
                }
            }
        }
    }

    for claim_id in claim_hypotheses.keys() {
        if !seen_hypotheses.contains(claim_id) {
            report.findings.push(Finding {
                hypothesis: claim_id.clone(),
                code: "missing_ledger_row",
                detail:
                    "hypothesis in registry/claims.json has no row in registry/experiments.json"
                        .to_string(),
            });
        }
    }

    report.total_hypotheses = seen_hypotheses.len();
    report.findings.sort();
    report
}

fn is_json_null(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Null))
}

pub(crate) fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    let month: u32 = value[5..7].parse().unwrap_or(0);
    let day: u32 = value[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

/// The first version keeps the plain name, so protocols frozen before versions existed stay where they are.
fn versioned_protocol_path(hypothesis: &str, version: usize) -> String {
    if version == 1 {
        format!("docs/experiments/{hypothesis}.md")
    } else {
        format!("docs/experiments/{hypothesis}.v{version}.md")
    }
}

fn protocol_version(hypothesis: &str, path: &str) -> Option<usize> {
    let rest = path
        .strip_prefix("docs/experiments/")?
        .strip_prefix(hypothesis)?
        .strip_suffix(".md")?;
    let version = if rest.is_empty() {
        1
    } else {
        rest.strip_prefix(".v")?.parse().ok()?
    };
    (versioned_protocol_path(hypothesis, version) == path).then_some(version)
}

/// Every earlier version stays bound: same file, same digest, frozen no later than the version after it.
fn check_superseded_versions<F>(
    hypothesis: &str,
    supersedes: &[Json],
    current_frozen_on: Option<&str>,
    resolve_file: &F,
    findings: &mut Vec<Finding>,
) where
    F: Fn(&str) -> Result<(String, Option<String>), String>,
{
    let mut add = |code, detail| {
        findings.push(Finding {
            hypothesis: hypothesis.to_string(),
            code,
            detail,
        });
    };
    let frozen_dates: Vec<Option<&str>> = supersedes
        .iter()
        .map(|entry| entry.get("frozen_on").and_then(Json::as_str))
        .chain([current_frozen_on])
        .collect();
    for (index, entry) in supersedes.iter().enumerate() {
        let version = index + 1;
        let expected_path = versioned_protocol_path(hypothesis, version);
        let digest = entry
            .get("protocol_digest")
            .and_then(Json::as_str)
            .filter(|digest| is_sha256_hex(digest));
        let frozen = frozen_dates[index].filter(|date| is_iso_date(date));
        let has_reason = entry
            .get("reason")
            .and_then(Json::as_str)
            .is_some_and(|reason| !reason.trim().is_empty());
        let (Some(digest), Some(frozen), true) = (digest, frozen, has_reason) else {
            add(
                "invalid_supersedes",
                format!(
                    "version {version} needs `protocol_digest` (SHA-256), `frozen_on` (YYYY-MM-DD) and the `reason` it was replaced"
                ),
            );
            continue;
        };
        if entry.get("protocol_path").and_then(Json::as_str) != Some(expected_path.as_str()) {
            add(
                "protocol_version_gap",
                format!("version {version} in `supersedes` must be `{expected_path}`"),
            );
            continue;
        }
        if frozen_dates[index + 1].is_some_and(|next| is_iso_date(next) && next < frozen) {
            add(
                "superseded_freeze_order",
                format!(
                    "version {version} was frozen on {frozen}, later than the version that replaces it"
                ),
            );
        }
        match resolve_file(&expected_path) {
            Ok((actual, _)) if actual == digest => {}
            Ok((actual, _)) => add(
                "superseded_protocol_changed",
                format!(
                    "frozen protocol `{expected_path}` hashed to `{actual}`, ledger records `{digest}`"
                ),
            ),
            Err(err) => add(
                "missing_superseded_protocol",
                format!("cannot verify frozen protocol `{expected_path}`: {err}"),
            ),
        }
    }
}

/// A measurement of a part of an experiment is bound to its file. It has no say in the hypothesis' status.
fn check_component_results<F>(
    hypothesis: &str,
    value: Option<&Json>,
    resolve_file: &F,
    report: &mut LedgerReport,
) where
    F: Fn(&str) -> Result<(String, Option<String>), String>,
{
    let mut add = |code, detail| {
        report.findings.push(Finding {
            hypothesis: hypothesis.to_string(),
            code,
            detail,
        });
    };
    let rows = match value {
        None | Some(Json::Null) => return,
        Some(value) => value.as_array(),
    };
    let Some(rows) = rows else {
        add(
            "invalid_component_result",
            "`component_results` must be an array".to_string(),
        );
        return;
    };
    for row in rows {
        let text = |key| {
            row.get(key)
                .and_then(Json::as_str)
                .filter(|text| !text.trim().is_empty())
        };
        let (Some(_), Some(artifact), Some(digest), Some(_)) = (
            text("measures"),
            text("result_artifact"),
            text("result_digest").filter(|digest| is_sha256_hex(digest)),
            text("result_collected_on").filter(|date| is_iso_date(date)),
        ) else {
            add(
                "invalid_component_result",
                "a component result needs `measures`, `result_artifact`, `result_digest` (SHA-256) and `result_collected_on` (YYYY-MM-DD)".to_string(),
            );
            continue;
        };
        match resolve_file(artifact) {
            Ok((actual, _)) if actual == digest => {}
            Ok((actual, _)) => add(
                "component_result_changed",
                format!("`{artifact}` hashed to `{actual}`, ledger records `{digest}`"),
            ),
            Err(err) => add(
                "missing_component_result",
                format!("cannot verify `{artifact}`: {err}"),
            ),
        }
    }
    report.component_results += rows.len();
}

fn check_protocol_sections(hypothesis: &str, path: &str, text: &str, findings: &mut Vec<Finding>) {
    let mut last_pos = 0usize;
    for heading in REQUIRED_PROTOCOL_HEADINGS {
        let mut found_offset = None;
        for (line_start, line) in line_offsets(&text[last_pos..]) {
            if line.trim_end() == heading {
                found_offset = Some(last_pos + line_start + line.len());
                break;
            }
        }
        if let Some(next_pos) = found_offset {
            last_pos = next_pos;
        } else {
            findings.push(Finding {
                hypothesis: hypothesis.to_string(),
                code: "missing_protocol_section",
                detail: format!(
                    "protocol file `{path}` is missing required section `{heading}` in canonical order"
                ),
            });
            break;
        }
    }
}

fn line_offsets(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    for line in text.split('\n') {
        out.push((start, line));
        start += line.len() + 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{Limits, parse};

    fn valid_protocol_markdown(id: &str) -> String {
        format!(
            "# {id} — Test Protocol\n\n\
             ## Question\nQuestion text.\n\n\
             ## Treatments\nTreatments text.\n\n\
             ## Outcomes\nOutcomes text.\n\n\
             ## Controls\nControls text.\n\n\
             ## Sample Size\nSample size text.\n\n\
             ## Confidence Method\nConfidence method text.\n\n\
             ## Kill Criterion\nKill criterion text.\n\n\
             ## Bound Identities\n- `protocol_schema`: `fa.experiment_protocol/1`\n"
        )
    }

    #[test]
    fn repository_experiments_ledger_is_clean_and_accounts_for_every_hypothesis() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("workspace root");
        let exp_bytes = fs::read(root.join("registry/experiments.json")).expect("experiments.json");
        let claims_bytes = fs::read(root.join("registry/claims.json")).expect("claims.json");
        let experiments = parse(&exp_bytes, Limits::default()).expect("valid experiments json");
        let claims = parse(&claims_bytes, Limits::default()).expect("valid claims json");

        let report = check_repository(root, &experiments, &claims);
        assert!(
            report.is_clean(),
            "expected clean repository experiments ledger, got findings: {:?}",
            report.findings
        );
        let hypotheses = claims
            .get("claims")
            .and_then(Json::as_array)
            .expect("claims array")
            .iter()
            .filter(|row| row.get("class").and_then(Json::as_str) == Some("hypothesis"))
            .count();
        assert!(hypotheses > 0);
        assert_eq!(report.total_hypotheses, hypotheses);
        assert_eq!(
            report.not_preregistered + report.preregistered + report.executed + report.exploratory,
            hypotheses
        );
    }

    #[test]
    fn late_protocol_freeze_after_result_collection_is_flagged_and_refused() {
        let claims = parse(
            br#"{
                "claims": [
                    {"id": "H1", "class": "hypothesis", "status": "supported", "result_artifacts": ["artifacts/experiments/h1-result.json"]}
                ]
            }"#,
            Limits::default(),
        )
        .expect("claims");
        let experiments = parse(
            br#"{
                "schema_version": "fa.experiments/0.4",
                "rule": "A result whose protocol digest was recorded after data collection began is exploratory and cannot be promoted.",
                "experiments": [
                    {
                        "hypothesis": "H1",
                        "protocol_path": "docs/experiments/H1.md",
                        "protocol_digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                        "frozen_on": "2026-10-26",
                        "bound_identities": ["model:v1"],
                        "result_artifact": "artifacts/experiments/h1-result.json",
                        "result_digest": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "result_collected_on": "2026-10-25",
                        "status": "executed"
                    }
                ]
            }"#,
            Limits::default(),
        )
        .expect("experiments");

        let report = check_with_resolver(&experiments, &claims, |path| match path {
            "docs/experiments/H1.md" => Ok((
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
                Some(valid_protocol_markdown("H1")),
            )),
            "artifacts/experiments/h1-result.json" => Ok((
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string(),
                None,
            )),
            other => Err(format!("unexpected path {other}")),
        });

        assert!(
            report
                .findings
                .iter()
                .any(|f| f.hypothesis == "H1" && f.code == "late_protocol_freeze"),
            "expected late_protocol_freeze finding, got: {:?}",
            report.findings
        );
    }

    #[test]
    fn exploratory_or_unregistered_hypothesis_promotion_in_claims_registry_is_refused() {
        let claims = parse(
            br#"{
                "claims": [
                    {"id": "H1", "class": "hypothesis", "status": "supported", "result_artifacts": []},
                    {"id": "H2", "class": "hypothesis", "status": "unmeasured", "result_artifacts": ["artifacts/experiments/h2.json"]}
                ]
            }"#,
            Limits::default(),
        )
        .expect("claims");
        let experiments = parse(
            br#"{
                "schema_version": "fa.experiments/0.4",
                "rule": "No exploratory promotion.",
                "experiments": [
                    {
                        "hypothesis": "H1",
                        "protocol_path": null,
                        "protocol_digest": null,
                        "frozen_on": null,
                        "bound_identities": [],
                        "result_artifact": null,
                        "result_digest": null,
                        "status": "not_preregistered"
                    },
                    {
                        "hypothesis": "H2",
                        "protocol_path": "docs/experiments/H2.md",
                        "protocol_digest": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
                        "frozen_on": "2026-10-25",
                        "bound_identities": ["model:v1"],
                        "result_artifact": null,
                        "result_digest": null,
                        "status": "preregistered"
                    }
                ]
            }"#,
            Limits::default(),
        )
        .expect("experiments");

        let report = check_with_resolver(&experiments, &claims, |_path| {
            Ok((
                "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc".to_string(),
                Some(valid_protocol_markdown("H2")),
            ))
        });

        assert!(
            report
                .findings
                .iter()
                .any(|f| f.hypothesis == "H1" && f.code == "unqualified_claim_promotion"),
            "expected H1 unqualified_claim_promotion, got: {:?}",
            report.findings
        );
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.hypothesis == "H2" && f.code == "unqualified_claim_promotion"),
            "expected H2 unqualified_claim_promotion, got: {:?}",
            report.findings
        );
    }

    #[test]
    fn protocol_digest_mismatch_and_missing_required_section_are_refused() {
        let claims = parse(
            br#"{
                "claims": [
                    {"id": "H15", "class": "hypothesis", "status": "unmeasured", "result_artifacts": []}
                ]
            }"#,
            Limits::default(),
        )
        .expect("claims");
        let experiments = parse(
            br#"{
                "schema_version": "fa.experiments/0.4",
                "rule": "No exploratory promotion.",
                "experiments": [
                    {
                        "hypothesis": "H15",
                        "protocol_path": "docs/experiments/H15.md",
                        "protocol_digest": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
                        "frozen_on": "2026-10-25",
                        "bound_identities": ["model:v1"],
                        "result_artifact": null,
                        "result_digest": null,
                        "status": "preregistered"
                    }
                ]
            }"#,
            Limits::default(),
        )
        .expect("experiments");

        let report = check_with_resolver(&experiments, &claims, |_path| {
            Ok((
                "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".to_string(),
                Some("# H15\n\n## Question\nOnly question present.\n".to_string()),
            ))
        });

        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "protocol_digest_mismatch"),
            "expected protocol_digest_mismatch, got: {:?}",
            report.findings
        );
        assert!(
            report
                .findings
                .iter()
                .any(|f| f.code == "missing_protocol_section"),
            "expected missing_protocol_section, got: {:?}",
            report.findings
        );
    }

    #[test]
    fn valid_executed_experiment_with_prior_freeze_and_matching_digests_permits_promotion() {
        let claims = parse(
            br#"{
                "claims": [
                    {"id": "H15", "class": "hypothesis", "status": "supported", "result_artifacts": ["artifacts/experiments/h15-result.json"]}
                ]
            }"#,
            Limits::default(),
        )
        .expect("claims");
        let experiments = parse(
            br#"{
                "schema_version": "fa.experiments/0.4",
                "rule": "No exploratory promotion.",
                "experiments": [
                    {
                        "hypothesis": "H15",
                        "protocol_path": "docs/experiments/H15.md",
                        "protocol_digest": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                        "frozen_on": "2026-10-25",
                        "bound_identities": ["model:v1"],
                        "result_artifact": "artifacts/experiments/h15-result.json",
                        "result_digest": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                        "result_collected_on": "2026-10-26",
                        "status": "executed"
                    }
                ]
            }"#,
            Limits::default(),
        )
        .expect("experiments");

        let report = check_with_resolver(&experiments, &claims, |path| match path {
            "docs/experiments/H15.md" => Ok((
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
                Some(valid_protocol_markdown("H15")),
            )),
            "artifacts/experiments/h15-result.json" => Ok((
                "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".to_string(),
                None,
            )),
            other => Err(format!("unexpected path {other}")),
        });

        assert!(
            report.is_clean(),
            "expected clean report for valid executed experiment, got: {:?}",
            report.findings
        );
        assert_eq!(report.executed, 1);
    }

    /// H17, whose first protocol is replaced by a second. `edit` changes one thing in the row.
    fn second_version(edit: (&str, &str), files: &[(&str, &str)], claim: &str) -> LedgerReport {
        let row = r#"{
            "schema_version": "fa.experiments/0.4",
            "rule": "No exploratory promotion.",
            "experiments": [{
                "hypothesis": "H17",
                "protocol_path": "docs/experiments/H17.v2.md",
                "protocol_digest": "DIGEST2",
                "frozen_on": "2026-12-28",
                "supersedes": [{
                    "protocol_path": "docs/experiments/H17.md",
                    "protocol_digest": "DIGEST1",
                    "frozen_on": "2026-10-25",
                    "reason": "It leaves out the published protocols."
                }],
                "component_results": [{
                    "measures": "what tells a scripted program that it was rewound",
                    "result_artifact": "tools/rewind_leaks/pilot.json",
                    "result_digest": "DIGEST3",
                    "result_collected_on": "2026-12-26"
                }],
                "bound_identities": ["model:v1"],
                "result_artifact": null,
                "result_digest": null,
                "status": "preregistered"
            }]
        }"#;
        assert!(row.contains(edit.0), "the edit must apply: {}", edit.0);
        let fill = |text: &str| {
            text.replace("DIGEST1", &"1".repeat(64))
                .replace("DIGEST2", &"2".repeat(64))
                .replace("DIGEST3", &"3".repeat(64))
        };
        let experiments = parse(
            fill(&row.replacen(edit.0, edit.1, 1)).as_bytes(),
            Limits::default(),
        )
        .expect("experiments");
        let claims = parse(
            format!(r#"{{"claims": [{{"id": "H17", "class": "hypothesis", {claim}}}]}}"#)
                .as_bytes(),
            Limits::default(),
        )
        .expect("claims");
        check_with_resolver(&experiments, &claims, |path| {
            files
                .iter()
                .find(|(name, _)| *name == path)
                .map(|(_, digest)| (fill(digest), Some(valid_protocol_markdown("H17"))))
                .ok_or_else(|| format!("no file {path}"))
        })
    }

    const VERSIONS: [(&str, &str); 3] = [
        ("docs/experiments/H17.md", "DIGEST1"),
        ("docs/experiments/H17.v2.md", "DIGEST2"),
        ("tools/rewind_leaks/pilot.json", "DIGEST3"),
    ];
    const UNMEASURED: &str = r#""status": "unmeasured", "result_artifacts": []"#;
    const UNEDITED: (&str, &str) = ("H17", "H17");

    fn codes(report: &LedgerReport) -> Vec<&'static str> {
        report.findings.iter().map(|finding| finding.code).collect()
    }

    #[test]
    fn a_second_protocol_version_passes_while_the_first_stays_frozen() {
        let report = second_version(UNEDITED, &VERSIONS, UNMEASURED);
        assert!(report.is_clean(), "{:?}", report.findings);
        assert_eq!((report.preregistered, report.executed), (1, 0));
        assert_eq!(report.component_results, 1);

        let same_day = second_version(("2026-12-28", "2026-10-25"), &VERSIONS, UNMEASURED);
        assert!(same_day.is_clean(), "{:?}", same_day.findings);
    }

    #[test]
    fn each_break_in_the_version_history_is_refused_with_its_own_code() {
        let [first, second, part] = VERSIONS;
        let third = ("docs/experiments/H17.v3.md", "DIGEST2");
        let padded = ("docs/experiments/H17.v02.md", "DIGEST2");
        let cases = [
            (
                UNEDITED,
                vec![(first.0, "DIGEST2"), second, part],
                "superseded_protocol_changed",
            ),
            (UNEDITED, vec![second, part], "missing_superseded_protocol"),
            (
                ("2026-12-28", "2026-10-24"),
                VERSIONS.to_vec(),
                "superseded_freeze_order",
            ),
            (
                ("H17.v2.md", "H17.v3.md"),
                vec![first, third, part],
                "protocol_version_gap",
            ),
            (
                ("H17.v2.md", "H17.v02.md"),
                vec![first, padded, part],
                "invalid_protocol_path",
            ),
            (
                (r#""supersedes""#, r#""earlier""#),
                VERSIONS.to_vec(),
                "protocol_version_gap",
            ),
            (
                ("It leaves out the published protocols.", " "),
                VERSIONS.to_vec(),
                "invalid_supersedes",
            ),
        ];
        for (edit, files, code) in cases {
            let report = second_version(edit, &files, UNMEASURED);
            assert_eq!(codes(&report), [code], "{edit:?}: {:?}", report.findings);
        }
    }

    #[test]
    fn a_measured_part_is_bound_to_its_file_and_never_tests_the_hypothesis() {
        let [first, second, part] = VERSIONS;
        let cases = [
            (
                UNEDITED,
                vec![first, second, (part.0, "DIGEST1")],
                "component_result_changed",
            ),
            (UNEDITED, vec![first, second], "missing_component_result"),
            (
                ("2026-12-26", "yesterday"),
                VERSIONS.to_vec(),
                "invalid_component_result",
            ),
        ];
        for (edit, files, code) in cases {
            let report = second_version(edit, &files, UNMEASURED);
            assert_eq!(codes(&report), [code], "{edit:?}: {:?}", report.findings);
        }
        let promoted = second_version(
            UNEDITED,
            &VERSIONS,
            r#""status": "supported", "result_artifacts": ["tools/rewind_leaks/pilot.json"]"#,
        );
        assert_eq!(codes(&promoted), ["unqualified_claim_promotion"]);
    }
}
