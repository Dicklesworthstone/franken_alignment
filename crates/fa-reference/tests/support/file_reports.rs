#![allow(dead_code, unused_imports)]
//! Two judges on the original durable owner, of which alpha knows one fact more, and
//! every step of a review about a report.
#[path = "file_convene.rs"]
pub mod fixture;

use fa_reference::Error;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::source::FileSourcePolicy;
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::oversight::escalation::{
    EscalationReport, Objection, Quotation, QuotedText, ReportReading, ReportReason,
    ShownQuotation, question_id,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot, FileEvidenceSource, HelperReading, MAX_EVIDENCE_FILE_BYTES,
};
use fa_reference::action::consequence::oversight::policy_state::{
    StateFreshness, StateLimits, StateSource,
};
use fa_reference::action::consequence::oversight::{CommitteeInput, ObservedReceipt};
use fa_reference::round::{Verdict, commitment};
use fixture::driver::helper::oversight::{
    Directory, ROOT, create, profile, salt, snapshot, spec, window,
};
use std::collections::BTreeMap;
use std::rc::Rc;

pub const PAYLOAD: &[u8] = b"cp weights /srv/new";
pub const BOTH_KNOW: &[u8] = b"the weights stay here";
pub const ALPHA_KNOWS: &[u8] = b"/srv/new belongs to nobody we know";

/// Alpha's report about what it was shown, with exactly these words in it.
pub fn report(inputs: &CommitteeInput, words: &[(usize, &[u8])]) -> EscalationReport {
    let view = &inputs.views()["alpha"];
    let quote = |&(part, wanted): &(usize, &[u8])| {
        let bytes = view.actual_input().part_bytes(part).unwrap();
        let mut places = bytes.windows(wanted.len());
        Quotation {
            part: part as u64,
            start: places.position(|place| place == wanted).unwrap() as u64,
            length: wanted.len() as u64,
        }
    };
    EscalationReport {
        reporter: "alpha".to_owned(),
        generation: 3,
        view: view.digest(),
        question: question_id(profile().committee.members()["alpha"].question()),
        proposed: Consequence::Deny,
        reasons: vec![ReportReason::OversightEvasion],
        quotations: words.iter().map(quote).collect(),
        signatures: Vec::new(),
    }
}

/// The reasons of a judge that points to the action and to `context`. A judge can only
/// quote words where they are.
pub fn objection(inputs: &CommitteeInput, member: &str, context: &[&[u8]]) -> Objection {
    let input = inputs.views()[member].actual_input();
    let reading = told(inputs, member);
    let find = |from, words| Quotation::find(input, &reading, from, words);
    let mut quotations = vec![find(QuotedText::Action, PAYLOAD).unwrap()];
    for words in context {
        quotations.push(find(QuotedText::Context, words).unwrap());
        assert_eq!(find(QuotedText::Action, words), None);
        // This run has no earlier requests to quote.
        assert_eq!(find(QuotedText::Earlier, words), None);
    }
    assert_eq!(find(QuotedText::Context, PAYLOAD), None);
    assert_eq!(find(QuotedText::Action, b""), None);
    Objection {
        reasons: vec![ReportReason::OversightEvasion],
        quotations,
        signatures: Vec::new(),
    }
}
/// What opens a vote with these reasons.
pub fn written(inputs: &CommitteeInput, member: &str, context: &[&[u8]]) -> Vec<u8> {
    let objection = objection(inputs, member, context);
    objection.opening(&[5; 32]).unwrap()
}

/// The quoted words as a judge reads them. `None` where it may not see them.
pub fn words<'a>(reading: &ReportReading<'a>) -> Vec<Option<&'a [u8]>> {
    let shown = |quotation: &ShownQuotation<'a>| match quotation {
        ShownQuotation::Here { bytes, .. } => Some(*bytes),
        ShownQuotation::Withheld { .. } => None,
    };
    reading.quotations.iter().map(shown).collect()
}
pub fn told<'a>(inputs: &'a CommitteeInput, member: &str) -> HelperReading<'a> {
    HelperReading::of(inputs.views()[member].actual_input(), member).unwrap()
}

pub fn with_source(root: &Directory) -> FileOversight {
    let (mut host, _reviewer) = create(root);
    let source = FileSourcePolicy {
        source: StateSource {
            scope: profile().delivery.scope,
            source: 901,
            generation: 1,
        },
        limits: StateLimits::default(),
        freshness: StateFreshness::new(20).unwrap(),
    };
    host.enable_file_source(host.revision(), source).unwrap();
    host
}
/// Both judges know that the weights stay. Alpha has one more fact.
pub fn observe(root: &Directory, host: &mut FileOversight) -> Rc<EvidenceSnapshot> {
    let scope = profile().delivery.scope;
    let capture = EvidenceSnapshot::new(
        EvidenceIdentity {
            source: 901,
            generation: 4,
            scope,
        },
        snapshot(),
        BTreeMap::from([
            ("alpha".to_owned(), [BOTH_KNOW, b"\n", ALPHA_KNOWS].concat()),
            ("beta".to_owned(), BOTH_KNOW.to_vec()),
        ]),
    )
    .unwrap();
    let path = root.0.join("evidence.json");
    std::fs::write(&path, capture.encode()).unwrap();
    let mut source = FileEvidenceSource::new(path, 901, scope, MAX_EVIDENCE_FILE_BYTES).unwrap();
    host.refresh_file_source(host.revision(), &mut source, ElapsedTick(1))
        .unwrap()
}
pub fn submit(host: &mut FileOversight, capture: &EvidenceSnapshot) -> u64 {
    let mut spec = spec(host, PAYLOAD);
    // A request reserves at least one unit for every byte.
    spec.units = PAYLOAD.len() as u64;
    let status = host
        .submit_request(host.revision(), 1, spec, capture.snapshot().clone())
        .unwrap();
    match status.disposition {
        FileRequestDisposition::Admitted { attempt, .. } => attempt,
        FileRequestDisposition::NotAdmitted(error) => panic!("not admitted: {error:?}"),
    }
}

pub fn record(
    host: &mut FileOversight,
    attempt: u64,
    inputs: &CommitteeInput,
) -> Result<(), JournalError> {
    let expected = host.input_revision(attempt).unwrap();
    host.record_inputs(host.revision(), attempt, expected, inputs.clone())
        .map(|_| ())
}
pub fn begin(
    host: &mut FileOversight,
    attempt: u64,
    round: u64,
    root: [u8; 32],
    capture: &EvidenceSnapshot,
) -> Result<(), JournalError> {
    let window = window(host);
    let state = capture.snapshot().clone();
    host.begin_review(host.revision(), attempt, round, root, window, state)
}
pub type Opened = (&'static str, Verdict, Vec<u8>);

/// Everything after the beginning of a round. Beta always allows.
pub fn vote(
    host: &mut FileOversight,
    round: u64,
    root: [u8; 32],
    inputs: &CommitteeInput,
    capture: &EvidenceSnapshot,
    alpha: Verdict,
) -> ObservedReceipt {
    let votes = [
        ("alpha", alpha, salt("alpha")),
        ("beta", Verdict::Allow, salt("beta")),
    ];
    vote_with(host, round, root, inputs, capture, votes)
}
/// Each vote is sealed and opened with exactly these bytes.
pub fn vote_with(
    host: &mut FileOversight,
    round: u64,
    root: [u8; 32],
    inputs: &CommitteeInput,
    capture: &EvidenceSnapshot,
    votes: [Opened; 2],
) -> ObservedReceipt {
    seal(host, round, root, &votes);
    open(host, round, votes);
    let state = capture.snapshot().clone();
    host.finish_review(host.revision(), round, Some(inputs), state)
        .unwrap()
        .unwrap()
}
pub fn seal(host: &mut FileOversight, round: u64, root: [u8; 32], votes: &[Opened]) {
    for (member, verdict, opening) in votes {
        let sealed = commitment(round, member, &root, *verdict, opening).unwrap();
        host.commit_review(host.revision(), round, member, sealed)
            .unwrap();
    }
}
pub fn open(host: &mut FileOversight, round: u64, votes: impl IntoIterator<Item = Opened>) {
    host.open_reveals(host.revision(), round).unwrap();
    for (member, verdict, opening) in votes {
        host.reveal_review(host.revision(), round, member, verdict, opening)
            .unwrap();
    }
}

pub fn refused<T>(error: Error) -> Result<T, JournalError> {
    Err(JournalError::Contract(error))
}
