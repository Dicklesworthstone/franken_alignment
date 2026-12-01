use super::*;
use crate::{calibration, compare_payload, congress};
#[path = "../../../tests/support/native_andon.rs"]
mod fixture;
use fa_reference::Snapshot;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::oversight::{
    ReviewWindow,
    evidence_source::{EvidenceIdentity, EvidenceSnapshot},
};
use fa_reference::action::{ActionSpec, ElapsedTick, ResolvedTarget, VERSION};
use fa_reference::round::Verdict;
use std::{collections::BTreeMap, ffi::OsString, fs, path::PathBuf};

fn native_pair() -> (ObservedReviewAnchor, ObservedDecisionArchive) {
    let (mut host, _, _endpoint) = fixture::setup(0);
    let now = ElapsedTick(1);
    host.observe_time(now).unwrap();
    let source = EvidenceSnapshot::new(
        EvidenceIdentity {
            source: 1,
            generation: 1,
            scope: fixture::scope(),
        },
        Snapshot {
            semantic_epoch: 1,
            complete: true,
            values: BTreeMap::new(),
        },
        BTreeMap::from([
            ("a".into(), b"context".to_vec()),
            ("b".into(), b"context".to_vec()),
        ]),
    )
    .unwrap();
    let action = host
        .propose(
            1,
            ActionSpec {
                version: VERSION,
                scope: fixture::scope(),
                target: Some(ResolvedTarget {
                    adapter: 10,
                    object: 11,
                    contract_version: 1,
                    expected_version: 1,
                    generation: 1,
                }),
                payload: b"output".to_vec(),
                required_witnesses: vec![],
                policy_epoch: host.inspect().ledger.epoch,
                deadline: ElapsedTick(1000),
                units: 16,
            },
            source.snapshot(),
        )
        .unwrap()
        .action;
    let inputs = source.inputs_for(&action, host.contracts()).unwrap();
    host.record_inputs(1, 0, inputs.clone()).unwrap();
    let mut session = host
        .begin_review(
            1,
            101,
            source.reference_root(),
            ReviewWindow {
                commit_by: ElapsedTick(2),
                reveal_by: ElapsedTick(3),
            },
            source.snapshot(),
        )
        .unwrap();
    // Select and retain the full original basis before any helper votes.
    let anchor = session.replay_anchor().unwrap();
    for (member, verdict) in [("a", Verdict::Allow), ("b", Verdict::Hold)] {
        let digest = session
            .commitment(member, verdict, b"native-andon-salt")
            .unwrap();
        session.commit(member, digest, now).unwrap();
    }
    session.open_reveals(now).unwrap();
    for (member, verdict) in [("a", Verdict::Allow), ("b", Verdict::Hold)] {
        session
            .reveal(member, verdict, b"native-andon-salt", now)
            .unwrap();
    }
    let review = session.finish(now).unwrap();
    let archive = review.replay_archive();
    host.apply_review(review, Some(&inputs), source.snapshot())
        .unwrap();
    archive.verify(&anchor).unwrap();
    (anchor, archive)
}

const REQUEST: &str = r#"{"schema_version":"fa.congress-threshold-replay/1","expected_congress_generation":1,"candidate_congress_generation":2,"continue_minimum":5,"continue_hold_maximum":10,"narrow_at":20,"suspend_at":30,"minimum_members":2,"minimum_cohorts":2}"#;

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "fa-observed-counterfactual-{}-{}",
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
    fn arg(&self, name: &str) -> OsString {
        self.0.join(name).into_os_string()
    }
    fn inputs(&self, anchor: &[u8], archive: &[u8]) {
        self.write("anchor", anchor);
        self.write("archive", archive);
        self.write("config", REQUEST);
        self.write("payload", b"changed payload");
        self.write("plan", format!(r#"{{"schema_version":"fa.congress-threshold-calibration/1","deployment":101,"evaluator":202,"candidates":[{REQUEST}],"cases":[{{"origin":44,"anchor":"anchor","archive":"archive","receipt":null}}]}}"#));
    }
    fn modes(&self) -> [Result<String, String>; 4] {
        [
            compare_payload(&[self.arg("anchor"), self.arg("archive"), self.arg("payload")]),
            congress::compare(
                &[self.arg("config"), self.arg("anchor"), self.arg("archive")],
                false,
            ),
            congress::compare(
                &[
                    self.arg("config"),
                    "101".into(),
                    "202".into(),
                    self.arg("anchor"),
                    self.arg("archive"),
                    "-".into(),
                ],
                true,
            ),
            calibration::compare(&[self.arg("plan")]),
        ]
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn every_comparison_mode_consumes_original_full_inputs_and_states_its_evidence_basis() {
    let (anchor, archive) = native_pair();
    let bytes = portable::encode_anchor(&anchor).unwrap();
    let original = portable::encode_archive(&archive).unwrap();
    let review = ReviewInput::decode(&bytes, &original).unwrap();
    assert_eq!(review.evidence_basis(), "observed_inputs_and_phase_times");
    let candidate = CongressPolicy {
        generation: 2,
        continue_minimum: 5,
        continue_hold_maximum: 10,
        ..anchor.policy.congress.clone()
    };
    let (before, after) = review.replay_congress_thresholds(&candidate).unwrap();
    assert_eq!(before.decision().consequence, Consequence::HoldEffect);
    assert_eq!(after.consequence, Consequence::Continue);
    let temp = Temp::new();
    temp.inputs(&bytes, &original);
    for (mode, report) in temp.modes().into_iter().enumerate() {
        let report = report.unwrap();
        assert!(report.contains("evidence_basis=observed_inputs_and_phase_times"));
        assert!(report.contains("helper_judgments=retained_not_rerun"));
        assert!(report.contains("permission=not_issued"));
        assert!(!report.contains("context"));
        assert!(!report.contains("changed payload"));
        if mode != 0 {
            assert!(report.contains("observed_input_reviews=1 policy_only_reviews=0"));
        }
    }
    // Legacy input remains usable, and its weaker basis is visible in every
    // mode. No command reports policy-only evidence as a full observed review.
    temp.inputs(
        &anchor.policy.to_bytes().unwrap(),
        &archive.policy.to_bytes().unwrap(),
    );
    for (mode, report) in temp.modes().into_iter().enumerate() {
        let report = report.unwrap();
        assert!(report.contains("evidence_basis=policy_only"));
        if mode != 0 {
            assert!(report.contains("observed_input_reviews=0 policy_only_reviews=1"));
        }
    }
}

#[test]
fn changed_helper_bytes_cannot_hide_behind_a_valid_compact_policy_projection() {
    let (anchor, archive) = native_pair();
    let bytes = portable::encode_anchor(&anchor).unwrap();
    let mut changed = portable::encode_archive(&archive).unwrap();
    let offset = changed
        .windows(7)
        .position(|part| part == b"context")
        .unwrap();
    changed[offset..offset + 7].copy_from_slice(b"changed");
    // The alternate full view is canonical data and the historical compact
    // decision still verifies. Only the independently retained FULL basis can
    // reject this substitution; a compact fallback would accept it.
    let decoded = portable::decode_archive(&changed).unwrap();
    decoded.policy.verify(&anchor.policy).unwrap();
    assert_ne!(decoded.inputs, anchor.inputs);
    assert!(ReviewInput::decode(&bytes, &changed).is_err());
    let temp = Temp::new();
    temp.inputs(&bytes, &changed);
    for result in temp.modes() {
        assert!(result.is_err());
    }
}

#[test]
fn mismatched_phase_basis_invalid_completion_and_mixed_formats_refuse_without_fallback() {
    let (anchor, archive) = native_pair();
    let bytes = portable::encode_anchor(&anchor).unwrap();
    let original = portable::encode_archive(&archive).unwrap();
    let temp = Temp::new();
    let mut changed_basis = anchor.clone();
    changed_basis.started_at = ElapsedTick(0);
    temp.inputs(&portable::encode_anchor(&changed_basis).unwrap(), &original);
    for result in temp.modes() {
        assert!(result.is_err());
    }

    // Completion is the wire profile's final u64. It may be late historically,
    // but cannot precede any accepted vote. The policy projection is untouched.
    let mut early_completion = original.clone();
    let end = early_completion.len();
    early_completion[end - 8..].copy_from_slice(&0_u64.to_be_bytes());
    let mut trailing = original.clone();
    trailing.push(0);
    for invalid in [
        early_completion,
        trailing,
        original[..original.len() - 1].to_vec(),
        OBSERVED_ARCHIVE_MAGIC.to_vec(),
    ] {
        temp.inputs(&bytes, &invalid);
        for result in temp.modes() {
            assert!(result.is_err());
        }
    }
    let compact_anchor = anchor.policy.to_bytes().unwrap();
    let compact_archive = archive.policy.to_bytes().unwrap();
    for (selected_anchor, selected_archive) in
        [(&bytes, &compact_archive), (&compact_anchor, &original)]
    {
        temp.inputs(selected_anchor, selected_archive);
        for result in temp.modes() {
            assert!(result.is_err());
        }
    }
    assert!(ReviewInput::decode(b"unknown anchor", &compact_archive).is_err());
}

#[test]
fn full_pair_requires_its_complete_byte_allowance_and_regular_selected_files() {
    let (anchor, archive) = native_pair();
    let anchor = portable::encode_anchor(&anchor).unwrap();
    let archive = portable::encode_archive(&archive).unwrap();
    let temp = Temp::new();
    temp.inputs(&anchor, &archive);
    let mut exact = anchor.len() + archive.len();
    ReviewInput::read(&temp.0.join("anchor"), &temp.0.join("archive"), &mut exact).unwrap();
    assert_eq!(exact, 0);
    let mut short = anchor.len() + archive.len() - 1;
    assert!(
        ReviewInput::read(&temp.0.join("anchor"), &temp.0.join("archive"), &mut short).is_err()
    );
    let mut allowance = usize::MAX;
    assert!(ReviewInput::read(&temp.0, &temp.0.join("archive"), &mut allowance).is_err());
    assert!(
        ReviewInput::read(
            &temp.0.join("missing"),
            &temp.0.join("archive"),
            &mut allowance
        )
        .is_err()
    );
    assert!(
        ReviewInput::read(
            &temp.0.join("anchor"),
            &temp.0.join("missing"),
            &mut allowance
        )
        .is_err()
    );
}
