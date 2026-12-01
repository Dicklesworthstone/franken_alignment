//! Compare a bounded, caller-selected set of decisions under one threshold change.
use super::{DecisionArchive, MAX_ARCHIVE_BYTES, ReviewAnchor, read_file};
use fa_reference::action::Scope;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::CongressPolicy;
use fa_reference::action::consequence::gate::containment::session::policy::Policy;
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fmt::Write;
use std::path::Path;

pub(super) const MAX_CASES: usize = 64;
const MAX_CONFIG_BYTES: usize = 4096;
const MAX_CORPUS_BYTES: usize = 32 * 1024 * 1024;

struct ThresholdRequest {
    expected_generation: u64,
    generation: u64,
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

    fn candidate(&self, historical: &CongressPolicy) -> Result<CongressPolicy, String> {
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
        })
    }

    fn push(&mut self, anchor: &ReviewAnchor, archive: &DecisionArchive) -> Result<(), String> {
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
        let (baseline, candidate) = archive
            .replay_congress_thresholds(anchor, &self.candidate)
            .map_err(|error| format!("round {}: {error:?}", anchor.round))?;
        let before = baseline.decision().consequence;
        let after = candidate.consequence;
        self.changed += usize::from(before != after);
        self.newly_continue +=
            usize::from(before != Consequence::Continue && after == Consequence::Continue);
        self.newly_restricted +=
            usize::from(before == Consequence::Continue && after != Consequence::Continue);
        self.rounds.insert(anchor.round);
        self.predecessors.insert(anchor.expected_control_sequence);
        writeln!(self.rows, "attempt={} round={} predecessor={} baseline={before:?} candidate={after:?} permit_weight={} hold_weight={} missing={} abstained={} baseline_rules={:?} candidate_rules={:?}",
            anchor.attempt, anchor.round, anchor.expected_control_sequence, baseline.tally().permit_weight,
            baseline.tally().hold_weight, baseline.missing().len(), baseline.abstained().len(),
            baseline.decision().rules, candidate.rules).expect("writing into a String");
        Ok(())
    }
}

pub(super) fn compare(args: &[OsString]) -> Result<String, String> {
    if args.len() < 3 || args.len() > 1 + 2 * MAX_CASES || args.len() % 2 != 1 {
        return Err(format!(
            "expected CONFIG followed by 1..={MAX_CASES} ANCHOR ARCHIVE pairs"
        ));
    }
    let request = ThresholdRequest::parse(&read_file(Path::new(&args[0]), MAX_CONFIG_BYTES)?)?;
    let mut remaining = MAX_CORPUS_BYTES;
    let mut corpus = None;
    for pair in args[1..].chunks_exact(2) {
        let anchor_bytes = read_file(Path::new(&pair[0]), MAX_ARCHIVE_BYTES.min(remaining))?;
        remaining -= anchor_bytes.len();
        let anchor =
            ReviewAnchor::from_bytes(&anchor_bytes).map_err(|e| format!("decode anchor: {e:?}"))?;
        let archive_bytes = read_file(Path::new(&pair[1]), MAX_ARCHIVE_BYTES.min(remaining))?;
        remaining -= archive_bytes.len();
        let archive = DecisionArchive::from_bytes(&archive_bytes)
            .map_err(|e| format!("decode archive: {e:?}"))?;
        if corpus.is_none() {
            corpus = Some(Corpus::new(&anchor, &request)?);
        }
        corpus
            .as_mut()
            .expect("initialized on first pair")
            .push(&anchor, &archive)?;
    }
    let corpus = corpus.ok_or("empty corpus")?;
    Ok(format!(
        "profile=reference-congress-threshold-replay/v1 basis=supplied_anchored_reviews permission=not_issued\nexact_policy_generation={} baseline_congress_generation={} candidate_congress_generation={}\nreview_pairs={} changed={} newly_continue={} newly_restricted={} corpus_bytes={}\n{}",
        corpus.exact.generation(),
        corpus.congress.generation,
        corpus.candidate.generation,
        corpus.rounds.len(),
        corpus.changed,
        corpus.newly_continue,
        corpus.newly_restricted,
        MAX_CORPUS_BYTES - remaining,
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
