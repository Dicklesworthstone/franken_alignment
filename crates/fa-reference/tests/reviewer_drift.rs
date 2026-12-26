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
    MAX_REVIEWS_PER_WINDOW, ReviewerDrift, ReviewerDriftAnswer as Answer, ReviewerDriftGap as Gap,
    ReviewerDriftPolicy,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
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
    evaluator: FileIndependentEvaluator,
}

impl Run {
    fn new() -> Self {
        let root = Directory::new();
        let (mut host, _) = FileOversight::create(root.store(), roomy()).unwrap();
        let evaluator = host
            .enable_credibility(host.revision(), protocol())
            .unwrap();
        host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
        Self {
            root,
            host,
            evaluator,
        }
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
