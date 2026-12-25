use super::*;

#[test]
fn closed_grammar_precedes_all_shared_mutation_options_and_file_reads() {
    for args in [
        vec![],
        vec!["situation"],
        vec!["situation", ""],
        vec!["inspect", "missing"],
        vec!["situation", "missing", "--page-size"],
        vec!["situation", "missing", "--page-size", "0"],
        vec!["situation", "missing", "--page-size", "65"],
        vec!["situation", "missing", "--page-size", "+1"],
        vec!["situation", "missing", "--page-size", "01"],
        vec![
            "situation",
            "missing",
            "--page-size",
            "18446744073709551616",
        ],
        vec![
            "situation",
            "missing",
            "--page-size",
            "1",
            "--page-size",
            "2",
        ],
        vec![
            "situation",
            "missing",
            "--history-anchor",
            "a",
            "--history-anchor",
            "b",
        ],
    ] {
        let args: Vec<_> = args.into_iter().map(str::to_owned).collect();
        let mut out = Vec::new();
        assert_eq!(command(&args, &mut out), Err(USAGE.to_owned()));
        assert!(out.is_empty());
    }
    for option in [
        "--andon",
        "--durable",
        "--guarded",
        "--credibility-activation",
        "--precheck-profile",
        "--retain-history-anchor",
    ] {
        let args: Vec<_> = ["situation", "missing-config", option, "missing"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(crate::command(args), Err(USAGE.to_owned()));
    }
    for args in [
        vec!["situation", "c"],
        vec!["situation", "c", "--page-size", "64"],
        vec![
            "situation",
            "c",
            "--history-anchor",
            "a",
            "--page-size",
            "1",
        ],
        vec![
            "situation",
            "c",
            "--page-size",
            "1",
            "--history-anchor",
            "a",
        ],
    ] {
        let args: Vec<_> = args.into_iter().map(str::to_owned).collect();
        assert!(Arguments::parse(&args).is_ok());
    }
}

#[test]
fn live_owner_can_be_inspected_without_source_helper_or_recovery_work() {
    let mut fixture = Fixture::new();
    fixture.clock();
    fixture.propose(1, false);
    fixture.propose(3, true);
    fixture.propose(2, true);
    let files = fixture.files();
    let state = fixture.host.inspect();
    let mut out = Vec::new();
    // Exercise the executable dispatcher, not only the previously disconnected
    // module. The live writer lock also proves this remains a historical read.
    crate::command_with_output(fixture.args(1), &mut out).unwrap();
    let pages = lines(&out);
    assert_eq!(pages.len(), 3);
    for (index, page) in pages.iter().enumerate() {
        assert_eq!(text(page, "schema"), "fa.publication-situation/1");
        assert_eq!(text(knowledge(page), "state"), "known");
        assert_eq!(
            text(knowledge(page).get("basis").unwrap(), "journal_revision"),
            state.revision.to_string()
        );
        assert_eq!(
            text(knowledge(page).get("basis").unwrap(), "origin"),
            "canonical_image"
        );
        assert_eq!(text(summary(page), "attempts"), "3");
        assert_eq!(text(summary(page), "pending_attempts"), "2");
        assert_eq!(text(value(page), "offset"), index.to_string());
        assert_eq!(complete(page), index == 2);
    }
    assert_eq!(
        pages
            .iter()
            .map(|page| text(&rows(page)[0], "attempt"))
            .collect::<Vec<_>>(),
        vec!["2", "3", "1"]
    );
    assert_eq!(fixture.files(), files);
    assert_eq!(fixture.host.inspect(), state);
    assert_eq!(fixture.config.source.status().read_attempts, 0);
    let json = String::from_utf8(out).unwrap();
    for private in [
        "secret-payload",
        "alpha",
        "beta",
        "payload_hex",
        "permit",
        "question_hex",
    ] {
        assert!(!json.contains(private));
    }
}

#[test]
fn unknown_abandonment_is_reported_as_liability_and_success_only_means_read_success() {
    let mut fixture = Fixture::new();
    fixture.clock();
    fixture.propose(1, true);
    fixture.dispatch(7);
    fixture.host.fence(fixture.host.revision()).unwrap();
    let state = fixture.host.inspect();
    fixture
        .host
        .abandon_unknown(
            fixture.host.revision(),
            FileAbandonRequest {
                operation: 9,
                attempt: 7,
                expected_control_sequence: state.control.sequence,
                expected_authority_epoch: state.control.ledger.epoch,
            },
        )
        .unwrap();
    let files = fixture.files();
    let state = fixture.host.inspect();
    let mut out = Vec::new();
    command(&fixture.args(1), &mut out).unwrap();
    let pages = lines(&out);
    assert_eq!(text(&rows(&pages[0])[0], "stage"), "irrecoverably_unknown");
    assert_eq!(text(summary(&pages[0]), "unresolved_attempts"), "1");
    assert_eq!(
        text(summary(&pages[0]), "irrecoverably_unknown_attempts"),
        "1"
    );
    assert_eq!(text(summary(&pages[0]), "charged_units"), "16");
    assert_eq!(text(summary(&pages[0]), "executions"), "0");
    assert_eq!(text(&rows(&pages[1])[0], "stage"), "cancelled");
    assert_eq!(fixture.files(), files);
    assert_eq!(fixture.host.inspect(), state);
}

#[test]
fn exact_custody_accepts_successors_but_refuses_rollback_without_output_or_repair() {
    let mut fixture = Fixture::new();
    fixture.clock();
    let older = fixture.files();
    fixture.propose(1, true);
    let anchor = fixture.anchor();
    let anchor_revision = fixture.host.revision();
    fixture.propose(2, false);
    let current = fixture.files();
    let mut args = fixture.args(64);
    args.extend(["--history-anchor".into(), anchor.to_str().unwrap().into()]);
    let mut out = Vec::new();
    command(&args, &mut out).unwrap();
    let pages = lines(&out);
    let basis = knowledge(&pages[0]).get("basis").unwrap();
    assert_eq!(text(basis, "anchored_through"), anchor_revision.to_string());
    assert_eq!(
        text(basis, "journal_revision"),
        fixture.host.revision().to_string()
    );
    assert_eq!(fixture.files(), current);
    for (path, bytes) in &older {
        fs::write(path, bytes).unwrap();
    }
    let mut out = Vec::new();
    assert!(command(&args, &mut out).is_err());
    assert!(out.is_empty());
    assert_eq!(fixture.files(), older);
    for (path, bytes) in &current {
        fs::write(path, bytes).unwrap();
    }
    let alias = fixture.root.0.join("anchor-alias");
    std::os::unix::fs::symlink(&anchor, &alias).unwrap();
    *args.last_mut().unwrap() = alias.to_str().unwrap().into();
    assert!(command(&args, &mut out).is_err());
    assert!(out.is_empty());
    assert_eq!(fixture.files(), current);
}

#[test]
fn anchored_situation_refuses_store_local_copies_even_through_a_directory_alias() {
    let mut fixture = Fixture::new();
    fixture.clock();
    let anchor = fixture.anchor();
    let internal = fixture.config.store.join("history.anchor");
    fs::copy(&anchor, &internal).unwrap();
    let alias = fixture.root.0.join("alias-to-store");
    std::os::unix::fs::symlink(&fixture.config.store, &alias).unwrap();
    let original = fixture.host.inspect();

    for path in [internal.clone(), alias.join("history.anchor")] {
        let mut args = fixture.args(64);
        args.extend(["--history-anchor".into(), path.to_str().unwrap().into()]);
        let mut out = Vec::new();
        let error = crate::command_with_output(args, &mut out).unwrap_err();
        assert!(error.contains("outside every authority store"));
        assert!(out.is_empty());
    }

    let mut args = fixture.args(64);
    args.extend(["--history-anchor".into(), anchor.to_str().unwrap().into()]);
    let mut out = Vec::new();
    crate::command_with_output(args, &mut out).unwrap();
    let pages = lines(&out);
    let basis = knowledge(&pages[0]).get("basis").unwrap();
    assert_eq!(
        text(basis, "anchored_through"),
        original.revision.to_string()
    );
    assert_eq!(fixture.host.inspect(), original);
    assert_eq!(fs::read(&internal).unwrap(), fs::read(&anchor).unwrap());
}

#[test]
fn complete_empty_history_is_distinct_from_missing_or_corrupt_history() {
    let fixture = Fixture::new();
    let mut out = Vec::new();
    command(&fixture.args(64), &mut out).unwrap();
    let pages = lines(&out);
    assert_eq!(pages.len(), 1);
    assert!(complete(&pages[0]) && rows(&pages[0]).is_empty());
    let files = fixture.files();
    let (path, bytes) = files.iter().max_by_key(|(_, bytes)| bytes.len()).unwrap();
    fs::write(path, &bytes[..bytes.len() - 1]).unwrap();
    let broken = fixture.files();
    out.clear();
    assert!(command(&fixture.args(64), &mut out).is_err());
    assert!(out.is_empty());
    assert_eq!(fixture.files(), broken);
    let original = fs::read_to_string(&fixture.config_file).unwrap();
    let missing = fixture.root.0.join("missing-store");
    fs::write(
        &fixture.config_file,
        original.replace(
            fixture.config.store.to_str().unwrap(),
            missing.to_str().unwrap(),
        ),
    )
    .unwrap();
    assert!(command(&fixture.args(64), &mut out).is_err());
    assert!(out.is_empty());
    assert!(!missing.exists());
}

#[test]
fn changes_since_anchor_report_only_changed_attempts_with_whole_cut_accounting() {
    let mut f = Fixture::new();
    f.clock();
    f.propose(9, true);
    f.propose(2, true);
    let prefix = f.host.revision();
    let anchor = f.anchor();
    f.host.cancel(f.host.revision(), 2).unwrap();
    f.propose(5, true);
    let files = f.files();
    let mut args = f.args(1);
    args.extend(["--changes-since".into(), anchor.to_str().unwrap().into()]);
    let mut output = Vec::new();
    crate::command_with_output(args, &mut output).unwrap();
    let pages = lines(&output);
    assert_eq!(pages.len(), 2);
    for (offset, page) in pages.iter().enumerate() {
        assert_eq!(text(page, "schema"), "fa.publication-situation-changes/1");
        let basis = knowledge(page).get("basis").unwrap();
        assert_eq!(
            text(basis.get("before").unwrap(), "journal_revision"),
            prefix.to_string()
        );
        assert_eq!(
            text(basis.get("after").unwrap(), "journal_revision"),
            f.host.revision().to_string()
        );
        assert_eq!(
            text(value(page).get("before_summary").unwrap(), "attempts"),
            "2"
        );
        assert_eq!(
            text(value(page).get("after_summary").unwrap(), "attempts"),
            "3"
        );
        assert_eq!(text(value(page), "changed_attempts"), "2");
        assert_eq!(text(value(page), "offset"), offset.to_string());
        assert_eq!(complete(page), offset == 1);
    }
    let first = &value(&pages[0]).get("changes").unwrap().as_array().unwrap()[0];
    assert_eq!(text(first.get("before").unwrap(), "attempt"), "2");
    assert_ne!(text(first.get("before").unwrap(), "stage"), "cancelled");
    assert_eq!(text(first.get("after").unwrap(), "stage"), "cancelled");
    let second = &value(&pages[1]).get("changes").unwrap().as_array().unwrap()[0];
    assert_eq!(second.get("before"), Some(&Json::Null));
    assert_eq!(text(second.get("after").unwrap(), "attempt"), "5");
    assert_eq!(
        second.get("after").unwrap().get("external_request"),
        Some(&Json::Null)
    );
    assert!(
        !String::from_utf8(output)
            .unwrap()
            .contains("secret-payload")
    );
    assert_eq!(f.files(), files);
}

#[test]
fn changes_distinguish_verified_empty_from_unavailable_and_refuse_conflicting_selectors() {
    let f = Fixture::new();
    let anchor = f.anchor();
    let mut args = f.args(64);
    args.extend(["--changes-since".into(), anchor.to_str().unwrap().into()]);
    let mut output = Vec::new();
    command(&args, &mut output).unwrap();
    let pages = lines(&output);
    assert_eq!(pages.len(), 1);
    assert!(complete(&pages[0]));
    assert_eq!(text(value(&pages[0]), "changed_attempts"), "0");
    assert_eq!(
        knowledge(&pages[0]).get("basis").unwrap().get("before"),
        knowledge(&pages[0]).get("basis").unwrap().get("after")
    );
    for flag in ["--changes-since", "--history-anchor"] {
        let mut duplicate = args.clone();
        duplicate.extend([flag.into(), anchor.to_str().unwrap().into()]);
        output.clear();
        assert_eq!(command(&duplicate, &mut output), Err(USAGE.to_owned()));
        assert!(output.is_empty());
    }
    let internal = f.config.store.join("retained.bin");
    fs::copy(&anchor, &internal).unwrap();
    *args.last_mut().unwrap() = internal.to_str().unwrap().into();
    assert!(command(&args, &mut output).is_err());
    assert!(output.is_empty());
    *args.last_mut().unwrap() = anchor.to_str().unwrap().into();
    let path = f.config.store.join("delivery.bin");
    let mut corrupt = fs::read(&path).unwrap();
    corrupt.push(0);
    fs::write(&path, &corrupt).unwrap();
    assert!(command(&args, &mut output).is_err());
    assert!(output.is_empty());
    assert_eq!(fs::read(path).unwrap(), corrupt);
}
