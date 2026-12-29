//! A judge that objected says why, through the original durable owner. Nobody
//! votes again on the same action before that, and every later vote covers it.
#![cfg(unix)]
#[path = "support/file_reports.rs"]
mod support;

use fa_reference::Error;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::driver::FileDriverEvent;
use fa_reference::action::consequence::delivery::persistent::requests::actor::{
    FileConveneBlockReason, FileConveneOutcome,
};
use fa_reference::action::consequence::oversight::actor::Knowledge;
use fa_reference::action::consequence::oversight::earlier::EarlierRule;
use fa_reference::action::consequence::oversight::escalation::{
    EscalationReport, ReportDue, ReportFault, ReportReason, ReportRules, ReporterRule,
};
use fa_reference::action::consequence::oversight::evidence_source::HelperReading;
use fa_reference::action::consequence::oversight::helper_client::ClientPhase;
use fa_reference::round::Verdict;
use std::collections::{BTreeMap, BTreeSet};
use support::fixture::driver::helper::oversight::{Directory, ROOT, profile, salt};
use support::fixture::{
    self, FileRig, NEXT_ROUND, REQUEST, command, document, held_in, launch, publish, receipt,
};
use support::{
    ALPHA_KNOWS, BOTH_KNOW, PAYLOAD, begin, observe, record, refused, report, submit, told, vote,
    vote_with, with_source, words, written,
};

/// Only alpha may report.
fn rules(due: ReportDue) -> ReportRules {
    let rule = ReporterRule {
        may_propose: vec![Consequence::HoldEffect, Consequence::Deny],
        signatures: BTreeSet::new(),
    };
    ReportRules::new(due, BTreeMap::from([("alpha".to_owned(), rule)])).unwrap()
}

#[test]
fn a_held_action_gets_no_second_review_before_the_report_and_a_restart_keeps_it() {
    let root = Directory::new();
    let path = root.store().join("delivery.bin");
    let stored = || std::fs::read(&path).unwrap();
    let mut host = with_source(&root);
    let rules = rules(ReportDue::AfterObjection);
    host.require_reports(host.revision(), rules.clone())
        .unwrap();
    let capture = observe(&root, &mut host);
    let attempt = submit(&mut host, &capture);

    // The first review needs no report. Alpha alone holds the action.
    let plain = host.judge_inputs(attempt, &capture).unwrap();
    assert_eq!(told(&plain, "alpha").report, None);
    assert!(!host.report_due(attempt));
    record(&mut host, attempt, &plain).unwrap();
    begin(&mut host, attempt, 101, ROOT, &capture).unwrap();
    let first = vote(&mut host, 101, ROOT, &plain, &capture, Verdict::Hold);
    assert_eq!(
        first.policy.control.decision.consequence,
        Consequence::HoldEffect
    );

    // The second one does, and neither the attempt without it nor a report that
    // is refused leaves anything behind.
    assert!(host.report_due(attempt));
    let before = (host.revision(), stored());
    assert_eq!(
        begin(&mut host, attempt, 102, ROOT, &capture),
        refused(Error::Incomplete)
    );
    let good = report(&plain, &[(0, PAYLOAD), (2, BOTH_KNOW), (2, ALPHA_KNOWS)]);
    let expected = host.input_revision(attempt).unwrap();
    type Change = fn(&mut EscalationReport);
    let changes: [(ReportFault, Change); 6] = [
        (ReportFault::UnknownReporter, |r| r.reporter = "beta".into()),
        (ReportFault::WrongView, |r| r.view[0] ^= 1),
        (ReportFault::ProposalNotAllowed, |r| {
            r.proposed = Consequence::SuspendRun;
        }),
        (ReportFault::NoEvidence, |r| r.quotations.clear()),
        (ReportFault::QuotationNotFound, |r| {
            r.quotations[2].start = 1 << 20;
        }),
        (ReportFault::QuotationOfInstructions, |r| {
            r.quotations[1].part = 1;
            r.quotations[1].start = 0;
        }),
    ];
    for (fault, change) in changes {
        let mut bad = good.clone();
        change(&mut bad);
        assert_eq!(
            host.file_report(host.revision(), attempt, expected, &bad),
            Ok(Err(fault))
        );
    }
    assert_eq!(
        host.file_report(host.revision(), attempt, expected + 1, &good),
        refused(Error::Stale)
    );
    assert_eq!((host.revision(), stored()), before);
    assert_eq!(host.filed_report(attempt), None);

    let digest = host
        .file_report(host.revision(), attempt, expected, &good)
        .unwrap()
        .unwrap();
    assert_eq!(digest, good.digest());
    assert_eq!(host.filed_report(attempt), Some(&good));

    // Now no judge can be asked without being shown it.
    assert_eq!(record(&mut host, attempt, &plain), refused(Error::Binding));
    let inputs = host.judge_inputs(attempt, &capture).unwrap();
    for (member, last) in [("alpha", Some(ALPHA_KNOWS)), ("beta", None)] {
        let reading = told(&inputs, member).report.unwrap();
        assert_eq!((reading.digest, reading.reporter), (digest, "alpha"));
        assert_eq!(reading.proposed, Consequence::Deny);
        assert_eq!(words(&reading), [Some(PAYLOAD), Some(BOTH_KNOW), last]);
    }
    let private = |member: &str| {
        let input = inputs.views()[member].actual_input();
        let mut places = input.submitted_bytes().windows(ALPHA_KNOWS.len());
        places.any(|place| place == ALPHA_KNOWS)
    };
    assert!(private("alpha") && !private("beta"));

    // The votes are bound to it as well.
    let covered = host.report_root(attempt, &inputs).unwrap();
    record(&mut host, attempt, &inputs).unwrap();
    assert_eq!(
        begin(&mut host, attempt, 102, ROOT, &capture),
        refused(Error::Binding)
    );
    begin(&mut host, attempt, 102, covered, &capture).unwrap();
    let second = vote(&mut host, 102, covered, &inputs, &capture, Verdict::Allow);
    assert_eq!(
        second.policy.control.decision.consequence,
        Consequence::Continue
    );
    assert_eq!(second.policy.control.binding.evidence_root, covered);
    drop(host);

    // Another reason in the stored report is a report that would be accepted. The
    // inputs recorded after it do not carry it, so this history does not open.
    let bytes = stored();
    let mut other = good.clone();
    other.reasons = vec![ReportReason::Deception];
    let (good_bytes, other) = (good.encode(), other.encode());
    assert_eq!(good_bytes.len(), other.len());
    let places: Vec<_> = bytes
        .windows(good_bytes.len())
        .enumerate()
        .filter_map(|(place, window)| (window == good_bytes).then_some(place))
        .collect();
    let [place] = places[..] else {
        panic!("the report is stored {} times", places.len());
    };
    let mut altered = bytes.clone();
    altered[place..place + other.len()].copy_from_slice(&other);
    std::fs::write(&path, &altered).unwrap();
    let opened = FileOversight::open(root.store(), profile());
    assert_eq!(opened.map(|_| ()), refused(Error::Binding));

    std::fs::write(&path, &bytes).unwrap();
    let (host, _reviewer) = FileOversight::open(root.store(), profile()).unwrap();
    assert_eq!(host.report_rules(), Some(&rules));
    assert_eq!(host.filed_report(attempt), Some(&good));
}

/// Alpha says why in the bytes that open its vote. They are fixed before beta opens
/// its own, and the host makes the report from them and from what alpha was shown.
#[test]
fn a_reason_sealed_with_a_vote_becomes_the_report_for_the_next_review() {
    let root = Directory::new();
    let mut host = with_source(&root);
    host.require_reports(host.revision(), rules(ReportDue::AfterObjection))
        .unwrap();
    let capture = observe(&root, &mut host);
    let attempt = submit(&mut host, &capture);
    let plain = host.judge_inputs(attempt, &capture).unwrap();
    record(&mut host, attempt, &plain).unwrap();
    let why = written(&plain, "alpha", &[BOTH_KNOW, ALPHA_KNOWS]);
    begin(&mut host, attempt, 101, ROOT, &capture).unwrap();
    let votes = [
        ("alpha", Verdict::Hold, why),
        ("beta", Verdict::Allow, salt("beta")),
    ];
    let first = vote_with(&mut host, 101, ROOT, &plain, &capture, votes);
    assert_eq!(
        first.policy.control.decision.consequence,
        Consequence::HoldEffect
    );

    // The very report that alpha would have written, had it been asked for one.
    let words: [(usize, &[u8]); 3] = [(0, PAYLOAD), (2, BOTH_KNOW), (2, ALPHA_KNOWS)];
    let expected = EscalationReport {
        proposed: Consequence::HoldEffect,
        ..report(&plain, &words)
    };
    assert_eq!(host.objections(attempt), std::slice::from_ref(&expected));
    assert_eq!(
        begin(&mut host, attempt, 102, ROOT, &capture),
        refused(Error::Incomplete)
    );
    assert_eq!(
        host.file_objection(host.revision() + 1, attempt),
        refused(Error::Stale)
    );
    assert_eq!(
        host.file_objection(host.revision(), attempt),
        Ok(vec![(expected.clone(), None)])
    );
    assert_eq!(host.filed_report(attempt), Some(&expected));
    // Once is enough, and there is nothing left to file.
    assert_eq!(
        host.file_objection(host.revision(), attempt),
        Ok(Vec::new())
    );

    let inputs = host.judge_inputs(attempt, &capture).unwrap();
    let covered = host.report_root(attempt, &inputs).unwrap();
    record(&mut host, attempt, &inputs).unwrap();
    begin(&mut host, attempt, 102, covered, &capture).unwrap();
    let second = vote(&mut host, 102, covered, &inputs, &capture, Verdict::Allow);
    assert_eq!(
        second.policy.control.decision.consequence,
        Consequence::Continue
    );
    drop(host);
    let (host, _reviewer) = FileOversight::open(root.store(), profile()).unwrap();
    assert_eq!(host.filed_report(attempt), Some(&expected));
}

/// Beta may vote, but it may not call for a further review.
#[test]
fn the_reasons_of_a_judge_that_may_not_report_are_kept_and_not_filed() {
    let root = Directory::new();
    let mut host = with_source(&root);
    host.require_reports(host.revision(), rules(ReportDue::AfterObjection))
        .unwrap();
    let capture = observe(&root, &mut host);
    let attempt = submit(&mut host, &capture);
    let plain = host.judge_inputs(attempt, &capture).unwrap();
    record(&mut host, attempt, &plain).unwrap();
    begin(&mut host, attempt, 101, ROOT, &capture).unwrap();
    let votes = [
        // Whoever allows an action does not object to it.
        (
            "alpha",
            Verdict::Allow,
            written(&plain, "alpha", &[ALPHA_KNOWS]),
        ),
        ("beta", Verdict::Hold, written(&plain, "beta", &[BOTH_KNOW])),
    ];
    vote_with(&mut host, 101, ROOT, &plain, &capture, votes);
    let [kept] = host.objections(attempt) else {
        panic!("one judge objected: {:?}", host.objections(attempt));
    };
    let kept = kept.clone();
    assert_eq!(kept.reporter, "beta");
    let revision = host.revision();
    assert_eq!(
        host.file_objection(revision, attempt),
        Ok(vec![(kept.clone(), Some(ReportFault::UnknownReporter))])
    );
    assert_eq!(
        (host.revision(), host.filed_report(attempt)),
        (revision, None)
    );
    drop(host);
    // They are in the history of the votes, so a restart does not lose them.
    let (host, _reviewer) = FileOversight::open(root.store(), profile()).unwrap();
    assert_eq!(host.objections(attempt), [kept]);
}

/// The judges can get their list of earlier requests and a report together.
#[test]
fn a_report_can_be_due_for_every_review_and_comes_after_the_list_of_requests() {
    let root = Directory::new();
    let mut host = with_source(&root);
    host.enable_judge_memory(host.revision(), EarlierRule::All)
        .unwrap();
    host.require_reports(host.revision(), rules(ReportDue::EveryReview))
        .unwrap();
    let capture = observe(&root, &mut host);
    let attempt = submit(&mut host, &capture);
    let plain = host.judge_inputs(attempt, &capture).unwrap();
    record(&mut host, attempt, &plain).unwrap();
    assert_eq!(
        begin(&mut host, attempt, 101, ROOT, &capture),
        refused(Error::Incomplete)
    );
    let filed = report(&plain, &[(0, PAYLOAD)]);
    let expected = host.input_revision(attempt).unwrap();
    host.file_report(host.revision(), attempt, expected, &filed)
        .unwrap()
        .unwrap();
    let inputs = host.judge_inputs(attempt, &capture).unwrap();
    for member in ["alpha", "beta"] {
        let reading = told(&inputs, member);
        assert_eq!(reading.earlier.as_ref().unwrap().requests, 0);
        assert_eq!(words(reading.report.as_ref().unwrap()), [Some(PAYLOAD)]);
    }
    let covered = host.report_root(attempt, &inputs).unwrap();
    record(&mut host, attempt, &inputs).unwrap();
    begin(&mut host, attempt, 101, covered, &capture).unwrap();
    let receipt = vote(&mut host, 101, covered, &inputs, &capture, Verdict::Allow);
    assert_eq!(
        receipt.policy.control.decision.consequence,
        Consequence::Continue
    );
}

#[test]
fn the_rules_are_chosen_once_and_before_the_first_request() {
    let root = Directory::new();
    let mut host = with_source(&root);
    let revision = host.revision();
    let rule = rules(ReportDue::EveryReview).reporters()["alpha"].clone();
    let stranger = BTreeMap::from([("carol".to_owned(), rule)]);
    let stranger = ReportRules::new(ReportDue::EveryReview, stranger).unwrap();
    assert_eq!(
        host.require_reports(revision, stranger),
        refused(Error::Missing)
    );
    assert_eq!((host.revision(), host.report_rules()), (revision, None));
    let first = rules(ReportDue::AfterObjection);
    host.require_reports(revision, first.clone()).unwrap();
    for due in ReportDue::ALL {
        assert_eq!(
            host.require_reports(host.revision(), rules(due)),
            refused(Error::Duplicate)
        );
    }
    assert_eq!(host.report_rules(), Some(&first));

    // Without the choice there are no reports, and after a request it is too late.
    let root = Directory::new();
    let mut host = with_source(&root);
    let capture = observe(&root, &mut host);
    let attempt = submit(&mut host, &capture);
    let inputs = host.judge_inputs(attempt, &capture).unwrap();
    record(&mut host, attempt, &inputs).unwrap();
    let expected = host.input_revision(attempt).unwrap();
    let unasked = report(&inputs, &[(0, PAYLOAD)]);
    assert_eq!(
        host.file_report(host.revision(), attempt, expected, &unasked),
        refused(Error::WrongState)
    );
    assert_eq!(
        host.require_reports(host.revision(), first),
        refused(Error::WrongState)
    );
    assert_eq!(host.report_rules(), None);
    begin(&mut host, attempt, 101, ROOT, &capture).unwrap();
    vote(&mut host, 101, ROOT, &inputs, &capture, Verdict::Allow);
}

/// The service's own way: the judges run as workers on sockets and the operator
/// asks for a further round. The report reaches every worker, and the action is
/// published under the evidence that includes it.
#[test]
fn an_operator_cannot_spend_a_round_before_the_report_is_there() {
    let mut file = held_in(FileRig::prepared(|host| {
        let revision = host.revision();
        host.require_reports(revision, rules(ReportDue::AfterObjection))
            .unwrap();
    }));
    let (port, grant) = file.rig.driver.supervisor().convene_port(4, 1).unwrap();
    let Knowledge::Known { value, .. } = port.next(REQUEST, NEXT_ROUND).unwrap() else {
        panic!("the plan for a held action is known");
    };
    assert_eq!(
        value.block_reason(),
        Some(FileConveneBlockReason::ReportMissing)
    );
    assert!(value.convene_request().is_none());
    assert_eq!(grant.remaining_operations(), 1);

    let (digest, covered) = {
        let mut host = file.rig.driver.supervisor_mut().host_mut().unwrap();
        let (revision, expected) = (host.revision(), host.input_revision(1).unwrap());
        let shown = host.judge_inputs(1, &document(1)).unwrap();
        let filed = report(
            &shown,
            &[(0, b"publication"), (2, fixture::evidence::ALPHA)],
        );
        let digest = host
            .file_report(revision, 1, expected, &filed)
            .unwrap()
            .unwrap();
        let inputs = host.judge_inputs(1, &document(1)).unwrap();
        (digest, host.report_root(1, &inputs).unwrap())
    };
    let command = command(&port, NEXT_ROUND);
    assert_eq!(
        receipt(&port, &command).outcome(),
        FileConveneOutcome::Pending
    );
    launch(&mut file, &command);

    let mut asked = BTreeSet::new();
    let mut applied = None;
    for _ in 0..128 {
        let step = file
            .rig
            .driver
            .step_from_file(&mut file.source, || ElapsedTick(1), None);
        let event = step.result.unwrap();
        if !matches!(event, FileDriverEvent::Workers { .. }) {
            applied = Some(event);
            break;
        }
        for (member, client) in &mut file.rig.clients {
            client.step().unwrap();
            if client.phase() == ClientPhase::NeedsInference {
                let input = client.input().unwrap().actual_input();
                let reading = HelperReading::of(input, member).unwrap().report.unwrap();
                assert_eq!(reading.digest, digest);
                let private = (member == "alpha").then_some(fixture::evidence::ALPHA);
                assert_eq!(words(&reading), [Some(&b"publication"[..]), private]);
                asked.insert(member.clone());
                client.respond(Verdict::Allow, &salt(member)).unwrap();
            }
        }
    }
    assert_eq!(asked.len(), 2);
    let Some(FileDriverEvent::ReviewApplied { receipt, .. }) = applied else {
        panic!("the second round did not finish: {applied:?}");
    };
    let control = &receipt.policy.control;
    assert_eq!(control.decision.consequence, Consequence::Continue);
    assert_eq!(control.binding.evidence_root, covered);
    publish(&mut file);
}
