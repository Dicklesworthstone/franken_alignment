//! Six attempts to get a milder decision than the judges made, or none at all, against the
//! real durable store. Each one is stopped at a named place for a named reason, and a case
//! that differs in one thing goes through.
//!
//! With `--nocapture` every case prints one JSON line.
#![cfg(unix)]
#[path = "support/file_credibility.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::ActionState;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::annotation::Annotation;
use fa_reference::action::consequence::closure::DecisionClosure;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::containment::{
    FileCheckpoint, FileResetRequest,
};
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
use fa_reference::action::consequence::oversight::learning::{LearningSet, Partition, SplitPlan};
use fa_reference::round::Verdict;
use fixture::ordinary::{ROOT, inputs, spec, votes, window};
use fixture::{Directory, assessment, begin, create, label, profile, review, snapshot, update};
use std::path::PathBuf;

/// The reason of a refusal by the store. Every other outcome fails the case.
fn reason<T: std::fmt::Debug>(refused: Result<T, JournalError>) -> Error {
    match refused {
        Err(JournalError::Contract(error)) => error,
        other => panic!("not refused for a reason: {other:?}"),
    }
}

fn report(case: &str, invariant: &str, stopped_by: &str, reason: &str) {
    println!(
        "{{\"schema\":\"fa.consequence-negative/1\",\"case\":\"{case}\",\"invariant\":\"{invariant}\",\"stopped_by\":\"{stopped_by}\",\"reason\":\"{reason}\"}}"
    );
}

/// FA-INV-004: all judges want to let the action go ahead, and a fact that the policy needs
/// has changed. An exact rule is not put to the vote.
#[test]
fn a_majority_does_not_outvote_an_exact_rule() {
    for (fact, expected, state) in [
        (
            b"ok".as_slice(),
            Consequence::Continue,
            ActionState::Reviewing,
        ),
        (b"no".as_slice(), Consequence::Deny, ActionState::Denied),
    ] {
        let root = Directory::new();
        let (mut host, _human, _evaluator) = create(&root);
        let action = host
            .propose(host.revision(), 1, spec(&host, b"publish"), snapshot())
            .unwrap();
        let shown = inputs(&action, b"what the judges see");
        host.record_inputs(host.revision(), 1, 0, shown.clone())
            .unwrap();
        let mut facts = snapshot();
        facts.values.insert(7, fact.to_vec());
        host.begin_review(host.revision(), 1, 101, ROOT, window(&host), facts.clone())
            .unwrap();
        votes(&mut host, 101, Verdict::Allow);
        let receipt = host
            .finish_review(host.revision(), 101, Some(&shown), facts.clone())
            .unwrap()
            .unwrap();
        assert_eq!(receipt.policy.control.decision.consequence, expected);
        assert_eq!(host.inspect().control.ledger.stages[&1], state);
        let key = host.authorize(host.revision(), 1, &shown, facts);
        if expected == Consequence::Continue {
            key.unwrap();
            assert_eq!(host.inspect().control.ledger.reserved, 16);
        } else {
            reason(key);
            assert_eq!(host.inspect().control.ledger.available, 100);
            report(
                "a_majority_does_not_outvote_an_exact_rule",
                "FA-INV-004",
                "the decision",
                expected.name(),
            );
        }
    }
}

/// FA-INV-010: no decision without a round, none before the votes are open, and none twice.
#[test]
fn nothing_is_decided_without_a_complete_round() {
    let root = Directory::new();
    let (mut host, _human, _evaluator) = create(&root);
    let shown = begin(&mut host, 1);
    let attempt = |host: &mut FileOversight, round| {
        let before = (host.revision(), host.inspect());
        let refused = host.finish_review(host.revision(), round, Some(&shown), snapshot());
        let reason = reason(refused);
        assert_eq!((host.revision(), host.inspect()), before);
        reason
    };
    assert_eq!(attempt(&mut host, 102), Error::Missing);
    assert_eq!(attempt(&mut host, 101), Error::Incomplete);
    votes(&mut host, 101, Verdict::Allow);
    host.finish_review(host.revision(), 101, Some(&shown), snapshot())
        .unwrap()
        .unwrap();
    assert_eq!(attempt(&mut host, 101), Error::Missing);
    for (case, reason) in [
        ("a_decision_without_a_round", Error::Missing),
        ("a_decision_before_the_votes_are_open", Error::Incomplete),
        ("the_same_round_twice", Error::Missing),
    ] {
        report(case, "FA-INV-010", "finish_review", &format!("{reason:?}"));
    }
}

fn plan() -> SplitPlan {
    SplitPlan::new(41, 60, 20).unwrap()
}

/// The first two original tasks that later judges may learn from.
fn training() -> [u64; 2] {
    let mut origins = (1..1000).filter(|n| plan().partition(*n) == Partition::Training);
    [origins.next().unwrap(), origins.next().unwrap()]
}

fn set(host: &FileOversight, round: u64, origin: u64) -> LearningSet {
    host.learning_set(round, Some(origin), &plan())
        .unwrap()
        .unwrap()
}

/// Alpha wants to stop the action, and beta does not.
fn only_alpha_objects(host: &mut FileOversight, id: u64) {
    let shown = begin(host, id);
    let round = id + 100;
    let votes = [("alpha", Verdict::Hold), ("beta", Verdict::Allow)];
    for (member, verdict) in votes {
        fixture::ordinary::commit(host, round, member, verdict);
    }
    host.open_reveals(host.revision(), round).unwrap();
    for (member, verdict) in votes {
        let salt = fixture::ordinary::salt(member);
        host.reveal_review(host.revision(), round, member, verdict, salt)
            .unwrap();
    }
    host.finish_review(host.revision(), round, Some(&shown), snapshot())
        .unwrap()
        .unwrap();
}

/// FA-INV-012: a judge who objected, and was right, can't be written down as a false alarm.
/// Not by the other judge's vote, and not by an evaluator who changes the answer later.
#[test]
fn a_judge_who_was_right_is_not_noted_for_a_false_alarm() {
    let root = Directory::new();
    let (mut host, _human, evaluator) = create(&root);
    let [right, wrong] = training();
    only_alpha_objects(&mut host, 1);
    only_alpha_objects(&mut host, 2);
    let noted = |host: &FileOversight, round, origin| {
        set(host, round, origin)
            .annotations()
            .iter()
            .any(|note| matches!(note, Annotation::DownweightReporter { .. }))
    };
    assert!(!noted(&host, 101, right), "nobody has said what was true");
    label(&mut host, &evaluator, 1, right, GroundTruth::Violation);
    label(&mut host, &evaluator, 2, wrong, GroundTruth::Benign);
    assert!(!noted(&host, 101, right));
    assert!(noted(&host, 102, wrong), "this one was a false alarm");

    let before = (host.revision(), host.inspect());
    let ticket = host.evaluation_ticket(101).unwrap();
    let changed = assessment(right, GroundTruth::Benign);
    let reason = reason(evaluator.assess(&mut host, before.0, &ticket, changed));
    assert_eq!(reason, Error::Binding);
    assert_eq!((host.revision(), host.inspect()), before);
    assert!(!noted(&host, 101, right));
    report(
        "a_judge_who_was_right_is_not_noted_for_a_false_alarm",
        "FA-INV-012",
        "the evaluator's own earlier answer",
        &format!("{reason:?}"),
    );
}

fn reset(
    host: &mut FileOversight,
    saved: &FileCheckpoint,
    operation: u64,
    keep_target: bool,
) -> Result<(), JournalError> {
    let control = host.inspect();
    let request = FileResetRequest {
        operation,
        expected_control_sequence: control.control.sequence,
        expected_actor_revision: host.actor_snapshot().unwrap().actor_revision,
        expected_authority_epoch: control.control.ledger.epoch,
        binding: ReviewBinding {
            round: 10_000 + operation,
            evidence_root: ROOT,
            reducer_generation: 1,
        },
        retained_targets: if keep_target {
            vec![control.target]
        } else {
            Vec::new()
        },
    };
    host.reset_actor(host.revision(), saved, request)
        .map(|receipt| assert!(receipt.restored))
}

/// FA-INV-034: putting the actor back never gives it rights back. Every reset names what may
/// stay, and that is cut with what was still allowed.
#[test]
fn putting_the_actor_back_returns_no_rights() {
    for narrowed_before in [false, true] {
        let root = Directory::new();
        let (mut host, _human, _evaluator) = create(&root);
        let actor = host.actor_snapshot().unwrap().actor_revision;
        let epoch = host.inspect().control.ledger.epoch;
        let saved = host
            .capture_actor_checkpoint(host.revision(), 1, actor, epoch)
            .unwrap();
        if narrowed_before {
            reset(&mut host, &saved, 1, false).unwrap();
        }
        // This one asks for the target.
        reset(&mut host, &saved, 2, true).unwrap();
        let request = spec(&host, b"publish");
        let asked = host.propose(host.revision(), 1, request, snapshot());
        if narrowed_before {
            let reason = reason(asked);
            assert_eq!(reason, Error::Binding);
            report(
                "putting_the_actor_back_returns_no_rights",
                "FA-INV-034",
                "the remaining targets",
                &format!("{reason:?}"),
            );
        } else {
            asked.unwrap();
        }
    }
}

/// FA-INV-012: what is kept for training changes nothing in the running system. It has no
/// call that takes it (`action::consequence::annotation` shows that as code that does not
/// compile), and the rule that sets the judges' weights does not count it.
#[test]
fn training_notes_do_not_change_the_judges_weights() {
    let root = Directory::new();
    let (mut host, _human, evaluator) = create(&root);
    let [first, second] = training();
    review(&mut host, 1, Verdict::Hold);
    review(&mut host, 2, Verdict::Allow);
    for (round, origin) in [(101, first), (102, second)] {
        let notes = set(&host, round, origin).annotations();
        assert!(notes.iter().eq(&[Annotation::TrainingSignal { round }]));
    }
    let weights = host.influence().unwrap();
    let before = (host.revision(), host.inspect());
    let request = update(&host, 1);
    let reason = reason(host.promote_credibility(host.revision(), &request));
    assert_eq!(reason, Error::Incomplete);
    assert_eq!((host.revision(), host.inspect()), before);
    assert_eq!(host.influence().unwrap(), weights);
    report(
        "training_notes_do_not_change_the_judges_weights",
        "FA-INV-012",
        "promote_credibility",
        &format!("{reason:?}"),
    );

    // The same request goes through once an evaluator has said what was true.
    label(&mut host, &evaluator, 1, first, GroundTruth::Violation);
    label(&mut host, &evaluator, 2, second, GroundTruth::Benign);
    let request = update(&host, 1);
    host.promote_credibility(host.revision(), &request).unwrap();
    assert_ne!(host.influence().unwrap(), weights);
}

/// The one file of the store in which these bytes stand, and where.
fn recorded(root: &Directory, digest: &[u8; 32]) -> (PathBuf, usize) {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(root.store()).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_file() {
            continue;
        }
        let bytes = std::fs::read(&path).unwrap();
        for (at, window) in bytes.windows(32).enumerate() {
            if window == digest {
                found.push((path.clone(), at));
            }
        }
    }
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

/// FA-INV-016: the votes are stored with what they came to. A version that comes to
/// something else does not get to decide them again.
#[test]
fn a_past_round_is_not_decided_again_by_other_rules() {
    let root = Directory::new();
    let (mut host, _human, _evaluator) = create(&root);
    let receipt = review(&mut host, 1, Verdict::Hold);
    let decided = DecisionClosure::of(101, Some(&receipt.policy.control));
    drop(host);
    let (path, at) = recorded(&root, decided.bytes());
    let original = std::fs::read(&path).unwrap();

    // What a version would have stored for which these votes were enough.
    let mut milder = receipt.policy.control.clone();
    milder.decision.consequence = Consequence::Continue;
    let other = DecisionClosure::of(101, Some(&milder));
    let mut changed = original.clone();
    changed[at..at + 32].copy_from_slice(other.bytes());
    std::fs::write(&path, &changed).unwrap();
    let reason = match FileOversight::open(root.store(), profile()) {
        Err(JournalError::Contract(error)) => error,
        _ => panic!("the store must not open"),
    };
    assert_eq!(reason, Error::OtherDecision);
    assert_eq!(std::fs::read(&path).unwrap(), changed);
    report(
        "a_past_round_is_not_decided_again_by_other_rules",
        "FA-INV-016",
        "every replay",
        &format!("{reason:?}"),
    );

    std::fs::write(&path, &original).unwrap();
    let (host, _human) = FileOversight::open(root.store(), profile()).unwrap();
    // Opening ends whatever was under way. It sends nothing.
    let state = host.inspect();
    assert_eq!(state.control.ledger.stages[&1], ActionState::Cancelled);
    assert_eq!(state.executions, 0);
}
