use super::*;
use fa_reference::strict_json::{self, Json, Limits};

const EXAMPLE: &[u8] = include_bytes!("../../../../examples/standing_oversight_dependency.json");

fn rows(source: &[u8]) -> Vec<Json> {
    replay(source)
        .unwrap()
        .lines()
        .map(|line| strict_json::parse(line.as_bytes(), Limits::default()).unwrap())
        .collect()
}

fn changes(rows: &[Json]) -> Vec<&Json> {
    rows.iter()
        .filter(|row| row.get("row").and_then(Json::as_str) == Some("finding"))
        .collect()
}

fn one_cut(query: &str, deltas: &str) -> String {
    format!(
        r#"{{"schema":"fa.standing-replay/1","projection":{{"source":1,"branch":2,"projection":3,"source_epoch":1}},"query":"{query}","width":2,"overflow":"refuse","cuts":[{{"sequence":1,"closed":true,"negative_domain_closed":true,"generations":{{"model":1,"codec":1,"monitor":1,"policy":1,"calibration":1}},"deltas":[{deltas}]}}]}}"#
    )
}

#[test]
fn sample_tracks_hidden_support_recovery_generation_and_exact_withdrawal() {
    let rows = rows(EXAMPLE);
    assert_eq!(
        rows[0].get("effect_authority").unwrap().as_bool(),
        Some(false)
    );
    let events = changes(&rows);
    let kinds: Vec<_> = events
        .iter()
        .map(|r| r.get("change").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        ["raised", "revised", "revalidated", "withdrawn", "raised"]
    );
    assert_eq!(
        events[0].get("precision").unwrap().as_str(),
        Some("coarsened")
    );
    assert_eq!(events[0].get("total_weight").unwrap().as_u64(), Some(5));
    assert_eq!(
        events[0].get("distinct_positive_atoms").unwrap().as_u64(),
        Some(2)
    );
    assert_eq!(events[1].get("precision").unwrap().as_str(), Some("exact"));
    let second = &events[1].get("supports").unwrap().as_array().unwrap()[0];
    assert_eq!(
        second.get("positive_ids").unwrap().as_array().unwrap()[0].as_u64(),
        Some(2)
    );
    assert_eq!(events[3].get("sequence").unwrap().as_u64(), Some(4));
    assert_eq!(
        events[3].get("evidence_sequence").unwrap().as_u64(),
        Some(3)
    );
    assert_eq!(events[4].get("total_weight").unwrap().as_u64(), Some(3));
    assert_eq!(
        rows.iter()
            .filter(|row| row.get("generation_rebuilt").and_then(Json::as_bool) == Some(true))
            .count(),
        1
    );
}

#[test]
fn remaining_registered_queries_use_typed_weights_and_guards() {
    let cases = [
        (
            "ungated_sink",
            r#"{"kind":"edge","id":9,"from":4,"to":5,"weight":2},{"kind":"edge","id":8,"from":5,"to":6,"weight":7}"#,
            4,
            6,
            14,
        ),
        (
            "invalidated_proposal",
            r#"{"kind":"held","id":9,"proposal":7,"key":8,"weight":3},{"kind":"invalidated","id":8,"key":8,"revision":9,"weight":2}"#,
            7,
            8,
            6,
        ),
        (
            "cohort_failure",
            r#"{"kind":"cohort_failure","id":20,"cohort":9,"failure":11,"weight":4}"#,
            9,
            11,
            4,
        ),
    ];
    for (query, deltas, subject, target, weight) in cases {
        let rows = rows(one_cut(query, deltas).as_bytes());
        let events = changes(&rows);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].get("subject").unwrap().as_u64(), Some(subject));
        assert_eq!(events[0].get("target").unwrap().as_u64(), Some(target));
        assert_eq!(
            events[0].get("total_weight").unwrap().as_u64(),
            Some(weight)
        );
    }
    let gates = r#"{"kind":"edge","id":9,"from":4,"to":5,"weight":2},{"kind":"edge","id":8,"from":5,"to":6,"weight":7},{"kind":"gate","id":1,"from":5,"to":6,"weight":1}"#;
    assert!(changes(&rows(one_cut("ungated_sink", gates).as_bytes())).is_empty());
}

#[test]
fn refuses_bad_final_cut_open_negation_and_ambiguous_records() {
    let example = std::str::from_utf8(EXAMPLE).unwrap();
    assert!(
        replay(
            example
                .replace("\"sequence\": 5", "\"sequence\": 6")
                .as_bytes()
        )
        .unwrap_err()
        .contains("IncompleteProductFrontier")
    );
    assert!(
        replay(
            example
                .replace("\"weight\": -1", "\"weight\": -2")
                .as_bytes()
        )
        .unwrap_err()
        .contains("LostRetraction")
    );
    assert!(
        replay(
            example
                .replace(
                    "\"negative_domain_closed\": true",
                    "\"negative_domain_closed\": false"
                )
                .as_bytes()
        )
        .unwrap_err()
        .contains("UnclosedNegativeDomain")
    );
    assert!(
        replay(example.replace("\"coarsen\"", "\"refuse\"").as_bytes())
            .unwrap_err()
            .contains("AntichainWidthExceeded")
    );
    let open = one_cut("invalidated_proposal", "").replace(
        "\"negative_domain_closed\":true",
        "\"negative_domain_closed\":false",
    );
    assert!(replay(open.as_bytes()).is_ok());
    assert!(
        replay(
            open.replace("\"closed\":true", "\"closed\":false")
                .as_bytes()
        )
        .is_err()
    );
    for delta in [
        r#"{"kind":"gate","id":1,"id":2,"from":1,"to":2,"weight":1}"#,
        r#"{"kind":"gate","id":1,"from":1,"to":2,"weight":1,"extra":0}"#,
        r#"{"kind":"edge","id":1,"from":1,"to":2,"weight":1.5}"#,
        r#"{"kind":"edge","id":1,"from":1,"to":2,"weight":9223372036854775808}"#,
        r#"{"kind":"edge","id":1,"from":1,"to":2,"weight":0}"#,
    ] {
        assert!(replay(one_cut("ungated_sink", delta).as_bytes()).is_err());
    }
}

#[test]
fn oversized_inputs_and_reports_do_not_return_partial_results() {
    assert!(replay(&vec![b' '; MAX_INPUT_BYTES + 1]).is_err());
    let mut out = Report("x".repeat(MAX_REPORT_BYTES - 1));
    assert!(out.write_str("yz").is_err());
    assert_eq!(out.0.len(), MAX_REPORT_BYTES - 1);
    assert!(out.write_str("y").is_ok());
    assert!(out.write_str("z").is_err());
}

#[test]
fn held_revision_excludes_earlier_and_equal_changes_at_the_command_boundary() {
    let deltas = r#"{"kind":"held_revision","id":1,"proposal":4,"key":7,"observed_revision":5,"weight":2},{"kind":"invalidated","id":2,"key":7,"revision":4,"weight":9223372036854775807},{"kind":"invalidated","id":3,"key":7,"revision":5,"weight":3},{"kind":"invalidated","id":4,"key":7,"revision":6,"weight":5}"#;
    let request = one_cut("invalidated_proposal", deltas);
    let rows = rows(request.as_bytes());
    let events = changes(&rows);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].get("total_weight").unwrap().as_u64(), Some(10));
    let supports = events[0].get("supports").unwrap().as_array().unwrap();
    assert_eq!(supports.len(), 1);
    let ids: Vec<_> = supports[0]
        .get("positive_ids")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_u64().unwrap())
        .collect();
    assert_eq!(ids, [1, 4]);
    assert!(replay(request.replace(",\"observed_revision\":5", "").as_bytes()).is_err());
}

#[test]
fn member_failure_records_need_two_different_helpers_for_the_same_failure() {
    let facts = r#"{"kind":"helper_failure","id":2,"cohort":5,"helper":20,"failure":8,"weight":4},{"kind":"helper_failure","id":1,"cohort":5,"helper":21,"failure":8,"weight":3}"#;
    let request = one_cut("cohort_failure", facts);
    let output = rows(request.as_bytes());
    let events = changes(&output);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].get("total_weight").unwrap().as_u64(), Some(12));
    let support = &events[0].get("supports").unwrap().as_array().unwrap()[0];
    let ids: Vec<_> = support
        .get("positive_ids")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|id| id.as_u64().unwrap())
        .collect();
    assert_eq!(ids, [1, 2]);
    assert!(
        changes(&rows(
            request.replace("\"helper\":21", "\"helper\":20").as_bytes()
        ))
        .is_empty()
    );
    assert!(replay(request.replace(",\"helper\":21", "").as_bytes()).is_err());
}

#[test]
fn named_route_replay_reports_original_hops_at_each_closed_cut() {
    let request = r#"{
      "schema":"fa.standing-route-replay/1","source":5,"sink":8,
      "projection":{"source":1,"branch":2,"projection":3,"source_epoch":4},
      "cuts":[
        {"sequence":1,"closed":true,"negative_domain_closed":true,
         "generations":{"model":1,"codec":1,"monitor":1,"policy":1,"calibration":1},
         "deltas":[
          {"id":70,"weight":1,"kind":"edge","from":5,"to":6},
          {"id":10,"weight":1,"kind":"edge","from":6,"to":7},
          {"id":40,"weight":1,"kind":"edge","from":7,"to":8}]},
        {"sequence":2,"closed":true,"negative_domain_closed":true,
         "generations":{"model":1,"codec":1,"monitor":1,"policy":2,"calibration":1},
         "deltas":[{"id":80,"weight":1,"kind":"gate","from":6,"to":7}]}
      ]}"#;
    let report = rows(request.as_bytes());
    assert_eq!(report.len(), 3);
    assert_eq!(
        report[0].get("effect_authority").unwrap().as_bool(),
        Some(false)
    );
    assert_eq!(report[1].get("state").unwrap().as_str(), Some("ungated"));
    let ids: Vec<_> = report[1]
        .get("path")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h.get("fact_id").unwrap().as_u64().unwrap())
        .collect();
    assert_eq!(ids, [70, 10, 40]);
    assert_eq!(report[2].get("state").unwrap().as_str(), Some("gated"));
    assert!(
        replay(
            request
                .replace(
                    r#""sequence":2,"closed":true"#,
                    r#""sequence":2,"closed":false"#
                )
                .as_bytes()
        )
        .is_err()
    );
    assert!(replay(request.replace(r#""sink":8"#, r#""sink":5"#).as_bytes()).is_err());
}
