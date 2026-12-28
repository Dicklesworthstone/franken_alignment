//! A judge that computes inside the supervisor reads about one token at each poll.
//! Those polls must not use up the journal, and nothing that one of them finds may
//! be lost, or decided at another time than before.
use super::*;
use crate::action::consequence::delivery::persistent::observed::driver::evidence::FileEvidenceReport;
use crate::action::consequence::delivery::persistent::observed::helpers::learned::native::NativeMemberRecord;
use crate::action::consequence::oversight::evidence_source::EvidenceError;
use crate::action::consequence::oversight::helper_workers::{HelperFailure, HelperStatus};
use crate::action::consequence::oversight::sidecar::receiver::native::SidecarEvaluationStatus;

const ROUND: u64 = 101;
const COMMIT_BY: u64 = 64;
const REVEAL_BY: u64 = 97;
/// The longest stretch that may go unrecorded: an eighth of the round.
const STEP: u64 = (REVEAL_BY - 1) / 32 * 4;

/// The same round as `native`, but long enough for polls that write nothing.
fn long(spelling: &[u8]) -> Raw {
    native_with(spelling, |launch| {
        launch.rounds[0].window = ReviewWindow {
            commit_by: ElapsedTick(COMMIT_BY),
            reveal_by: ElapsedTick(REVEAL_BY),
        };
    })
}

impl Raw {
    fn look(&mut self, now: u64) -> FileEvidenceReport<FileNativeDriverEvent> {
        self.run
            .step_from_policy_file(&mut self.source, || ElapsedTick(now), None)
    }
    fn running(&self) -> bool {
        self.run.review().status() == NativeReviewStatus::Running
    }
    fn revision(&self) -> u64 {
        self.run.supervisor().host().unwrap().revision()
    }
    fn recorded(&self) -> u64 {
        let host = self.run.supervisor().host().unwrap();
        host.inspect().control.ledger.elapsed.unwrap().0
    }
    fn polls(&self) -> usize {
        self.run.progress().polls
    }
    fn members(&self) -> Vec<NativeMemberRecord> {
        self.run.review().records()[&ROUND]
            .members
            .values()
            .map(|member| member.expect("every judge was asked"))
            .collect()
    }
    fn workers(&self) -> Vec<HelperStatus> {
        self.run.review().records()[&ROUND]
            .workers
            .values()
            .copied()
            .collect()
    }
    fn committed(&self) -> usize {
        self.workers()
            .iter()
            .filter(|worker| worker.committed)
            .count()
    }
    fn finish(&mut self, now: u64) {
        while self.running() {
            self.look(now).result.unwrap();
        }
        assert_eq!(self.run.review().status(), NativeReviewStatus::Finished);
    }
    fn approved(&self) -> bool {
        self.run.progress().phase == FileDriverPhase::AwaitingDispatch { request: 71 }
    }
}

#[test]
fn judges_that_compute_cost_the_journal_a_few_records_and_do_the_same_work() {
    for (spelling, allows) in [(b"allow".as_slice(), true), (b"deny".as_slice(), false)] {
        // A round this short records every poll.
        let mut loud = native(spelling);
        let before = loud.revision();
        complete(&mut loud.run, &mut loud.source, 1);
        let polls = loud.polls();
        assert!(loud.revision() - before >= polls as u64);

        let mut quiet = long(spelling);
        let before = quiet.revision();
        let reads = quiet.source.status().read_attempts;
        let mut now = 1;
        let mut recorded = 0;
        while quiet.running() {
            now = 1 + quiet.polls() as u64 * 40 / polls as u64;
            let known = quiet.revision();
            let report = quiet.look(now);
            report.result.unwrap();
            assert_eq!(report.observations, vec![Ok(capture(1).identity())]);
            if quiet.revision() == known {
                assert!(report.source_updates.is_empty());
            } else {
                assert_eq!(report.source_updates, vec![Ok(capture(1).identity())]);
                recorded += 1;
            }
            assert!(
                now - quiet.recorded() < STEP,
                "the clock says {now}, the journal still says {}",
                quiet.recorded()
            );
        }
        assert!(now < COMMIT_BY);
        // One record for each stretch of time, one for each judge's commitment, and
        // two for the reveals and the end.
        let most = now / STEP + 2 + 2;
        assert!(
            recorded <= most,
            "{recorded} of {polls} polls were recorded, up to tick {now}"
        );
        assert!(quiet.revision() - before <= most * 8);
        // A silent poll is still a poll. It reads the evidence, it is counted, and
        // the judges do the same work and give the same answer.
        assert_eq!(quiet.polls(), polls);
        assert_eq!(
            quiet.source.status().read_attempts,
            reads + polls as u64,
            "{polls} polls"
        );
        assert_eq!(quiet.members(), loud.members());
        assert_eq!((quiet.approved(), loud.approved()), (allows, allows));
        assert_eq!(
            quiet.run.supervisor().host().unwrap().inspect().executions,
            0
        );
    }
}

#[test]
fn a_silent_poll_still_notices_changed_and_missing_evidence_at_once() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Change {
        SameAgain,
        Newer,
        Missing,
    }
    for change in [Change::SameAgain, Change::Newer, Change::Missing] {
        let mut s = long(b"allow");
        let before = s.revision();
        s.look(2).result.unwrap();
        assert_eq!(s.revision(), before, "nothing happened yet");
        let reads = s.source.status().read_attempts;
        let polls = s.polls();
        let path = s.root.store().with_extension("policy");
        match change {
            Change::SameAgain => publish(&path, &capture(1)),
            Change::Newer => publish(&path, &capture(2)),
            Change::Missing => std::fs::remove_file(&path).unwrap(),
        }
        let report = s.look(3);
        assert_eq!(
            s.source.status().read_attempts,
            reads + 1,
            "{change:?}: what a poll finds is what it records, not a second reading"
        );
        if change == Change::SameAgain {
            report.result.unwrap();
            assert_eq!(s.revision(), before);
            s.finish(3);
            assert!(s.approved());
            continue;
        }
        assert!(report.result.is_err(), "{change:?} went unnoticed");
        assert!(s.revision() > before, "{change:?} was not written down");
        assert_eq!(s.recorded(), 3);
        assert_eq!(s.polls(), polls, "no judge computes on doubtful evidence");
        assert_eq!(s.run.review().status(), NativeReviewStatus::Cancelled);
        assert!(!s.approved());
        if change == Change::Newer {
            let host = s.run.supervisor().host().unwrap();
            let producer = host.file_source_status().unwrap().producer.unwrap();
            assert_eq!(producer, capture(2).identity());
        } else {
            assert_eq!(
                report.observations,
                vec![Err(EvidenceError::Io(std::io::ErrorKind::NotFound))]
            );
        }
    }
}

#[test]
fn an_answer_counts_until_the_last_tick_before_the_deadline_and_not_at_it() {
    for (handed_over, counts) in [(COMMIT_BY - 1, true), (COMMIT_BY, false)] {
        let mut s = long(b"allow");
        let judged = |member: &NativeMemberRecord| {
            matches!(member.progress.status, SidecarEvaluationStatus::Judged(_))
        };
        while !s.members().iter().all(judged) {
            s.look(2).result.unwrap();
        }
        // The slower judge has its answer, but nobody was told yet.
        assert!(s.committed() < s.workers().len());
        s.look(handed_over).result.unwrap();
        assert_eq!(s.recorded(), handed_over);
        assert_eq!(s.committed() == s.workers().len(), counts);
        if counts {
            s.finish(handed_over);
        } else {
            assert!(
                s.workers()
                    .iter()
                    .any(|worker| worker.failure == Some(HelperFailure::CommitDeadline))
            );
            s.finish(REVEAL_BY);
        }
        assert_eq!(s.approved(), counts);
    }
}

#[test]
fn a_deadline_that_passes_while_the_judges_compute_is_recorded_and_approves_nothing() {
    let mut s = long(b"allow");
    s.look(2).result.unwrap();
    assert_eq!(s.recorded(), 1);
    s.look(COMMIT_BY).result.unwrap();
    assert_eq!(s.recorded(), COMMIT_BY);
    assert!(
        s.workers()
            .iter()
            .all(|worker| worker.failure == Some(HelperFailure::CommitDeadline))
    );
    s.finish(REVEAL_BY);
    assert!(!s.approved());
}

#[test]
fn a_silent_poll_refuses_a_clock_that_runs_backwards_and_spends_its_allowance() {
    let mut s = long(b"allow");
    s.look(9).result.unwrap();
    s.look(9).result.unwrap();
    assert_eq!(s.recorded(), 1, "neither reading was written down");
    assert!(s.look(8).result.is_err());
    assert!(!s.approved());

    let mut s = native_with(b"allow", |launch| {
        launch.rounds[0].window = ReviewWindow {
            commit_by: ElapsedTick(COMMIT_BY),
            reveal_by: ElapsedTick(REVEAL_BY),
        };
        launch.limits.polls = 5;
    });
    let before = s.revision();
    for poll in 1..=5 {
        s.look(2).result.unwrap();
        assert_eq!(s.polls(), poll);
    }
    assert_eq!(s.revision(), before);
    assert!(s.look(2).result.is_err());
    assert!(!s.running());
    assert!(!s.approved());
}
