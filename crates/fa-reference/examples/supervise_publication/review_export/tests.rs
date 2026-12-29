use super::*;
use fa_reference::action::consequence::oversight::{CommitteeInput, ReviewWindow, action_frame};
use fa_reference::action::consequence::{
    Consequence,
    gate::containment::session::policy::controller::replay::{DecisionArchive, ReviewAnchor},
};
use fa_reference::action::{ActionSpec, ElapsedTick, FrozenAction, VERSION};
use fa_reference::evidence_view::{AuthorizationProjection, EvidenceViewManifest};
use fa_reference::full_input::{ActualHelperInput, ByteSpan, PartKind, SubmittedPart};
use fa_reference::round::{Verdict, commitment};
use fa_reference::{
    Error, Snapshot,
    strict_json::{self, Json, Limits},
};
use std::{
    collections::BTreeMap,
    io,
    os::unix::fs::PermissionsExt,
    sync::atomic::{AtomicU64, Ordering},
};

#[path = "tests/learning.rs"]
mod learning;

static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture {
    root: PathBuf,
    config: Config,
    file: PathBuf,
    host: FileOversight,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.root) {
            eprintln!("export fixture cleanup: {error}");
        }
    }
}
impl Fixture {
    fn new() -> Self {
        let root = crate::test_directory::create(format!(
            "fa-export-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let json = include_str!("../../../fixtures/supervised_publication.json").replace(
            "/operator/publication-store",
            root.join("store").to_str().unwrap(),
        );
        let file = root.join("config.json");
        fs::write(&file, &json).unwrap();
        let config = Config::decode(json.as_bytes()).unwrap();
        let (mut host, _) = FileOversight::create(&config.store, config.profile.clone()).unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        Self {
            root,
            config,
            file,
            host,
        }
    }
    fn views(&self, action: &FrozenAction, extra: &[u8]) -> CommitteeInput {
        let contracts = &self.config.profile.committee;
        let views = [("alpha", 1), ("beta", 2)]
            .into_iter()
            .map(|(name, projection_id)| {
                let helper = &contracts.members()[name];
                let mut bytes = action_frame(action);
                let boundary = bytes.len();
                bytes.extend_from_slice(helper.question());
                let extra_start = bytes.len();
                bytes.extend_from_slice(extra);
                let end = bytes.len();
                let actual = ActualHelperInput::new(
                    bytes,
                    helper.profile_at(action.spec().policy_epoch),
                    vec![
                        SubmittedPart {
                            kind: PartKind::Other,
                            span: ByteSpan {
                                start: 0,
                                end: boundary,
                            },
                        },
                        SubmittedPart {
                            kind: PartKind::Question,
                            span: ByteSpan {
                                start: boundary,
                                end: extra_start,
                            },
                        },
                        SubmittedPart {
                            kind: PartKind::Other,
                            span: ByteSpan {
                                start: extra_start,
                                end,
                            },
                        },
                    ],
                    vec![],
                )
                .unwrap();
                let view = EvidenceViewManifest::new(
                    actual,
                    AuthorizationProjection {
                        projection_id,
                        policy_epoch: action.spec().policy_epoch,
                        projected_originals: vec![],
                    },
                    vec![],
                )
                .unwrap();
                (name.to_owned(), view)
            })
            .collect();
        CommitteeInput::capture(action, contracts, views).unwrap()
    }
    fn begin(&mut self) -> CommitteeInput {
        let allow = || (Verdict::Allow, b"a salt for tests".to_vec());
        self.begin_with([("alpha", allow()), ("beta", allow())])
    }
    /// Everything of round 101 but its finish. Each vote has the bytes that open it.
    fn begin_with(&mut self, votes: [(&str, (Verdict, Vec<u8>)); 2]) -> CommitteeInput {
        let action = self
            .host
            .propose(
                self.host.revision(),
                1,
                ActionSpec {
                    version: VERSION,
                    scope: self.config.profile.delivery.scope,
                    target: Some(self.host.inspect().target),
                    payload: b"original-payload".to_vec(),
                    required_witnesses: vec![],
                    policy_epoch: 0,
                    deadline: ElapsedTick(100),
                    units: 16,
                },
                snapshot(),
            )
            .unwrap();
        let inputs = self.views(&action, b"original-whole-helper-input");
        self.host
            .record_inputs(self.host.revision(), 1, 0, inputs.clone())
            .unwrap();
        self.host
            .begin_review(
                self.host.revision(),
                1,
                101,
                [9; 32],
                ReviewWindow {
                    commit_by: ElapsedTick(5),
                    reveal_by: ElapsedTick(8),
                },
                snapshot(),
            )
            .unwrap();
        for (name, (verdict, opening)) in &votes {
            let digest = commitment(101, name, &[9; 32], *verdict, opening).unwrap();
            self.host
                .commit_review(self.host.revision(), 101, name, digest)
                .unwrap();
        }
        self.host.open_reveals(self.host.revision(), 101).unwrap();
        for (name, (verdict, opening)) in votes {
            self.host
                .reveal_review(self.host.revision(), 101, name, verdict, opening)
                .unwrap();
        }
        inputs
    }
    fn anchor(&self) -> PathBuf {
        let mut bytes = Vec::new();
        self.host
            .history_anchor()
            .unwrap()
            .write_to(&mut bytes, MAX_HISTORY_ANCHOR_BYTES)
            .unwrap();
        let path = self.root.join("retained.anchor");
        fs::write(&path, bytes).unwrap();
        path
    }
    fn args(&self, anchor: &Path, output: &Path) -> Vec<String> {
        vec![
            "export-review".into(),
            self.file.to_str().unwrap().into(),
            "101".into(),
            anchor.to_str().unwrap().into(),
            output.to_str().unwrap().into(),
        ]
    }
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fs::read_dir(&self.config.store)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file())
            .map(|path| {
                let bytes = fs::read(&path).unwrap();
                (path, bytes)
            })
            .collect()
    }
}
fn snapshot() -> Snapshot {
    Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::from([(7, b"ok".to_vec())]),
    }
}
fn manifest(bytes: &[u8]) -> Json {
    strict_json::parse(
        bytes,
        Limits {
            max_bytes: 8192,
            max_depth: 5,
            max_items: 128,
            max_string_bytes: 256,
        },
    )
    .unwrap()
}

#[test]
fn exports_original_portable_capsules_beside_live_owner_and_retains_application_context() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    let original_anchor = f.host.review_anchor(101).unwrap();
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let retained = f.anchor();
    let finish = f.host.revision();
    f.host
        .observe_time(f.host.revision(), ElapsedTick(2))
        .unwrap();
    let files = f.files();
    let state = f.host.inspect();
    let directory = f.root.join("export");
    let mut out = Vec::new();
    crate::command_with_output(f.args(&retained, &directory), &mut out).unwrap();
    assert_eq!(fs::read(directory.join("manifest.json")).unwrap(), out);
    let record = manifest(&out);
    assert_eq!(
        record.get("completed_revision").and_then(Json::as_u64),
        Some(finish)
    );
    assert_eq!(
        record
            .get("verified_journal_revision")
            .and_then(Json::as_u64),
        Some(state.revision)
    );
    assert_eq!(
        record
            .get("application")
            .unwrap()
            .get("status")
            .and_then(Json::as_str),
        Some("applied")
    );
    let anchor =
        ReviewAnchor::from_bytes(&fs::read(directory.join("anchor.bin")).unwrap()).unwrap();
    let archive =
        DecisionArchive::from_bytes(&fs::read(directory.join("decision.bin")).unwrap()).unwrap();
    assert_eq!(anchor, original_anchor.policy);
    assert_eq!(archive, f.host.review_replay(101).unwrap().archive().policy);
    assert_eq!(
        archive.verify(&anchor).unwrap().decision().consequence,
        Consequence::Continue
    );
    let observed_anchor =
        portable::decode_anchor(&fs::read(directory.join("observed-anchor.bin")).unwrap()).unwrap();
    let observed_bytes = fs::read(directory.join("observed-decision.bin")).unwrap();
    let observed = portable::decode_archive(&observed_bytes).unwrap();
    assert_eq!(observed_anchor, original_anchor);
    assert_eq!(&observed, f.host.review_replay(101).unwrap().archive());
    assert_eq!(observed.inputs.as_ref(), &inputs);
    // Verify against the independently retained pre-vote anchor, not a new
    // anchor reconstructed from the decoded archive itself.
    assert_eq!(
        portable::verify_archive_bytes(&observed_bytes, &original_anchor)
            .unwrap()
            .decision()
            .consequence,
        Consequence::Continue
    );
    assert_eq!(
        record.get("schema_version").and_then(Json::as_str),
        Some("fa.review-export/2")
    );
    assert_eq!(
        record.get("full_input_archive_exported"),
        Some(&Json::Bool(true))
    );
    for name in [
        "anchor.bin",
        "decision.bin",
        "observed-anchor.bin",
        "observed-decision.bin",
    ] {
        assert_eq!(
            record
                .get("files")
                .unwrap()
                .get(name)
                .and_then(Json::as_u64),
            Some(fs::metadata(directory.join(name)).unwrap().len())
        );
    }
    assert_eq!(
        fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
        0o700
    );
    for name in [
        "anchor.bin",
        "decision.bin",
        "observed-anchor.bin",
        "observed-decision.bin",
        "manifest.json",
    ] {
        assert_eq!(
            fs::metadata(directory.join(name))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
    assert_eq!(f.host.inspect(), state);
    assert_eq!(f.files(), files);
    assert_eq!(f.config.source.status().read_attempts, 0);
}

#[test]
fn continue_with_stale_application_is_exported_as_refused_without_changing_history() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    let changed = f.views(inputs.action(), b"different-whole-helper-input");
    assert_eq!(
        f.host
            .finish_review(f.host.revision(), 101, Some(&changed), snapshot())
            .unwrap(),
        Err(Error::Stale)
    );
    let retained = f.anchor();
    let directory = f.root.join("refused");
    let files = f.files();
    let mut out = Vec::new();
    command(&f.args(&retained, &directory), &mut out).unwrap();
    let record = manifest(&out);
    assert_eq!(
        record.get("consequence").and_then(Json::as_str),
        Some("Continue")
    );
    assert_eq!(
        record
            .get("application")
            .unwrap()
            .get("status")
            .and_then(Json::as_str),
        Some("refused")
    );
    assert_eq!(
        record
            .get("application")
            .unwrap()
            .get("error")
            .and_then(Json::as_str),
        Some("Stale")
    );
    assert_eq!(
        record.get("application_inputs").and_then(Json::as_str),
        Some("changed")
    );
    let exported =
        portable::decode_archive(&fs::read(directory.join("observed-decision.bin")).unwrap())
            .unwrap();
    assert_eq!(exported.inputs.as_ref(), &inputs);
    assert_ne!(exported.inputs.as_ref(), &changed);
    let mut wrong_anchor =
        portable::decode_anchor(&fs::read(directory.join("observed-anchor.bin")).unwrap()).unwrap();
    wrong_anchor.inputs = std::rc::Rc::new(changed);
    assert_eq!(exported.verify(&wrong_anchor), Err(Error::Binding));
    assert_eq!(f.files(), files);
}

#[test]
fn early_anchor_and_invalid_suffix_refuse_before_creating_any_export() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    let early = f.anchor();
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let directory = f.root.join("export");
    let mut out = Vec::new();
    assert!(command(&f.args(&early, &directory), &mut out).is_err());
    assert!(!directory.exists());
    assert!(out.is_empty());
    let retained = f.anchor();
    let path = f.config.store.join("delivery.bin");
    let mut bytes = fs::read(&path).unwrap();
    bytes.push(0);
    fs::write(&path, &bytes).unwrap();
    assert!(command(&f.args(&retained, &directory), &mut out).is_err());
    assert!(!directory.exists());
    assert!(out.is_empty());
    assert_eq!(fs::read(&path).unwrap(), bytes);
}

#[test]
fn output_cannot_overwrite_or_hide_inside_the_authority_store_and_anchor_is_external() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let retained = f.anchor();
    let existing = f.root.join("existing");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("sentinel"), b"preserve").unwrap();
    let alias = f.root.join("alias");
    std::os::unix::fs::symlink(&f.config.store, &alias).unwrap();
    let mut out = Vec::new();
    for directory in [
        existing.clone(),
        f.config.store.join("export"),
        alias.join("export"),
    ] {
        assert!(command(&f.args(&retained, &directory), &mut out).is_err());
        assert!(out.is_empty());
    }
    assert_eq!(fs::read(existing.join("sentinel")).unwrap(), b"preserve");
    assert!(!f.config.store.join("export").exists());
    let local = f.config.store.join("anchor");
    fs::copy(&retained, &local).unwrap();
    let directory = f.root.join("new");
    assert!(command(&f.args(&alias.join("anchor"), &directory), &mut out).is_err());
    assert!(!directory.exists());
    assert!(out.is_empty());
}

#[test]
fn cancelled_export_has_no_complete_marker_and_stdout_failure_does_not_retry_or_erase_files() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let retained = f.anchor();
    let review = FileReviewCompletion::Applied(f.host.review_replay(101).unwrap());
    let bundle = Bundle::encode(&review, f.host.revision()).unwrap();
    let partial = f.root.join("partial");
    let mut checks = 0;
    assert!(
        bundle
            .write_new(&partial, &mut || {
                checks += 1;
                if checks == 2 {
                    Err("cancelled".into())
                } else {
                    Ok(())
                }
            })
            .is_err()
    );
    assert!(partial.join("anchor.bin").exists());
    assert!(!partial.join("manifest.json").exists());
    struct Fails;
    impl Write for Fails {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("injected sink failure"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let complete = f.root.join("complete");
    let state = f.host.inspect();
    let error = command(&f.args(&retained, &complete), &mut Fails).unwrap_err();
    assert!(error.contains("completed archive remains"));
    assert_eq!(
        manifest(&fs::read(complete.join("manifest.json")).unwrap())
            .get("status")
            .and_then(Json::as_str),
        Some("complete")
    );
    assert_eq!(f.host.inspect(), state);
}

#[test]
fn every_capsule_must_finish_before_export_is_marked_complete() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let review = FileReviewCompletion::Applied(f.host.review_replay(101).unwrap());
    let bundle = Bundle::encode(&review, f.host.revision()).unwrap();
    let names = [
        "anchor.bin",
        "decision.bin",
        "observed-anchor.bin",
        "observed-decision.bin",
    ];
    for stop_after in 1..=names.len() {
        let directory = f.root.join(format!("partial-{stop_after}"));
        let mut checkpoints = 0;
        let error = bundle
            .write_new(&directory, &mut || {
                checkpoints += 1;
                if checkpoints == stop_after + 1 {
                    Err("injected interruption between capsules".into())
                } else {
                    Ok(())
                }
            })
            .unwrap_err();
        assert!(error.contains("incomplete"));
        assert!(!directory.join("manifest.json").exists());
        for (index, name) in names.iter().enumerate() {
            assert_eq!(directory.join(name).exists(), index < stop_after);
        }
    }
    let directory = f.root.join("complete-capsules");
    bundle.write_new(&directory, &mut || Ok(())).unwrap();
    assert_eq!(
        fs::read(directory.join("manifest.json")).unwrap(),
        bundle.manifest.as_bytes()
    );
    let exported =
        portable::decode_archive(&fs::read(directory.join("observed-decision.bin")).unwrap())
            .unwrap();
    assert_eq!(&exported, review.archive());
    assert!(exported.verify(review.anchor()).is_ok());
}

#[test]
fn complete_grammar_rejects_live_flags_and_noncanonical_rounds_before_reads() {
    for args in [
        vec![],
        vec!["export-review"],
        vec!["export-review", "c", "0", "a", "o"],
        vec!["export-review", "c", "+1", "a", "o"],
        vec!["export-review", "c", "01", "a", "o"],
        vec!["export-review", "c", "1", "a", "o", "--guarded", "p"],
        vec![
            "export-review",
            "c",
            "1",
            "a",
            "o",
            "--learned-recipe",
            "--x",
        ],
        vec!["export-review", "c", "18446744073709551616", "a", "o"],
    ] {
        let args = args.into_iter().map(str::to_owned).collect::<Vec<_>>();
        let mut out = Vec::new();
        assert_eq!(command(&args, &mut out), Err(USAGE.to_owned()));
        assert!(out.is_empty());
    }
}

#[test]
fn late_sync_or_flush_reports_elapsed_failure_without_erasing_a_completed_export() {
    let mut f = Fixture::new();
    let inputs = f.begin();
    f.host
        .finish_review(f.host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    let retained = f.anchor();
    let state = f.host.inspect();
    let directory = f.root.join("late-sync");
    let mut out = Vec::new();
    let error = command_with_elapsed(&f.args(&retained, &directory), &mut out, &mut || {
        if directory.join("manifest.json").exists() {
            Duration::MAX
        } else {
            Duration::ZERO
        }
    })
    .unwrap_err();
    assert!(error.contains("completed archive remains"));
    assert!(error.contains("no report was emitted"));
    assert!(out.is_empty());
    assert_eq!(
        manifest(&fs::read(directory.join("manifest.json")).unwrap())
            .get("status")
            .and_then(Json::as_str),
        Some("complete")
    );

    struct LateFlush<'a> {
        completed: &'a std::cell::Cell<bool>,
        bytes: Vec<u8>,
    }
    impl Write for LateFlush<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.bytes.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            self.completed.set(true);
            Ok(())
        }
    }
    let completed = std::cell::Cell::new(false);
    let mut sink = LateFlush {
        completed: &completed,
        bytes: Vec::new(),
    };
    let directory = f.root.join("late-flush");
    let error = command_with_elapsed(&f.args(&retained, &directory), &mut sink, &mut || {
        if completed.get() {
            Duration::MAX
        } else {
            Duration::ZERO
        }
    })
    .unwrap_err();
    assert!(error.contains("report was already emitted"));
    assert_eq!(
        fs::read(directory.join("manifest.json")).unwrap(),
        sink.bytes
    );
    assert_eq!(f.host.inspect(), state);
}
