use super::*;

fn changes_manifest(entries: &[String]) -> String {
    manifest(entries).replace(
        "\"schema\":\"fa.publication-situation-fleet/1\"",
        "\"schema\":\"fa.publication-situation-fleet/2\",\"mode\":\"changes_since_anchors\"",
    )
}
fn comparison(page: &Json) -> &Json {
    page.get("changes").unwrap()
}

#[test]
fn fleet_changes_report_actual_receipt_transitions_and_unchanged_members_with_both_cuts() {
    let mut a = Fixture::new();
    a.clock();
    a.dispatch(9);
    let aa = a.anchor();
    let before_revision = a.host.revision();
    a.host.publish(a.host.revision(), 9).unwrap();
    a.host.reconcile(a.host.revision(), 9).unwrap();
    let mut b = Fixture::new();
    b.clock();
    let ba = b.anchor();
    b.propose(2, true);
    b.propose(4, true);
    let c = Fixture::new();
    let ca = c.anchor();
    let selected = args(
        &a,
        &changes_manifest(&[
            member(1, &a.config_file, None, Some(&aa)),
            member(2, &b.config_file, None, Some(&ba)),
            member(3, &c.config_file, None, Some(&ca)),
        ]),
    );
    let before = (
        a.files(),
        b.files(),
        c.files(),
        a.host.inspect(),
        b.host.inspect(),
    );
    let mut out = Vec::new();
    invoke(&selected, &mut out).unwrap();
    let pages = pages(&out);
    assert_eq!(
        pages.iter().map(|p| text(p, "member")).collect::<Vec<_>>(),
        vec!["2", "2", "1", "3"]
    );
    for (index, page) in pages.iter().enumerate() {
        assert_eq!(
            text(page, "schema"),
            "fa.publication-situation-fleet-changes-page/1"
        );
        assert_eq!(text(page, "member_state"), "known");
        assert!(flag(page, "all_members_known"));
        assert!(!flag(page, "atomic_cut"));
        assert_eq!(flag(page, "enumeration_complete"), index == 3);
        assert_eq!(text(page.get("coverage").unwrap(), "declared_members"), "3");
    }
    let first = comparison(&pages[0]);
    let second = comparison(&pages[1]);
    assert_eq!(text(value(first), "changed_attempts"), "2");
    assert_eq!(text(value(second), "offset"), "1");
    assert_eq!(
        knowledge(first).get("basis"),
        knowledge(second).get("basis")
    );
    assert!(!complete(first));
    assert!(complete(second));
    let confirmed = comparison(&pages[2]);
    let basis = knowledge(confirmed).get("basis").unwrap();
    assert_eq!(
        text(basis.get("before").unwrap(), "journal_revision"),
        before_revision.to_string()
    );
    assert_eq!(
        text(basis.get("after").unwrap(), "journal_revision"),
        a.host.revision().to_string()
    );
    let transition = &value(confirmed).get("changes").unwrap().as_array().unwrap()[0];
    assert_eq!(
        text(transition.get("before").unwrap(), "stage"),
        "dispatching"
    );
    assert_eq!(text(transition.get("after").unwrap(), "stage"), "confirmed");
    assert_eq!(
        text(
            value(confirmed).get("before_summary").unwrap(),
            "charged_units"
        ),
        "16"
    );
    assert_eq!(
        text(
            value(confirmed).get("after_summary").unwrap(),
            "charged_units"
        ),
        "16"
    );
    let unchanged = comparison(&pages[3]);
    assert_eq!(text(value(unchanged), "changed_attempts"), "0");
    assert!(complete(unchanged));
    assert_eq!(
        value(unchanged).get("before_summary"),
        value(unchanged).get("after_summary")
    );
    assert_eq!(
        before,
        (
            a.files(),
            b.files(),
            c.files(),
            a.host.inspect(),
            b.host.inspect()
        )
    );
    let json = String::from_utf8(out).unwrap();
    for secret in [
        "secret-payload",
        "alpha",
        "question_hex",
        a.root.0.to_str().unwrap(),
    ] {
        assert!(!json.contains(secret));
    }
}

#[test]
fn fleet_changes_retain_missing_invalid_rolled_back_and_unanchored_slots_without_fallback() {
    let mut known = Fixture::new();
    known.clock();
    let anchor = known.anchor();
    known.propose(2, true);
    let absent = Fixture::new();
    let unanchored = Fixture::new();
    let invalid = Fixture::new();
    let mut rolled = Fixture::new();
    let original = fs::read(rolled.config.store.join("delivery.bin")).unwrap();
    rolled.clock();
    let ra = rolled.anchor();
    fs::write(rolled.config.store.join("delivery.bin"), original).unwrap();
    let bad_anchor = invalid.root.0.join("bad.anchor");
    fs::write(&bad_anchor, b"not an anchor").unwrap();
    let missing_anchor = absent.root.0.join("missing.anchor");
    let selected = args(
        &known,
        &changes_manifest(&[
            member(1, &known.config_file, None, Some(&anchor)),
            member(2, &absent.config_file, None, Some(&missing_anchor)),
            member(3, &unanchored.config_file, None, None),
            member(4, &invalid.config_file, None, Some(&bad_anchor)),
            member(5, &rolled.config_file, None, Some(&ra)),
        ]),
    );
    let before = (
        known.files(),
        absent.files(),
        unanchored.files(),
        invalid.files(),
        rolled.files(),
    );
    let mut out = Vec::new();
    assert!(
        invoke(&selected, &mut out)
            .unwrap_err()
            .contains("unknown members")
    );
    let pages = pages(&out);
    assert_eq!(pages.len(), 5);
    for page in &pages[..4] {
        assert_eq!(text(page, "member_state"), "unknown");
        assert!(matches!(page.get("changes"), Some(Json::Null)));
        assert_eq!(text(page.get("coverage").unwrap(), "unknown_members"), "4");
        assert!(!flag(page, "all_members_known"));
    }
    assert_eq!(text(&pages[4], "member"), "1");
    assert!(flag(&pages[4], "enumeration_complete"));
    assert_eq!(text(value(comparison(&pages[4])), "changed_attempts"), "1");
    assert_eq!(
        before,
        (
            known.files(),
            absent.files(),
            unanchored.files(),
            invalid.files(),
            rolled.files()
        )
    );
    assert!(!missing_anchor.exists());
}

#[test]
fn comparison_selection_is_closed_and_does_not_change_legacy_profile_meaning() {
    let fixture = Fixture::new();
    let anchor = fixture.anchor();
    let entry = member(1, &fixture.config_file, None, Some(&anchor));
    let original = manifest(std::slice::from_ref(&entry));
    let changed = changes_manifest(&[entry]);
    for bad in [
        original.replace(
            "\"runtime_ms\"",
            "\"mode\":\"changes_since_anchors\",\"runtime_ms\"",
        ),
        changed.replace("\"mode\":\"changes_since_anchors\",", ""),
        changed.replace("changes_since_anchors", "current"),
        changed.replace("\"changes_since_anchors\"", "null"),
        changed.replace("\"mode\":", "\"mode\":\"changes_since_anchors\",\"mode\":"),
    ] {
        let mut out = Vec::new();
        assert!(invoke(&args(&fixture, &bad), &mut out).is_err());
        assert!(out.is_empty());
    }
    let mut out = Vec::new();
    invoke(&args(&fixture, &original), &mut out).unwrap();
    assert_eq!(
        text(&pages(&out)[0], "schema"),
        "fa.publication-situation-fleet-page/1"
    );
    out.clear();
    invoke(&args(&fixture, &changed), &mut out).unwrap();
    assert_eq!(
        text(&pages(&out)[0], "schema"),
        "fa.publication-situation-fleet-changes-page/1"
    );
}

#[test]
fn comparison_event_limits_charge_each_history_once_and_deadlines_precede_output() {
    let mut a = Fixture::new();
    a.clock();
    let aa = a.anchor();
    a.propose(1, true);
    let mut b = Fixture::new();
    b.clock();
    let ba = b.anchor();
    b.propose(2, true);
    let events = a.host.revision() + b.host.revision();
    let document = changes_manifest(&[
        member(1, &a.config_file, None, Some(&aa)),
        member(2, &b.config_file, None, Some(&ba)),
    ]);
    let exact = document.replace(
        "\"replay_events\":65536",
        &format!("\"replay_events\":{events}"),
    );
    let selected = args(&a, &exact);
    let mut out = Vec::new();
    invoke(&selected, &mut out).unwrap();
    let short = document.replace(
        "\"replay_events\":65536",
        &format!("\"replay_events\":{}", events - 1),
    );
    out.clear();
    assert!(invoke(&args(&a, &short), &mut out).is_err());
    assert!(out.is_empty());
    let selected = args(&a, &exact);
    let calls = Rc::new(Cell::new(0));
    let mut sink = FirstWrite {
        bytes: Vec::new(),
        calls: Rc::clone(&calls),
        first: None,
    };
    operator::command_with(
        &selected,
        &mut || {
            calls.set(calls.get() + 1);
            Duration::ZERO
        },
        &mut sink,
    )
    .unwrap();
    let before = (a.files(), b.files());
    for cut in 0..sink.first.unwrap() {
        let mut calls = 0;
        let mut out = Vec::new();
        let result = operator::command_with(
            &selected,
            &mut || {
                let at = calls;
                calls += 1;
                if at == cut {
                    Duration::MAX
                } else {
                    Duration::ZERO
                }
            },
            &mut out,
        );
        assert!(result.is_err(), "checkpoint {cut}");
        assert!(out.is_empty(), "checkpoint {cut}");
    }
    for limited in [
        exact.replace("\"output_bytes\":4194304", "\"output_bytes\":1"),
        exact.replace("\"journal_bytes\":268435456", "\"journal_bytes\":1"),
    ] {
        let mut out = Vec::new();
        assert!(invoke(&args(&a, &limited), &mut out).is_err());
        assert!(out.is_empty());
    }
    assert_eq!(before, (a.files(), b.files()));
}
