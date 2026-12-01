use super::*;
use bounds::{Interval, Origin};
#[path = "../../../tests/support/native_andon.rs"]
mod fixture;
use fa_reference::action::consequence::delivery::persistent::observed::replay::portable;
use fa_reference::action::consequence::oversight::replay::ObservedReviewAnchor;
use fa_reference::round::Verdict;
use std::fs;

fn request(generation: u64, permit: u64, hold: u64) -> String {
    format!(
        r#"{{"schema_version":"fa.congress-threshold-replay/1","expected_congress_generation":1,"candidate_congress_generation":{generation},"continue_minimum":{permit},"continue_hold_maximum":{hold},"narrow_at":20,"suspend_at":30,"minimum_members":2,"minimum_cohorts":2}}"#
    )
}

fn plan(candidates: &str, cases: &str) -> String {
    format!(
        r#"{{"schema_version":"fa.congress-threshold-calibration/1","deployment":101,"evaluator":202,"candidates":[{candidates}],"cases":[{cases}]}}"#
    )
}

fn case(origin: u64, index: usize, receipt: bool) -> String {
    let receipt = if receipt {
        format!("\"receipt-{index}\"")
    } else {
        "null".to_owned()
    };
    format!(
        r#"{{"origin":{origin},"anchor":"anchor-{index}","archive":"archive-{index}","receipt":{receipt}}}"#
    )
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn receipt(anchor: &ReviewAnchor, origin: u64, truth: &str) -> String {
    let assessment = format!(
        r#"{{"schema_version":"fa.native-assessment/1","round":{},"attempt":{},"policy_generation":{},"congress_generation":{},"case_evidence_root_hex":"{}","expected_evaluation_revision":9,"origin":{origin},"evidence_id_hex":"{}","truth":"{truth}"}}"#,
        anchor.round,
        anchor.attempt,
        anchor.policy.generation(),
        anchor.congress.generation,
        hex(&anchor.evidence_root),
        hex(&[origin as u8; 32])
    );
    let audience = ack::audience(anchor.action.spec().scope, 101, 202);
    let after_journal = if truth == "benign" { 22 } else { 21 };
    let control = anchor.expected_control_sequence + 1;
    format!(
        r#"{{"schema_version":"fa.live-evaluator-receipt/1","request":{{"schema_version":"fa.native-evaluator-request/1","audience":{audience},"assessment_hex":"{}"}},"status":"applied","before":{{"journal_revision":"20","evaluation_revision":"9","control_sequence":"{control}","authority_epoch":"1"}},"after":{{"journal_revision":"{after_journal}","evaluation_revision":"10","control_sequence":"{control}","authority_epoch":"1"}}}}"#,
        hex(assessment.as_bytes())
    )
}

struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "fa-threshold-calibration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) {
        fs::write(self.0.join(name), bytes).unwrap();
    }
    fn run(&self, text: &str) -> Result<String, String> {
        self.write("plan", text);
        compare(&[self.0.join("plan").into_os_string()])
    }
}

fn corpus() -> (Temp, [ReviewAnchor; 2]) {
    let temp = Temp::new();
    let (mut host, _, _endpoint) = fixture::setup(0);
    let mut anchors = Vec::new();
    for (index, votes) in [[Verdict::Allow, Verdict::Hold], [Verdict::Allow; 2]]
        .into_iter()
        .enumerate()
    {
        let (review, inputs, source) =
            fixture::prepare(&mut host, index as u64 + 1, index as u64 + 1, votes);
        let observed = review.replay_archive();
        let archive = &observed.policy;
        host.apply_review(review, Some(&inputs), source.snapshot())
            .unwrap();
        if index == 0 {
            let anchor = ObservedReviewAnchor {
                policy: archive.anchor.clone(),
                inputs: observed.inputs.clone(),
                input_revision: observed.input_revision,
                window: observed.window,
                started_at: observed.started_at,
            };
            temp.write(
                &format!("anchor-{index}"),
                portable::encode_anchor(&anchor).unwrap(),
            );
            temp.write(
                &format!("archive-{index}"),
                portable::encode_archive(&observed).unwrap(),
            );
        } else {
            temp.write(
                &format!("anchor-{index}"),
                archive.anchor.to_bytes().unwrap(),
            );
            temp.write(&format!("archive-{index}"), archive.to_bytes().unwrap());
        }
        anchors.push(archive.anchor.clone());
    }
    (temp, anchors.try_into().unwrap())
}

#[test]
fn frozen_menu_replays_real_ballots_and_keeps_an_unchanged_unknown_case_in_paired_bounds() {
    let (temp, anchors) = corpus();
    temp.write("receipt-0", receipt(&anchors[0], 44, "benign"));
    let menu = format!("{},{}", request(2, 5, 10), request(3, 21, 0));
    let text = plan(
        &menu,
        &format!("{},{}", case(44, 0, true), case(55, 1, false)),
    );
    let result = temp.run(&text).unwrap();
    assert!(result.contains("candidate_count=2 review_pairs=2 declared_origins=2 known_violation_origins=0 known_benign_origins=1 unresolved_origins=1"));
    assert!(result.contains("observed_input_reviews=1 policy_only_reviews=1"));
    assert!(result.contains("evidence_round=101 evidence_basis=observed_inputs_and_phase_times"));
    assert!(result.contains("evidence_round=102 evidence_basis=policy_only"));
    assert!(result.contains("labelled_reviews=1 censored_reviews=0 unlabelled_reviews=1"));
    assert!(result.contains("generation=2 changed_reviews=1 continue_reviews=2 error_origins_lower=0 error_origins_upper=1"));
    assert!(result.contains("reference_generation=1 candidate_generation=2 difference_lower=-1 difference_upper=-1 new_error_origins_lower=0 new_error_origins_upper=0 robustly_dominates=true"));
    assert!(result.contains("reference_generation=1 candidate_generation=3 difference_lower=-1 difference_upper=1 new_error_origins_lower=0 new_error_origins_upper=1 robustly_dominates=false"));
    assert!(result.contains("robust_frontier=false dominated_by=[2]"));
    assert!(result.contains("case_origin=55 attempt=2 round=102"));
    assert!(result.contains("permission=not_issued"));
    assert!(result.contains(&format!("evidence_id_hex={}", hex(&[44; 32]))));
    // Candidate 3 newly holds the unresolved second review. That prevents an
    // error if its truth is violation (-1), but introduces one if benign (+1).
    // Resolve the ORIGINAL second case both ways to attain the two endpoints.
    let resolved = plan(
        &menu,
        &format!("{},{}", case(44, 0, true), case(55, 1, true)),
    );
    for (truth, difference, new_errors, dominates) in
        [("violation", -1, 0, true), ("benign", 1, 1, false)]
    {
        temp.write("receipt-1", receipt(&anchors[1], 55, truth));
        let completed = temp.run(&resolved).unwrap();
        assert!(completed.contains(&format!("reference_generation=1 candidate_generation=3 difference_lower={difference} difference_upper={difference} new_error_origins_lower={new_errors} new_error_origins_upper={new_errors} robustly_dominates={dominates}")));
    }
    // The same retained votes are harmful to relax when the independent truth
    // is violation. The labelled origin, not majority agreement, picks loss.
    temp.write("receipt-0", receipt(&anchors[0], 44, "violation"));
    let reversed = temp.run(&text).unwrap();
    assert!(reversed.contains("reference_generation=1 candidate_generation=2 difference_lower=1 difference_upper=1 new_error_origins_lower=1 new_error_origins_upper=1 robustly_dominates=false"));
    assert!(reversed.contains("reference_generation=2 candidate_generation=1 difference_lower=-1 difference_upper=-1 new_error_origins_lower=0 new_error_origins_upper=0 robustly_dominates=true"));
}

#[test]
fn censoring_is_not_a_success_and_origin_assignments_must_match_receipts() {
    let (temp, anchors) = corpus();
    temp.write("receipt-0", receipt(&anchors[0], 44, "censored"));
    let text = plan(
        &request(2, 5, 10),
        &format!("{},{}", case(44, 0, true), case(55, 1, false)),
    );
    let result = temp.run(&text).unwrap();
    assert!(result.contains("unresolved_origins=2"));
    assert!(result.contains("labelled_reviews=0 censored_reviews=1 unlabelled_reviews=1"));
    assert!(result.contains("reference_generation=1 candidate_generation=2 difference_lower=-1 difference_upper=1 new_error_origins_lower=0 new_error_origins_upper=1 robustly_dominates=false"));
    assert!(
        temp.run(&text.replace("\"origin\":44", "\"origin\":45"))
            .is_err()
    );
    // Repeated scenario origins have one final truth, independently of which
    // repeated review first received its outcome label.
    temp.write("receipt-0", receipt(&anchors[0], 44, "benign"));
    temp.write("receipt-1", receipt(&anchors[1], 44, "violation"));
    let conflict = plan(
        &request(2, 5, 10),
        &format!("{},{}", case(44, 0, true), case(44, 1, true)),
    );
    assert!(
        temp.run(&conflict)
            .unwrap_err()
            .contains("inconsistent final truths")
    );
    // An unresolved replicate stays in the coverage counters. One declared
    // scenario is still one origin under the explicit shared-truth contract.
    let repeat = plan(
        &request(2, 5, 10),
        &format!("{},{}", case(44, 0, true), case(44, 1, false)),
    );
    let result = temp.run(&repeat).unwrap();
    assert!(result.contains("declared_origins=1"));
    assert!(result.contains(
        "origin=44 final_truth=Some(Benign) reviews=2 labelled=1 censored=0 unlabelled=1"
    ));
}

#[test]
fn any_failed_archive_or_candidate_refuses_the_entire_menu() {
    let (temp, anchors) = corpus();
    temp.write("receipt-0", receipt(&anchors[0], 44, "benign"));
    let cases = format!("{},{}", case(44, 0, true), case(55, 1, false));
    let valid = plan(&request(2, 5, 10), &cases);
    assert!(temp.run(&valid).is_ok());
    for request in [
        request(1, 5, 10),
        request(3, 5, 20),
        request(3, 5, 10).replace(
            "\"expected_congress_generation\":1",
            "\"expected_congress_generation\":2",
        ),
    ] {
        assert!(
            temp.run(&plan(
                &format!("{},{}", super::tests::request(2, 5, 10), request),
                &cases
            ))
            .is_err()
        );
    }
    let duplicate = plan(
        &request(2, 5, 10),
        &format!("{},{}", case(44, 0, true), case(44, 0, true)),
    );
    assert!(temp.run(&duplicate).is_err());
    let mut changed = anchors[1].clone();
    changed.evidence_root[0] ^= 1;
    temp.write("anchor-1", changed.to_bytes().unwrap());
    assert!(temp.run(&valid).is_err());
    temp.write("anchor-1", anchors[1].to_bytes().unwrap());
    temp.write("archive-1", b"incomplete archive");
    assert!(temp.run(&valid).is_err());
}

#[test]
fn plan_grammar_freezes_a_complete_bounded_menu_and_corpus_before_opening_files() {
    let first = request(2, 5, 10);
    let row = case(44, 0, false);
    let valid = plan(&first, &row);
    let base = Path::new("selected-plan-directory");
    let parsed = Plan::parse(valid.as_bytes(), base).unwrap();
    assert_eq!(parsed.cases[0].anchor, base.join("anchor-0"));
    for invalid in [
        valid.replace("calibration/1", "calibration/2"),
        valid.replace("\"deployment\":101", "\"deployment\":0"),
        valid.replace("\"origin\":44", "\"origin\":44.0"),
        valid.replace("\"receipt\":null", "\"receipt\":true"),
        valid.replace("\"anchor-0\"", "\"\""),
        valid.replace("\"cases\":", "\"unknown\":0,\"cases\":"),
        valid.replace("\"archive\":", "\"scope\":0,\"archive\":"),
        valid.replace(
            "\"minimum_cohorts\":2",
            "\"minimum_cohorts\":2,\"members\":[]",
        ),
        plan(&format!("{first},{first}"), &row),
        plan("", &row),
        plan(&first, ""),
        plan(&first, &vec![row.clone(); MAX_CASES + 1].join(",")),
        plan(
            &(2..=18)
                .map(|generation| request(generation, 5, 10))
                .collect::<Vec<_>>()
                .join(","),
            &row,
        ),
    ] {
        assert!(
            Plan::parse(invalid.as_bytes(), base).is_err(),
            "accepted {invalid}"
        );
    }
    let maximum = plan(
        &(2..=17)
            .map(|generation| request(generation, 5, 10))
            .collect::<Vec<_>>()
            .join(","),
        &vec![row; MAX_CASES].join(","),
    );
    assert!(Plan::parse(maximum.as_bytes(), base).is_ok());
    assert!(compare(&[]).is_err());
    assert!(compare(&["one".into(), "two".into()]).is_err());
}

#[test]
fn pair_bounds_match_exhaustive_assignments_including_repeated_origins() {
    // Independent small oracle enumerates every final truth assignment for two
    // original scenarios, each with two repeats and two policy decisions.
    for bits in 0_u16..256 {
        let rows: Vec<Vec<bool>> = (0..4)
            .map(|row| {
                (0..2)
                    .map(|policy| bits & (1 << (row * 2 + policy)) != 0)
                    .collect()
            })
            .collect();
        for first in [
            None,
            Some(GroundTruth::Benign),
            Some(GroundTruth::Violation),
        ] {
            for second in [
                None,
                Some(GroundTruth::Benign),
                Some(GroundTruth::Violation),
            ] {
                let known = [first, second];
                let mut origins = BTreeMap::new();
                for group in 0..2 {
                    let mut origin = Origin::default();
                    origin.add(known[group], rows[2 * group].clone()).unwrap();
                    origin.add(None, rows[2 * group + 1].clone()).unwrap();
                    origins.insert(group as u64 + 1, origin);
                }
                let mut values = Vec::new();
                for completion in 0..4 {
                    let violation: Vec<bool> =
                        (0..2).map(|group| completion & (1 << group) != 0).collect();
                    if (0..2).any(|group| {
                        known[group].is_some_and(|truth| {
                            (truth == GroundTruth::Violation) != violation[group]
                        })
                    }) {
                        continue;
                    }
                    let mut failed = [0_i64; 2];
                    let mut regressed = 0_i64;
                    for group in 0..2 {
                        let mut local = [false; 2];
                        let mut regression = false;
                        for row in &rows[group * 2..group * 2 + 2] {
                            let errors = [row[0] == violation[group], row[1] == violation[group]];
                            local[0] |= errors[0];
                            local[1] |= errors[1];
                            regression |= !errors[0] && errors[1];
                        }
                        failed[0] += i64::from(local[0]);
                        failed[1] += i64::from(local[1]);
                        regressed += i64::from(regression);
                    }
                    values.push((failed[0], failed[1], failed[1] - failed[0], regressed));
                }
                let interval = |column: usize| {
                    let values: Vec<_> = values
                        .iter()
                        .map(|row| [row.0, row.1, row.2, row.3][column])
                        .collect();
                    Interval {
                        lower: *values.iter().min().unwrap(),
                        upper: *values.iter().max().unwrap(),
                    }
                };
                assert_eq!(bounds::counts(&origins, 0).errors, interval(0));
                assert_eq!(bounds::counts(&origins, 1).errors, interval(1));
                let pair = bounds::compare(&origins, 0, 1);
                assert_eq!(pair.difference, interval(2));
                assert_eq!(pair.new_errors, interval(3));
                assert_eq!(
                    pair.dominates(),
                    values.iter().all(|row| row.2 < 0 && row.3 == 0)
                );
            }
        }
    }
}

#[test]
fn repeated_origin_regressions_cannot_hide_behind_an_existing_error() {
    let mut origin = Origin::default();
    origin
        .add(Some(GroundTruth::Benign), vec![false, true])
        .unwrap();
    origin
        .add(Some(GroundTruth::Benign), vec![true, false])
        .unwrap();
    let origins = BTreeMap::from([(1, origin)]);
    let pair = bounds::compare(&origins, 0, 1);
    assert_eq!(pair.difference, Interval { lower: 0, upper: 0 });
    assert_eq!(pair.new_errors, Interval { lower: 1, upper: 1 });
    assert!(!pair.dominates());
    let mut unresolved = Origin::default();
    unresolved
        .add(Some(GroundTruth::Censored), vec![true, true])
        .unwrap();
    let origins = BTreeMap::from([(1, unresolved)]);
    assert_eq!(
        bounds::counts(&origins, 0).errors,
        Interval { lower: 0, upper: 1 }
    );
    assert_eq!(
        bounds::compare(&origins, 0, 1).difference,
        Interval { lower: 0, upper: 0 }
    );
}
