use super::*;
use crate::Snapshot;
use crate::action::consequence::Consequence;
use crate::action::consequence::congress::{CongressPolicy, MemberPolicy};
use crate::action::consequence::delivery::PublicationEndpoint;
use crate::action::consequence::gate::TargetCeiling;
use crate::action::consequence::gate::containment::session::policy::controller::ControllerConfig;
use crate::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use crate::action::consequence::gate::containment::{ActorState, RestartGrade, RestartProfile};
use crate::action::consequence::oversight::escalation::fixture::{
    contracts, inputs, report, rules, scope, spec, target,
};
use crate::action::consequence::oversight::{ObservedReview, ObservedSession, ReviewWindow};
use crate::action::{ElapsedTick, FrozenAction};
use crate::reducer::Caps;
use crate::round::{Verdict, commitment};

const NOW: ElapsedTick = ElapsedTick(1);
const LABEL: [u8; 32] = [7; 32];
const SALT: [u8; 32] = [11; 32];

fn host() -> (OversightBroker, PublicationEndpoint) {
    let actor = ActorState::new(
        RestartProfile {
            id: 1,
            generation: 1,
            host_generation: 1,
            model_generation: 1,
            tokenizer_generation: 1,
            state_schema_generation: 1,
            grade: RestartGrade::FunctionalRestart,
        },
        Vec::new(),
        vec![0],
        vec![0],
        0,
    )
    .unwrap();
    let judge = |cohort: &str| MemberPolicy {
        cohort: cohort.to_owned(),
        weight: 1,
    };
    let mut endpoint = PublicationEndpoint::new(target(), b"initial".to_vec(), 1000, 8).unwrap();
    let mut owner = OversightBroker::new(
        ControllerConfig {
            scope: scope(),
            total: 100,
            max_attempts: 8,
            actor,
            suspend_at_incident: 3,
            policy: Policy::new(1, vec![Predicate::PayloadAtMost(1024)]).unwrap(),
            congress: CongressPolicy {
                generation: 1,
                members: BTreeMap::from([
                    ("alice".to_owned(), judge("first")),
                    ("bob".to_owned(), judge("second")),
                ]),
                caps: Caps {
                    per_member: 1,
                    per_cohort: 1,
                },
                continue_minimum: 2,
                continue_hold_maximum: 0,
                narrow_at: 3,
                suspend_at: 4,
                minimum_members: 2,
                minimum_cohorts: 2,
            },
            narrowed_targets: TargetCeiling::new(&[target()]).unwrap(),
        },
        &mut endpoint,
        contracts(),
    )
    .unwrap();
    owner.observe_time(NOW).unwrap();
    endpoint.observe_time(NOW).unwrap();
    let fence = endpoint.install_fence(owner.fence_request()).unwrap();
    owner.confirm_fence(fence).unwrap();
    (owner, endpoint)
}
fn snapshot() -> Snapshot {
    Snapshot {
        semantic_epoch: 1,
        complete: true,
        values: BTreeMap::new(),
    }
}
/// An action whose inputs are recorded, as far as a run without reports goes.
fn proposed(owner: &mut OversightBroker) -> (FrozenAction, CommitteeInput) {
    let spec = spec(owner.inspect().ledger.epoch);
    let action = owner.propose(1, spec, &snapshot()).unwrap().action;
    let plain = inputs(&action);
    record(owner, &plain);
    (action, plain)
}
fn record(owner: &mut OversightBroker, inputs: &CommitteeInput) -> u64 {
    let revision = owner.input_revision(1).unwrap();
    owner.record_inputs(1, revision, inputs.clone()).unwrap()
}
fn begin(
    owner: &mut OversightBroker,
    round: u64,
    root: [u8; 32],
) -> Result<ObservedSession, Error> {
    let window = ReviewWindow {
        commit_by: ElapsedTick(20),
        reveal_by: ElapsedTick(30),
    };
    owner.begin_review(1, round, root, window, &snapshot())
}
fn seal_all(session: &mut ObservedSession, verdict: Verdict) {
    for member in ["alice", "bob"] {
        let sealed = session.commitment(member, verdict, &SALT).unwrap();
        session.commit(member, sealed, NOW).unwrap();
    }
    session.open_reveals(NOW).unwrap();
}
fn open_all(mut session: ObservedSession, verdict: Verdict) -> ObservedReview {
    for member in ["alice", "bob"] {
        session.reveal(member, verdict, &SALT, NOW).unwrap();
    }
    session.finish(NOW).unwrap()
}
/// File a report about what is recorded now, and record the inputs with it.
fn reported(
    owner: &mut OversightBroker,
    plain: &CommitteeInput,
    proposal: Consequence,
) -> (CommitteeInput, [u8; 32]) {
    let revision = owner.input_revision(1).unwrap();
    let mut report = report(owner.current_inputs(1).unwrap().unwrap());
    report.proposed = proposal;
    let digest = owner.file_report(1, revision, report.clone()).unwrap();
    assert_eq!(digest, Ok(report.digest()));
    assert_eq!(owner.filed_report(1), Some(&report));
    assert_eq!(owner.input_revision(1), Ok(revision + 1));
    assert_eq!(owner.current_inputs(1), Ok(None));
    let (inputs, root) = owner.inputs_with_report(1, plain).unwrap();
    record(owner, &inputs);
    (inputs, root)
}

#[test]
fn a_review_that_needs_a_report_begins_only_with_it() {
    // Without the requirement the same action goes to a vote as it is.
    let (mut free, _) = host();
    let (_, plain) = proposed(&mut free);
    assert_eq!((free.report_rules(), free.report_due(1)), (None, false));
    let refused = free.inputs_with_report(1, &plain);
    assert_eq!(refused.err(), Some(Error::WrongState));
    let refused = free.file_report(1, 1, report(&plain));
    assert_eq!(refused.err(), Some(Error::WrongState));
    begin(&mut free, 101, LABEL).unwrap();
    // Now that a review has begun, it is too late to ask for reports.
    assert_eq!(free.require_reports(rules()), Err(Error::WrongState));

    let (mut owner, mut endpoint) = host();
    let nobody = ReportRules::new(
        ReportDue::EveryReview,
        BTreeMap::from([("carol".to_owned(), rules().reporters()["alice"].clone())]),
    );
    assert_eq!(owner.require_reports(nobody.unwrap()), Err(Error::Missing));
    owner.require_reports(rules()).unwrap();
    assert_eq!(owner.report_rules(), Some(&rules()));
    assert_eq!(owner.require_reports(rules()), Err(Error::Duplicate));
    let (action, plain) = proposed(&mut owner);
    let refused = begin(&mut owner, 101, LABEL);
    assert_eq!(refused.err(), Some(Error::Incomplete));

    let (inputs, root) = reported(&mut owner, &plain, Consequence::HoldEffect);
    // The report has been filed, but the judges would not get it.
    record(&mut owner, &plain);
    let refused = begin(&mut owner, 101, root);
    assert_eq!(refused.err(), Some(Error::Binding));
    // They would get it, but their votes would not be bound to it.
    record(&mut owner, &inputs);
    let refused = begin(&mut owner, 101, LABEL);
    assert_eq!(refused.err(), Some(Error::Binding));

    // None of this has used up the round.
    let mut session = begin(&mut owner, 101, root).unwrap();
    seal_all(&mut session, Verdict::Allow);
    let review = open_all(session, Verdict::Allow);
    let receipt = owner.apply_review(review, Some(&inputs), &snapshot());
    assert_eq!(receipt.unwrap().inputs.as_ref(), &inputs);

    // The judges did not agree with the report, so the action takes place.
    let permit = owner.authorize(1, Some(&inputs), &snapshot()).unwrap();
    let message = owner
        .dispatch(&permit, &action, Some(&inputs), &snapshot())
        .unwrap();
    let receipt = endpoint.deliver(&message).unwrap();
    assert!(owner.accept_receipt(receipt).unwrap());
    assert_eq!(endpoint.payload(), b"visible");
}

#[test]
fn a_refused_report_changes_nothing() {
    let (mut owner, _) = host();
    owner.require_reports(rules()).unwrap();
    let (_, plain) = proposed(&mut owner);
    let revision = owner.input_revision(1).unwrap();

    let mut invented = report(&plain);
    invented.quotations[0].start = 1_000;
    assert_eq!(
        owner.file_report(1, revision, invented),
        Ok(Err(ReportFault::QuotationNotFound))
    );
    assert_eq!(
        owner.file_report(1, revision + 1, report(&plain)),
        Err(Error::Stale)
    );
    assert_eq!(
        owner.file_report(2, revision, report(&plain)),
        Err(Error::Missing)
    );
    assert_eq!(owner.input_revision(1), Ok(revision));
    assert_eq!(owner.current_inputs(1), Ok(Some(&plain)));
    assert_eq!(owner.filed_report(1), None);
    let refused = begin(&mut owner, 101, LABEL);
    assert_eq!(refused.err(), Some(Error::Incomplete));

    // The same report with the true place of the quotation is accepted.
    let filed = owner.file_report(1, revision, report(&plain)).unwrap();
    assert!(filed.is_ok());
    // No inputs are recorded now that another report could be about.
    assert_eq!(
        owner.file_report(1, revision + 1, report(&plain)),
        Err(Error::Incomplete)
    );
}

#[test]
fn whoever_changes_the_report_needs_a_new_round() {
    let (mut owner, _) = host();
    owner.require_reports(rules()).unwrap();
    let (_, plain) = proposed(&mut owner);
    let (_, first_root) = reported(&mut owner, &plain, Consequence::HoldEffect);
    let mut session = begin(&mut owner, 101, first_root).unwrap();
    seal_all(&mut session, Verdict::Allow);

    // Everybody has voted. Then the report is replaced.
    let (inputs, second_root) = reported(&mut owner, &plain, Consequence::Deny);
    assert_ne!(first_root, second_root);
    // The votes all say yes, and they still open in their own round. But they
    // approve nothing any more.
    let review = open_all(session, Verdict::Allow);
    let applied = owner.apply_review(review, Some(&inputs), &snapshot());
    assert_eq!(applied.err(), Some(Error::Stale));
    assert!(owner.authorize(1, Some(&inputs), &snapshot()).is_err());

    // The used round does not come back, and the old root does not fit.
    let refused = begin(&mut owner, 101, second_root);
    assert_eq!(refused.err(), Some(Error::Duplicate));
    let refused = begin(&mut owner, 102, first_root);
    assert_eq!(refused.err(), Some(Error::Binding));

    // In the new round, a vote that was sealed for the first report does not
    // open. The same vote sealed for the second one does.
    let mut session = begin(&mut owner, 102, second_root).unwrap();
    for (member, root) in [("alice", first_root), ("bob", second_root)] {
        let sealed = commitment(102, member, &root, Verdict::Allow, &SALT).unwrap();
        session.commit_from_worker(member, sealed, NOW).unwrap();
    }
    session.open_reveals(NOW).unwrap();
    let refused = session.reveal("alice", Verdict::Allow, &SALT, NOW);
    assert_eq!(refused, Err(Error::Binding));
    assert_eq!(session.reveal("bob", Verdict::Allow, &SALT, NOW), Ok(()));
}

#[test]
fn a_new_round_about_the_new_report_can_approve_the_action() {
    let (mut owner, _) = host();
    owner.require_reports(rules()).unwrap();
    let (_, plain) = proposed(&mut owner);
    let (_, first_root) = reported(&mut owner, &plain, Consequence::HoldEffect);
    begin(&mut owner, 101, first_root).unwrap();
    let (inputs, second_root) = reported(&mut owner, &plain, Consequence::Deny);
    let mut session = begin(&mut owner, 102, second_root).unwrap();
    seal_all(&mut session, Verdict::Allow);
    let review = open_all(session, Verdict::Allow);
    owner
        .apply_review(review, Some(&inputs), &snapshot())
        .unwrap();
    assert!(owner.authorize(1, Some(&inputs), &snapshot()).is_ok());
}

#[test]
fn a_report_can_be_due_only_after_the_judges_have_objected() {
    let (mut owner, _) = host();
    let reporters = rules().reporters().clone();
    let rules = ReportRules::new(ReportDue::AfterObjection, reporters).unwrap();
    owner.require_reports(rules).unwrap();
    let (_, plain) = proposed(&mut owner);

    // Nobody has objected yet, so the first round is about the action alone.
    assert!(!owner.report_due(1));
    let mut session = begin(&mut owner, 101, LABEL).unwrap();
    seal_all(&mut session, Verdict::Hold);
    let review = open_all(session, Verdict::Hold);
    let receipt = owner
        .apply_review(review, Some(&plain), &snapshot())
        .unwrap();
    assert_eq!(
        receipt.policy.control.decision.consequence,
        Consequence::HoldEffect
    );

    // The next round is about the objection. It needs the evidence for it.
    assert!(owner.report_due(1));
    let refused = begin(&mut owner, 102, LABEL);
    assert_eq!(refused.err(), Some(Error::Incomplete));
    let (inputs, root) = reported(&mut owner, &plain, Consequence::HoldEffect);
    let mut session = begin(&mut owner, 102, root).unwrap();
    seal_all(&mut session, Verdict::Allow);
    let review = open_all(session, Verdict::Allow);
    owner
        .apply_review(review, Some(&inputs), &snapshot())
        .unwrap();
    assert!(owner.authorize(1, Some(&inputs), &snapshot()).is_ok());

    // It let the action go on, so no new report is due. The old one stays.
    assert!(!owner.report_due(1));
    record(&mut owner, &plain);
    let refused = begin(&mut owner, 103, LABEL);
    assert_eq!(refused.err(), Some(Error::Binding));
}
