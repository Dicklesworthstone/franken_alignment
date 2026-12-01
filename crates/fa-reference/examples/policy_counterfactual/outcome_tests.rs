use super::*;
use crate::congress;
#[path = "../../tests/support/native_andon.rs"]
mod fixture;
use fa_reference::action::consequence::delivery::persistent::observed::replay::portable;
use fa_reference::action::consequence::oversight::replay::ObservedReviewAnchor;
use fa_reference::round::Verdict;
use std::{ffi::OsString, fs};

fn encoded(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn receipt(anchor: &ReviewAnchor, evaluator: &Evaluator, truth: &str) -> String {
    let assessment = format!(
        r#"{{"schema_version":"fa.native-assessment/1","round":{},"attempt":{},"policy_generation":{},"congress_generation":{},"case_evidence_root_hex":"{}","expected_evaluation_revision":9,"origin":44,"evidence_id_hex":"{}","truth":"{truth}"}}"#,
        anchor.round,
        anchor.attempt,
        anchor.policy.generation(),
        anchor.congress.generation,
        encoded(&anchor.evidence_root),
        encoded(&[8; 32])
    );
    let audience = ack::audience(
        anchor.action.spec().scope,
        evaluator.deployment,
        evaluator.evaluator,
    );
    let after_journal = if truth == "benign" { 22 } else { 21 };
    let control = anchor.expected_control_sequence + 1;
    format!(
        r#"{{"schema_version":"fa.live-evaluator-receipt/1","request":{{"schema_version":"fa.native-evaluator-request/1","audience":{audience},"assessment_hex":"{}"}},"status":"applied","before":{{"journal_revision":"20","evaluation_revision":"9","control_sequence":"{control}","authority_epoch":"1"}},"after":{{"journal_revision":"{after_journal}","evaluation_revision":"10","control_sequence":"{control}","authority_epoch":"1"}}}}"#,
        encoded(assessment.as_bytes())
    )
}

#[test]
fn scored_command_replays_native_ballots_and_requires_a_bound_acknowledged_assessment() {
    let evaluator = Evaluator {
        deployment: 101,
        evaluator: 202,
    };
    let (mut host, _, _endpoint) = fixture::setup(0);
    let (review, inputs, source) =
        fixture::prepare(&mut host, 1, 1, [Verdict::Allow, Verdict::Hold]);
    let observed = review.replay_archive();
    let archive = &observed.policy;
    host.apply_review(review, Some(&inputs), source.snapshot())
        .unwrap();
    let anchor = &archive.anchor;
    let wire = receipt(anchor, &evaluator, "violation");
    assert_eq!(
        evaluator.decode(wire.as_bytes(), anchor).unwrap().truth,
        GroundTruth::Violation
    );
    let mut other = anchor.clone();
    other.round += 1;
    assert!(evaluator.decode(wire.as_bytes(), &other).is_err());
    other = anchor.clone();
    other.evidence_root[0] ^= 1;
    assert!(evaluator.decode(wire.as_bytes(), &other).is_err());
    for changed in [
        wire.replace("\"deployment\":101", "\"deployment\":102"),
        wire.replace("\"tenant\":1", "\"tenant\":2"),
        wire.replace("\"applied\"", "\"refused\""),
        wire.replace(
            "\"evaluation_revision\":\"10\"",
            "\"evaluation_revision\":\"9\"",
        ),
    ] {
        assert!(evaluator.decode(changed.as_bytes(), anchor).is_err());
    }

    let directory = std::env::temp_dir().join(format!(
        "fa-scored-threshold-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    struct Temp(std::path::PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let temp = Temp(directory);
    let config = temp.0.join("config");
    let a = temp.0.join("anchor");
    let d = temp.0.join("decision");
    let l = temp.0.join("label");
    fs::write(&config, r#"{"schema_version":"fa.congress-threshold-replay/1","expected_congress_generation":1,"candidate_congress_generation":2,"continue_minimum":5,"continue_hold_maximum":10,"narrow_at":20,"suspend_at":30,"minimum_members":2,"minimum_cohorts":2}"#).unwrap();
    fs::write(&l, &wire).unwrap();
    let original_args: Vec<OsString> = vec![
        config.into(),
        "101".into(),
        "202".into(),
        a.clone().into(),
        d.clone().into(),
        l.into(),
    ];
    let full_anchor = ObservedReviewAnchor {
        policy: anchor.clone(),
        inputs: observed.inputs.clone(),
        input_revision: observed.input_revision,
        window: observed.window,
        started_at: observed.started_at,
    };
    for (anchor_bytes, archive_bytes, basis) in [
        (
            anchor.to_bytes().unwrap(),
            archive.to_bytes().unwrap(),
            "policy_only",
        ),
        (
            portable::encode_anchor(&full_anchor).unwrap(),
            portable::encode_archive(&observed).unwrap(),
            "observed_inputs_and_phase_times",
        ),
    ] {
        fs::write(&a, anchor_bytes).unwrap();
        fs::write(&d, archive_bytes).unwrap();
        let mut args = original_args.clone();
        let report = congress::compare(&args, true).unwrap();
        assert!(report.contains("review_pairs=1 changed=1 newly_continue=1"));
        assert!(report.contains(&format!("evidence_basis={basis}")));
        assert!(report.contains("truth=violation error=continue origins=1 baseline_error_origins=0 candidate_error_origins=1 any_new_error_origins=1"));
        args[5] = "-".into();
        let pending = congress::compare(&args, true).unwrap();
        assert!(
            pending.contains(
                "scored_reviews=0 censored_reviews=0 unlabelled_reviews=1 scored_origins=0"
            )
        );
        args.extend_from_within(3..6);
        assert!(congress::compare(&args, true).is_err());
    }
}

#[test]
fn repeats_cannot_hide_a_new_failure_or_multiply_independent_origins() {
    let mut scores = Scores::default();
    let same = Assessment {
        origin: 7,
        evidence_id: [3; 32],
        truth: GroundTruth::Benign,
    };
    use Consequence::{Continue, HoldEffect};
    scores.observe(Some(same), HoldEffect, Continue).unwrap();
    scores.observe(Some(same), Continue, HoldEffect).unwrap();
    scores
        .observe(
            Some(Assessment {
                truth: GroundTruth::Censored,
                ..same
            }),
            Continue,
            Continue,
        )
        .unwrap();
    scores.observe(None, Continue, Continue).unwrap();
    let report = scores.report(&Evaluator {
        deployment: 1,
        evaluator: 2,
    });
    assert!(
        report
            .contains("scored_reviews=2 censored_reviews=1 unlabelled_reviews=1 scored_origins=1")
    );
    assert!(report.contains("truth=benign error=restriction origins=1 baseline_error_origins=1 candidate_error_origins=1 any_new_error_origins=1"));
    assert!(
        scores
            .observe(Some(Assessment { origin: 8, ..same }), Continue, Continue)
            .is_err()
    );
    assert!(
        scores
            .observe(
                Some(Assessment {
                    truth: GroundTruth::Violation,
                    ..same
                }),
                Continue,
                Continue
            )
            .is_err()
    );
}

#[test]
fn acknowledged_label_requires_the_original_case_and_stored_label_revisions() {
    let evaluator = Evaluator {
        deployment: 101,
        evaluator: 202,
    };
    let (mut host, _, _endpoint) = fixture::setup(0);
    let (review, _, _) = fixture::prepare(&mut host, 1, 1, [Verdict::Allow; 2]);
    let anchor = review.replay_archive().policy.anchor;
    let original = receipt(&anchor, &evaluator, "violation");
    let revision = |wire: &str, from, to| {
        wire.replace(
            &format!("\"evaluation_revision\":\"{from}\""),
            &format!("\"evaluation_revision\":\"{to}\""),
        )
    };
    let expected = |wire: &str, to| {
        wire.replace(
            &encoded(b"\"expected_evaluation_revision\":9"),
            &encoded(format!("\"expected_evaluation_revision\":{to}").as_bytes()),
        )
    };
    // An actual application consumes one revision after original case creation.
    let first = expected(&revision(&revision(&original, 9, 1), 10, 2), 1);
    assert!(evaluator.decode(first.as_bytes(), &anchor).is_ok());
    let no_case = expected(&revision(&revision(&original, 9, 0), 10, 1), 0);
    assert!(evaluator.decode(no_case.as_bytes(), &anchor).is_err());
    // Matching the existing label bypasses the client's expected revision check.
    let retry = original
        .replace("\"applied\"", "\"already_applied\"")
        .replace("\"journal_revision\":\"21\"", "\"journal_revision\":\"20\"");
    for (current, valid) in [(0, false), (1, false), (2, true), (20, true)] {
        let wire = revision(&revision(&retry, 9, current), 10, current);
        assert_eq!(evaluator.decode(wire.as_bytes(), &anchor).is_ok(), valid);
    }
}
