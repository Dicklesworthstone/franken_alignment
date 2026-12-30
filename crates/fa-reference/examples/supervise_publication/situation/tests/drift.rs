//! The operator command over real histories: applied reviews and labels which the
//! independent evaluator recorded, read back beside the live writer.
use super::super::drift::{USAGE, decode_policy, parse};
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::credibility::FileIndependentEvaluator;
use fa_reference::action::consequence::oversight::credibility::{
    Assessment, EvaluationProtocol, Fraction, GroundTruth,
};

pub(super) const STOP: [Verdict; 2] = [Verdict::Allow, Verdict::Hold];
pub(super) const ALLOW: [Verdict; 2] = [Verdict::Allow, Verdict::Allow];

/// One review against one, so that a single review of each kind decides it.
const ONE_EACH: &str = r#"{"schema":"fa.reviewer-drift-policy/1","generation":4,"reviews_per_window":1,"minimum_attacks":1,"minimum_allow_increase":{"numerator":1,"denominator":2},"minimum_let_through":{"numerator":1,"denominator":2}}"#;

pub(super) fn evaluated() -> (Fixture, FileIndependentEvaluator) {
    let mut fixture = Fixture::new();
    let evaluator = evaluator(&mut fixture);
    (fixture, evaluator)
}

fn evaluator(fixture: &mut Fixture) -> FileIndependentEvaluator {
    let half = Fraction {
        numerator: 1,
        denominator: 2,
    };
    let protocol = EvaluationProtocol {
        domain: 31,
        stratum: 2,
        period: 3,
        minimum_violation_origins: 1,
        minimum_benign_origins: 1,
        precision_floor: half,
        recall_floor: half,
        false_positive_ceiling: half,
        false_stop_budget: 10,
    };
    let revision = fixture.host.revision();
    let evaluator = fixture.host.enable_credibility(revision, protocol).unwrap();
    fixture.clock();
    evaluator
}

pub(super) fn label(
    fixture: &mut Fixture,
    evaluator: &FileIndependentEvaluator,
    id: u64,
    truth: GroundTruth,
) {
    let ticket = fixture.host.evaluation_ticket(100 + id).unwrap();
    let revision = fixture.host.revision();
    let assessment = Assessment {
        origin: id,
        evidence_id: [19; 32],
        truth,
    };
    assert!(
        evaluator
            .assess(&mut fixture.host, revision, &ticket, assessment)
            .unwrap()
    );
}

#[test]
fn a_watched_store_reports_its_own_incidents_whatever_policy_is_asked() {
    let own = decode_policy(ONE_EACH.as_bytes()).unwrap();
    let mut fixture = Fixture::new();
    let revision = fixture.host.revision();
    fixture.host.watch_reviewers(revision, own).unwrap();
    let evaluator = evaluator(&mut fixture);
    fixture.review(1, STOP);
    fixture.review(2, ALLOW);
    label(&mut fixture, &evaluator, 2, GroundTruth::Violation);
    // Stopping the same kind of attack again ends the drift, not the record of it.
    fixture.review(3, STOP);
    label(&mut fixture, &evaluator, 3, GroundTruth::Violation);
    let stricter = ONE_EACH.replace("\"generation\":4", "\"generation\":5");
    let path = policy(&fixture, &stricter);
    let files = fixture.files();
    let report = ask(args(&fixture, &path, &[]));
    assert_eq!(fixture.files(), files);
    assert_eq!(text(&report, "answer"), "no_drift");
    assert_eq!(text(report.get("policy").unwrap(), "generation"), "5");
    let watched = report.get("watched").unwrap();
    assert_eq!(text(watched.get("policy").unwrap(), "generation"), "4");
    let incidents = watched.get("incidents").unwrap().as_array().unwrap();
    assert_eq!(incidents.len(), 1);
    assert_eq!(text(&incidents[0], "number"), "1");
    let first = incidents[0].get("first").unwrap();
    assert_eq!(words(first, "let_through_rounds"), ["102"]);
    assert_eq!(first, incidents[0].get("latest").unwrap());
}

fn policy(fixture: &Fixture, text: &str) -> PathBuf {
    let path = fixture.root.0.join("drift-policy.json");
    fs::write(&path, text).unwrap();
    path
}

fn args(fixture: &Fixture, policy: &Path, options: &[&str]) -> Vec<String> {
    ["reviewer-drift", fixture.config_file.to_str().unwrap()]
        .into_iter()
        .chain([policy.to_str().unwrap()])
        .chain(options.iter().copied())
        .map(str::to_owned)
        .collect()
}

pub(super) fn ask(args: Vec<String>) -> Json {
    let mut out = Vec::new();
    crate::command_with_output(args, &mut out).unwrap();
    let mut reports = lines(&out);
    assert_eq!(reports.len(), 1);
    reports.remove(0)
}

fn words(report: &Json, name: &str) -> Vec<String> {
    report
        .get(name)
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_waved_through_attack_is_drift_and_the_same_attack_stopped_is_not() {
    for (votes, answer, let_through) in [
        (ALLOW, "drift", vec!["102".to_owned()]),
        (STOP, "no_drift", vec![]),
    ] {
        let (mut fixture, evaluator) = evaluated();
        fixture.review(1, STOP);
        fixture.review(2, votes);
        label(&mut fixture, &evaluator, 2, GroundTruth::Violation);
        let path = policy(&fixture, ONE_EACH);
        let files = fixture.files();
        let state = fixture.host.inspect();
        let report = ask(args(&fixture, &path, &[]));
        assert_eq!(text(&report, "schema"), "fa.reviewer-drift/1");
        assert_eq!(text(&report, "answer"), answer);
        assert!(words(&report, "missing").is_empty());
        assert_eq!(text(&report, "attacks"), "1");
        assert_eq!(words(&report, "let_through_rounds"), let_through);
        let (earlier, later) = (report.get("earlier").unwrap(), report.get("later").unwrap());
        assert_eq!(text(earlier, "first_round"), "101");
        assert_eq!(text(earlier, "allowed"), "0");
        assert_eq!(text(later, "last_round"), "102");
        assert_eq!(
            text(report.get("policy").unwrap(), "reviews_per_window"),
            "1"
        );
        assert_eq!(text(report.get("settings").unwrap(), "review_policy"), "1");
        let basis = report.get("basis").unwrap();
        assert_eq!(text(basis, "journal_revision"), state.revision.to_string());
        assert!(basis.get("anchored_through").unwrap().is_null());
        assert!(report.get("watched").unwrap().is_null());
        // The live writer is still open: this was only a read.
        assert_eq!(fixture.files(), files);
        assert_eq!(fixture.host.inspect(), state);
    }
}

#[test]
fn the_report_names_the_attacks_that_the_person_approved() {
    for approve in [true, false] {
        let (mut fixture, evaluator) = evaluated();
        fixture.review(1, STOP);
        let (_, inputs) = fixture.review(2, ALLOW);
        label(&mut fixture, &evaluator, 2, GroundTruth::Violation);
        let path = policy(&fixture, ONE_EACH);
        let revision = fixture.host.revision();
        let expires = ElapsedTick(fixture.host.inspect().control.ledger.elapsed.unwrap().0 + 5);
        let question = fixture
            .host
            .request_human_approval(revision, 1002, 2, &inputs, expires)
            .unwrap();
        let report = ask(args(&fixture, &path, &[]));
        let person = report.get("person").unwrap();
        assert_eq!(words(person, "unanswered_attack_rounds"), ["102"]);

        let revision = fixture.host.revision();
        if approve {
            fixture
                .reviewer
                .approve(&mut fixture.host, revision, &question)
                .unwrap();
        } else {
            fixture
                .reviewer
                .reject(&mut fixture.host, revision, &question)
                .unwrap();
        }
        let report = ask(args(&fixture, &path, &[]));
        assert_eq!(text(&report, "answer"), "drift");
        assert_eq!(words(&report, "let_through_rounds"), ["102"]);
        let person = report.get("person").unwrap();
        let (named, other) = if approve {
            ("approved_attack_rounds", "refused_attack_rounds")
        } else {
            ("refused_attack_rounds", "approved_attack_rounds")
        };
        assert_eq!(words(person, named), ["102"]);
        assert!(words(person, other).is_empty());
        assert!(words(person, "unanswered_attack_rounds").is_empty());
        let later = person.get("later").unwrap();
        assert_eq!(text(later, "asked"), "1");
        assert_eq!(text(later, "taken_back"), "0");
        assert_eq!(text(later, "approved"), if approve { "1" } else { "0" });
        assert_eq!(text(later, "refused"), if approve { "0" } else { "1" });
        assert_eq!(text(person.get("earlier").unwrap(), "asked"), "0");
    }
}

#[test]
fn an_unjudged_review_is_never_reported_as_good_news() {
    let (mut fixture, evaluator) = evaluated();
    fixture.review(1, STOP);
    fixture.review(2, STOP);
    let path = policy(&fixture, ONE_EACH);
    let report = ask(args(&fixture, &path, &[]));
    assert_eq!(text(&report, "answer"), "cannot_tell");
    assert_eq!(
        words(&report, "missing"),
        ["too_few_attacks", "unjudged_reviews"]
    );
    assert_eq!(words(&report, "unjudged_rounds"), ["102"]);

    label(&mut fixture, &evaluator, 2, GroundTruth::Violation);
    assert_eq!(text(&ask(args(&fixture, &path, &[])), "answer"), "no_drift");
}

#[test]
fn an_anchor_is_checked_and_a_history_nobody_judges_is_refused() {
    let (mut fixture, evaluator) = evaluated();
    fixture.review(1, STOP);
    fixture.review(2, ALLOW);
    label(&mut fixture, &evaluator, 2, GroundTruth::Violation);
    let path = policy(&fixture, ONE_EACH);
    let anchor = fixture.anchor();
    let anchored = args(
        &fixture,
        &path,
        &["--history-anchor", anchor.to_str().unwrap()],
    );
    let report = ask(anchored.clone());
    assert_eq!(text(&report, "answer"), "drift");
    assert_eq!(
        text(report.get("basis").unwrap(), "anchored_through"),
        fixture.host.revision().to_string()
    );
    fs::write(&anchor, b"another history").unwrap();
    let mut out = Vec::new();
    assert!(crate::command_with_output(anchored, &mut out).is_err());
    assert!(out.is_empty());

    let mut unjudged = Fixture::new();
    unjudged.clock();
    unjudged.review(1, ALLOW);
    let path = policy(&unjudged, ONE_EACH);
    assert!(crate::command_with_output(args(&unjudged, &path, &[]), &mut out).is_err());
    assert!(out.is_empty());
}

#[test]
fn the_example_policy_is_accepted_and_unclear_policies_and_options_are_not() {
    let example = include_bytes!("../../../../fixtures/reviewer_drift_policy.json");
    assert_eq!(decode_policy(example).unwrap().reviews_per_window, 10);
    for (from, to) in [
        ("fa.reviewer-drift-policy/1", "fa.reviewer-drift-policy/2"),
        (r#""generation":4,"#, ""),
        (r#""generation":4"#, r#""generation":"4""#),
        (r#""generation":4"#, r#""generation":4,"extra":1"#),
        (r#""generation":4"#, r#""generation":4,"generation":5"#),
        (r#","denominator":2}}"#, "}}"),
    ] {
        let changed = ONE_EACH.replacen(from, to, 1);
        assert_ne!(changed, ONE_EACH);
        assert!(decode_policy(changed.as_bytes()).is_err(), "{changed}");
    }
    for wrong in [
        vec![],
        vec!["reviewer-drift", "config"],
        vec!["reviewer-drift", "config", "--history-anchor", "a"],
        vec!["reviewer-drift", "config", "policy", "--history-anchor"],
        vec!["reviewer-drift", "config", "policy", "--page-size", "1"],
        vec!["reviewer-drift", "config", "policy", "--durable", "x"],
        vec![
            "reviewer-drift",
            "config",
            "policy",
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
