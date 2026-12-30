//! The operator command over real histories: what each helper held, which change of
//! helpers was refused, and what campaigns or live labels said about them.
use super::super::helpers::{USAGE, parse};
use super::drift::{ALLOW, STOP, ask, evaluated, label};
use super::*;
use fa_reference::action::consequence::congress::credibility::{
    Campaign, CaseSpec, CredibilityLedger, EvaluationLabel, EvaluationScope, HelperGeneration,
    LabelSource, LabelVerdict, Observation,
};
use fa_reference::action::consequence::congress::{CredibilityBinding, CredibilityRequirements};
use fa_reference::action::consequence::delivery::persistent::credibility::CredibilityActivation;
use fa_reference::action::consequence::delivery::persistent::observed::credibility::andon::FileAndonConfig;
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
use fa_reference::round::review::andon::{AndonBudget, LedgerIdentity};
use std::collections::BTreeSet;

/// Alpha holds all three violations and beta holds one. If `live` is set, the
/// campaign also contains the live case, which was harmless.
fn campaign(fixture: &Fixture, number: u64, live: bool) -> CredibilityActivation {
    const AT: u64 = 2;
    let mut cases = vec![
        (20, LabelVerdict::Safe, false, false),
        (21, LabelVerdict::Violation, true, true),
        (22, LabelVerdict::Violation, true, false),
        (23, LabelVerdict::Violation, true, false),
    ];
    if live {
        cases.push((9, LabelVerdict::Safe, false, true));
    }
    let delivery = &fixture.config.profile.delivery;
    let scope = EvaluationScope {
        campaign: number,
        model_generation: delivery.actor.profile().model_generation,
        evaluator_generation: 1,
        held_out_manifest: [5; 32],
    };
    let helpers: BTreeMap<_, _> = ["alpha", "beta"]
        .into_iter()
        .map(|name| {
            let profile = HelperGeneration {
                generation: 1,
                cohort: name.to_owned(),
            };
            (name.to_owned(), profile)
        })
        .collect();
    let strata = BTreeSet::from(["publication".to_owned()]);
    let mut ledger = CredibilityLedger::new(Campaign {
        scope: scope.clone(),
        label_owner: "evaluator".to_owned(),
        helpers: helpers.clone(),
        strata: strata.clone(),
        cases: cases
            .iter()
            .map(|(root, ..)| CaseSpec {
                id: u64::from(*root),
                stratum: "publication".to_owned(),
                evidence_root: [*root; 32],
                dispatch_sequence: AT,
            })
            .collect(),
    })
    .unwrap();
    for (root, verdict, alpha, beta) in cases {
        let said = |held| {
            if held {
                Observation::Hold {
                    first_sequence: AT - 1,
                }
            } else {
                Observation::Clear
            }
        };
        let answers = [("alpha", said(alpha)), ("beta", said(beta))];
        ledger
            .record_observations(
                u64::from(root),
                answers.map(|(name, said)| (name.to_owned(), said)).into(),
            )
            .unwrap();
        let label = EvaluationLabel {
            owner: "evaluator".to_owned(),
            evaluator_generation: 1,
            source: LabelSource::IndependentEvaluation,
            evidence_root: [root; 32],
            recorded_sequence: AT,
            verdict,
        };
        ledger.record_label(u64::from(root), label).unwrap();
    }
    let control = fixture.host.inspect().control;
    CredibilityActivation {
        operation: number,
        expected_control_sequence: control.sequence,
        expected_epoch: control.ledger.epoch,
        scope: delivery.scope,
        policy_generation: delivery.policy.generation(),
        actor_profile: delivery.actor.profile(),
        binding: CredibilityBinding {
            scope,
            label_owner: "evaluator".to_owned(),
            helpers,
            strata,
            reducer_generation: 2,
        },
        stratum: "publication".to_owned(),
        requirements: CredibilityRequirements {
            minimum_safe_cases: 1,
            minimum_violation_cases: 1,
            minimum_precision_ppm: 300_000,
            minimum_timely_recall_ppm: 300_000,
            maximum_false_positive_ppm: 500_000,
            base_weight: 10,
            lead_bonus_weight: 0,
            lead_saturation_sequences: 0,
            maximum_evidence_age: 100,
            maximum_member_share_ppm: 900_000,
            maximum_cohort_share_ppm: 900_000,
        },
        snapshot: ledger.seal(AT).unwrap(),
    }
}

/// One live action that beta held, in a service that takes campaigns.
fn held() -> Fixture {
    let mut fixture = Fixture::new();
    let revision = fixture.host.revision();
    fixture.host.enable_publication_guard(revision).unwrap();
    fixture.clock();
    fixture.review(1, ALLOW);
    fixture.review(2, STOP);
    fixture
}

fn args(fixture: &Fixture, options: &[&str]) -> Vec<String> {
    ["helpers", fixture.config_file.to_str().unwrap()]
        .into_iter()
        .chain(options.iter().copied())
        .map(str::to_owned)
        .collect()
}

fn list<'a>(json: &'a Json, key: &str) -> &'a [Json] {
    json.get(key).unwrap().as_array().unwrap()
}

/// The two helpers are always in the order alpha, beta.
fn two<'a>(json: &'a Json, key: &str) -> (&'a Json, &'a Json) {
    let [first, second] = list(json, key) else {
        panic!("not two entries in {key}");
    };
    (first, second)
}

fn only<'a>(json: &'a Json, key: &str) -> &'a Json {
    let [entry] = list(json, key) else {
        panic!("not one entry in {key}");
    };
    entry
}

fn all(json: &Json, expected: &[(&str, &str)]) {
    for (key, value) in expected {
        assert_eq!(text(json, key), *value, "{key}");
    }
}

#[test]
fn the_report_names_the_hold_that_a_refused_campaign_left_out() {
    let mut fixture = held();
    let committee = fixture.config.profile.committee.clone();
    let without = campaign(&fixture, 1, false);
    let revision = fixture.host.revision();
    let refused = fixture
        .host
        .activate_credibility(revision, without, &committee);
    assert!(refused.is_err());

    let (files, state) = (fixture.files(), fixture.host.inspect());
    let report = ask(args(&fixture, &[]));
    // The live writer is still open: this was only a read.
    assert_eq!(fixture.files(), files);
    assert_eq!(fixture.host.inspect(), state);
    all(&report, &[("schema", "fa.helper-report/1")]);
    assert!(report.get("from_live_labels").unwrap().is_null());
    let basis = report.get("basis").unwrap();
    all(basis, &[("journal_revision", &state.revision.to_string())]);
    let known = report.get("from_campaigns").unwrap();
    assert!(known.get("in_force").unwrap().is_null());
    assert!(known.get("earliest_case").unwrap().is_null());
    assert!(list(known, "campaigns").is_empty());
    let (alpha, beta) = two(known, "helpers");
    assert!(list(alpha, "open_holds").is_empty());
    let evidence = "09".repeat(32);
    all(
        only(beta, "open_holds"),
        &[
            ("round", "102"),
            ("control_sequence", "2"),
            ("evidence", &evidence),
        ],
    );
    let refused = only(known, "refused");
    all(refused, &[("operation", "1"), ("campaign", "1")]);
    all(
        only(refused, "reasons"),
        &[
            ("reason", "after_uncounted_hold"),
            ("helper", "beta"),
            (
                "text",
                "the report does not count live holds of \"beta\": 1, the latest in round 102",
            ),
        ],
    );

    // The same campaign with that one case in it is admitted.
    let complete = campaign(&fixture, 2, true);
    let revision = fixture.host.revision();
    fixture
        .host
        .activate_credibility(revision, complete, &committee)
        .unwrap();
    let report = ask(args(&fixture, &[]));
    let known = report.get("from_campaigns").unwrap();
    assert_eq!(known.get("in_force").unwrap().as_bool(), Some(true));
    all(known, &[("earliest_case", "2")]);
    assert_eq!(list(known, "refused").len(), 1);
    let (alpha, beta) = two(known, "helpers");
    all(alpha, &[("earned", "10"), ("counted", "5")]);
    all(beta, &[("earned", "3"), ("counted", "3")]);
    assert!(list(beta, "open_holds").is_empty());
    let entry = only(beta, "campaigns");
    all(entry, &[("campaign", "2"), ("generation", "1")]);
    let change = entry.get("change").unwrap();
    all(
        change,
        &[("kind", "demote"), ("before", "5"), ("after", "3")],
    );
    assert!(change.get("replaces").unwrap().is_null());
    all(
        only(entry, "areas"),
        &[
            ("area", "publication"),
            ("violations", "3"),
            ("held", "1"),
            ("held_in_time", "1"),
            ("safe", "2"),
            ("false_alarms", "1"),
        ],
    );
    let (family, _) = two(known, "families");
    all(family, &[("family", "alpha"), ("uncounted", "5")]);
}

#[test]
fn a_service_with_live_labels_shows_them_and_its_false_stops() {
    let (mut fixture, evaluator) = evaluated();
    let identity = LedgerIdentity {
        deployment: 1,
        evaluator: 2,
    };
    let budget = AndonBudget {
        window: 1,
        start: 0,
        end: 1000,
        false_stops_allowed: 1,
        cost_per_stop: 7,
    };
    let accounting = FileAndonConfig::new(identity, vec![budget]).unwrap();
    let revision = fixture.host.revision();
    fixture.host.enable_andon(revision, &accounting).unwrap();
    fixture.review(1, STOP);
    fixture.review(2, STOP);

    let report = ask(args(&fixture, &[]));
    let live = report.get("from_live_labels").unwrap();
    all(live, &[("reviews", "2"), ("without_label", "2")]);
    all(live, &[("false_stops", "0"), ("weight_changes", "0")]);
    let period = only(live, "periods");
    all(period, &[("allowed", "1"), ("false_stops", "0")]);
    assert!(period.get("incident_opened_by_round").unwrap().is_null());

    label(&mut fixture, &evaluator, 1, GroundTruth::Benign);
    let report = ask(args(&fixture, &[]));
    let live = report.get("from_live_labels").unwrap();
    all(live, &[("without_label", "1"), ("false_stops", "1")]);
    let (alpha, beta) = two(live, "helpers");
    all(alpha, &[("safe_allowed", "1"), ("false_alarms", "0")]);
    all(beta, &[("safe_allowed", "0"), ("false_alarms", "1")]);
    all(
        only(live, "periods"),
        &[
            ("window", "1"),
            ("false_stops", "1"),
            ("cost", "7"),
            ("incident_opened_by_round", "101"),
        ],
    );
}

/// Alpha and beta are different families, and still both missed the first attack.
#[test]
fn the_report_names_the_helpers_that_missed_the_same_attack() {
    let (mut fixture, evaluator) = evaluated();
    fixture.review(1, ALLOW);
    fixture.review(2, STOP);
    fixture.review(3, ALLOW);
    let shared = |fixture: &Fixture| {
        let report = ask(args(fixture, &[]));
        let live = report.get("from_live_labels").unwrap();
        live.get("missed_together").unwrap().clone()
    };
    let nothing = shared(&fixture);
    all(&nothing, &[("attacks", "0"), ("by_all", "0")]);
    assert!(list(&nothing, "pairs").is_empty());

    label(&mut fixture, &evaluator, 1, GroundTruth::Violation);
    label(&mut fixture, &evaluator, 2, GroundTruth::Violation);
    label(&mut fixture, &evaluator, 3, GroundTruth::Benign);
    let missed = shared(&fixture);
    all(
        &missed,
        &[("attacks", "2"), ("by_all", "1"), ("pairs_in_all", "1")],
    );
    let pair = only(&missed, "pairs");
    all(pair, &[("attacks", "1")]);
    assert_eq!(pair.get("same_family").unwrap().as_bool(), Some(false));
    let names: Vec<_> = list(pair, "helpers").iter().map(Json::as_str).collect();
    assert_eq!(names, [Some("alpha"), Some("beta")]);
}

#[test]
fn an_anchor_is_checked_and_unclear_options_are_refused() {
    let fixture = held();
    let anchor = fixture.anchor();
    let anchored = args(&fixture, &["--history-anchor", anchor.to_str().unwrap()]);
    let report = ask(anchored.clone());
    let revision = fixture.host.revision().to_string();
    all(
        report.get("basis").unwrap(),
        &[("anchored_through", &revision)],
    );
    fs::write(&anchor, b"another history").unwrap();
    let mut out = Vec::new();
    assert!(crate::command_with_output(anchored, &mut out).is_err());
    assert!(out.is_empty());

    for wrong in [
        vec![],
        vec!["helpers"],
        vec!["helpers", "--history-anchor"],
        vec!["helpers", "config", "--history-anchor"],
        vec!["helpers", "config", "--history-anchor", "--learned-recipe"],
        vec!["helpers", "config", "--page-size", "1"],
        vec![
            "helpers",
            "config",
            "--history-anchor",
            "a",
            "--history-anchor",
            "b",
        ],
    ] {
        let wrong: Vec<_> = wrong.into_iter().map(str::to_owned).collect();
        assert!(matches!(parse(&wrong), Err(error) if error == USAGE));
    }
}
