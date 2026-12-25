use super::*;

fn prepare_args(root: &Root, output: &Path) -> Vec<String> {
    let mut arguments = args(root, "prepare-plan");
    arguments.push(output.display().to_string());
    arguments
}

#[test]
fn offline_export_preserves_live_registrations_and_drives_real_fleet_recovery() {
    let root = Root::new();
    let first = member(&root, 1);
    let second = member(&root, 2);
    let original = FileShutdownPlan::new(
        900,
        vec![
            first.shutdown_domain(1).unwrap(),
            second.shutdown_domain(2).unwrap(),
        ],
        16,
        4_194_304,
    )
    .unwrap();
    let before = [image(&root, 1), image(&root, 2)];
    drop(second);
    let second_path = root.0.join("domain-2");
    let offline = root.0.join("offline");
    fs::rename(&second_path, &offline).unwrap();
    manifest(&root, 2);
    let output = root.0.join("registration.bin");
    let mut report = Vec::new();
    command(&prepare_args(&root, &output), &mut report).unwrap();
    assert_eq!(parse(&report).get("members").unwrap().as_u64(), Some(2));
    assert_eq!(fs::read(&output).unwrap(), original.encode().unwrap());
    assert_eq!(
        fs::metadata(&output).unwrap().permissions().mode() & 0o077,
        0
    );
    assert!(!root.coordinator().exists());
    assert!(!second_path.exists());
    drop(first);
    fs::rename(offline, second_path).unwrap();
    assert_eq!(before, [image(&root, 1), image(&root, 2)]);

    // Remove both source anchors, then exercise the actual archive-consuming operator.
    let mut archived = document(&root, 2).replace(
        "\"fa.shutdown-fleet/1\"",
        &format!(
            "\"fa.shutdown-fleet/2\",\"plan_archive\":\"{}\"",
            output.display()
        ),
    );
    for id in 1..=2 {
        let path = root.0.join(format!("member-{id}.anchor"));
        archived = archived.replace(&format!(",\"history_anchor\":\"{}\"", path.display()), "");
        fs::remove_file(path).unwrap();
    }
    private(&root.manifest(), archived.as_bytes());
    assert_eq!(
        run_ok(&root, "create")
            .get("all_observed_drained")
            .unwrap()
            .as_bool(),
        Some(true)
    );
    let stopped = [image(&root, 1), image(&root, 2)];
    let coordinator = coordinated(&root);
    assert_eq!(
        run_ok(&root, "resume")
            .get("final_revision")
            .unwrap()
            .as_str(),
        Some("4")
    );
    assert_eq!(stopped, [image(&root, 1), image(&root, 2)]);
    assert_eq!(coordinator, coordinated(&root));
}

#[test]
fn preparation_refuses_collisions_substitutions_and_extra_options_without_effects() {
    let root = Root::new();
    let _host = member(&root, 1);
    manifest(&root, 1);
    let before = image(&root, 1);
    let reserved = root.0.join("reserved.bin");
    private(&reserved, b"retain original");
    let linked = root.0.join("linked");
    std::os::unix::fs::symlink(root.0.join("domain-1"), &linked).unwrap();
    for output in [
        &reserved,
        &root.coordinator(),
        &root.0.join("domain-1/plan"),
        &linked.join("plan"),
    ] {
        let mut report = Vec::new();
        assert!(command(&prepare_args(&root, output), &mut report).is_err());
        assert!(report.is_empty());
    }
    assert_eq!(fs::read(reserved).unwrap().as_slice(), b"retain original");
    let output = root.0.join("candidate");
    let mut wrong_args = prepare_args(&root, &output);
    wrong_args.push("--drain-only".into());
    assert!(command(&wrong_args, &mut Vec::new()).is_err());
    private(&root.0.join("member-1.anchor"), b"wrong registration");
    assert!(command(&prepare_args(&root, &output), &mut Vec::new()).is_err());
    assert!(!output.exists());
    assert!(!root.coordinator().exists());
    assert_eq!(image(&root, 1), before);
}

#[test]
fn learned_entry_uses_offline_admission_and_deadline_without_reading_live_clock() {
    let root = Root::new();
    let _host = member(&root, 1);
    let profile = document(&root, 1).replace(
        "\"fa.shutdown-fleet/1\"",
        "\"fa.shutdown-fleet/3\",\"plan_archive\":null",
    );
    private(&root.manifest(), profile.as_bytes());
    let output = root.0.join("prepared");
    let arguments = prepare_args(&root, &output);
    let clock = || -> Result<ElapsedTick, String> { panic!("preparation read live clock") };
    let mut report = Vec::new();
    assert!(
        command_with_learned(
            &arguments,
            clock,
            &mut || Duration::from_secs(11),
            &mut unavailable_learned,
            &mut report,
        )
        .is_err()
    );
    assert!(report.is_empty());
    assert!(!output.exists());
    command_with_learned(
        &arguments,
        clock,
        &mut || Duration::ZERO,
        &mut unavailable_learned,
        &mut report,
    )
    .unwrap();
    assert_eq!(
        parse(&report).get("operation").unwrap().as_str(),
        Some("900")
    );
    assert!(output.is_file());
    assert!(!root.coordinator().exists());
}
