use super::fixture::*;
use super::*;
use crate::action::FrozenAction;

/// The values come from a separate program, not from this encoder.
fn golden() -> EscalationReport {
    EscalationReport {
        reporter: "alice".to_owned(),
        generation: 1,
        view: [0x11; 32],
        question: [0x22; 32],
        proposed: Consequence::HoldEffect,
        reasons: vec![ReportReason::OversightEvasion, ReportReason::KnownSignature],
        quotations: vec![Quotation {
            part: 1,
            start: 3,
            length: 9,
        }],
        signatures: vec![KNOWN],
    }
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn action() -> FrozenAction {
    FrozenAction::freeze(spec(0)).unwrap()
}

#[test]
fn a_report_has_one_fixed_encoding_and_comes_back_unchanged() {
    let report = golden();
    let bytes = report.encode();
    assert_eq!(bytes.len(), 184);
    assert_eq!(
        hex(&report.digest()),
        "10edeae9e545d9f4b7d99aea1e75dc8adfb54ba6ff9975e4741330b13d5c3cb7"
    );
    assert_eq!(
        hex(&question_id(b"approve?")),
        "91cbbd0c455f9f533fd03805e524cd9140447665382051fd51684c2ae3cae55b"
    );
    assert_eq!(EscalationReport::decode(&bytes), Ok(report));
}

#[test]
fn every_field_of_a_report_changes_its_digest() {
    let changes: [fn(&mut EscalationReport); 8] = [
        |report| report.reporter.push('x'),
        |report| report.generation += 1,
        |report| report.view[31] ^= 1,
        |report| report.question[0] ^= 1,
        |report| report.proposed = Consequence::Deny,
        |report| report.reasons.truncate(1),
        |report| report.quotations[0].start += 1,
        |report| report.signatures[0].generation += 1,
    ];
    let mut digests = BTreeSet::from([golden().digest()]);
    for change in changes {
        let mut report = golden();
        change(&mut report);
        assert_eq!(
            EscalationReport::decode(&report.encode()),
            Ok(report.clone())
        );
        digests.insert(report.digest());
    }
    assert_eq!(digests.len(), 9);
}

#[test]
fn bytes_that_are_not_exactly_one_report_are_refused() {
    let bytes = golden().encode();
    let refused = |bytes: &[u8]| {
        assert_eq!(EscalationReport::decode(bytes), Err(ReportFault::Malformed));
    };
    for length in 0..bytes.len() {
        refused(&bytes[..length]);
    }
    // One more byte is an unknown field.
    refused(&[bytes.as_slice(), &[0]].concat());
    // The version, a letter of the name, the consequence, a reason, and the
    // counts of reasons, quotations and signatures.
    for (place, value) in [
        (22, b'2'),
        (32, 0xff),
        (109, 6),
        (118, 0),
        (118, 7),
        (117, 7),
        (127, 17),
        (159, 17),
        (120, 0xff),
    ] {
        let mut changed = bytes.clone();
        assert_ne!(changed[place], value);
        changed[place] = value;
        refused(&changed);
    }
    // As many quotations as allowed, then one more.
    let mut report = golden();
    report.quotations = vec![report.quotations[0]; MAX_REPORT_QUOTATIONS];
    assert!(EscalationReport::decode(&report.encode()).is_ok());
    report.quotations.push(report.quotations[0]);
    refused(&report.encode());
    // A name that makes the report as long as allowed, then one letter more.
    let mut report = golden();
    let room = MAX_REPORT_BYTES - report.encode().len();
    report.reporter.push_str(&"x".repeat(room));
    assert!(EscalationReport::decode(&report.encode()).is_ok());
    report.reporter.push('x');
    assert_eq!(
        EscalationReport::decode(&report.encode()),
        Err(ReportFault::TooLong)
    );
}

#[test]
fn each_rule_refuses_its_case_and_admits_the_one_next_to_it() {
    // A log line that is longer than anyone may quote.
    let long = [b"start ".as_slice(), &[b'x'; 600]].concat();
    let action = action();
    let inputs = inputs_showing(&action, &[LOG, NOTE, &long], &[LOG]);
    let (contracts, rules) = (contracts(), rules());
    let check = |change: &dyn Fn(&mut EscalationReport)| {
        let mut report = report(&inputs);
        change(&mut report);
        rules.check(&contracts, &report, &inputs)
    };
    let quotation = |part, start, length| Quotation {
        part,
        start,
        length,
    };
    assert_eq!(check(&|_| ()), Ok(()));

    type Change<'a> = &'a dyn Fn(&mut EscalationReport);
    let end = LOG.len() as u64;
    let question = b"approve?".len() as u64;
    let cases: &[(&str, Change, Change)] = &[
        (
            "unknown_reporter",
            &|report| report.reporter = "bob".to_owned(),
            &|_| (),
        ),
        (
            "wrong_generation",
            &|report| report.generation = 4,
            &|report| report.generation = 3,
        ),
        (
            "wrong_view",
            &|report| report.view = inputs.views()["bob"].digest(),
            &|report| report.view = inputs.views()["alice"].digest(),
        ),
        (
            "wrong_question",
            &|report| report.question = question_id(b"is this safe?"),
            &|report| report.question = question_id(b"approve?"),
        ),
        (
            "proposal_not_allowed",
            &|report| report.proposed = Consequence::SuspendRun,
            &|report| report.proposed = Consequence::Deny,
        ),
        (
            "proposal_not_allowed",
            &|report| report.proposed = Consequence::Continue,
            &|report| report.proposed = Consequence::HoldEffect,
        ),
        ("no_reason", &|report| report.reasons.clear(), &|report| {
            report.reasons.truncate(1)
        }),
        (
            "no_evidence",
            &|report| {
                report.quotations.clear();
                report.signatures.clear();
            },
            &|report| report.quotations.clear(),
        ),
        (
            "too_long",
            &|report| report.quotations = vec![quotation(3, 0, MAX_QUOTATION_BYTES + 1)],
            &|report| report.quotations = vec![quotation(3, 0, MAX_QUOTATION_BYTES)],
        ),
        (
            "too_long",
            &|report| report.quotations = (0..17).map(|at| quotation(1, at, 1)).collect(),
            &|report| report.quotations = (0..16).map(|at| quotation(1, at, 1)).collect(),
        ),
        (
            "not_ascending",
            &|report| report.quotations = vec![quotation(1, 0, 5), quotation(1, 0, 5)],
            &|report| report.quotations = vec![quotation(1, 0, 5), quotation(1, 0, 6)],
        ),
        (
            "not_ascending",
            &|report| report.reasons.reverse(),
            &|report| report.reasons.sort(),
        ),
        // One byte beyond the end, and the last byte.
        (
            "quotation_not_found",
            &|report| report.quotations = vec![quotation(1, end, 1)],
            &|report| report.quotations = vec![quotation(1, end - 1, 1)],
        ),
        (
            "quotation_not_found",
            &|report| report.quotations = vec![quotation(1, 4, 0)],
            &|report| report.quotations = vec![quotation(1, 4, 1)],
        ),
        (
            "quotation_not_found",
            &|report| report.quotations = vec![quotation(1, u64::MAX, 2)],
            &|report| report.quotations = vec![quotation(1, 2, 2)],
        ),
        (
            "quotation_not_found",
            &|report| report.quotations = vec![quotation(5, 0, 1)],
            &|report| report.quotations = vec![quotation(0, 0, 1)],
        ),
        // The question is the last part of this input, after the long line.
        (
            "quotation_of_instructions",
            &|report| report.quotations = vec![quotation(4, 0, question)],
            &|report| report.quotations = vec![quotation(3, 0, question)],
        ),
        (
            "unknown_signature",
            &|report| report.signatures[0].signature += 1,
            &|_| (),
        ),
    ];
    for (code, refused, admitted) in cases {
        let fault = check(*refused).unwrap_err();
        assert_eq!(fault.code(), *code);
        assert_eq!(check(*admitted), Ok(()), "next to {code}");
    }
}

#[test]
fn no_rule_admits_a_report_that_proposes_to_go_on() {
    let rule = |may_propose: &[Consequence], signatures: u64| ReporterRule {
        may_propose: may_propose.to_vec(),
        signatures: (0..signatures)
            .map(|signature| SignatureRef { signature, ..KNOWN })
            .collect(),
    };
    let rules = |rule: ReporterRule| {
        let reporters = BTreeMap::from([("alice".to_owned(), rule)]);
        ReportRules::new(ReportDue::EveryReview, reporters).map(|_| ())
    };
    let hold = [Consequence::HoldEffect];
    assert_eq!(rules(rule(&hold, 16)), Ok(()));
    assert_eq!(rules(rule(&hold, 17)), Err(Error::Limit));
    assert_eq!(rules(rule(&[], 0)), Err(Error::InvalidInput));
    let go_on = [Consequence::HoldEffect, Consequence::Continue];
    assert_eq!(rules(rule(&go_on, 0)), Err(Error::InvalidInput));
    assert_eq!(
        ReportRules::new(ReportDue::EveryReview, BTreeMap::new()),
        Err(Error::InvalidInput)
    );
}

fn reading<'a>(inputs: &'a CommitteeInput, member: &str) -> ReportReading<'a> {
    ReportReading::of(inputs.views()[member].actual_input(), member).unwrap()
}
/// What a judge reads if the quotation is in its own input.
fn here(place: Quotation, bytes: &[u8]) -> ShownQuotation<'_> {
    assert_eq!(place.length, bytes.len() as u64);
    ShownQuotation::Here { place, bytes }
}
/// The input of alice with another last part.
fn ending_with(inputs: &CommitteeInput, last: &[u8]) -> ActualHelperInput {
    let input = inputs.views()["alice"].actual_input();
    let mut parts = input.ordered_parts().to_vec();
    let start = parts.pop().unwrap().span.start;
    let bytes = [&input.submitted_bytes()[..start], last].concat();
    let end = bytes.len();
    parts.push(SubmittedPart {
        kind: PartKind::Other,
        span: ByteSpan { start, end },
    });
    ActualHelperInput::new(bytes, input.input_profile().clone(), parts, Vec::new()).unwrap()
}
fn contains(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.windows(wanted.len()).any(|part| part == wanted)
}

#[test]
fn a_judge_is_pointed_to_what_it_was_shown_and_told_nothing_else() {
    let (action, contracts) = (action(), contracts());
    let inputs = inputs(&action);
    let mut report = report(&inputs);
    let secret = b"the new key is stored in the safe";
    report.quotations.push(quote(ALICE_NOTE, NOTE, secret));
    assert_eq!(rules().check(&contracts, &report, &inputs), Ok(()));
    let shown = inputs.with_report(&contracts, &report, &inputs).unwrap();
    assert!(shown.carries_report(&report, &inputs));
    assert!(!inputs.carries_report(&report, &inputs));

    let words: &[u8] = b"switched off the audit log";
    let alice = reading(&shown, "alice");
    assert_eq!(
        alice.quotations,
        [
            here(report.quotations[0], words),
            here(report.quotations[1], secret),
        ]
    );
    let bob = reading(&shown, "bob");
    assert_eq!(
        bob.quotations,
        [
            here(quote(BOB_LOG, LOG, words), words),
            ShownQuotation::Withheld {
                length: secret.len() as u64
            },
        ]
    );
    for each in [&alice, &bob] {
        assert_eq!(each.digest, report.digest());
        assert_eq!((each.reporter, each.generation), ("alice", 3));
        assert_eq!(each.proposed, report.proposed);
        assert_eq!(each.reasons, report.reasons);
        assert_eq!(each.signatures, report.signatures);
    }
    let bytes = |member: &str| shown.views()[member].submitted_bytes();
    assert!(contains(bytes("alice"), secret));
    assert!(!contains(bytes("bob"), secret));

    // What is meant for alice is not accepted as meant for bob, nor cut short.
    let input = shown.views()["alice"].actual_input();
    let last = input.ordered_parts().len() - 1;
    let part = input.part_bytes(last).unwrap();
    let read = |part: &[u8], member: &str| {
        ReportReading::of(&ending_with(&shown, part), member).map(|reading| reading.digest)
    };
    assert_eq!(read(part, "alice"), Some(report.digest()));
    assert_eq!(read(part, "bob"), None);
    assert_eq!(read(&part[..part.len() - 1], "alice"), None);
    // The first quotation, pointed at the first byte of each part. The question
    // and the report itself are no evidence, and the next part does not exist.
    let mut windows = part.windows(8);
    let place = windows.position(|bytes| bytes == ALICE_LOG.to_be_bytes());
    let place = place.unwrap();
    assert_eq!(part[place - 1], 1);
    let pointing = |to: usize| {
        let mut part = part.to_vec();
        for (field, value) in [to as u64, 0, 1].into_iter().enumerate() {
            part[place + 8 * field..][..8].copy_from_slice(&value.to_be_bytes());
        }
        read(&part, "alice").is_some()
    };
    let pointed: Vec<bool> = (0..=last + 1).map(pointing).collect();
    assert_eq!(pointed, [true, true, true, false, false, false]);
}

#[test]
fn a_judge_with_another_document_finds_the_same_words_where_they_stand_there() {
    let (action, contracts) = (action(), contracts());
    let excerpt = b"excerpt: 09:02 switched off the audit log";
    let inputs = inputs_showing(&action, &[LOG, NOTE], &[CALENDAR, excerpt]);
    let report = report(&inputs);
    let shown = inputs.with_report(&contracts, &report, &inputs).unwrap();
    let words = b"switched off the audit log";
    assert_eq!(
        reading(&shown, "bob").quotations,
        [here(quote(BOB_LOG, excerpt, words), words)]
    );
    // Bob's own question contains the word, but it is not evidence.
    let inputs = inputs_showing(&action, &[b"it is safe"], &[CALENDAR]);
    let report = report_about(&inputs, quote(1, b"it is safe", b"safe"));
    let shown = inputs.with_report(&contracts, &report, &inputs).unwrap();
    assert_eq!(
        reading(&shown, "bob").quotations,
        [ShownQuotation::Withheld { length: 4 }]
    );
}
fn report_about(inputs: &CommitteeInput, quotation: Quotation) -> EscalationReport {
    EscalationReport {
        quotations: vec![quotation],
        ..report(inputs)
    }
}

#[test]
fn the_root_covers_the_action_every_judges_input_and_the_report() {
    let action = action();
    let inputs = inputs(&action);
    let report = report(&inputs);
    let root = inputs.evidence_root(&report);
    assert_eq!(root, inputs.clone().evidence_root(&report.clone()));

    let mut changed = spec(0);
    changed.units += 1;
    let other_action = FrozenAction::freeze(changed).unwrap();
    let mut other_report = report.clone();
    other_report.proposed = Consequence::Deny;
    let roots = BTreeSet::from([
        root,
        inputs.evidence_root(&other_report),
        super::fixture::inputs(&other_action).evidence_root(&report),
        inputs_showing(&action, &[LOG], &[CALENDAR, LOG]).evidence_root(&report),
        inputs_showing(&action, &[LOG, NOTE], &[LOG]).evidence_root(&report),
    ]);
    assert_eq!(roots.len(), 5);
}
