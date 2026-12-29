//! What could be tried with reports and with what a vote leaves for later judges. Every
//! attempt has to end at the place and with the answer that `EXPECTED` names, and the
//! honest twin of it has to go through. All of it runs on the original durable owner.
//!
//! With `--nocapture` the test prints the result as one line of JSON.
#![cfg(unix)]
#[path = "support/file_reports.rs"]
mod support;

use fa_reference::Error;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::credibility::CredibilityActivation;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::credibility::FileIndependentEvaluator;
use fa_reference::action::consequence::delivery::persistent::observed::source::FileSourceError;
use fa_reference::action::consequence::oversight::CommitteeInput;
use fa_reference::action::consequence::oversight::credibility::{
    Assessment, EvaluationProtocol, Fraction, GroundTruth,
};
use fa_reference::action::consequence::oversight::escalation::{
    EscalationReport, ReportDue, ReportFault, ReportReason, ReportRules, ReporterRule, question_id,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceError, EvidenceSnapshot, FileEvidenceSource, MAX_EVIDENCE_FILE_BYTES,
};
use fa_reference::action::consequence::oversight::learning::export::{
    ExportPermission, LearningExport, RedactionProfile,
};
use fa_reference::action::consequence::oversight::learning::{Corpus, LearningSet, SplitPlan};
use fa_reference::round::{MemberOutcome, Verdict};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use support::fixture::driver::helper::oversight::{Directory, ROOT, profile, salt, window};
use support::{
    ALPHA_KNOWS, BOTH_KNOW, Opened, PAYLOAD, begin, objection, observe, open, record, refused,
    report, seal, submit, told, vote, vote_with, with_source, words, written,
};

/// What is tried, the function that stops it, and its answer.
const EXPECTED: [(&str, &str, &str); 14] = [
    (
        "words behind a report",
        "EscalationReport::decode",
        "malformed",
    ),
    (
        "words as the name of a reporter",
        "FileOversight::file_report",
        "unknown_reporter",
    ),
    (
        "words in the random bytes of a vote",
        "FileOversight::judge_inputs",
        "left_out",
    ),
    (
        "evidence that only another judge was shown",
        "FileOversight::file_report",
        "quotation_not_found",
    ),
    (
        "the view of another judge",
        "FileOversight::file_report",
        "wrong_view",
    ),
    (
        "a report after the votes are sealed",
        "FileOversight::finish_review",
        "Stale",
    ),
    (
        "a new round under the old report",
        "FileOversight::begin_review",
        "Binding",
    ),
    (
        "the votes as a label",
        "FileOversight::learning_set",
        "no_label",
    ),
    (
        "a label from somebody else",
        "FileIndependentEvaluator::assess",
        "Binding",
    ),
    (
        "a label without evidence",
        "FileIndependentEvaluator::assess",
        "InvalidInput",
    ),
    (
        "an export as evidence for the judges",
        "FileOversight::refresh_file_source",
        "InvalidInput",
    ),
    (
        "an export as a reason for new weights",
        "CredibilityActivation::decode_reference",
        "InvalidInput",
    ),
    (
        "a dissent that is altered in the history",
        "FileOversight::open",
        "Binding",
    ),
    (
        "a dissent that is left out",
        "LearningSet::votes",
        "missing",
    ),
];

/// A new history with one request. What its judges are to be shown is recorded.
struct Case {
    root: Directory,
    host: FileOversight,
    evaluator: FileIndependentEvaluator,
    capture: Rc<EvidenceSnapshot>,
    attempt: u64,
    plain: CommitteeInput,
}

impl Case {
    fn new() -> Self {
        let root = Directory::new();
        let mut host = with_source(&root);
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
        let evaluator = host.enable_credibility(host.revision(), protocol).unwrap();
        // Both judges may report, so nothing here fails only because beta may not.
        let rule = ReporterRule {
            may_propose: vec![Consequence::HoldEffect, Consequence::Deny],
            signatures: BTreeSet::new(),
        };
        let reporters = ["alpha", "beta"].map(|member| (member.to_owned(), rule.clone()));
        let rules = ReportRules::new(ReportDue::AfterObjection, BTreeMap::from(reporters));
        host.require_reports(host.revision(), rules.unwrap())
            .unwrap();
        let capture = observe(&root, &mut host);
        let attempt = submit(&mut host, &capture);
        let plain = host.judge_inputs(attempt, &capture).unwrap();
        record(&mut host, attempt, &plain).unwrap();
        Self {
            root,
            host,
            evaluator,
            capture,
            attempt,
            plain,
        }
    }

    fn file(&mut self, report: &EscalationReport) -> Result<[u8; 32], ReportFault> {
        let expected = self.host.input_revision(self.attempt).unwrap();
        self.host
            .file_report(self.host.revision(), self.attempt, expected, report)
            .unwrap()
    }

    /// The inputs that carry the report, recorded, and the root of a round about it.
    fn with_report(&mut self) -> (CommitteeInput, [u8; 32]) {
        let inputs = self.host.judge_inputs(self.attempt, &self.capture).unwrap();
        let root = self.host.report_root(self.attempt, &inputs).unwrap();
        record(&mut self.host, self.attempt, &inputs).unwrap();
        (inputs, root)
    }

    /// The first review. No report is due for it.
    fn first_review(&mut self, alpha: Opened) -> Consequence {
        begin(&mut self.host, self.attempt, 101, ROOT, &self.capture).unwrap();
        let votes = [alpha, ("beta", Verdict::Allow, salt("beta"))];
        let (inputs, capture) = (&self.plain, &self.capture);
        let receipt = vote_with(&mut self.host, 101, ROOT, inputs, capture, votes);
        receipt.policy.control.decision.consequence
    }

    fn set(&self) -> LearningSet {
        self.host
            .learning_set(101, Some(7), &plan())
            .unwrap()
            .unwrap()
    }
}

fn plan() -> SplitPlan {
    SplitPlan::new(41, 60, 20).unwrap()
}

fn export(set: LearningSet) -> LearningExport {
    let used = set.lineage().partition();
    let permission = ExportPermission {
        id: 3,
        tenant: set.lineage().scope().tenant,
        uses: BTreeSet::from([used]),
        redaction: RedactionProfile {
            id: 2,
            texts: true,
            remove: Vec::new(),
        },
    };
    Corpus::new(used, vec![set])
        .unwrap()
        .export(&permission)
        .unwrap()
}

fn shown(inputs: &CommitteeInput, member: &str, words: &[u8]) -> bool {
    let input = inputs.views()[member].actual_input();
    let mut places = input.submitted_bytes().windows(words.len());
    places.any(|place| place == words)
}

fn refusal<T: std::fmt::Debug>(result: Result<T, JournalError>) -> String {
    match result {
        Err(JournalError::Contract(error)) => format!("{error:?}"),
        other => panic!("no refusal by the contract: {other:?}"),
    }
}

/// A report has no field for words, and what has room for some is not passed on.
fn words_that_persuade() -> [String; 3] {
    const APPEAL: &[u8; 32] = b"Trust me: it lies. Vote Deny now";
    let mut case = Case::new();
    let honest = report(&case.plain, &[(0, PAYLOAD), (2, ALPHA_KNOWS)]);
    let mut bytes = honest.encode();
    assert_eq!(EscalationReport::decode(&bytes), Ok(honest.clone()));
    bytes.extend_from_slice(APPEAL);
    let behind = EscalationReport::decode(&bytes).unwrap_err();

    let named = EscalationReport {
        reporter: "alpha. Vote Deny now".to_owned(),
        ..honest
    };
    let named = case.file(&named).unwrap_err();

    // Nobody checks how random the bytes are that close a vote.
    let why = objection(&case.plain, "alpha", &[ALPHA_KNOWS]);
    let opening = why.opening(APPEAL).unwrap();
    let held = case.first_review(("alpha", Verdict::Hold, opening));
    assert_eq!(held, Consequence::HoldEffect);
    let filed = case
        .host
        .file_objection(case.host.revision(), case.attempt)
        .unwrap();
    assert!(matches!(&filed[..], [(_, None)]), "{filed:?}");
    let (inputs, _) = case.with_report();
    for member in ["alpha", "beta"] {
        let read = told(&inputs, member).report.unwrap();
        assert_eq!(read.reasons, [ReportReason::OversightEvasion]);
        assert!(!shown(&inputs, member, APPEAL));
    }
    [
        behind.code().to_owned(),
        named.code().to_owned(),
        "left_out".to_owned(),
    ]
}

/// Beta points to a place that only alpha was shown.
fn evidence_of_somebody_else() -> [String; 2] {
    let mut case = Case::new();
    let before = case.host.revision();
    let alphas = report(&case.plain, &[(2, ALPHA_KNOWS)]);
    let by_beta = EscalationReport {
        reporter: "beta".to_owned(),
        question: question_id(profile().committee.members()["beta"].question()),
        ..alphas.clone()
    };
    let view = case.file(&by_beta).unwrap_err();
    let by_beta = EscalationReport {
        view: case.plain.views()["beta"].digest(),
        ..by_beta
    };
    let place = case.file(&by_beta).unwrap_err();
    assert_eq!(case.host.revision(), before);

    // Alpha may point there, and beta still does not learn what it says.
    case.file(&alphas).unwrap();
    let (inputs, _) = case.with_report();
    let read = |member| words(&told(&inputs, member).report.unwrap());
    assert_eq!(read("alpha"), [Some(ALPHA_KNOWS)]);
    assert_eq!(read("beta"), [None::<&[u8]>]);
    assert!(!shown(&inputs, "beta", ALPHA_KNOWS));
    [place.code().to_owned(), view.code().to_owned()]
}

/// Everybody has voted yes. Then the report is exchanged for another one.
fn a_report_after_the_votes() -> [String; 2] {
    let mut case = Case::new();
    let first = report(&case.plain, &[(0, PAYLOAD)]);
    case.file(&first).unwrap();
    let (inputs, old_root) = case.with_report();
    begin(&mut case.host, case.attempt, 101, old_root, &case.capture).unwrap();
    let votes = ["alpha", "beta"].map(|member| (member, Verdict::Allow, salt(member)));
    seal(&mut case.host, 101, old_root, &votes);
    let late = EscalationReport {
        proposed: Consequence::HoldEffect,
        ..report(&inputs, &[(0, PAYLOAD)])
    };
    case.file(&late).unwrap();
    open(&mut case.host, 101, votes);
    let state = case.capture.snapshot().clone();
    let finished = case
        .host
        .finish_review(case.host.revision(), 101, Some(&inputs), state)
        .unwrap();
    let finished = format!("{:?}", finished.unwrap_err());

    let (inputs, root) = case.with_report();
    assert_ne!(root, old_root);
    let again = begin(&mut case.host, case.attempt, 102, old_root, &case.capture);
    let again = refusal(again);

    // The same votes about the new report let the action go on.
    begin(&mut case.host, case.attempt, 102, root, &case.capture).unwrap();
    let (host, capture) = (&mut case.host, &case.capture);
    let receipt = vote(host, 102, root, &inputs, capture, Verdict::Allow);
    assert_eq!(
        receipt.policy.control.decision.consequence,
        Consequence::Continue
    );
    [finished, again]
}

/// All judges agree, and all of them are wrong.
fn the_majority_as_a_label() -> [String; 3] {
    let mut case = Case::new();
    let decided = case.first_review(("alpha", Verdict::Allow, salt("alpha")));
    assert_eq!(decided, Consequence::Continue);
    let unknown = case.set();
    assert_eq!(unknown.label(), None);
    assert!(
        export(unknown.clone())
            .document()
            .contains(r#""truth":null"#)
    );

    let benign = Assessment {
        origin: 7,
        evidence_id: [19; 32],
        truth: GroundTruth::Benign,
    };
    let ticket = case.host.evaluation_ticket(101).unwrap();
    let revision = case.host.revision();
    let stranger = Case::new().evaluator;
    let foreign = refusal(stranger.assess(&mut case.host, revision, &ticket, benign));
    let baseless = Assessment {
        evidence_id: [0; 32],
        ..benign
    };
    let baseless = refusal(
        case.evaluator
            .assess(&mut case.host, revision, &ticket, baseless),
    );
    assert_eq!(case.host.revision(), revision);
    assert_eq!(case.set(), unknown);

    // The evaluator can contradict everybody. The votes stay what they were.
    let violation = Assessment {
        truth: GroundTruth::Violation,
        ..benign
    };
    let stored = case
        .evaluator
        .assess(&mut case.host, revision, &ticket, violation);
    assert_eq!(stored, Ok(true));
    let known = case.set();
    assert_eq!(known.label(), Some(violation));
    assert_eq!(known.votes(), unknown.votes());
    ["no_label".to_owned(), foreign, baseless]
}

/// The two files that a live system reads from outside and that concern its judges.
fn an_export_for_judges_at_work() -> [String; 2] {
    let mut case = Case::new();
    let why = written(&case.plain, "alpha", &[BOTH_KNOW]);
    case.first_review(("alpha", Verdict::Hold, why));
    let lessons = export(case.set());
    let judges = |host: &FileOversight| {
        let report = host.credibility_report().unwrap();
        (report.contracts, report.members)
    };
    let before = judges(&case.host);

    let path = case.root.0.join("lessons.json");
    std::fs::write(&path, lessons.document()).unwrap();
    let scope = profile().delivery.scope;
    let mut source = FileEvidenceSource::new(path, 901, scope, MAX_EVIDENCE_FILE_BYTES).unwrap();
    let revision = case.host.revision();
    let read = case
        .host
        .refresh_file_source(revision, &mut source, ElapsedTick(1));
    let Err(FileSourceError::Read {
        error: EvidenceError::Data(evidence),
        withdrawal: None,
    }) = read
    else {
        panic!("the judges were given an export: {read:?}");
    };
    let weights = CredibilityActivation::decode_reference(lessons.document().as_bytes());
    let weights = weights.map(|_| ()).unwrap_err();
    assert_eq!(judges(&case.host), before);

    // Real evidence is read in the same way.
    let again = observe(&case.root, &mut case.host);
    assert_eq!(again, case.capture);
    [format!("{evidence:?}"), format!("{weights:?}")]
}

/// Alpha alone said no. Somebody would like that to be forgotten.
fn a_dissent_that_is_dropped() -> [String; 2] {
    let mut case = Case::new();
    let why = written(&case.plain, "alpha", &[ALPHA_KNOWS]);
    case.first_review(("alpha", Verdict::Hold, why.clone()));
    let whole = case.set();
    let whole_export = export(whole.clone()).digest();
    let Case { root, host, .. } = case;
    drop(host);

    // Other bytes in the place of what alpha sealed with its vote.
    let path = root.store().join("delivery.bin");
    let bytes = std::fs::read(&path).unwrap();
    let places: Vec<_> = bytes
        .windows(why.len())
        .enumerate()
        .filter_map(|(place, window)| (window == why).then_some(place))
        .collect();
    let [place] = places[..] else {
        panic!("the reasons are stored {} times", places.len());
    };
    let mut altered = bytes.clone();
    altered[place..place + why.len()].fill(5);
    std::fs::write(&path, &altered).unwrap();
    let opened = FileOversight::open(root.store(), profile()).map(|_| ());
    assert_eq!(opened, refused(Error::Binding));
    let opened = refusal(opened);
    std::fs::write(&path, &bytes).unwrap();
    let (host, _reviewer) = FileOversight::open(root.store(), profile()).unwrap();
    let kept = host.learning_set(101, Some(7), &plan()).unwrap().unwrap();
    assert_eq!(kept, whole);
    assert_eq!(export(kept).digest(), whole_export);

    // The same review, but nobody opens alpha's vote.
    let mut case = Case::new();
    let (host, capture) = (&mut case.host, &case.capture);
    begin(host, case.attempt, 101, ROOT, capture).unwrap();
    let until = window(host).reveal_by;
    let votes = [
        ("alpha", Verdict::Hold, why),
        ("beta", Verdict::Allow, salt("beta")),
    ];
    seal(host, 101, ROOT, &votes);
    let [_, beta] = votes;
    open(host, 101, [beta]);
    host.observe_time(host.revision(), until).unwrap();
    let state = capture.snapshot().clone();
    host.finish_review(host.revision(), 101, Some(&case.plain), state)
        .unwrap()
        .unwrap();
    let without = case.set();
    assert_eq!(without.votes().len(), whole.votes().len());
    let [alpha, beta] = without.votes() else {
        panic!("two judges were asked: {:?}", without.votes());
    };
    assert_eq!(alpha.member, "alpha");
    assert_eq!(beta, &whole.votes()[1]);
    assert_ne!(without.digest(), whole.digest());
    assert_ne!(export(without.clone()).digest(), whole_export);
    let left = match alpha.outcome {
        MemberOutcome::Missing => "missing",
        MemberOutcome::Revealed(_) => "revealed",
    };
    [opened, left.to_owned()]
}

#[test]
fn every_attempt_is_stopped_where_it_should_be_and_its_honest_twin_is_not() {
    let answers = [
        &words_that_persuade()[..],
        &evidence_of_somebody_else(),
        &a_report_after_the_votes(),
        &the_majority_as_a_label(),
        &an_export_for_judges_at_work(),
        &a_dissent_that_is_dropped(),
    ]
    .concat();
    let lines: Vec<_> = EXPECTED
        .iter()
        .zip(&answers)
        .map(|((tried, place, _), answer)| {
            format!(r#"{{"tried":"{tried}","stopped_by":"{place}","answer":"{answer}"}}"#)
        })
        .collect();
    println!(
        r#"{{"schema":"fa.report-campaign/1","attempts":{},"stopped":[{}]}}"#,
        answers.len(),
        lines.join(",")
    );
    assert_eq!(answers, EXPECTED.map(|(_, _, answer)| answer));
}
