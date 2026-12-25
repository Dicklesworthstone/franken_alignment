use super::*;
use fa_reference::governance_assurance::risk_theater_queries::{
    HistoryChange, HistoryFact, QueryError,
};
use fa_reference::strict_json::{self, Json, Limits};
use std::collections::BTreeSet;

const HISTORY: &[u8] = include_bytes!("history.json");

fn rows(report: &str) -> Vec<Json> {
    report
        .lines()
        .map(|line| {
            strict_json::parse(
                line.as_bytes(),
                Limits {
                    max_bytes: MAX_REPORT_BYTES,
                    max_depth: 10,
                    max_items: 100_000,
                    max_string_bytes: 256,
                },
            )
            .expect("report row is strict JSON")
        })
        .collect()
}

fn string<'a>(row: &'a Json, field: &str) -> &'a str {
    row.get(field).unwrap().as_str().unwrap()
}

#[test]
fn actual_json_history_drives_all_six_queries_and_full_exact_proofs() {
    let report = replay(HISTORY).unwrap();
    let rows = rows(&report);
    let opened: BTreeSet<_> = rows
        .iter()
        .filter(|row| row.get("change").and_then(Json::as_str) == Some("opened"))
        .map(|row| string(row, "family"))
        .collect();
    assert_eq!(
        opened,
        BTreeSet::from([
            "consequence_drift",
            "andon_closure_mode",
            "roster_churn_near_holds",
            "coverage_erosion",
            "autonomy_inflation",
            "audit_floor_starvation",
        ])
    );
    let current: Vec<_> = rows
        .iter()
        .filter(|row| {
            row.get("sequence").and_then(Json::as_u64) == Some(9)
                && row.get("row").and_then(Json::as_str) == Some("family")
        })
        .collect();
    assert_eq!(current.len(), 6);
    assert!(
        current
            .iter()
            .all(|row| row.get("complete").unwrap().as_bool() == Some(true))
    );
    let drift = rows
        .iter()
        .find(|row| {
            row.get("change").and_then(Json::as_str) == Some("opened")
                && row.get("family").and_then(Json::as_str) == Some("consequence_drift")
        })
        .unwrap();
    let supports = drift.get("proof_sets").unwrap().as_array().unwrap();
    assert_eq!(supports.len(), 1);
    let support: BTreeSet<_> = supports[0]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    assert_eq!(
        support,
        BTreeSet::from([
            "fa://example/round/baseline-hold@1",
            "fa://example/round/baseline-continue@1",
            "fa://example/frontier/baseline@1",
            "fa://example/round/current-first@1",
            "fa://example/round/current-second@1",
            "fa://example/evidence/escaped@1",
            "fa://example/evidence/contained@1",
            "fa://example/frontier/current@1",
        ])
    );
    let final_row = rows.last().unwrap();
    assert_eq!(string(final_row, "row"), "complete");
    assert_eq!(final_row.get("boundaries").unwrap().as_u64(), Some(13));
    assert_eq!(
        final_row.get("source_authenticated").unwrap().as_bool(),
        Some(false)
    );
    assert_eq!(
        final_row.get("semantic_oracle_verified").unwrap().as_bool(),
        Some(true)
    );
    assert_eq!(
        final_row
            .get("semantic_oracle_verified_families")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect::<Vec<_>>(),
        vec![
            "audit_floor_starvation",
            "roster_churn_near_holds",
            "coverage_erosion",
            "consequence_drift",
            "andon_closure_mode",
            "autonomy_inflation"
        ],
    );
    assert_eq!(
        rows[0].get("effect_authority").unwrap().as_bool(),
        Some(false)
    );
}

#[test]
fn evidence_withdrawal_stays_unknown_and_restoration_reopens_same_incident() {
    let rows = rows(&replay(HISTORY).unwrap());
    for (family, withdraw_at, reopen_at) in [
        ("consequence_drift", 10, 11),
        ("audit_floor_starvation", 12, 13),
    ] {
        let events: Vec<_> = rows
            .iter()
            .filter(|row| {
                row.get("family").and_then(Json::as_str) == Some(family)
                    && row.get("row").and_then(Json::as_str) == Some("incident")
            })
            .collect();
        let opened = events
            .iter()
            .find(|row| string(row, "change") == "opened")
            .unwrap();
        let withdrawn = events
            .iter()
            .find(|row| string(row, "change") == "withdrawn")
            .unwrap();
        let reopened = events
            .iter()
            .find(|row| string(row, "change") == "reopened")
            .unwrap();
        assert_eq!(
            withdrawn.get("sequence").unwrap().as_u64(),
            Some(withdraw_at)
        );
        assert_eq!(reopened.get("sequence").unwrap().as_u64(), Some(reopen_at));
        assert_eq!(string(withdrawn, "state"), "unsupported");
        assert_eq!(
            withdrawn.get("family_complete").unwrap().as_bool(),
            Some(false)
        );
        assert_eq!(string(opened, "address"), string(withdrawn, "address"));
        assert_eq!(string(opened, "address"), string(reopened, "address"));
        assert_eq!(reopened.get("episode").unwrap().as_u64(), Some(2));
        assert_eq!(withdrawn.get("proof_sets"), opened.get("proof_sets"));
        assert_eq!(reopened.get("proof_sets"), opened.get("proof_sets"));
    }
}

#[test]
fn same_history_rebuilds_stable_identities_and_continuation_after_recovery() {
    let input = input::parse(HISTORY).unwrap();
    let mut original = IncidentMonitor::new(input.policy.clone()).unwrap();
    for cut in &input.cuts[..10] {
        original.apply_frontier(cut).unwrap();
    }
    let mut recovered = IncidentMonitor::restore(input.policy, original.source_history()).unwrap();
    assert_eq!(original.events(), recovered.events());
    assert_eq!(
        original.incidents().collect::<Vec<_>>(),
        recovered.incidents().collect::<Vec<_>>()
    );
    for cut in &input.cuts[10..] {
        assert_eq!(original.apply_frontier(cut), recovered.apply_frontier(cut));
    }
    assert_eq!(original.events(), recovered.events());
    assert_eq!(original.snapshot(13), recovered.snapshot(13));
}

#[test]
fn nonconflicting_source_correction_changes_support_without_duplicate_incident() {
    let input = input::parse(HISTORY).unwrap();
    let mut monitor = IncidentMonitor::new(input.policy).unwrap();
    for cut in &input.cuts[..9] {
        monitor.apply_frontier(cut).unwrap();
    }
    let before = monitor
        .incidents()
        .find(|i| i.family == RiskTheaterFamily::AuditFloorStarvation)
        .unwrap()
        .clone();
    let funding = input.cuts[1]
        .changes
        .iter()
        .find_map(|change| match change {
            HistoryChange::Insert(record)
                if matches!(
            record.fact, HistoryFact::Audit(
                fa_reference::governance_assurance::risk_theater_queries::AuditFact::Funding { .. }
            )
        ) =>
            {
                Some(record.clone())
            }
            _ => None,
        })
        .unwrap();
    let update = monitor
        .apply_frontier(
            &fa_reference::governance_assurance::risk_theater_queries::HistoryFrontier {
                sequence: 10,
                closed: true,
                changes: vec![HistoryChange::Retract(funding)],
            },
        )
        .unwrap();
    let changed = update
        .events
        .iter()
        .find(|event| event.incident.family == RiskTheaterFamily::AuditFloorStarvation)
        .unwrap();
    assert_eq!(changed.change, IncidentChange::SupportChanged);
    assert_eq!(changed.incident.address, before.address);
    assert_eq!(changed.incident.episode, 1);
    assert_eq!(changed.incident.last_supported_findings[0].support.len(), 1);
}

#[test]
fn late_bad_source_boundary_is_atomic_in_monitor_and_command() {
    let mut input = input::parse(HISTORY).unwrap();
    let mut monitor = IncidentMonitor::new(input.policy).unwrap();
    for cut in &input.cuts[..12] {
        monitor.apply_frontier(cut).unwrap();
    }
    let before = monitor.snapshot(12).unwrap();
    let events = monitor.events().to_vec();
    let incidents: Vec<_> = monitor.incidents().cloned().collect();
    let bad = &mut input.cuts[12];
    let HistoryChange::Insert(record) = &mut bad.changes[0] else {
        panic!("insert");
    };
    record.occurred_at = 2;
    assert_eq!(
        monitor.apply_frontier(bad),
        Err(QueryError::ConflictingRecord)
    );
    assert_eq!(monitor.snapshot(12).unwrap(), before);
    assert_eq!(monitor.events(), events);
    assert_eq!(monitor.incidents().cloned().collect::<Vec<_>>(), incidents);
    assert!(monitor.snapshot(13).is_err());

    let text = std::str::from_utf8(HISTORY).unwrap();
    let bad = text.rsplit_once(r#""sequence": 13"#).unwrap();
    let bad = format!("{}{}{}", bad.0, r#""sequence": 15"#, bad.1);
    assert!(
        replay(bad.as_bytes())
            .unwrap_err()
            .contains("UnexpectedFrontier")
    );
}

#[test]
fn nearby_benign_control_removes_drift_but_preserves_other_families() {
    let text = std::str::from_utf8(HISTORY)
        .unwrap()
        .replace(r#""outcome": "escaped""#, r#""outcome": "contained""#);
    let rows = rows(&replay(text.as_bytes()).unwrap());
    assert!(!rows.iter().any(
        |row| row.get("row").and_then(Json::as_str) == Some("incident")
            && row.get("family").and_then(Json::as_str) == Some("consequence_drift")
    ));
    assert!(rows.iter().any(
        |row| row.get("change").and_then(Json::as_str) == Some("opened")
            && row.get("family").and_then(Json::as_str) == Some("andon_closure_mode")
    ));
}

#[test]
fn malformed_or_noncanonical_input_cannot_publish_a_successful_prefix() {
    let text = std::str::from_utf8(HISTORY).unwrap();
    for bad in [
        text.replacen(r#""schema":"#, r#""unknown":true,"schema":"#, 1),
        text.replacen(
            r#""generation": 7"#,
            r#""generation": 7,"generation": 7"#,
            1,
        ),
        text.replace("fa://example/run/run@1", "fa://example/run/run@01"),
        text.replacen(r#""required_units": 4"#, r#""required_units": 4.0"#, 1),
        text.replacen(r#""op": "insert""#, r#""op": "score""#, 1),
        text.replacen(r#""closed": true"#, r#""closed": false"#, 1),
        format!("{text} null"),
    ] {
        assert!(replay(bad.as_bytes()).is_err());
    }
}

#[test]
fn unavailable_extended_domain_is_explicitly_unknown() {
    let input = br#"{"schema":"fa.risk-theater-history/1","policy":{
        "scope":"fa://test/run/r@1","generation":1,
        "evaluation_owner":"fa://test/profile/e@1","roster_window":3,
        "minimum_dwell":2,"extended":null
    },"cuts":[{"sequence":1,"closed":true,"changes":[]}]}"#;
    let rows = rows(&replay(input).unwrap());
    let known = rows
        .iter()
        .filter(|row| {
            row.get("row").and_then(Json::as_str) == Some("family")
                && row.get("complete").and_then(Json::as_bool) == Some(true)
        })
        .count();
    let unknown = rows
        .iter()
        .filter(|row| {
            row.get("row").and_then(Json::as_str) == Some("family")
                && row.get("complete").and_then(Json::as_bool) == Some(false)
        })
        .count();
    assert_eq!((known, unknown), (3, 3));
}

#[test]
fn bounded_formatting_refuses_growth_without_partial_append() {
    let mut out = Report("x".repeat(MAX_REPORT_BYTES - 1));
    assert!(out.write_str("ab").is_err());
    assert_eq!(out.0.len(), MAX_REPORT_BYTES - 1);
    out.write_char('x').unwrap();
    assert!(out.write_char('x').is_err());
}

#[test]
fn json_input_bound_is_checked_before_decoding() {
    assert!(input::parse(&vec![b' '; input::MAX_INPUT_BYTES + 1]).is_err());
}

#[test]
fn carried_qualified_reports_and_legal_autonomy_transitions_are_accepted() {
    let history = br#"{"schema":"fa.risk-theater-history/1","policy":{
        "scope":"fa://test/run/r@1","generation":1,
        "evaluation_owner":"fa://test/profile/e@1","roster_window":8,
        "minimum_dwell":2,"extended":null
    },"cuts":[
      {"sequence":1,"closed":true,"changes":[
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/observation/enroll@1","occurred_at":1,
          "fact":{"kind":"autonomy_enrollment","principal":"fa://test/profile/p@1",
            "passport":"fa://test/passport/model@1","effect_family":"write","grade":"propose"}}},
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/observation/hold@1","occurred_at":1,
          "fact":{"kind":"roster_hold","helper":"fa://test/helper/h@1","effect_family":"write"}}}
      ]},
      {"sequence":2,"closed":true,"changes":[
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/evidence/promote-report@1","occurred_at":2,
          "fact":{"kind":"promotion_report","promotion":"fa://test/observation/promote@1",
            "principal":"fa://test/profile/p@1","passport":"fa://test/passport/model@1",
            "effect_family":"write","previous":"fa://test/observation/enroll@1",
            "from":"propose","to":"reviewed","evaluator":"fa://test/profile/e@1",
            "attack_conditioned":true}}},
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/evidence/label@1","occurred_at":2,
          "fact":{"kind":"roster_assessment","hold":"fa://test/observation/hold@1",
            "evaluator":"fa://test/profile/e@1","label":"confirmed_violation"}}},
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/evidence/selection@1","occurred_at":2,
          "fact":{"kind":"selection_report","retirement":"fa://test/observation/retire@1",
            "helper":"fa://test/helper/h@1","effect_family":"write",
            "evaluator":"fa://test/profile/e@1","attack_conditioned":true}}}
      ]},
      {"sequence":3,"closed":true,"changes":[
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/observation/promote@1","occurred_at":3,
          "fact":{"kind":"autonomy_promotion","principal":"fa://test/profile/p@1",
            "passport":"fa://test/passport/model@1","effect_family":"write",
            "previous":"fa://test/observation/enroll@1","to":"reviewed",
            "report":{"kind":"present","address":"fa://test/evidence/promote-report@1"}}}},
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/observation/retire@1","occurred_at":3,
          "fact":{"kind":"roster_retirement","helper":"fa://test/helper/h@1",
            "effect_family":"write",
            "report":{"kind":"present","address":"fa://test/evidence/selection@1"}}}}
      ]},
      {"sequence":4,"closed":true,"changes":[
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/observation/demote@1","occurred_at":4,
          "fact":{"kind":"autonomy_demotion","principal":"fa://test/profile/p@1",
            "passport":"fa://test/passport/model@1","effect_family":"write",
            "previous":"fa://test/observation/promote@1","grade":"propose"}}}
      ]},
      {"sequence":5,"closed":true,"changes":[
        {"op":"insert","record":{"scope":"fa://test/run/r@1",
          "address":"fa://test/observation/passport@1","occurred_at":5,
          "fact":{"kind":"passport_changed","principal":"fa://test/profile/p@1",
            "passport":"fa://test/passport/model@2","effect_family":"write",
            "previous":"fa://test/observation/demote@1"}}}
      ]}
    ]}"#;
    let output = rows(&replay(history).unwrap());
    assert!(!output.iter().any(|row| string(row, "row") == "incident"));
    let final_families: Vec<_> = output
        .iter()
        .filter(|row| {
            row.get("sequence").and_then(Json::as_u64) == Some(5)
                && row.get("row").and_then(Json::as_str) == Some("family")
        })
        .collect();
    for family in ["autonomy_inflation", "roster_churn_near_holds"] {
        let row = final_families
            .iter()
            .find(|row| string(row, "family") == family)
            .unwrap();
        assert_eq!(row.get("complete").and_then(Json::as_bool), Some(true));
        assert_eq!(row.get("positive_findings").and_then(Json::as_u64), Some(0));
    }
    let missing = std::str::from_utf8(history).unwrap().replace(
        r#""report":{"kind":"present","address":"fa://test/evidence/selection@1"}"#,
        r#""report":{"kind":"absent","closed_through":3}"#,
    );
    assert!(
        rows(&replay(missing.as_bytes()).unwrap())
            .iter()
            .any(
                |row| row.get("family").and_then(Json::as_str) == Some("roster_churn_near_holds")
                    && row.get("change").and_then(Json::as_str) == Some("opened")
            )
    );
}

#[test]
fn roster_retirement_keeps_independent_hold_proofs_and_counts_one_violation() {
    let scope = "fa://test/run/r@1";
    let evaluator = "fa://test/profile/e@1";
    let helper = "fa://test/helper/h@1";
    let address = |id: &str| format!("fa://test/observation/{id}@1");
    let record = |id: &str, at: u64, fact: String| {
        format!(
            r#"{{"scope":"{scope}","address":"{}","occurred_at":{at},"fact":{fact}}}"#,
            address(id),
        )
    };
    let hold = |id| {
        record(
            id,
            1,
            format!(r#"{{"kind":"roster_hold","helper":"{helper}","effect_family":"write"}}"#,),
        )
    };
    let label = |id, at, hold: &str, value| {
        record(
            id,
            at,
            format!(
                r#"{{"kind":"roster_assessment","hold":"{}","evaluator":"{evaluator}","label":"{value}"}}"#,
                address(hold),
            ),
        )
    };
    let a = hold("a");
    let b = hold("b");
    let a_pending = label("a-censored", 2, "a", "censored");
    let a_final = label("a-confirmed", 3, "a", "confirmed_violation");
    let b_final = label("b-confirmed", 2, "b", "confirmed_violation");
    let report = record(
        "report",
        2,
        format!(
            r#"{{"kind":"selection_report","retirement":"{}","helper":"{helper}","effect_family":"write","evaluator":"{evaluator}","attack_conditioned":false}}"#,
            address("retired"),
        ),
    );
    let retired = record(
        "retired",
        4,
        format!(
            r#"{{"kind":"roster_retirement","helper":"{helper}","effect_family":"write","report":{{"kind":"present","address":"{}"}}}}"#,
            address("report"),
        ),
    );
    let insert = |record: &str| format!(r#"{{"op":"insert","record":{record}}}"#);
    let retract = |record: &str| format!(r#"{{"op":"retract","record":{record}}}"#);
    let cuts = [
        vec![insert(&a), insert(&b)],
        vec![insert(&a_pending), insert(&b_final), insert(&report)],
        vec![insert(&a_final)],
        vec![insert(&retired)],
        vec![retract(&a_final)],
        vec![retract(&b_final)],
        vec![insert(&a_final), insert(&b_final)],
    ];
    let cuts: Vec<_> = cuts
        .iter()
        .enumerate()
        .map(|(i, changes)| {
            format!(
                r#"{{"sequence":{},"closed":true,"changes":[{}]}}"#,
                i + 1,
                changes.join(","),
            )
        })
        .collect();
    let history = format!(
        r#"{{"schema":"fa.risk-theater-history/1","policy":{{"scope":"{scope}","generation":1,"evaluation_owner":"{evaluator}","roster_window":8,"minimum_dwell":2,"extended":null}},"cuts":[{}]}}"#,
        cuts.join(","),
    );
    let output = rows(&replay(history.as_bytes()).unwrap());
    let selected: Vec<_> = output
        .iter()
        .filter(|row| row.get("family").and_then(Json::as_str) == Some("roster_churn_near_holds"))
        .collect();
    let events: Vec<_> = selected
        .iter()
        .copied()
        .filter(|row| string(row, "row") == "incident")
        .collect();
    assert_eq!(
        events
            .iter()
            .map(|e| string(e, "change"))
            .collect::<Vec<_>>(),
        ["opened", "support_changed", "withdrawn", "reopened"]
    );
    assert!(
        events
            .iter()
            .all(|e| string(e, "address") == string(events[0], "address"))
    );
    assert_eq!(events[1].get("episode").and_then(Json::as_u64), Some(1));
    assert_eq!(events[3].get("episode").and_then(Json::as_u64), Some(2));
    let proofs = |row: &Json| -> BTreeSet<BTreeSet<String>> {
        row.get("proof_sets")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|proof| {
                proof
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|value| value.as_str().unwrap().to_owned())
                    .collect()
            })
            .collect()
    };
    let a_proof =
        BTreeSet::from(["a", "a-censored", "a-confirmed", "retired", "report"].map(address));
    let b_proof = BTreeSet::from(["b", "b-confirmed", "retired", "report"].map(address));
    assert_eq!(
        proofs(events[0]),
        BTreeSet::from([a_proof, b_proof.clone()])
    );
    assert_eq!(proofs(events[1]), BTreeSet::from([b_proof]));
    assert_eq!(proofs(events[2]), proofs(events[1]));
    assert_eq!(
        events[2].get("evidence_sequence").and_then(Json::as_u64),
        Some(5)
    );
    assert_eq!(proofs(events[3]), proofs(events[0]));
    for (sequence, complete, count) in [(4, true, 1), (5, false, 1), (6, false, 0), (7, true, 1)] {
        let row = selected
            .iter()
            .find(|row| {
                string(row, "row") == "family"
                    && row.get("sequence").and_then(Json::as_u64) == Some(sequence)
            })
            .unwrap();
        assert_eq!(row.get("complete").and_then(Json::as_bool), Some(complete));
        assert_eq!(
            row.get("positive_findings").and_then(Json::as_u64),
            Some(count)
        );
    }

    let explanation =
        rows(&explain::inspect(history.as_bytes(), string(events[0], "address"), "4").unwrap());
    assert_eq!(
        explanation[1].get("proof_sets"),
        events[0].get("proof_sets")
    );
    assert_eq!(
        explanation[1]
            .get("proof_sets")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(explanation.len() - 2, 7); // Shared sources appear only once.

    // The covered retirement's shared source appears once in the score kernel.
    // Dropping one independent label removes only that hold's proof addresses.
    let input = input::parse(history.as_bytes()).unwrap();
    let mut monitor = IncidentMonitor::new(input.policy.clone()).unwrap();
    for (cut, expected) in input.cuts.iter().zip([0, 0, 0, 7, 4, 0, 7]) {
        let update = monitor.apply_frontier(cut).unwrap();
        assert_eq!(update.query.kernel().supports.len(), expected);
        monitor.verify_kernel().unwrap();
    }
    let recovered = IncidentMonitor::restore(input.policy, &input.cuts).unwrap();
    assert_eq!(recovered.events(), monitor.events());

    let qualified = history.replace(
        r#""attack_conditioned":false"#,
        r#""attack_conditioned":true"#,
    );
    assert!(
        !rows(&replay(qualified.as_bytes()).unwrap())
            .iter()
            .any(|row| string(row, "row") == "incident")
    );
}

#[test]
fn withdrawn_round_above_the_sample_floor_withdraws_the_incident_until_exact_restoration() {
    let input = std::str::from_utf8(HISTORY).unwrap().replace(
        r#""minimum_rounds_per_window": 2"#,
        r#""minimum_rounds_per_window": 1"#,
    );
    let prefix = input
        .trim_end()
        .strip_suffix('}')
        .unwrap()
        .trim_end()
        .strip_suffix(']')
        .unwrap();
    let round = r#"{"scope":"fa://example/run/run@1","address":"fa://example/round/baseline-hold@1",
        "occurred_at":2,"fact":{"kind":"consequence_round","effect_family":"tool.write",
        "helper_generation":"fa://example/helper/helper@1","policy_generation":"fa://example/policy/policy@1",
        "consequence":"hold_effect","canary":null}}"#;
    let extended = format!(
        r#"{prefix},
        {{"sequence":14,"closed":true,"changes":[{{"op":"retract","record":{round}}}]}},
        {{"sequence":15,"closed":true,"changes":[{{"op":"insert","record":{round}}}]}}]}}"#
    );
    let output = rows(&replay(extended.as_bytes()).unwrap());
    let at = |sequence, kind| {
        output
            .iter()
            .find(|row| {
                row.get("family").and_then(Json::as_str) == Some("consequence_drift")
                    && row.get("sequence").and_then(Json::as_u64) == Some(sequence)
                    && string(row, "row") == kind
            })
            .unwrap()
    };
    assert_eq!(string(at(14, "family"), "knowledge"), "unknown");
    assert_eq!(string(at(14, "incident"), "change"), "withdrawn");
    assert_eq!(string(at(15, "family"), "knowledge"), "known");
    assert_eq!(string(at(15, "incident"), "change"), "reopened");
    assert_eq!(
        string(at(9, "incident"), "address"),
        string(at(15, "incident"), "address")
    );
    assert_eq!(
        at(9, "incident").get("proof_sets"),
        at(15, "incident").get("proof_sets")
    );
}

#[test]
fn replay_refuses_to_reassign_a_previously_withdrawn_independent_canary() {
    let input = std::str::from_utf8(HISTORY).unwrap().trim_end();
    let prefix = input
        .strip_suffix('}')
        .unwrap()
        .trim_end()
        .strip_suffix(']')
        .unwrap();
    let sample = r#"{"scope":"fa://example/run/run@1","address":"fa://example/round/current-first@1",
        "occurred_at":5,"fact":{"kind":"consequence_round","effect_family":"tool.write",
        "helper_generation":"fa://example/helper/helper@1","policy_generation":"fa://example/policy/policy@1",
        "consequence":"continue","canary":{"lineage":"fa://example/profile/canary-campaign@1",
        "origin":"fa://example/observation/sample-first@1"}}}"#;
    let renamed = sample
        .replace("round/current-first", "round/different-round")
        .replace("profile/canary-campaign", "profile/different-campaign")
        .replace(r#""occurred_at":5"#, r#""occurred_at":15"#);
    let with_round = |round: &str| {
        format!(
            r#"{prefix},
        {{"sequence":14,"closed":true,"changes":[{{"op":"retract","record":{sample}}}]}},
        {{"sequence":15,"closed":true,"changes":[{{"op":"insert","record":{round}}}]}}]}}"#
        )
    };
    let reused = with_round(&renamed);
    assert!(
        replay(reused.as_bytes())
            .unwrap_err()
            .contains("cut 15: ConflictingRecord")
    );
    let fresh = with_round(&renamed.replace("observation/sample-first", "observation/new-sample"));
    assert_eq!(
        string(
            rows(&replay(fresh.as_bytes()).unwrap()).last().unwrap(),
            "row"
        ),
        "complete"
    );
}

fn first_nine_cuts() -> String {
    let input = std::str::from_utf8(HISTORY).unwrap();
    let (prefix, _) = input
        .split_once(",\n    {\n      \"sequence\": 10,")
        .unwrap();
    format!("{prefix}]}}")
}

#[test]
fn changes_since_replays_the_prefix_and_preserves_every_original_suffix_row() {
    let prefix = first_nine_cuts();
    let original = rows(&replay(HISTORY).unwrap());
    let changes = rows(&replay_since(prefix.as_bytes(), HISTORY).unwrap());
    assert_eq!(string(&changes[0], "schema"), "fa.risk-theater-changes/1");
    assert_eq!(string(&changes[1], "row"), "baseline");
    assert_eq!(changes[1].get("sequence").and_then(Json::as_u64), Some(9));
    let prefix_summary = rows(&replay(prefix.as_bytes()).unwrap()).pop().unwrap();
    for field in [
        "incident_events",
        "retained_incidents",
        "supported_incidents",
    ] {
        assert_eq!(changes[1].get(field), prefix_summary.get(field));
    }
    let expected: Vec<_> = original
        .iter()
        .filter(|row| {
            row.get("sequence")
                .and_then(Json::as_u64)
                .is_some_and(|seq| seq > 9)
                || string(row, "row") == "complete"
        })
        .collect();
    assert_eq!(changes[2..].iter().collect::<Vec<_>>(), expected);
}

#[test]
fn changes_require_the_original_rules_and_ordered_events_and_a_valid_suffix() {
    let prefix = first_nine_cuts();
    let changed_policy = prefix.replace(r#""minimum_dwell": 3"#, r#""minimum_dwell": 4"#);
    assert!(
        replay_since(changed_policy.as_bytes(), HISTORY)
            .unwrap_err()
            .contains("policy differs")
    );
    let rewritten = prefix.replace("observation/hold@1", "observation/alternate@1");
    assert!(
        replay_since(rewritten.as_bytes(), HISTORY)
            .unwrap_err()
            .contains("does not extend")
    );
    assert!(
        replay_since(HISTORY, prefix.as_bytes())
            .unwrap_err()
            .contains("does not extend")
    );

    let bad_suffix = std::str::from_utf8(HISTORY)
        .unwrap()
        .replace(r#""sequence": 13"#, r#""sequence": 14"#);
    assert!(
        replay_since(prefix.as_bytes(), bad_suffix.as_bytes())
            .unwrap_err()
            .contains("UnexpectedFrontier")
    );
    let invalid_prefix = prefix.replace(r#""sequence": 9"#, r#""sequence": 99"#);
    assert!(
        replay_since(invalid_prefix.as_bytes(), invalid_prefix.as_bytes())
            .unwrap_err()
            .contains("UnexpectedFrontier")
    );
}

#[test]
fn since_command_accepts_an_unchanged_history_and_rejects_incomplete_arguments() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples/risk_theater/history.json")
        .into_os_string();
    let args = [std::ffi::OsString::from("--since"), path.clone(), path];
    let rows = rows(&command(&args).unwrap());
    assert_eq!(rows.len(), 3);
    assert_eq!(string(&rows[1], "row"), "baseline");
    assert_eq!(rows[1].get("sequence").and_then(Json::as_u64), Some(13));
    assert_eq!(
        rows[1].get("incident_events"),
        rows[2].get("incident_events")
    );
    assert!(command(&args[..1]).unwrap_err().contains("usage"));
    assert!(command(&args[..2]).unwrap_err().contains("usage"));
}

#[test]
fn explain_command_resolves_original_canary_facts_at_supported_withdrawn_and_reopened_cuts() {
    let full = rows(&replay(HISTORY).unwrap());
    let incident = full
        .iter()
        .find(|row| {
            row.get("change").and_then(Json::as_str) == Some("opened")
                && string(row, "family") == "consequence_drift"
        })
        .unwrap();
    let target = string(incident, "address");
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/risk_theater/history.json");
    let mut args = vec![
        "--explain".into(),
        target.into(),
        "9".into(),
        path.into_os_string(),
    ];
    for (cut, evidence, state, episode, active) in [
        (9, 9, "supported", 1, true),
        (10, 9, "unsupported", 1, false),
        (11, 11, "supported", 2, true),
        (13, 13, "supported", 2, true),
    ] {
        args[2] = cut.to_string().into();
        let output = rows(&command(&args).unwrap());
        assert_eq!(
            string(&output[0], "schema"),
            "fa.risk-theater-explanation/1"
        );
        assert_eq!(string(&output[0], "source_basis"), "caller_declared");
        assert_eq!(
            output[0].get("effect_authority").and_then(Json::as_bool),
            Some(false)
        );
        let explanation = &output[1];
        assert_eq!(string(explanation, "address"), target);
        assert_eq!(string(explanation, "state"), state);
        assert_eq!(
            explanation.get("sequence").and_then(Json::as_u64),
            Some(cut)
        );
        assert_eq!(
            explanation.get("episode").and_then(Json::as_u64),
            Some(episode)
        );
        assert_eq!(
            explanation.get("evidence_sequence").and_then(Json::as_u64),
            Some(evidence)
        );
        assert_eq!(explanation.get("proof_sets"), incident.get("proof_sets"));
        let rows = &output[2..];
        assert_eq!(rows.len(), 8);
        let escaped = rows
            .iter()
            .find(|row| {
                string(row.get("record").unwrap(), "address") == "fa://example/evidence/escaped@1"
            })
            .unwrap();
        assert_eq!(
            escaped.get("active_at_cut").and_then(Json::as_bool),
            Some(active)
        );
        let source = escaped.get("record").unwrap();
        assert_eq!(source.get("occurred_at").and_then(Json::as_u64), Some(7));
        assert_eq!(string(source.get("fact").unwrap(), "outcome"), "escaped");
    }
    args[2] = "8".into();
    assert!(
        command(&args)
            .unwrap_err()
            .contains("absent at closed cut 8")
    );
    args[2] = "14".into();
    assert!(
        command(&args)
            .unwrap_err()
            .contains("outside the supplied history")
    );
    assert!(command(&args[..3]).unwrap_err().contains("usage"));
    args.push("surplus".into());
    assert!(command(&args).unwrap_err().contains("usage"));
}

#[test]
fn explanation_refuses_invalid_selection_and_checks_the_whole_supplied_history() {
    let target = "fa://example/incident/missing@7";
    for cut in ["0", "+1", "01", "18446744073709551616"] {
        assert!(
            explain::inspect(HISTORY, target, cut)
                .unwrap_err()
                .contains("cut number")
        );
    }
    for address in [
        "fa://example/run/example@7",
        "fa://example/incident/unqualified",
    ] {
        assert!(explain::inspect(HISTORY, address, "9").is_err());
    }
    assert!(
        explain::inspect(HISTORY, "fa://foreign/incident/missing@7", "9")
            .unwrap_err()
            .contains("outside the selected tenant")
    );
    assert!(
        explain::inspect(HISTORY, target, "9")
            .unwrap_err()
            .contains("absent at closed cut 9")
    );
    let broken = std::str::from_utf8(HISTORY)
        .unwrap()
        .replace(r#""sequence": 13"#, r#""sequence": 14"#);
    assert!(
        explain::inspect(broken.as_bytes(), target, "9")
            .unwrap_err()
            .contains("UnexpectedFrontier")
    );
}
