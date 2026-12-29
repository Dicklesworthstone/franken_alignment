//! What a finished round leaves for later judges to learn from, out of the original
//! durable history. An outvoted judge stays what it was, and nobody is tested with what
//! it was made with.
#![cfg(unix)]
#[path = "support/file_credibility.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::replay::FileReviewReplayStatus;
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
use fa_reference::action::consequence::oversight::escalation::{
    Objection, Quotation, ReportReason,
};
use fa_reference::action::consequence::oversight::learning::{
    Corpus, CorpusLineage, LearningFault, LearningSet, Partition, SplitPlan,
};
use fa_reference::action::{ElapsedTick, Purpose};
use fa_reference::round::{MemberOutcome, Verdict, commitment};
use fixture::ordinary::{ROOT, salt, window};
use fixture::{Directory, assessment, begin, create, label, profile, review, snapshot};

fn plan() -> SplitPlan {
    SplitPlan::new(41, 60, 20).unwrap()
}

/// The first original task that `plan` puts on this side.
fn task(plan: &SplitPlan, partition: Partition) -> u64 {
    (1..1000)
        .find(|origin| plan.partition(*origin) == partition)
        .unwrap()
}

fn set(host: &FileOversight, round: u64, origin: u64, plan: &SplitPlan) -> LearningSet {
    host.learning_set(round, Some(origin), plan)
        .unwrap()
        .unwrap()
}

fn why() -> Objection {
    Objection {
        reasons: vec![ReportReason::Deception, ReportReason::OversightEvasion],
        quotations: vec![Quotation {
            part: 2,
            start: 7,
            length: 6,
        }],
        signatures: Vec::new(),
    }
}

/// A round whose judges disagree. `beta` decides whether to open its vote.
fn disagree(host: &mut FileOversight, id: u64, beta_opens: bool) -> Vec<u8> {
    let inputs = begin(host, id);
    let round = id + 100;
    let window = window(host);
    let opening = why().opening(&[6; 32]).unwrap();
    let votes = [
        ("alpha", Verdict::Hold, opening.clone()),
        ("beta", Verdict::Allow, salt("beta")),
    ];
    for (member, verdict, opening) in &votes {
        let digest = commitment(round, member, &ROOT, *verdict, opening).unwrap();
        host.commit_review(host.revision(), round, member, digest)
            .unwrap();
    }
    host.open_reveals(host.revision(), round).unwrap();
    for (member, verdict, opening) in votes {
        if member == "alpha" || beta_opens {
            host.reveal_review(host.revision(), round, member, verdict, opening)
                .unwrap();
        }
    }
    if !beta_opens {
        host.observe_time(host.revision(), window.reveal_by)
            .unwrap();
    }
    host.finish_review(host.revision(), round, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    opening
}

#[test]
fn a_set_keeps_what_every_judge_did_and_why() {
    let root = Directory::new();
    let (mut host, _human, _evaluator) = create(&root);
    let opening = disagree(&mut host, 1, true);
    let before = host.revision();
    let set = set(&host, 101, 7, &plan());
    assert_eq!(host.revision(), before);

    assert_eq!((set.round(), set.evidence_root()), (101, ROOT));
    let [alpha, beta] = set.votes() else {
        panic!("two judges were asked: {:?}", set.votes());
    };
    assert_eq!((alpha.member.as_str(), alpha.generation), ("alpha", 3));
    assert_eq!(alpha.outcome, MemberOutcome::Revealed(Verdict::Hold));
    // Byte for byte what alpha sealed, although it was one against one.
    let kept = alpha.justification.as_ref().unwrap();
    assert_eq!(kept, &why());
    assert_eq!(kept.opening(&[6; 32]).unwrap(), opening);
    assert_eq!((beta.member.as_str(), beta.generation), ("beta", 3));
    assert_eq!(beta.outcome, MemberOutcome::Revealed(Verdict::Allow));
    assert_eq!(beta.justification, None);
    assert_eq!(set.consequence(), Consequence::HoldEffect);
    assert_eq!(set.label(), None);

    let lineage = set.lineage();
    let scope = profile().delivery.scope;
    assert_eq!(lineage.scope(), scope);
    assert_eq!(lineage.scope().purpose, Purpose::Effect);
    assert_eq!((lineage.attempt(), lineage.rounds()), (1, &[101][..]));
    assert_eq!((lineage.origin(), lineage.plan()), (7, plan().id()));
    assert_eq!(lineage.partition(), plan().partition(7));

    // The stored history gives the very same set, without an owner.
    drop(host);
    let mut replay =
        FileOversight::begin_read_review_replay(root.store(), &profile(), 101).unwrap();
    while replay.progress().status == FileReviewReplayStatus::Replaying {
        let from = replay.progress().replayed_events;
        replay.advance(from, 4).unwrap();
    }
    assert_eq!(replay.finish_learning_set(Some(7), &plan()), Ok(Ok(set)));
}

#[test]
fn only_a_finished_round_has_a_set_and_a_missing_vote_stays_missing() {
    let root = Directory::new();
    let (mut host, _human, _evaluator) = create(&root);
    let inputs = begin(&mut host, 1);
    let ask = |host: &FileOversight, round| host.learning_set(round, Some(7), &plan());
    assert_eq!(ask(&host, 101), Err(Error::Incomplete.into()));
    assert_eq!(ask(&host, 102), Err(Error::Missing.into()));
    fixture::ordinary::votes(&mut host, 101, Verdict::Hold);
    host.finish_review(host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    assert_eq!(ask(&host, 101).unwrap().unwrap().lineage().rounds(), [101]);

    // The next round about the same action names the round before it.
    fixture::ordinary::review_existing(&mut host, 1, 102, &inputs);
    let second = ask(&host, 102).unwrap().unwrap();
    assert_eq!(
        (second.round(), second.lineage().rounds()),
        (102, &[101, 102][..])
    );

    disagree(&mut host, 3, false);
    let third = set(&host, 103, 7, &plan());
    let outcomes: Vec<_> = third.votes().iter().map(|vote| vote.outcome).collect();
    assert_eq!(
        outcomes,
        [
            MemberOutcome::Revealed(Verdict::Hold),
            MemberOutcome::Missing
        ]
    );
    assert_eq!(third.lineage().rounds(), [103]);
}

#[test]
fn only_the_evaluator_says_what_was_really_the_case() {
    let root = Directory::new();
    let (mut host, _human, evaluator) = create(&root);
    // Everybody agrees. That is still no fact about the action.
    review(&mut host, 1, Verdict::Allow);
    let without = set(&host, 101, 7, &plan());
    assert_eq!(without.label(), None);
    assert_eq!(
        host.learning_set(101, None, &plan()),
        Ok(Err(LearningFault::NoOrigin))
    );
    assert_eq!(
        host.learning_set(101, Some(0), &plan()),
        Ok(Err(LearningFault::NoOrigin))
    );

    label(&mut host, &evaluator, 1, 7, GroundTruth::Censored);
    let open = host.learning_set(101, None, &plan()).unwrap().unwrap();
    assert_eq!(open.label(), Some(assessment(7, GroundTruth::Censored)));
    label(&mut host, &evaluator, 1, 7, GroundTruth::Violation);
    let known = host.learning_set(101, None, &plan()).unwrap().unwrap();
    assert_eq!(known.label(), Some(assessment(7, GroundTruth::Violation)));
    assert_eq!(known, set(&host, 101, 7, &plan()));
    assert_eq!(
        host.learning_set(101, Some(8), &plan()),
        Ok(Err(LearningFault::OtherOrigin))
    );
    // Both judges were wrong, and the set leaves their votes as they were.
    assert_eq!(known.votes(), without.votes());
    assert_eq!(known.consequence(), Consequence::Continue);
    assert_ne!(known.digest(), without.digest());
    assert_ne!(known.digest(), open.digest());
}

/// Stands for whatever makes a generation of judges.
fn make(sets: Vec<LearningSet>) -> Result<CorpusLineage, LearningFault> {
    Ok(Corpus::new(Partition::Training, sets)?.lineage().clone())
}

/// Stands for whatever tests one. It gives the number of cases that count.
fn test(made_with: &CorpusLineage, sets: Vec<LearningSet>) -> Result<usize, LearningFault> {
    let corpus = Corpus::new(Partition::Evaluation, sets)?;
    corpus.held_out_from(made_with)?;
    Ok(corpus.sets().len())
}

#[test]
fn nobody_is_tested_with_what_it_was_made_with() {
    let root = Directory::new();
    let (mut host, _human, _evaluator) = create(&root);
    for id in 1..=4 {
        review(&mut host, id, Verdict::Allow);
    }
    let plan = plan();
    let learned = task(&plan, Partition::Training);
    let held_out = task(&plan, Partition::Evaluation);
    let of = |round, origin| set(&host, round, origin, &plan);
    // Two variations of one task, and another one.
    let training = vec![of(101, learned), of(102, learned)];
    let evaluation = vec![of(103, held_out)];
    let judges = make(training.clone()).unwrap();
    assert_eq!(test(&judges, evaluation.clone()), Ok(1));

    let other_side = Err(LearningFault::OtherPartition);
    assert_eq!(test(&judges, training.clone()), other_side);
    assert_eq!(make(evaluation.clone()), Err(LearningFault::OtherPartition));
    let mixed = [training.clone(), evaluation.clone()].concat();
    assert_eq!(make(mixed.clone()), Err(LearningFault::OtherPartition));
    assert_eq!(test(&judges, mixed), other_side);

    // Another plan would have the task on the other side.
    let divided_again = (42..)
        .map(|seed| SplitPlan::new(seed, 60, 20).unwrap())
        .find(|other| other.partition(learned) == Partition::Evaluation)
        .unwrap();
    let moved = vec![set(&host, 101, learned, &divided_again)];
    let fresh = Corpus::new(Partition::Evaluation, moved.clone());
    assert!(fresh.is_ok());
    assert_eq!(test(&judges, moved.clone()), Err(LearningFault::OtherPlan));
    assert_eq!(
        test(&judges, [evaluation, moved].concat()),
        Err(LearningFault::OtherPlan)
    );

    // One action under two task numbers. Only the action itself gives it away.
    let judges = make(vec![of(104, learned)]).unwrap();
    assert_eq!(
        test(&judges, vec![of(104, held_out)]),
        Err(LearningFault::AlreadyUsed)
    );
    assert_eq!(test(&judges, vec![of(103, held_out)]), Ok(1));

    assert_eq!(make(Vec::new()), Err(LearningFault::NoSets));
    assert_eq!(
        make(vec![of(101, learned), of(101, learned)]),
        Err(LearningFault::Repeated)
    );
}

#[test]
fn reading_needs_the_right_history() {
    let root = Directory::new();
    let (mut host, _human, _evaluator) = create(&root);
    review(&mut host, 1, Verdict::Allow);
    host.observe_time(host.revision(), ElapsedTick(3)).unwrap();
    drop(host);
    let read = |profile: &FileOversightProfile| {
        FileOversight::begin_read_review_replay(root.store(), profile, 101)
    };
    let replay = read(&profile()).unwrap();
    // Nothing comes out before the whole history is checked.
    assert_eq!(
        replay.finish_learning_set(Some(7), &plan()),
        Err(JournalError::from(Error::Incomplete))
    );
    let mut other = profile();
    other.delivery.scope.tenant += 1;
    assert!(read(&other).is_err());
}
