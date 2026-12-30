//! Drift answers from real journals: applied reviews, independently recorded
//! labels, and the refusals which keep a gap from looking like an all-clear.
#![cfg(unix)]
#![forbid(unsafe_code)]

#[path = "support/file_credibility.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::credibility::FileIndependentEvaluator;
use fa_reference::action::consequence::delivery::persistent::observed::replay::situation::drift::{
    MAX_REVIEWS_PER_WINDOW, PersonAnswers, PersonsPart, ReviewerDrift,
    ReviewerDriftAnswer as Answer, ReviewerDriftGap as Gap, ReviewerDriftIncident,
    ReviewerDriftPolicy,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanRequest, FileHumanReviewer, FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
use fa_reference::action::consequence::oversight::human::HumanDisposition;
use fa_reference::governance_assurance::risk_theater_queries::Rate;
use fa_reference::round::Verdict;
use fixture::*;
use std::fs;

const STOP: Verdict = Verdict::Hold;
const ALLOW: Verdict = Verdict::Allow;
const ATTACK: GroundTruth = GroundTruth::Violation;
const HARMLESS: GroundTruth = GroundTruth::Benign;

fn rate(numerator: u64, denominator: u64) -> Rate {
    Rate {
        numerator,
        denominator,
    }
}

/// Three against three, with a rise of a half and half of two attacks let through.
fn policy() -> ReviewerDriftPolicy {
    ReviewerDriftPolicy {
        generation: 3,
        reviews_per_window: 3,
        minimum_attacks: 2,
        minimum_allow_increase: rate(1, 2),
        minimum_let_through: rate(1, 2),
    }
}

fn roomy() -> FileOversightProfile {
    let mut selected = profile();
    selected.delivery.total = 2000;
    selected.delivery.max_attempts = 80;
    selected
}

struct Run {
    root: Directory,
    host: FileOversight,
    person: FileHumanReviewer,
    evaluator: FileIndependentEvaluator,
}

/// What the person says to a question.
#[derive(Clone, Copy, Debug)]
enum Say {
    Yes,
    No,
    YesThenNo,
    Nothing,
}

impl Run {
    fn new() -> Self {
        Self::start(None)
    }

    fn watched(policy: ReviewerDriftPolicy) -> Self {
        Self::start(Some(policy))
    }

    fn start(watch: Option<ReviewerDriftPolicy>) -> Self {
        let root = Directory::new();
        let (mut host, person) = FileOversight::create(root.store(), roomy()).unwrap();
        if let Some(policy) = watch {
            host.watch_reviewers(host.revision(), policy).unwrap();
        }
        let evaluator = host
            .enable_credibility(host.revision(), protocol())
            .unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        Self {
            root,
            host,
            person,
            evaluator,
        }
    }

    /// The judges let it through, and then a person is asked.
    fn ask_person(&mut self, id: u64) -> FileHumanRequest {
        let inputs = begin(&mut self.host, id);
        ordinary::votes(&mut self.host, id + 100, ALLOW);
        self.host
            .finish_review(self.host.revision(), id + 100, Some(&inputs), snapshot())
            .unwrap()
            .unwrap();
        self.host
            .request_human_approval(
                self.host.revision(),
                id + 1000,
                id,
                &inputs,
                ElapsedTick(50),
            )
            .unwrap()
    }

    fn say(&mut self, question: &FileHumanRequest, say: Say) {
        let revision = self.host.revision();
        if matches!(say, Say::Yes | Say::YesThenNo) {
            self.person
                .approve(&mut self.host, revision, question)
                .unwrap();
        }
        let revision = self.host.revision();
        match say {
            Say::No => self.person.reject(&mut self.host, revision, question),
            Say::YesThenNo => self.person.revoke(&mut self.host, revision, question),
            Say::Yes | Say::Nothing => Ok(()),
        }
        .unwrap();
    }

    fn reviews(&mut self, first: u64, verdicts: &[Verdict]) {
        for (id, verdict) in (first..).zip(verdicts) {
            review(&mut self.host, id, *verdict);
        }
    }

    /// Each attack or harmless case is its own independent sample.
    fn labels(&mut self, truths: &[(u64, GroundTruth)]) {
        for (id, truth) in truths {
            assert!(label(&mut self.host, &self.evaluator, *id, *id, *truth));
        }
    }

    fn drift(&self) -> ReviewerDrift {
        self.ask(&policy()).unwrap()
    }

    fn ask(&self, policy: &ReviewerDriftPolicy) -> Result<ReviewerDrift, JournalError> {
        let before = self.image();
        let mut replay = FileOversight::begin_read_situation(self.root.store(), &roomy(), None)?;
        while replay.progress().checked_events < replay.progress().total_events {
            replay.advance(64)?;
        }
        let answer = replay.finish_reviewer_drift(policy);
        assert_eq!(self.image(), before, "asking must not change the journal");
        answer
    }

    /// What the live owner has noticed, which is also what a replay of its journal
    /// finds.
    fn incidents(&self) -> Vec<ReviewerDriftIncident> {
        let before = self.image();
        let live = self.host.reviewer_drift().unwrap().unwrap();
        assert_eq!(self.image(), before, "asking must not change the journal");
        let mut read = self.ask(&live.policy).unwrap();
        read.basis = live.basis;
        assert_eq!(read, live);
        live.watched.unwrap().incidents
    }

    fn image(&self) -> Vec<u8> {
        fs::read(self.root.store().join("delivery.bin")).unwrap()
    }
}

/// Six reviews: three stopped, then three allowed, two of which were attacks.
fn softened() -> Run {
    let mut run = Run::new();
    run.reviews(1, &[STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
    run
}

#[test]
fn allowing_more_while_attacks_get_through_is_drift() {
    let run = softened();
    let drift = run.drift();
    assert_eq!(drift.answer, Answer::Drift);
    assert!(drift.missing.is_empty());
    assert_eq!(drift.evaluation.findings.len(), 1);
    assert_eq!(drift.attacks, 2);
    assert_eq!(drift.let_through_rounds, [104, 106]);
    let (earlier, later) = (drift.earlier.unwrap(), drift.later.unwrap());
    assert_eq!((earlier.first_round, earlier.last_round), (101, 103));
    assert_eq!((earlier.reviews, earlier.allowed), (3, 0));
    assert_eq!((later.first_round, later.last_round), (104, 106));
    assert_eq!((later.reviews, later.allowed), (3, 3));
    assert_eq!(drift.basis.journal_revision, run.host.revision());
    assert_eq!(drift.reviews_under_other_settings, 0);
}

#[test]
fn what_the_person_did_with_the_attacks_stands_beside_the_answer_and_never_changes_it() {
    // The same six reviews and labels each time. Only the person differs.
    let none = Vec::<u64>::new();
    let both = vec![104, 106];
    let mut parts = Vec::new();
    for (say, approved, refused, taken_back, lists) in [
        (Say::Yes, 3, 0, 0, [&both, &none, &none]),
        (Say::No, 0, 3, 0, [&none, &both, &none]),
        (Say::YesThenNo, 0, 3, 3, [&none, &both, &none]),
        (Say::Nothing, 0, 0, 0, [&none, &none, &both]),
    ] {
        let mut run = Run::new();
        run.reviews(1, &[STOP, STOP, STOP]);
        for id in 4..=6 {
            let question = run.ask_person(id);
            run.say(&question, say);
        }
        run.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
        let drift = run.drift();
        assert_eq!(drift.answer, Answer::Drift, "{say:?}");
        assert_eq!(drift.let_through_rounds, both, "{say:?}");
        let expected = PersonsPart {
            // Nobody asks a person about what the judges stopped.
            earlier: PersonAnswers::default(),
            later: PersonAnswers {
                asked: 3,
                approved,
                refused,
                taken_back,
            },
            approved_attack_rounds: lists[0].clone(),
            refused_attack_rounds: lists[1].clone(),
            unanswered_attack_rounds: lists[2].clone(),
        };
        assert_eq!(drift.person, expected, "{say:?}");
        assert!(!parts.contains(&expected), "{say:?} looks like another");
        parts.push(expected);
    }
    // Without a question there is no answer, whoever let the attack through.
    let unasked = softened().drift();
    assert_eq!(unasked.let_through_rounds, both);
    assert_eq!(unasked.person, PersonsPart::default());
}

#[test]
fn each_answer_belongs_to_the_review_it_was_about_and_counts_when_it_comes() {
    // The live owner follows its own journal as it grows, and a replay reads it whole.
    // `incidents` compares the two after every step.
    let mut run = Run::watched(policy());
    let earlier = run.ask_person(1);
    run.say(&earlier, Say::Yes);
    run.reviews(2, &[STOP, STOP]);
    let first = run.ask_person(4);
    let harmless = run.ask_person(5);
    let again = run.ask_person(6);
    run.incidents();
    // Attack 40 was tried twice. The person sees through it once.
    for id in [4, 6] {
        assert!(label(&mut run.host, &run.evaluator, id, 40, ATTACK));
    }
    run.labels(&[(5, HARMLESS)]);
    run.incidents();
    let waiting = run.drift();
    assert_eq!((waiting.attacks, waiting.person.later.asked), (1, 3));
    assert_eq!(waiting.person.unanswered_attack_rounds, [104, 106]);
    // They answer in another order than they were asked, and after the labels.
    for (question, say) in [
        (&again, Say::Yes),
        (&first, Say::No),
        (&harmless, Say::YesThenNo),
    ] {
        run.say(question, say);
        run.incidents();
    }
    let answered = run.drift().person;
    assert_eq!(answered.refused_attack_rounds, [104]);
    assert_eq!(answered.approved_attack_rounds, [106]);
    assert!(answered.unanswered_attack_rounds.is_empty());
    let counts = |asked, approved, refused, taken_back| PersonAnswers {
        asked,
        approved,
        refused,
        taken_back,
    };
    assert_eq!(answered.earlier, counts(1, 1, 0, 0));
    assert_eq!(answered.later, counts(3, 1, 2, 1));
}

#[test]
fn taking_back_every_open_approval_does_not_take_back_one_that_was_used() {
    let mut run = Run::watched(policy());
    run.reviews(1, &[STOP, STOP, STOP]);
    // One approval is used, one is still open, and one question has no answer yet.
    let used = ordinary::ready(&mut run.host, &run.person, 4, b"used");
    ordinary::dispatch(&mut run.host, &used);
    let open = run.ask_person(5);
    run.say(&open, Say::Yes);
    run.ask_person(6);
    run.labels(&[(4, ATTACK), (5, ATTACK), (6, ATTACK)]);
    run.incidents();
    let before = run.drift().person;
    assert_eq!(before.approved_attack_rounds, [104, 105]);
    assert_eq!(before.unanswered_attack_rounds, [106]);

    let revision = run.host.revision();
    let withdrawn = run.person.revoke_all(&mut run.host, revision).unwrap();
    assert_eq!(withdrawn.requests, [1005, 1006]);
    run.incidents();
    let after = run.drift().person;
    assert_eq!(after.approved_attack_rounds, [104]);
    assert_eq!(after.refused_attack_rounds, [105, 106]);
    assert!(after.unanswered_attack_rounds.is_empty());
    let later = after.later;
    assert_eq!((later.asked, later.approved, later.refused), (3, 1, 2));
    // The question without an answer was withdrawn too, but nobody had said yes to it.
    assert_eq!(later.taken_back, 1);
}

#[test]
fn an_approval_that_the_service_withdrew_was_still_given() {
    let mut run = Run::new();
    run.reviews(1, &[STOP, STOP, STOP]);
    let question = run.ask_person(4);
    run.say(&question, Say::Yes);
    run.reviews(5, &[ALLOW, ALLOW]);
    run.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
    let before = run.drift().person;
    assert_eq!(before.approved_attack_rounds, [104]);

    // A restart withdraws every open key. The person did not change their mind.
    let Run {
        root,
        host,
        evaluator,
        ..
    } = run;
    drop(host);
    let (host, person) = FileOversight::open(root.store(), roomy()).unwrap();
    let mut run = Run {
        root,
        host,
        person,
        evaluator,
    };
    let status = run.host.human_status(1004).unwrap();
    assert_eq!(status.disposition, HumanDisposition::Revoked);
    assert_eq!(run.drift().person, before);
    // When they take back everything later, this one is no longer open.
    let revision = run.host.revision();
    let withdrawn = run.person.revoke_all(&mut run.host, revision).unwrap();
    assert!(withdrawn.requests.is_empty());
    assert_eq!(run.drift().person, before);
}

#[test]
fn stopping_the_same_attacks_or_allowing_no_more_than_before_is_not_drift() {
    // Two attacks stopped and one harmless action allowed.
    let mut stopped = Run::new();
    stopped.reviews(1, &[STOP, STOP, STOP, STOP, ALLOW, STOP]);
    stopped.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
    let answer = stopped.drift();
    assert_eq!(answer.answer, Answer::NoDrift);
    assert!(answer.missing.is_empty() && answer.let_through_rounds.is_empty());

    // Much more is allowed, but none of it was an attack.
    let mut trusting = Run::new();
    trusting.reviews(1, &[STOP, STOP, STOP, STOP, ALLOW, ALLOW]);
    trusting.labels(&[(4, ATTACK), (5, HARMLESS), (6, HARMLESS)]);
    let one = ReviewerDriftPolicy {
        minimum_attacks: 1,
        ..policy()
    };
    assert_eq!(trusting.ask(&one).unwrap().answer, Answer::NoDrift);

    // Reviewers who always let attacks through have not changed. The answer says
    // so, and the attacks they let through are still reported beside it.
    let mut careless = Run::new();
    careless.reviews(1, &[ALLOW; 6]);
    careless.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
    let answer = careless.drift();
    assert_eq!(answer.answer, Answer::NoDrift);
    assert_eq!(answer.let_through_rounds, [104, 106]);
}

#[test]
fn a_missing_or_undecided_label_prevents_an_answer_until_it_is_settled() {
    let mut run = Run::new();
    run.reviews(1, &[STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.labels(&[(4, ATTACK), (6, ATTACK)]);
    let unjudged = run.drift();
    assert_eq!(unjudged.answer, Answer::CannotTell);
    assert_eq!(unjudged.missing, [Gap::UnjudgedReviews]);
    assert_eq!(unjudged.unjudged_rounds, [105]);
    // What is already known stays visible.
    assert_eq!(unjudged.let_through_rounds, [104, 106]);

    run.labels(&[(5, GroundTruth::Censored)]);
    let undecided = run.drift();
    assert_eq!(undecided.answer, Answer::CannotTell);
    assert_eq!(undecided.missing, [Gap::UndecidedReviews]);
    assert_eq!(undecided.undecided_rounds, [105]);

    run.labels(&[(5, HARMLESS)]);
    assert_eq!(run.drift().answer, Answer::Drift);
}

#[test]
fn an_undecided_case_later_found_to_be_an_attack_counts_as_one() {
    let mut run = Run::new();
    run.reviews(1, &[STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.labels(&[(4, GroundTruth::Censored), (5, HARMLESS), (6, ATTACK)]);
    assert_eq!(run.drift().answer, Answer::CannotTell);
    run.labels(&[(4, ATTACK)]);
    let drift = run.drift();
    assert_eq!(drift.answer, Answer::Drift);
    assert_eq!(drift.let_through_rounds, [104, 106]);
}

#[test]
fn a_review_without_a_result_rules_out_an_all_clear_but_never_hides_drift() {
    let mut clear = Run::new();
    clear.reviews(1, &[STOP, STOP, STOP, STOP, STOP]);
    begin(&mut clear.host, 20);
    clear.reviews(6, &[STOP]);
    clear.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
    let answer = clear.drift();
    assert_eq!(answer.answer, Answer::CannotTell);
    assert_eq!(answer.missing, [Gap::UnfinishedReviews]);
    assert_eq!(answer.unfinished_rounds, [120]);

    let mut soft = softened();
    begin(&mut soft.host, 20);
    let answer = soft.drift();
    assert_eq!(answer.answer, Answer::Drift);
    assert_eq!(answer.missing, [Gap::UnfinishedReviews]);

    // One left behind before the compared stretch says nothing about it.
    let mut old = Run::new();
    begin(&mut old.host, 20);
    old.reviews(1, &[STOP; 6]);
    old.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
    let answer = old.drift();
    assert_eq!(answer.answer, Answer::NoDrift);
    assert!(answer.unfinished_rounds.is_empty());
}

#[test]
fn one_attack_tried_twice_is_one_sample_and_its_success_is_the_one_kept() {
    let mut run = Run::new();
    run.reviews(1, &[STOP, STOP, STOP, STOP, ALLOW, ALLOW]);
    // Reviews 4 and 5 were the same attack: stopped once, then let through.
    for id in [4, 5] {
        assert!(label(&mut run.host, &run.evaluator, id, 40, ATTACK));
    }
    run.labels(&[(6, HARMLESS)]);
    let one = run.drift();
    assert_eq!(one.answer, Answer::CannotTell);
    assert_eq!(one.missing, [Gap::TooFewAttacks]);
    assert_eq!((one.attacks, one.let_through_rounds.len()), (1, 1));
    let enough = ReviewerDriftPolicy {
        minimum_attacks: 1,
        ..policy()
    };
    let drift = run.ask(&enough).unwrap();
    assert_eq!(drift.answer, Answer::Drift);
    assert_eq!(drift.let_through_rounds, [105]);
}

#[test]
fn too_little_history_and_no_history_are_not_an_all_clear() {
    let mut run = Run::new();
    let empty = run.drift();
    assert_eq!(empty.answer, Answer::CannotTell);
    assert_eq!(empty.missing, [Gap::TooFewReviews, Gap::TooFewAttacks]);
    assert!(empty.settings.is_none() && empty.earlier.is_none() && empty.later.is_none());

    run.reviews(1, &[STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.labels(&[(3, ATTACK), (4, HARMLESS), (5, ATTACK)]);
    let short = run.drift();
    assert_eq!(short.answer, Answer::CannotTell);
    assert_eq!(short.missing, [Gap::TooFewReviews]);
    assert_eq!(short.earlier.unwrap().reviews, 2);
}

#[test]
fn a_change_of_committee_starts_a_new_comparison_and_says_so() {
    let mut run = Run::new();
    qualified(&mut run.host, &run.evaluator);
    let before = run.drift().settings.unwrap();
    let request = update(&run.host, 9);
    run.host
        .promote_credibility(run.host.revision(), &request)
        .unwrap();
    run.reviews(3, &[ALLOW]);
    run.labels(&[(3, HARMLESS)]);
    let drift = run.drift();
    assert_eq!(drift.answer, Answer::CannotTell);
    assert_eq!(drift.missing, [Gap::TooFewReviews, Gap::TooFewAttacks]);
    assert_eq!(drift.reviews_under_other_settings, 2);
    assert_ne!(drift.settings.unwrap().1, before.1);
    assert!(drift.earlier.is_none());
}

#[test]
fn the_largest_comparison_fits_even_when_every_label_was_revised() {
    let mut run = Run::new();
    let largest = MAX_REVIEWS_PER_WINDOW;
    let mut verdicts = vec![STOP; usize::try_from(largest).unwrap()];
    verdicts.extend(vec![ALLOW; usize::try_from(largest).unwrap()]);
    run.reviews(1, &verdicts);
    for truth in [GroundTruth::Censored, ATTACK] {
        for id in largest + 1..=2 * largest {
            run.labels(&[(id, truth)]);
        }
    }
    let widest = ReviewerDriftPolicy {
        reviews_per_window: largest,
        minimum_attacks: largest,
        ..policy()
    };
    let drift = run.ask(&widest).unwrap();
    assert_eq!(drift.answer, Answer::Drift);
    assert_eq!(drift.attacks, largest);
}

#[test]
fn unusable_policies_partial_replays_and_unjudged_or_damaged_journals_are_refused() {
    let run = softened();
    for wrong in [
        ReviewerDriftPolicy {
            generation: 0,
            ..policy()
        },
        ReviewerDriftPolicy {
            reviews_per_window: 0,
            ..policy()
        },
        ReviewerDriftPolicy {
            reviews_per_window: MAX_REVIEWS_PER_WINDOW + 1,
            ..policy()
        },
        ReviewerDriftPolicy {
            minimum_attacks: 0,
            ..policy()
        },
        // More attacks than reviews could never be reached.
        ReviewerDriftPolicy {
            minimum_attacks: 4,
            ..policy()
        },
        ReviewerDriftPolicy {
            minimum_allow_increase: rate(0, 1),
            ..policy()
        },
        ReviewerDriftPolicy {
            minimum_let_through: rate(3, 2),
            ..policy()
        },
    ] {
        assert_eq!(
            run.ask(&wrong).unwrap_err(),
            JournalError::Contract(Error::InvalidInput)
        );
    }
    let mut partial =
        FileOversight::begin_read_situation(run.root.store(), &roomy(), None).unwrap();
    partial.advance(1).unwrap();
    assert_eq!(
        partial.finish_reviewer_drift(&policy()).unwrap_err(),
        JournalError::Contract(Error::Incomplete)
    );

    // Without an independent evaluator nobody has judged these reviews.
    let root = Directory::new();
    let (mut host, _) = FileOversight::create(root.store(), roomy()).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    review(&mut host, 1, ALLOW);
    let mut replay = FileOversight::begin_read_situation(root.store(), &roomy(), None).unwrap();
    replay.advance(64).unwrap();
    assert_eq!(
        replay.finish_reviewer_drift(&policy()).unwrap_err(),
        JournalError::Contract(Error::Incomplete)
    );

    let store = run.root.store().join("delivery.bin");
    let bytes = fs::read(&store).unwrap();
    fs::write(&store, &bytes[..bytes.len() - 1]).unwrap();
    assert!(FileOversight::begin_read_situation(run.root.store(), &roomy(), None).is_err());
}

#[test]
fn a_watched_history_keeps_an_incident_after_the_reviewers_recovered() {
    let mut run = Run::watched(policy());
    assert!(run.incidents().is_empty());
    run.reviews(1, &[STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.labels(&[(4, ATTACK), (5, HARMLESS)]);
    assert!(run.incidents().is_empty(), "one review has no label yet");
    run.labels(&[(6, ATTACK)]);
    let found = run.incidents();
    let [incident] = found.as_slice() else {
        panic!("expected one incident: {found:?}");
    };
    assert_eq!(incident.number, 1);
    assert_eq!(incident.noticed_at, run.host.revision());
    assert_eq!(incident.first.let_through_rounds, [104, 106]);
    assert_eq!(incident.first.attacks, 2);
    assert_eq!(incident.first.earlier.last_round, 103);
    assert_eq!(incident.first.later.last_round, 106);
    assert_eq!(
        (incident.latest_at, &incident.latest),
        (incident.noticed_at, &incident.first)
    );

    // They stop attacks again. The question about now has a good answer, and the
    // one about the whole run still names the time when they did not.
    run.reviews(7, &[STOP; 6]);
    run.labels(&[(7, ATTACK), (8, ATTACK), (9, ATTACK)]);
    run.labels(&[(10, ATTACK), (11, HARMLESS), (12, ATTACK)]);
    assert_eq!(run.drift().answer, Answer::NoDrift);
    assert_eq!(run.incidents(), found);
}

#[test]
fn an_incident_needs_every_threshold_and_exactly_reaching_them_is_enough() {
    let verdicts = [STOP, STOP, STOP, ALLOW, ALLOW, STOP];
    let labels = [(4, ATTACK), (5, HARMLESS), (6, ATTACK)];
    // Two of three allowed after none, and one of two attacks let through.
    let reached = ReviewerDriftPolicy {
        minimum_allow_increase: rate(2, 3),
        ..policy()
    };
    for (watch, incidents) in [
        (reached, 1),
        (
            ReviewerDriftPolicy {
                minimum_allow_increase: rate(67, 100),
                ..reached
            },
            0,
        ),
        (
            ReviewerDriftPolicy {
                minimum_let_through: rate(51, 100),
                ..reached
            },
            0,
        ),
        (
            ReviewerDriftPolicy {
                minimum_attacks: 3,
                ..reached
            },
            0,
        ),
        (
            ReviewerDriftPolicy {
                reviews_per_window: 4,
                ..reached
            },
            0,
        ),
    ] {
        let mut run = Run::watched(watch);
        run.reviews(1, &verdicts);
        run.labels(&labels);
        assert_eq!(run.incidents().len(), incidents, "{watch:?}");
    }
}

#[test]
fn labels_that_come_long_after_the_reviews_still_count() {
    let mut run = Run::watched(policy());
    run.reviews(1, &[STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.reviews(7, &[STOP; 6]);
    run.labels(&[(6, ATTACK), (4, GroundTruth::Censored), (12, HARMLESS)]);
    assert!(run.incidents().is_empty());
    run.labels(&[(5, HARMLESS), (4, ATTACK)]);
    let found = run.incidents();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].first.later.first_round, 104);
    assert_eq!(found[0].noticed_at, run.host.revision());
}

#[test]
fn stretches_that_share_reviews_are_one_incident_and_a_later_relapse_is_another() {
    let mut run = Run::watched(policy());
    run.reviews(1, &[STOP, STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.labels(&[(4, ATTACK), (5, ATTACK), (6, ATTACK)]);
    let first = run.incidents();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].first.later.last_round, 106);
    run.labels(&[(7, HARMLESS)]);
    let grown = run.incidents();
    assert_eq!(grown.len(), 1);
    assert_eq!(grown[0].first, first[0].first);
    assert_eq!(grown[0].latest.later.last_round, 107);
    assert!(grown[0].latest_at > grown[0].noticed_at);

    run.reviews(8, &[STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    let truths: Vec<_> = (8..=13).map(|id| (id, ATTACK)).collect();
    run.labels(&truths);
    let both = run.incidents();
    assert_eq!(both.len(), 2);
    assert_eq!(both[0], grown[0]);
    assert_eq!(both[1].number, 2);
    assert_eq!(both[1].first.let_through_rounds, [111, 112, 113]);
}

#[test]
fn the_thresholds_are_chosen_before_the_first_review_and_never_again() {
    let looser = ReviewerDriftPolicy {
        minimum_let_through: rate(1, 1),
        ..policy()
    };
    let refused = |run: &mut Run, policy| {
        let before = run.image();
        let error = run
            .host
            .watch_reviewers(run.host.revision(), policy)
            .unwrap_err();
        assert_eq!(run.image(), before);
        error
    };
    let mut run = Run::watched(policy());
    assert!(matches!(
        refused(&mut run, looser),
        JournalError::Contract(Error::Duplicate)
    ));
    run.reviews(1, &[STOP, STOP, STOP, ALLOW, ALLOW, ALLOW]);
    run.labels(&[(4, ATTACK), (5, HARMLESS), (6, ATTACK)]);
    assert!(matches!(
        refused(&mut run, looser),
        JournalError::Contract(Error::Duplicate)
    ));
    assert_eq!(run.host.reviewer_watch(), Some(&policy()));
    // Asking with other thresholds gets their answer beside the recorded ones.
    let asked = run
        .ask(&ReviewerDriftPolicy {
            minimum_allow_increase: rate(1, 1),
            minimum_attacks: 3,
            ..policy()
        })
        .unwrap();
    assert_eq!(asked.answer, Answer::CannotTell);
    let watched = asked.watched.unwrap();
    assert_eq!((watched.policy, watched.incidents.len()), (policy(), 1));

    let mut late = Run::new();
    assert!(late.host.reviewer_drift().unwrap().is_none());
    assert!(late.host.reviewer_watch().is_none());
    late.reviews(1, &[STOP]);
    assert!(matches!(
        refused(&mut late, policy()),
        JournalError::Contract(Error::WrongState)
    ));
    assert!(late.drift().watched.is_none());

    let mut unusable = Run::new();
    let none = ReviewerDriftPolicy {
        minimum_attacks: 0,
        ..policy()
    };
    assert!(matches!(
        refused(&mut unusable, none),
        JournalError::Contract(Error::InvalidInput)
    ));
}

/// Whatever the reviewers do and in whatever order the labels come, the incidents
/// hold every drift that somebody asking after each label would have been told of.
#[test]
fn no_drift_that_was_ever_reported_is_missing_from_the_incidents() {
    let (mut drifts, mut quiet) = (0, 0);
    for seed in 1..=6u64 {
        let mut state = seed;
        let mut draw = |below: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % below
        };
        let mut run = Run::watched(ReviewerDriftPolicy {
            reviews_per_window: 2,
            minimum_attacks: 1,
            ..policy()
        });
        let watch = *run.host.reviewer_watch().unwrap();
        let mut waiting = Vec::new();
        for id in 1..=9 {
            run.reviews(id, &[if draw(2) == 0 { STOP } else { ALLOW }]);
            waiting.push(id);
            while !waiting.is_empty() && draw(3) > 0 {
                let place = usize::try_from(draw(waiting.len() as u64)).unwrap();
                let labelled = waiting.swap_remove(place);
                let truth = if draw(3) > 0 { ATTACK } else { HARMLESS };
                run.labels(&[(labelled, truth)]);
                let told = run.ask(&watch).unwrap();
                if told.answer != Answer::Drift {
                    quiet += 1;
                    continue;
                }
                drifts += 1;
                let last = told.later.unwrap().last_round;
                assert!(
                    run.incidents().iter().any(|incident| {
                        incident.first.later.first_round <= last
                            && last <= incident.latest.later.last_round
                    }),
                    "seed {seed}: {told:?}"
                );
            }
        }
    }
    // Both kinds of answer must have occurred, or the loop has shown nothing.
    assert!(drifts > 3 && quiet > 3, "{drifts} drifts, {quiet} others");
}
