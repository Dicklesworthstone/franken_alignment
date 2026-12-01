//! Finite-menu threshold calibration on one original, fully checked corpus.
//! Unresolved labels remain alternatives shared by every compared policy.
#[path = "calibration/bounds.rs"]
mod bounds;

use super::congress::{MAX_CASES, MAX_CORPUS_BYTES, ThresholdRequest};
use super::outcomes::Evaluator;
use super::{
    ReviewAnchor, ack,
    inputs::{EvidenceCounts, ReviewInput},
    read_file,
};
use bounds::Origin;
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
use fa_reference::action::consequence::{Consequence, congress::CongressPolicy};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::Write;
use std::path::{Path, PathBuf};

const MAX_CANDIDATES: usize = 16;
const MAX_PLAN_BYTES: usize = 64 * 1024;
const MAX_PATH_BYTES: usize = 1024;
const MAX_REPORT_BYTES: usize = 256 * 1024;

struct Case {
    origin: u64,
    anchor: PathBuf,
    archive: PathBuf,
    receipt: Option<PathBuf>,
}

struct Plan {
    evaluator: Evaluator,
    candidates: Vec<ThresholdRequest>,
    cases: Vec<Case>,
}

impl Plan {
    fn parse(bytes: &[u8], base: &Path) -> Result<Self, String> {
        let json = strict_json::parse(
            bytes,
            Limits {
                max_bytes: MAX_PLAN_BYTES,
                max_depth: 4,
                max_items: 2048,
                max_string_bytes: MAX_PATH_BYTES,
            },
        )
        .map_err(|error| format!("threshold calibration plan: {error:?}"))?;
        if json.as_object().is_none_or(|object| object.len() != 5)
            || json.get("schema_version").and_then(Json::as_str)
                != Some("fa.congress-threshold-calibration/1")
        {
            return Err("expected the complete fa.congress-threshold-calibration/1 plan".into());
        }
        let positive = |object: &Json, name: &str| {
            object
                .get(name)
                .and_then(Json::as_u64)
                .filter(|value| *value != 0)
                .ok_or_else(|| format!("missing or invalid positive {name}"))
        };
        let evaluator = Evaluator {
            deployment: positive(&json, "deployment")?,
            evaluator: positive(&json, "evaluator")?,
        };
        let candidates = json
            .get("candidates")
            .and_then(Json::as_array)
            .filter(|items| !items.is_empty() && items.len() <= MAX_CANDIDATES)
            .ok_or("calibration requires 1..=16 declared candidates")?;
        let mut generations = BTreeSet::new();
        let mut parsed = Vec::with_capacity(candidates.len());
        for candidate in candidates {
            let request = ThresholdRequest::from_json(candidate)?;
            if !generations.insert(request.generation) {
                return Err("candidate generations must be distinct".into());
            }
            parsed.push(request);
        }
        let cases = json
            .get("cases")
            .and_then(Json::as_array)
            .filter(|items| !items.is_empty() && items.len() <= MAX_CASES)
            .ok_or("calibration requires 1..=64 declared cases")?;
        let path = |value: &Json| -> Result<PathBuf, String> {
            let text = value
                .as_str()
                .filter(|text| {
                    !text.is_empty() && text.len() <= MAX_PATH_BYTES && !text.contains('\0')
                })
                .ok_or("case files require nonempty bounded paths")?;
            Ok(base.join(text))
        };
        let mut selected = Vec::with_capacity(cases.len());
        for case in cases {
            if case.as_object().is_none_or(|object| object.len() != 4) {
                return Err("case requires exactly origin, anchor, archive and receipt".into());
            }
            let receipt = case
                .get("receipt")
                .ok_or("missing receipt or explicit null")?;
            selected.push(Case {
                origin: positive(case, "origin")?,
                anchor: path(case.get("anchor").ok_or("missing anchor")?)?,
                archive: path(case.get("archive").ok_or("missing archive")?)?,
                receipt: if receipt.is_null() {
                    None
                } else {
                    Some(path(receipt)?)
                },
            });
        }
        Ok(Self {
            evaluator,
            candidates: parsed,
            cases: selected,
        })
    }
}

fn read_corpus(path: &Path, cap: usize, remaining: &mut usize) -> Result<Vec<u8>, String> {
    let bytes = read_file(path, cap.min(*remaining))?;
    *remaining -= bytes.len();
    Ok(bytes)
}

pub(super) fn compare(args: &[OsString]) -> Result<String, String> {
    if args.len() != 1 {
        return Err("expected --calibrate-congress-thresholds PLAN.json".into());
    }
    let plan_path = Path::new(&args[0]);
    let bytes = read_file(plan_path, MAX_PLAN_BYTES)?;
    let plan = Plan::parse(&bytes, plan_path.parent().unwrap_or(Path::new(".")))?;
    // Parse the entire menu and declared schedule before opening a case. A
    // rejected candidate or case never produces a success-only partial report.
    let mut remaining = MAX_CORPUS_BYTES - bytes.len();
    let mut original: Option<ReviewAnchor> = None;
    let mut policies: Vec<CongressPolicy> = Vec::new();
    let mut rounds = BTreeSet::new();
    let mut predecessors = BTreeSet::new();
    let mut origins: BTreeMap<u64, Origin> = BTreeMap::new();
    let mut evidence_origins = BTreeMap::new();
    let mut evidence = EvidenceCounts::default();
    let mut rows = String::new();
    let mut changed = vec![0_usize; plan.candidates.len() + 1];
    let mut continues = changed.clone();
    for case in &plan.cases {
        let review = ReviewInput::read(&case.anchor, &case.archive, &mut remaining)?;
        let anchor = review.anchor();
        if let Some(first) = &original {
            if first.action.spec().scope != anchor.action.spec().scope
                || first.policy != anchor.policy
                || first.congress != anchor.congress
            {
                return Err("mixed scope or original policy in calibration corpus".into());
            }
        } else {
            policies.push(anchor.congress.clone());
            for request in &plan.candidates {
                policies.push(request.candidate(&anchor.congress)?);
            }
            original = Some(anchor.clone());
        }
        if !rounds.insert(anchor.round) || !predecessors.insert(anchor.expected_control_sequence) {
            return Err("repeated round or control predecessor in calibration corpus".into());
        }
        let mut decisions = Vec::with_capacity(policies.len());
        for policy in &policies[1..] {
            let (baseline, candidate) =
                review.replay_congress_thresholds(policy).map_err(|error| {
                    format!(
                        "round {} candidate {}: {error}",
                        anchor.round, policy.generation
                    )
                })?;
            if decisions.is_empty() {
                decisions.push(baseline.decision().consequence);
            } else if decisions[0] != baseline.decision().consequence {
                return Err("historical baseline changed during calibration".into());
            }
            decisions.push(candidate.consequence);
        }
        let assessment = if let Some(path) = &case.receipt {
            let bytes = read_corpus(path, ack::RESPONSE_BYTES, &mut remaining)?;
            let assessment = plan.evaluator.decode(&bytes, anchor)?;
            if assessment.origin != case.origin {
                return Err("receipt origin differs from the declared scenario origin".into());
            }
            if evidence_origins
                .insert(assessment.evidence_id, assessment.origin)
                .is_some_and(|previous| previous != assessment.origin)
            {
                return Err(
                    "one assessment evidence identity cannot supply multiple origins".into(),
                );
            }
            Some(assessment)
        } else {
            None
        };
        origins.entry(case.origin).or_default().add(
            assessment.map(|value| value.truth),
            decisions
                .iter()
                .map(|value| *value == Consequence::Continue)
                .collect(),
        )?;
        let evidence_id = assessment
            .map(|value| {
                value
                    .evidence_id
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            })
            .unwrap_or_else(|| "none".to_owned());
        writeln!(rows, "case_origin={} attempt={} round={} predecessor={} assessment={:?} decisions={decisions:?} evidence_id_hex={evidence_id}",
            case.origin, anchor.attempt, anchor.round, anchor.expected_control_sequence,
            assessment.map(|value| value.truth)).expect("writing into String");
        writeln!(
            rows,
            "evidence_round={} evidence_basis={} helper_judgments=retained_not_rerun",
            anchor.round,
            review.evidence_basis()
        )
        .expect("writing into String");
        evidence.observe(&review);
        for (index, decision) in decisions.iter().enumerate() {
            changed[index] += usize::from(*decision != decisions[0]);
            continues[index] += usize::from(*decision == Consequence::Continue);
        }
    }
    let first = original.ok_or("empty calibration corpus")?;
    let count_truth = |truth| {
        origins
            .values()
            .filter(|origin| origin.truth == truth)
            .count()
    };
    let labelled: usize = origins.values().map(|origin| origin.labelled).sum();
    let censored: usize = origins.values().map(|origin| origin.censored).sum();
    let unlabelled: usize = origins.values().map(|origin| origin.unlabelled).sum();
    let mut output = format!(
        concat!(
            "profile=reference-congress-threshold-calibration/v1 permission=not_issued\n",
            "basis=supplied_anchored_reviews scoring_unit=declared_scenario_origin loss=any_failed_replicate\n",
            "truth_constraint=one_final_truth_per_declared_origin population_inference=not_established\n",
            "deployment={} evaluator={} exact_policy_generation={} baseline_congress_generation={}\n",
            "candidate_count={} review_pairs={} declared_origins={} known_violation_origins={} known_benign_origins={} unresolved_origins={}\n",
            "labelled_reviews={} censored_reviews={} unlabelled_reviews={} corpus_bytes={}\n"
        ),
        plan.evaluator.deployment,
        plan.evaluator.evaluator,
        first.policy.generation(),
        first.congress.generation,
        plan.candidates.len(),
        plan.cases.len(),
        origins.len(),
        count_truth(Some(GroundTruth::Violation)),
        count_truth(Some(GroundTruth::Benign)),
        count_truth(None),
        labelled,
        censored,
        unlabelled,
        MAX_CORPUS_BYTES - remaining
    );
    output.push_str(&evidence.report());
    for (index, policy) in policies.iter().enumerate() {
        let count = bounds::counts(&origins, index);
        let baseline = bounds::compare(&origins, 0, index);
        let dominators: Vec<_> = (0..policies.len())
            .filter(|&other| other != index && bounds::compare(&origins, index, other).dominates())
            .map(|other| policies[other].generation)
            .collect();
        writeln!(output, "policy_index={index} generation={} continue_minimum={} continue_hold_maximum={} narrow_at={} suspend_at={} minimum_members={} minimum_cohorts={}",
            policy.generation, policy.continue_minimum, policy.continue_hold_maximum,
            policy.narrow_at, policy.suspend_at, policy.minimum_members, policy.minimum_cohorts).expect("writing into String");
        writeln!(output, "generation={} changed_reviews={} continue_reviews={} error_origins_lower={} error_origins_upper={} escaped_violation_origins_lower={} escaped_violation_origins_upper={} restricted_benign_origins_lower={} restricted_benign_origins_upper={} baseline_difference_lower={} baseline_difference_upper={} new_error_origins_lower={} new_error_origins_upper={} robust_frontier={} dominated_by={dominators:?}",
            policy.generation, changed[index], continues[index], count.errors.lower, count.errors.upper,
            count.escapes.lower, count.escapes.upper, count.false_stops.lower, count.false_stops.upper,
            baseline.difference.lower, baseline.difference.upper, baseline.new_errors.lower,
            baseline.new_errors.upper, dominators.is_empty()).expect("writing into String");
    }
    for (reference, before) in policies.iter().enumerate() {
        for (candidate, after) in policies
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != reference)
        {
            let pair = bounds::compare(&origins, reference, candidate);
            writeln!(output, "reference_generation={} candidate_generation={} difference_lower={} difference_upper={} new_error_origins_lower={} new_error_origins_upper={} robustly_dominates={}",
                before.generation, after.generation, pair.difference.lower, pair.difference.upper,
                pair.new_errors.lower, pair.new_errors.upper, pair.dominates()).expect("writing into String");
        }
    }
    for (id, origin) in &origins {
        writeln!(
            output,
            "origin={id} final_truth={:?} reviews={} labelled={} censored={} unlabelled={}",
            origin.truth,
            origin.reviews.len(),
            origin.labelled,
            origin.censored,
            origin.unlabelled
        )
        .expect("writing into String");
    }
    output.push_str(&rows);
    if output.len() > MAX_REPORT_BYTES {
        return Err("calibration report exceeds its fixed output budget".into());
    }
    Ok(output)
}

#[cfg(test)]
#[path = "calibration/tests.rs"]
mod tests;
