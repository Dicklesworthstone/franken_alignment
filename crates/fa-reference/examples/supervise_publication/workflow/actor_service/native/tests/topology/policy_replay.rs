use super::*;
use fa_reference::strict_json::{self, Limits};
use std::path::Path;

#[test]
fn native_policy_comparison_requires_the_paired_cut_and_preserves_the_store() {
    let root = Root::new();
    let config = configured_at(&root, 0);
    let native = inputs(&root, &config);
    let retained = history(&config, &root, None, 1);
    let topology = mediated::Selection::read(
        &config, &creation(&root), false, Some(&retained), None,
    ).unwrap();
    let (result, response, _, _) = run(&root, config, native, 91, &retained, &topology,
        finish::Intent::Existing, ReviewDecision::Approve, || ElapsedTick(1000));
    result.unwrap();
    assert!(executed(&response));

    let config = configured_at(&root, 0);
    let canonical = config.store.join("delivery.bin");
    let before = fs::read(&canonical).unwrap();
    let pending = config.store.join("delivery.pending");
    fs::write(&pending, b"separately retained staging").unwrap();
    fs::remove_file(config.source.path()).unwrap();
    let anchor = root.0.join("history-1.bin");
    let saved = checkpoint(&root, 1);
    let source = root.0.join("source-1.bin");
    let archives = [anchor.as_path(), source.as_path()];
    let original_archives = archives.map(|path| fs::read(path).unwrap());
    let (mut args, path) = replay_arguments(&root, &config, &anchor, saved.last_operation());

    assert_refused(&args);
    args.extend(["--topology-profile".into(), path.display().to_string()]);
    assert_comparison(&args, &saved);
    assert_eq!(archives.map(|path| fs::read(path).unwrap()), original_archives);
    assert_eq!(fs::read(canonical).unwrap(), before);
    assert_eq!(fs::read(pending).unwrap(), b"separately retained staging");
    assert!(!config.source.path().exists());
    assert!(!root.0.join("absent-graph").exists());
    assert!(!root.0.join("absent-inventory").exists());
}

fn replay_arguments(
    root: &Root, config: &Config, anchor: &Path, last_operation: u64,
) -> (Vec<String>, PathBuf) {
    let supervisor = root.0.join("supervisor.json");
    let candidate = root.0.join("candidate.json");
    let template = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/supervised_publication.json"));
    let document = template
        .replace("/operator/publication-store", config.store.to_str().unwrap())
        .replace("/operator/evidence.json", config.source.path().to_str().unwrap())
        .replace("696e697469616c", "");
    fs::write(&supervisor, document).unwrap();
    let decoded = Config::read(&supervisor).unwrap();
    crate::config::assert_oversight_profiles_eq(&decoded.profile, &config.profile);
    assert_eq!(decoded.source_policy, config.source_policy);
    assert_eq!(decoded.store, config.store);
    assert_eq!(decoded.source.path(), config.source.path());
    fs::write(&candidate, br#"{
        "schema_version":"fa.policy-replay-request/1","expected_policy_generation":1,
        "limits":{"cases":16,"input_bytes":1048576,"output_bytes":1048576},
        "candidate":{"generation":2,"nodes":[{"op":"payload_at_most","maximum":0}]}
    }"#).unwrap();
    let path = root.0.join("historical-topology.json");
    fs::write(&path, format!(r#"{{
        "schema_version":"fa.mediated-submit/2",
        "initial":{{"topology_path":"{}","inventory_path":"{}"}},
        "source_checkpoint":"{}",
        "next":{{"topology_path":"{}","inventory_path":"{}"}},
        "operation":{}
    }}"#, root.0.join("initial.json").display(), root.0.join("initial-inventory.json").display(),
        root.0.join("source-1.bin").display(), root.0.join("absent-graph").display(),
        root.0.join("absent-inventory").display(), last_operation + 1)).unwrap();
    let args = vec!["policy-replay".into(), supervisor.display().to_string(),
        candidate.display().to_string(), "--native-text".into(),
        root.0.join("recipe.json").display().to_string(), "--history-anchor".into(),
        anchor.display().to_string()];
    (args, path)
}

fn assert_refused(args: &[String]) {
    let mut output = Vec::new();
    assert!(crate::command_with_output(args.to_vec(), &mut output).is_err());
    assert!(output.is_empty());
}

fn assert_comparison(args: &[String], expected: &TopologyCheckpoint) {
    let mut output = Vec::new();
    crate::command_with_output(args.to_vec(), &mut output).unwrap();
    let document = strict_json::parse(&output, Limits::default()).unwrap();
    assert_eq!(document.get("schema_version").unwrap().as_str(), Some("fa.policy-replay/1"));
    let report = document.get("knowledge").unwrap().get("value").unwrap();
    let cut = report.get("cut").unwrap();
    assert_eq!(cut.get("journal_revision").unwrap().as_u64(), Some(expected.history_anchor().revision()));
    assert_eq!(cut.get("executions").unwrap().as_u64(), Some(1));
    assert_eq!(report.get("authority").unwrap().as_str(), Some("not_issued"));
    assert_eq!(report.get("policy_changed").unwrap().as_bool(), Some(false));
    assert_eq!(report.get("case_count").unwrap().as_u64(), Some(2));
    let blocked = report.get("newly_blocked").unwrap().as_array().unwrap();
    assert_eq!(blocked.len(), 2);
    for kind in ["proposal", "review"] {
        assert!(blocked.iter().any(|id| id.get("kind").unwrap().as_str() == Some(kind)));
    }
}

pub(in super::super) fn check_accounted(
    root: &Root, config: &Config, anchor: &Path, accounting: &Path,
    saved: &TopologyCheckpoint,
) {
    let (mut args, path) = replay_arguments(root, config, anchor, saved.last_operation());
    args.extend(["--topology-profile".into(), path.display().to_string()]);
    let source = root.0.join("source-1.bin");
    let archives = [anchor, source.as_path()];
    let original_archives = archives.map(|path| fs::read(path).unwrap());
    let canonical = config.store.join("delivery.bin");
    let original = fs::read(&canonical).unwrap();
    assert_refused(&args);
    assert_eq!(fs::read(&canonical).unwrap(), original);
    let floors = root.0.join("policy-replay-floors.json");
    let minimum = saved.minimum();
    fs::write(&floors, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        minimum.journal_revision, minimum.control_sequence, minimum.authority_epoch)).unwrap();
    args.extend(["--andon".into(), accounting.display().to_string(), "--evaluation-recovery".into(), floors.display().to_string()]);
    let valid = fs::read_to_string(&floors).unwrap();
    let raised = valid.replace(&format!("\"journal_revision\":{}", minimum.journal_revision),
        &format!("\"journal_revision\":{}", minimum.journal_revision + 1));
    assert_ne!(raised, valid);
    fs::write(&floors, raised).unwrap();
    assert_refused(&args);
    assert_eq!(fs::read(&canonical).unwrap(), original);
    fs::write(&floors, valid).unwrap();
    assert_comparison(&args, saved);
    assert_eq!(fs::read(canonical).unwrap(), original);
    assert_eq!(archives.map(|path| fs::read(path).unwrap()), original_archives);
    assert!(!root.0.join("absent-graph").exists());
    assert!(!root.0.join("absent-inventory").exists());
}
