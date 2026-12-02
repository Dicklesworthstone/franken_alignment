use super::*;
use crate::workflow::actor_service::NativePolicyReplay;
use fa_reference::action::consequence::{
    gate::containment::session::policy::{Policy, Predicate},
    policy_campaign::ReplayLimits,
};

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
    let (mut args, path) = replay_arguments(&root, &root.0.join("history-1.bin"), checkpoint(&root, 1).last_operation());
    let compare = |args: &[String]| {
        let candidate = Policy::new(config.profile.delivery.policy.generation() + 1,
            vec![Predicate::PayloadAtMost(0)]).unwrap();
        NativePolicyReplay::admit(args, &config)?.read(&config, candidate,
            ReplayLimits { cases: 16, input_bytes: 1_048_576 }, || Ok(()))
    };
    assert!(compare(&args).is_err(), "omitted topology accepted mediated history");
    args.extend(["--topology-profile".into(), path.display().to_string()]);
    let (cut, comparison) = compare(&args).unwrap();
    assert_eq!(cut.executions, 1);
    assert_eq!(cut.revision, checkpoint(&root, 1).history_anchor().revision());
    assert_eq!(comparison.cases().len(), 2);
    assert_eq!(comparison.newly_blocked().len(), 2);
    assert_eq!(fs::read(canonical).unwrap(), before);
    assert_eq!(fs::read(pending).unwrap(), b"separately retained staging");
    assert!(!root.0.join("absent-graph").exists());
}

fn replay_arguments(root: &Root, anchor: &std::path::Path, last_operation: u64) -> (Vec<String>, PathBuf) {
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
    let args = vec!["policy-replay".into(), root.0.join("supervisor.json").display().to_string(),
        root.0.join("candidate.json").display().to_string(), "--native-text".into(),
        root.0.join("recipe.json").display().to_string(), "--history-anchor".into(),
        anchor.display().to_string()];
    (args, path)
}

pub(in super::super) fn check_accounted(
    root: &Root, config: &Config, anchor: &std::path::Path, accounting: &std::path::Path,
    saved: &TopologyCheckpoint,
) {
    let (mut args, path) = replay_arguments(root, anchor, saved.last_operation());
    args.extend(["--topology-profile".into(), path.display().to_string()]);
    let candidate = Policy::new(config.profile.delivery.policy.generation() + 1,
        vec![Predicate::PayloadAtMost(0)]).unwrap();
    let limits = ReplayLimits { cases: 16, input_bytes: 1_048_576 };
    let compare = |args: &[String]| NativePolicyReplay::admit(args, config)?
        .read(config, candidate.clone(), limits, || Ok(()));
    assert!(compare(&args).is_err(), "unselected accounting contract accepted");
    let floors = root.0.join("policy-replay-floors.json");
    let minimum = saved.minimum();
    fs::write(&floors, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        minimum.journal_revision, minimum.control_sequence, minimum.authority_epoch)).unwrap();
    args.extend(["--andon".into(), accounting.display().to_string(), "--evaluation-recovery".into(), floors.display().to_string()]);
    let canonical = config.store.join("delivery.bin");
    let original = fs::read(&canonical).unwrap();
    let valid = fs::read_to_string(&floors).unwrap();
    let raised = valid.replace(&format!("\"journal_revision\":{}", minimum.journal_revision),
        &format!("\"journal_revision\":{}", minimum.journal_revision + 1));
    assert_ne!(raised, valid);
    fs::write(&floors, raised).unwrap();
    assert!(compare(&args).is_err(), "unmet evaluator floor accepted");
    assert_eq!(fs::read(&canonical).unwrap(), original);
    fs::write(&floors, valid).unwrap();
    let (cut, report) = compare(&args).unwrap();
    assert_eq!(fs::read(canonical).unwrap(), original);
    assert_eq!(cut.revision, minimum.journal_revision);
    assert_eq!(cut.executions, 1);
    assert_eq!(report.newly_blocked().len(), 2);
}
