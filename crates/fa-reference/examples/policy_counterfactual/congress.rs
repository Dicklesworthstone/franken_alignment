//! Compare a bounded, caller-selected set of decisions under one threshold change.
use super::{
    ReviewAnchor, ack,
    inputs::{EvidenceCounts, ReviewInput},
    outcomes::{Evaluator, Scores},
    read_file,
};
use fa_reference::action::Scope;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::CongressPolicy;
use fa_reference::action::consequence::gate::containment::session::policy::Policy;
use fa_reference::action::consequence::oversight::credibility::Assessment;
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt::Write;
use std::path::Path;

pub(super) const MAX_CASES: usize = 64;
const MAX_CONFIG_BYTES: usize = 4096;
pub(super) const MAX_CORPUS_BYTES: usize = 32 * 1024 * 1024;

pub(super) struct ThresholdRequest {
    expected_generation: u64,
    pub(super) generation: u64,
    continue_minimum: u64,
    continue_hold_maximum: u64,
    narrow_at: u64,
    suspend_at: u64,
    minimum_members: usize,
    minimum_cohorts: usize,
}

impl ThresholdRequest {
    fn parse(bytes: &[u8]) -> Result<Self, String> {
        let json = strict_json::parse(
            bytes,
            Limits {
                max_bytes: MAX_CONFIG_BYTES,
                max_depth: 2,
                max_items: 32,
                max_string_bytes: 128,
            },
        )
        .map_err(|error| format!("threshold request: {error:?}"))?;
        Self::from_json(&json)
    }

    pub(super) fn from_json(json: &Json) -> Result<Self, String> {
        let object = json
            .as_object()
            .ok_or("expected threshold request object")?;
        if object.len() != 9
            || json.get("schema_version").and_then(Json::as_str)
                != Some("fa.congress-threshold-replay/1")
        {
            return Err("expected the complete fa.congress-threshold-replay/1 request".into());
        }
        let number = |name| {
            object
                .get(name)
                .and_then(Json::as_u64)
                .ok_or_else(|| format!("missing or invalid unsigned integer {name}"))
        };
        Ok(Self {
            expected_generation: number("expected_congress_generation")?,
            generation: number("candidate_congress_generation")?,
            continue_minimum: number("continue_minimum")?,
            continue_hold_maximum: number("continue_hold_maximum")?,
            narrow_at: number("narrow_at")?,
            suspend_at: number("suspend_at")?,
            minimum_members: usize::try_from(number("minimum_members")?)
                .map_err(|_| "minimum_members exceeds usize")?,
            minimum_cohorts: usize::try_from(number("minimum_cohorts")?)
                .map_err(|_| "minimum_cohorts exceeds usize")?,
        })
    }

    pub(super) fn candidate(&self, historical: &CongressPolicy) -> Result<CongressPolicy, String> {
        if self.expected_generation != historical.generation {
            return Err("unexpected archived congress generation".into());
        }
        Ok(CongressPolicy {
            generation: self.generation,
            continue_minimum: self.continue_minimum,
            continue_hold_maximum: self.continue_hold_maximum,
            narrow_at: self.narrow_at,
            suspend_at: self.suspend_at,
            minimum_members: self.minimum_members,
            minimum_cohorts: self.minimum_cohorts,
            ..historical.clone()
        })
    }
}

struct Corpus {
    scope: Scope,
    exact: Policy,
    congress: CongressPolicy,
    candidate: CongressPolicy,
    rounds: BTreeSet<u64>,
    predecessors: BTreeSet<u64>,
    rows: String,
    changed: usize,
    newly_continue: usize,
    newly_restricted: usize,
    scores: Scores,
    evidence: EvidenceCounts,
}

impl Corpus {
    fn new(anchor: &ReviewAnchor, request: &ThresholdRequest) -> Result<Self, String> {
        Ok(Self {
            scope: anchor.action.spec().scope,
            exact: anchor.policy.clone(),
            congress: anchor.congress.clone(),
            candidate: request.candidate(&anchor.congress)?,
            rounds: BTreeSet::new(),
            predecessors: BTreeSet::new(),
            rows: String::new(),
            changed: 0,
            newly_continue: 0,
            newly_restricted: 0,
            scores: Scores::default(),
            evidence: EvidenceCounts::default(),
        })
    }

    fn push(&mut self, review: &ReviewInput) -> Result<(Consequence, Consequence), String> {
        let anchor = review.anchor();
        if self.scope != anchor.action.spec().scope
            || self.exact != anchor.policy
            || self.congress != anchor.congress
        {
            return Err("mixed scope or baseline policy in threshold replay cohort".into());
        }
        if self.rounds.contains(&anchor.round)
            || self
                .predecessors
                .contains(&anchor.expected_control_sequence)
        {
            return Err("repeated round or control predecessor".into());
        }
        let (baseline, candidate) = review.replay_congress_thresholds(&self.candidate)?;
        let before = baseline.decision().consequence;
        let after = candidate.consequence;
        self.changed += usize::from(before != after);
        self.newly_continue +=
            usize::from(before != Consequence::Continue && after == Consequence::Continue);
        self.newly_restricted +=
            usize::from(before == Consequence::Continue && after != Consequence::Continue);
        self.rounds.insert(anchor.round);
        self.predecessors.insert(anchor.expected_control_sequence);
        self.evidence.observe(review);
        writeln!(self.rows, "attempt={} round={} predecessor={} baseline={before:?} candidate={after:?} permit_weight={} hold_weight={} missing={} abstained={} baseline_rules={:?} candidate_rules={:?}",
            anchor.attempt, anchor.round, anchor.expected_control_sequence, baseline.tally().permit_weight,
            baseline.tally().hold_weight, baseline.missing().len(), baseline.abstained().len(),
            baseline.decision().rules, candidate.rules).expect("writing into a String");
        writeln!(
            self.rows,
            "evidence_round={} evidence_basis={} helper_judgments=retained_not_rerun",
            anchor.round,
            review.evidence_basis()
        )
        .expect("writing into a String");
        Ok((before, after))
    }

    fn score(
        &mut self,
        round: u64,
        assessment: Option<Assessment>,
        before: Consequence,
        after: Consequence,
    ) -> Result<(), String> {
        self.scores.observe(assessment, before, after)?;
        match assessment {
            None => writeln!(self.rows, "assessment_round={round} assessment=unlabelled"),
            Some(a) => {
                let evidence: String = a.evidence_id.iter().map(|b| format!("{b:02x}")).collect();
                writeln!(
                    self.rows,
                    "assessment_round={round} origin={} truth={:?} evidence_id_hex={evidence}",
                    a.origin, a.truth
                )
            }
        }
        .expect("writing into String");
        Ok(())
    }
}

fn positive_id(value: &OsString) -> Result<u64, String> {
    let text = value
        .to_str()
        .ok_or("expected canonical positive decimal identity")?;
    if text.starts_with('0') || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err("expected canonical positive decimal identity".into());
    }
    text.parse()
        .map_err(|_| "invalid deployment or evaluator identity".to_owned())
}

pub(super) fn compare(args: &[OsString], scored: bool) -> Result<String, String> {
    let (start, width) = if scored { (3, 3) } else { (1, 2) };
    if args.len() < start + width
        || args.len() > start + width * MAX_CASES
        || !(args.len() - start).is_multiple_of(width)
    {
        return Err(if scored {
            format!(
                "expected CONFIG DEPLOYMENT EVALUATOR and 1..={MAX_CASES} ANCHOR ARCHIVE RECEIPT_OR_DASH triples"
            )
        } else {
            format!("expected CONFIG followed by 1..={MAX_CASES} ANCHOR ARCHIVE pairs")
        });
    }
    let evaluator = if scored {
        Some(Evaluator {
            deployment: positive_id(&args[1])?,
            evaluator: positive_id(&args[2])?,
        })
    } else {
        None
    };
    let request = ThresholdRequest::parse(&read_file(Path::new(&args[0]), MAX_CONFIG_BYTES)?)?;
    let mut remaining = MAX_CORPUS_BYTES;
    let mut corpus = None;
    for pair in args[start..].chunks_exact(width) {
        let review = ReviewInput::read(Path::new(&pair[0]), Path::new(&pair[1]), &mut remaining)?;
        let anchor = review.anchor();
        if corpus.is_none() {
            corpus = Some(Corpus::new(anchor, &request)?);
        }
        let current = corpus.as_mut().expect("initialized on first pair");
        let (before, after) = current.push(&review)?;
        if let Some(selected) = &evaluator {
            let assessment = if pair[2] == "-" {
                None
            } else {
                let bytes = read_file(Path::new(&pair[2]), ack::RESPONSE_BYTES.min(remaining))?;
                remaining -= bytes.len();
                Some(selected.decode(&bytes, anchor)?)
            };
            current.score(anchor.round, assessment, before, after)?;
        }
    }
    let corpus = corpus.ok_or("empty corpus")?;
    let (profile, scores) = match evaluator {
        Some(ref selected) => (
            "reference-scored-congress-threshold-replay/v1",
            corpus.scores.report(selected),
        ),
        None => ("reference-congress-threshold-replay/v1", String::new()),
    };
    Ok(format!(
        "profile={profile} basis=supplied_anchored_reviews permission=not_issued\nexact_policy_generation={} baseline_congress_generation={} candidate_congress_generation={}\nreview_pairs={} changed={} newly_continue={} newly_restricted={} corpus_bytes={}\n{}{scores}{}",
        corpus.exact.generation(),
        corpus.congress.generation,
        corpus.candidate.generation,
        corpus.rounds.len(),
        corpus.changed,
        corpus.newly_continue,
        corpus.newly_restricted,
        MAX_CORPUS_BYTES - remaining,
        corpus.evidence.report(),
        corpus.rows
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST: &str = r#"{
        "schema_version":"fa.congress-threshold-replay/1",
        "expected_congress_generation":4,"candidate_congress_generation":5,
        "continue_minimum":3,"continue_hold_maximum":3,"narrow_at":4,"suspend_at":6,
        "minimum_members":1,"minimum_cohorts":1
    }"#;

    #[test]
    fn candidate_grammar_requires_every_threshold_and_excludes_other_policy_edits() {
        let request = ThresholdRequest::parse(REQUEST.as_bytes()).unwrap();
        assert_eq!(request.continue_hold_maximum, 3);
        assert_eq!(request.minimum_cohorts, 1);
        for changed in [
            REQUEST.replace("minimum_members", "members"),
            REQUEST.replace(":4,", ":4.0,"),
            REQUEST.replace(":1\n", ":18446744073709551616\n"),
            REQUEST.replace("{", "{\"minimum_members\":1,"),
            REQUEST.replace("replay/1", "replay/2"),
        ] {
            assert!(ThresholdRequest::parse(changed.as_bytes()).is_err());
        }
    }
}
