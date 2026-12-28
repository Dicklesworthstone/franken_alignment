use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::shutdown::coordinator::FileShutdownClockBinding;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn coordinator_for(root: &Root) -> (FileShutdownCoordinator, Vec<FileShutdownClockBinding>) {
    let spec = Spec::read(&root.manifest()).unwrap();
    let prepared = spec.prepare(&root.manifest(), &mut || Ok(())).unwrap();
    let bindings = prepared
        .plan
        .domains()
        .iter()
        .map(|domain| FileShutdownClockBinding {
            domain: domain.id(),
            clock_domain: domain.clock_domain(),
        })
        .collect();
    let owner = FileShutdownCoordinator::create(
        root.coordinator(),
        &prepared.plan,
        prepared.spec.coordinator_bytes,
    )
    .unwrap();
    (owner, bindings)
}

#[test]
fn reconcile_reports_observed_pending_and_missing_without_starting_another_stop() {
    let root = Root::new();
    for id in 1..=3 {
        drop(member(&root, id));
    }
    manifest(&root, 3);
    let (mut owner, bindings) = coordinator_for(&root);
    assert!(
        catch_unwind(AssertUnwindSafe(|| {
            owner.recover_registered_pass_with_clocks(
                0,
                &bindings,
                1,
                |binding| {
                    if binding.domain == 2 {
                        panic!("after second durable intent");
                    }
                    Ok(ElapsedTick(2))
                },
                |_| true,
            )
        }))
        .is_err()
    );
    assert_eq!(owner.revision(), 3);
    drop(owner);
    let domain_bytes: Vec<_> = (1..=3).map(|id| image(&root, id)).collect();
    let journal = coordinated(&root);
    let mut out = Vec::new();
    let error = command_with_learned(
        &args(&root, "reconcile"),
        || panic!("evidence-only pass read live clock"),
        &mut || Duration::ZERO,
        &mut unavailable_learned,
        &mut out,
    )
    .unwrap_err();
    assert!(error.contains("incomplete"));
    let report = parse(&out);
    let rows = report.get("members").unwrap().as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0]
            .get("latest_saved_visit")
            .unwrap()
            .get("state")
            .unwrap()
            .as_str(),
        Some("observed")
    );
    assert_eq!(
        rows[1]
            .get("latest_saved_visit")
            .unwrap()
            .get("state")
            .unwrap()
            .as_str(),
        Some("entered")
    );
    assert!(matches!(
        rows[2].get("latest_saved_visit"),
        Some(Json::Null)
    ));
    let current: Vec<_> = rows
        .iter()
        .map(|row| {
            row.get("current")
                .unwrap()
                .get("result")
                .unwrap()
                .as_str()
                .unwrap()
        })
        .collect();
    assert_eq!(current, ["observed", "evidence_refused", "not_visited"]);
    assert_eq!(
        report.get("all_observed_drained").unwrap().as_bool(),
        Some(false)
    );
    assert_eq!(coordinated(&root), journal);
    assert_eq!(
        domain_bytes,
        (1..=3).map(|id| image(&root, id)).collect::<Vec<_>>()
    );
    let mut invalid = args(&root, "reconcile");
    invalid.push("--drain-only".into());
    assert!(command(&invalid, &mut Vec::new()).is_err());
    assert_eq!(coordinated(&root), journal);
}

#[test]
fn reconcile_acknowledges_a_proven_pending_completion_once_without_domain_writes() {
    let root = Root::new();
    drop(member(&root, 1));
    manifest(&root, 1);
    let (mut owner, bindings) = coordinator_for(&root);
    let mut pending = None;
    let pass = owner
        .recover_registered_pass_with_clocks(
            0,
            &bindings,
            1,
            |_| {
                pending = Some(coordinated(&root));
                Ok(ElapsedTick(2))
            },
            |_| true,
        )
        .unwrap();
    assert!(pass.all_observed_drained());
    drop(owner);
    let stopped = image(&root, 1);
    // Reconstruct the real crash cut: original durable intent, settled member,
    // coordinator completion lost before acknowledgment.
    private(&root.coordinator().join("delivery.bin"), &pending.unwrap());
    let mut out = Vec::new();
    command(&args(&root, "reconcile"), &mut out).unwrap();
    let report = parse(&out);
    assert_eq!(report.get("initial_revision").unwrap().as_str(), Some("1"));
    assert_eq!(report.get("final_revision").unwrap().as_str(), Some("2"));
    assert_eq!(
        report.get("all_observed_drained").unwrap().as_bool(),
        Some(true)
    );
    let settled = coordinated(&root);
    out.clear();
    command(&args(&root, "reconcile"), &mut out).unwrap();
    assert_eq!(
        parse(&out).get("initial_revision").unwrap().as_str(),
        Some("2")
    );
    assert_eq!(coordinated(&root), settled);
    assert_eq!(image(&root, 1), stopped);
}

#[test]
fn reconcile_names_a_member_whose_store_an_earlier_version_wrote() {
    let root = Root::new();
    for id in 1..=2 {
        drop(member(&root, id));
    }
    manifest(&root, 2);
    run_ok(&root, "create");
    let store = root.0.join("domain-2/delivery.bin");
    let current = image(&root, 2);
    // The first eight bytes name the format. No version 3 exists.
    for (version, code) in [(1, "old_format"), (3, "binding")] {
        let mut other = current.clone();
        assert_eq!(other[7], 2);
        other[7] = version;
        private(&store, &other);
        let mut out = Vec::new();
        let error = command(&args(&root, "reconcile"), &mut out).unwrap_err();
        assert!(error.contains("incomplete"));
        let report = parse(&out);
        assert_eq!(
            report.get("all_observed_drained").unwrap().as_bool(),
            Some(false)
        );
        let rows = report.get("members").unwrap().as_array().unwrap();
        let shown = |row: usize, field: &str| {
            let current = rows[row].get("current").unwrap();
            current.get(field).and_then(Json::as_str).map(str::to_owned)
        };
        assert_eq!(shown(0, "result").as_deref(), Some("observed"));
        assert_eq!(shown(1, "result").as_deref(), Some("evidence_refused"));
        assert_eq!(shown(1, "error").as_deref(), Some(code));
        assert_eq!(image(&root, 2), other);
    }
    private(&store, &current);
    command(&args(&root, "reconcile"), &mut Vec::new()).unwrap();
}
