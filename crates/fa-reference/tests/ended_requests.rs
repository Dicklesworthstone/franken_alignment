//! Who had the last word on each request of the actor, read from the stored history.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod support;
use fa_reference::Error;
use fa_reference::action::consequence::delivery::StopRequest;
use fa_reference::action::consequence::delivery::persistent::{FilePermit, JournalError};
use fa_reference::action::consequence::delivery::persistent::observed::containment::FileResetRequest;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::decisions::{
    EndedRequest, EndedRequests, LastWord,
};
use fa_reference::action::consequence::delivery::persistent::observed::*;
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::oversight::actor::ActorOutcome;
use fa_reference::action::{ElapsedTick, FrozenAction};
use fa_reference::round::Verdict;
use support::*;

/// Submit a request that is admitted.
fn ask(host: &mut FileOversight, request: u64) -> (u64, FrozenAction) {
    let spec = spec(host, b"publish");
    let status = host
        .submit_request(host.revision(), request, spec, snapshot())
        .unwrap();
    let FileRequestDisposition::Admitted { attempt, .. } = status.disposition else {
        panic!("not admitted: {status:?}");
    };
    (attempt, host.request_action(request).unwrap().clone())
}

/// One review in which beta is for it, and alpha votes as given.
fn review(
    host: &mut FileOversight,
    (attempt, action): &(u64, FrozenAction),
    round: u64,
    alpha: Verdict,
) {
    let inputs = inputs(action, &round.to_be_bytes());
    let expected = host.input_revision(*attempt).unwrap();
    host.record_inputs(host.revision(), *attempt, expected, inputs.clone())
        .unwrap();
    let window = window(host);
    host.begin_review(host.revision(), *attempt, round, ROOT, window, snapshot())
        .unwrap();
    let votes = [("alpha", alpha), ("beta", Verdict::Allow)];
    for (member, verdict) in votes {
        commit(host, round, member, verdict);
    }
    host.open_reveals(host.revision(), round).unwrap();
    for (member, verdict) in votes {
        host.reveal_review(host.revision(), round, member, verdict, salt(member))
            .unwrap();
    }
    host.finish_review(host.revision(), round, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
}

/// Take the automatic key for a request that the judges let through in `round`, and
/// ask the person.
fn ask_person(
    host: &mut FileOversight,
    (attempt, action): &(u64, FrozenAction),
    round: u64,
) -> (FilePermit, FileHumanRequest) {
    let inputs = inputs(action, &round.to_be_bytes());
    let automatic = host
        .authorize(host.revision(), *attempt, &inputs, snapshot())
        .unwrap();
    let until = ElapsedTick(host.inspect().control.ledger.elapsed.unwrap().0 + 30);
    let question = host
        .request_human_approval(host.revision(), round + 1000, *attempt, &inputs, until)
        .unwrap();
    (automatic, question)
}

fn read(root: &Directory) -> EndedRequests {
    let store = root.store();
    let mut replay = FileOversight::begin_read_situation(&store, &profile(), None).unwrap();
    let total = replay.progress().total_events;
    while replay.progress().checked_events < total {
        replay.advance(64).unwrap();
    }
    let ended = replay.finish_ended_requests().unwrap();
    assert_eq!(ended.basis.journal_revision, total as u64);
    ended
}

#[test]
fn four_requests_get_the_same_word_and_only_the_history_says_why() {
    use ActorOutcome::{CancelledBeforeDispatch, Denied, Executed, NotAdmitted};
    let root = Directory::new();
    let (mut host, reviewer) = create(&root);
    let actor = host.actor_snapshot().unwrap().actor_revision;
    let epoch = host.inspect().control.ledger.epoch;
    let saved = host
        .capture_actor_checkpoint(host.revision(), 1, actor, epoch)
        .unwrap();

    // Two that no judge sees: the policy forbids one, and one is too dear for the budget.
    let forbidden = spec(&host, b"publish");
    let mut facts = snapshot();
    facts.values.insert(7, b"no".to_vec());
    host.submit_request(host.revision(), 1, forbidden, facts)
        .unwrap();
    let mut dear = spec(&host, b"publish");
    dear.units = 101;
    host.submit_request(host.revision(), 2, dear, snapshot())
        .unwrap();

    // Everybody lets this one through.
    let third = ask(&mut host, 3);
    review(&mut host, &third, 103, Verdict::Allow);
    let (automatic, question) = ask_person(&mut host, &third, 103);
    let revision = host.revision();
    let human = reviewer.approve(&mut host, revision, &question).unwrap();
    let keys = Keys {
        action: third.1.clone(),
        inputs: inputs(&third.1, &103_u64.to_be_bytes()),
        automatic,
        human,
        request: question,
    };
    dispatch(&mut host, &keys);
    host.publish(host.revision(), third.0).unwrap();
    host.reconcile(host.revision(), third.0).unwrap();

    // One judge is against this one.
    let fourth = ask(&mut host, 4);
    review(&mut host, &fourth, 104, Verdict::Deny);
    host.cancel_request(host.revision(), 4).unwrap();

    // The judges let the next one through the second time, and the person does not.
    let fifth = ask(&mut host, 5);
    review(&mut host, &fifth, 105, Verdict::Hold);
    review(&mut host, &fifth, 205, Verdict::Allow);
    let (_, question) = ask_person(&mut host, &fifth, 205);
    let revision = host.revision();
    reviewer.reject(&mut host, revision, &question).unwrap();
    host.cancel_request(host.revision(), 5).unwrap();

    // Everybody is for this one, and the actor no longer wants it.
    let sixth = ask(&mut host, 6);
    review(&mut host, &sixth, 106, Verdict::Allow);
    let (_, question) = ask_person(&mut host, &sixth, 106);
    let revision = host.revision();
    reviewer.approve(&mut host, revision, &question).unwrap();
    host.cancel_request(host.revision(), 6).unwrap();

    // The judges are for this one, and it is taken back all the same.
    let seventh = ask(&mut host, 7);
    review(&mut host, &seventh, 107, Verdict::Allow);
    let state = host.inspect();
    let back = FileResetRequest {
        operation: 7,
        expected_control_sequence: state.control.sequence,
        expected_actor_revision: actor,
        expected_authority_epoch: epoch,
        binding: ReviewBinding {
            round: 1000,
            evidence_root: ROOT,
            reducer_generation: 1,
        },
        retained_targets: vec![state.target],
    };
    host.withdraw_and_reset_actor(host.revision(), &saved, back)
        .unwrap();

    // Nobody has decided on the last one yet.
    ask(&mut host, 8);

    let row = |request, answer, last_word, reviews| EndedRequest {
        request,
        answer,
        last_word,
        reviews,
    };
    let mut expected = vec![
        row(1, Denied, LastWord::Rule, 0),
        row(2, NotAdmitted, LastWord::Rule, 0),
        row(3, Executed, LastWord::LetThrough, 1),
        row(4, CancelledBeforeDispatch, LastWord::Judges, 1),
        row(5, CancelledBeforeDispatch, LastWord::Person, 2),
        row(6, CancelledBeforeDispatch, LastWord::Other, 1),
        row(7, CancelledBeforeDispatch, LastWord::Draw, 1),
    ];
    let now = read(&root);
    assert_eq!((&now.ended, now.open), (&expected, 1));

    // A stop ends it without anybody's word on it, and changes no other row.
    let state = host.inspect().control;
    let stop = StopRequest {
        operation: 1,
        expected_control_sequence: state.sequence,
        expected_authority_epoch: state.ledger.epoch,
    };
    host.request_stop(host.revision(), stop).unwrap();
    expected.push(row(8, CancelledBeforeDispatch, LastWord::Other, 0));
    let after = read(&root);
    assert_eq!((after.ended, after.open), (expected, 0));
}

#[test]
fn a_yes_on_changed_evidence_is_nobodys_word_until_the_judges_decide_again() {
    use Verdict::{Allow, Hold};
    for (first, again, last_word, reviews) in [
        (Allow, None, LastWord::Other, 0),
        (Allow, Some(Allow), LastWord::Other, 1),
        (Allow, Some(Hold), LastWord::Judges, 1),
        // A no does not need the evidence to be as it was.
        (Hold, None, LastWord::Judges, 1),
    ] {
        let root = Directory::new();
        let (mut host, _reviewer) = create(&root);
        let only = ask(&mut host, 1);
        let old = inputs(&only.1, b"what the judges read");
        host.record_inputs(host.revision(), only.0, 0, old).unwrap();
        let window = window(&host);
        host.begin_review(host.revision(), only.0, 101, ROOT, window, snapshot())
            .unwrap();
        votes(&mut host, 101, first);
        let new = inputs(&only.1, b"what it says by now");
        let result = host
            .finish_review(host.revision(), 101, Some(&new), snapshot())
            .unwrap();
        let refused = (first == Allow).then_some(Error::Stale);
        assert_eq!(result.err(), refused);
        if let Some(alpha) = again {
            review(&mut host, &only, 201, alpha);
        }
        host.cancel_request(host.revision(), 1).unwrap();
        let expected = EndedRequest {
            request: 1,
            answer: ActorOutcome::CancelledBeforeDispatch,
            last_word,
            reviews,
        };
        assert_eq!(read(&root).ended, [expected], "{first:?} {again:?}");
    }
}

#[test]
fn a_part_of_a_history_gives_no_answer() {
    let root = Directory::new();
    let (mut host, _reviewer) = create(&root);
    ask(&mut host, 1);
    let begin = || FileOversight::begin_read_situation(root.store(), &profile(), None).unwrap();
    let mut replay = begin();
    replay.advance(1).unwrap();
    assert!(replay.progress().checked_events < replay.progress().total_events);
    assert_eq!(
        replay.finish_ended_requests().unwrap_err(),
        JournalError::Contract(Error::Incomplete)
    );
    // The same history, read to its end, does.
    let whole = read(&root);
    assert_eq!((whole.ended.len(), whole.open), (0, 1));
}
