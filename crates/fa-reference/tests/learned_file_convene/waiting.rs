//! A judge in its own program may think for as long as its round allows. The looks
//! at it in between must not use up the journal, and nothing that such a look finds
//! may be lost, or decided at another time than before.
use super::fixture::{Prepared, prepare, profile};
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::{
    driver::{
        evidence::FileEvidenceReport,
        process_learned::{
            FileProcessDriverEvent, FileProcessDriverLaunch, FileProcessSupervisedDriver,
        },
    },
    helpers::learned_sockets::processes::sequence::{LearnedProcessLimits, LearnedProcessStatus},
};
use fa_reference::action::consequence::oversight::{
    evidence_source::EvidenceError,
    helper_client::{ClientPhase, HelperClient},
    helper_processes::HelperProgram,
    helper_workers::{HelperFailure, HelperStatus},
    learned_host::sidecar::workers::LearnedWorkerSchedule,
};
use fa_reference::round::Verdict;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const COMMIT_BY: u64 = 60_000;
const REVEAL_BY: u64 = 120_000;
/// The longest stretch that may go unrecorded: an eighth of the round.
const STEP: u64 = (REVEAL_BY - 1) / 32 * 4;
/// The most events that one recorded look at a single judge may write.
const LOOK: u64 = 8;
const JUDGE: &str = "FA_WAITING_JUDGE";

fn until(what: &str, mut reached: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(60);
    while !reached() {
        assert!(Instant::now() < end, "waited a minute for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// This executable becomes the judge only with its variable set. The judge reads
/// the question, thinks until it finds the file `answer`, and then allows.
#[test]
fn judge_process() {
    if std::env::var(JUDGE).is_err() {
        return;
    }
    let expected = profile().committee.members()["reviewer"].profile_at(0);
    let mut client = HelperClient::<UnixStream>::from_process_stdin(expected).unwrap();
    let mut asked = false;
    until("the supervisor", || {
        if client.step().is_err() {
            return true;
        }
        match client.phase() {
            ClientPhase::NeedsInference => {
                if !asked {
                    std::fs::write("asked", b"the whole question arrived").unwrap();
                    asked = true;
                }
                if Path::new("answer").exists() {
                    client.respond(Verdict::Allow, &[11; 32]).unwrap();
                }
                false
            }
            ClientPhase::AwaitingReveal => {
                std::fs::write("committed", b"the whole commitment was sent").unwrap();
                false
            }
            phase => phase == ClientPhase::ReplySent,
        }
    });
}

struct Thinking {
    // The directory goes last, after everything that still writes to it.
    run: FileProcessSupervisedDriver,
    source: FileEvidenceSource,
    path: PathBuf,
    place: PathBuf,
    _actor: FileLearnedTextStreamActorPort,
    _ticket: FileActorTicket<FileOversight>,
    _reviewer: FileHumanReviewer,
    _root: super::legacy::Directory,
}
impl Thinking {
    /// A judge that has read its question, at tick 1.
    fn begin(lease: u64) -> Self {
        let Prepared {
            root,
            actor,
            ticket,
            reviewer,
            driver,
            source,
            path,
            sidecar,
            evidence_root,
            ..
        } = prepare(ElapsedTick(REVEAL_BY + 1_000), lease);
        let place = root.0.join(HELD_ROUND.to_string());
        std::fs::create_dir(&place).unwrap();
        let program = HelperProgram::new(
            std::env::current_exe().unwrap(),
            place.clone(),
            ["--exact", "waiting::judge_process", "--nocapture"]
                .map(OsString::from)
                .to_vec(),
            BTreeMap::from([(OsString::from(JUDGE), OsString::from("1"))]),
        )
        .unwrap();
        let journal_revision = driver.supervisor().host().unwrap().revision();
        let launch = FileProcessDriverLaunch {
            journal_revision,
            request: REQUEST,
            sidecar,
            schedule: LearnedWorkerSchedule {
                rounds: vec![LearnedWorkerRound {
                    round: HELD_ROUND,
                    evidence_root,
                    window: ReviewWindow {
                        commit_by: ElapsedTick(COMMIT_BY),
                        reveal_by: ElapsedTick(REVEAL_BY),
                    },
                }],
                helpers: HelperLimits::default(),
                polls: MAX_LEARNED_REVIEW_POLLS,
            },
            programs: BTreeMap::from([(
                HELD_ROUND,
                BTreeMap::from([("reviewer".to_owned(), program)]),
            )]),
            limits: LearnedProcessLimits { starts: 1 },
        };
        let run = driver
            .start_process_learned_sequence(launch, super::legacy::snapshot(), || ElapsedTick(1))
            .unwrap();
        let mut case = Self {
            run,
            source,
            path,
            place,
            _actor: actor,
            _ticket: ticket,
            _reviewer: reviewer,
            _root: root,
        };
        until("the judge to read its question", || {
            case.look(1).result.unwrap();
            case.place.join("asked").exists()
        });
        // This one takes in that nothing is left to send.
        case.look(1).result.unwrap();
        case
    }
    fn look(&mut self, now: u64) -> FileEvidenceReport<FileProcessDriverEvent> {
        self.look_with_clock(|| ElapsedTick(now))
    }
    fn look_with_clock(
        &mut self,
        clock: impl FnMut() -> ElapsedTick,
    ) -> FileEvidenceReport<FileProcessDriverEvent> {
        self.run
            .step_from_policy_file(&mut self.source, clock, None)
    }
    fn answer(&self) {
        std::fs::write(self.place.join("answer"), b"allow").unwrap();
        until("the judge to commit itself", || {
            self.place.join("committed").exists()
        });
    }
    /// Look until the round is over. Time passes slowly: this waits for a program.
    fn finish(&mut self, mut now: u64) {
        until("the round to end", || {
            now += 1;
            self.look(now).result.unwrap();
            self.run.review().status() != LearnedProcessStatus::Running
        });
        assert_eq!(self.run.review().status(), LearnedProcessStatus::Finished);
        self.reap();
    }
    fn reap(&mut self) {
        until("the judge's program to end", || {
            self.run.reap_helpers();
            self.run.all_helpers_reaped()
        });
    }
    fn revision(&self) -> u64 {
        self.run.supervisor().host().unwrap().revision()
    }
    fn recorded(&self) -> u64 {
        let host = self.run.supervisor().host().unwrap();
        host.inspect().control.ledger.elapsed.unwrap().0
    }
    fn judge(&self) -> HelperStatus {
        self.run.review().records()[&HELD_ROUND].socket.workers["reviewer"]
    }
    fn approved(&self) -> bool {
        self.run.progress().phase == FileDriverPhase::AwaitingDispatch { request: REQUEST }
    }
}

#[test]
fn a_judge_that_thinks_costs_the_journal_a_few_records_and_its_vote_counts() {
    const LOOKS: u64 = 1_000;
    let mut case = Thinking::begin(REVEAL_BY);
    let before = case.revision();
    let reads = case.source.status().read_attempts;
    let polls = case.run.progress().polls as u64;
    let mut now = 1;
    let mut quiet = 0;
    for look in 0..LOOKS {
        let known = case.revision();
        let report = case.look_with_clock(|| {
            now += 40;
            ElapsedTick(now)
        });
        report.result.unwrap();
        assert_eq!(report.observations.len(), 1, "look {look} read no evidence");
        if case.revision() == known {
            assert!(report.source_updates.is_empty());
            quiet += 1;
        }
        assert!(
            now - case.recorded() < STEP,
            "look {look}: the clock says {now}, the journal still says {}",
            case.recorded()
        );
    }
    assert!(now < COMMIT_BY);
    let written = case.revision() - before;
    assert!(
        (1..=(now / STEP + 1) * LOOK).contains(&written),
        "{written} records for {LOOKS} looks up to {now}"
    );
    assert!(
        quiet >= LOOKS - (now / STEP + 1),
        "only {quiet} quiet looks"
    );
    // A quiet look is still a look: it reads the evidence, and it is counted.
    assert_eq!(case.source.status().read_attempts, reads + LOOKS);
    assert_eq!(case.run.progress().polls as u64, polls + LOOKS);
    assert!(!case.judge().committed);

    case.answer();
    now += 40;
    case.look(now).result.unwrap();
    assert!(case.judge().committed);
    assert_eq!(case.recorded(), now, "the vote keeps the time it arrived");
    case.finish(now);
    assert!(case.approved());
}

#[test]
fn a_quiet_look_still_notices_changed_and_missing_evidence_at_once() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Change {
        SameAgain,
        Newer,
        Missing,
    }
    for change in [Change::SameAgain, Change::Newer, Change::Missing] {
        let mut case = Thinking::begin(REVEAL_BY);
        let before = case.revision();
        case.look(100).result.unwrap();
        assert_eq!(case.revision(), before, "nothing happened yet");
        let reads = case.source.status().read_attempts;
        match change {
            Change::SameAgain => {
                replace(&case.path, &document(1, super::legacy::snapshot(), &[]));
            }
            Change::Newer => replace(&case.path, &document(2, super::legacy::snapshot(), &[])),
            Change::Missing => std::fs::remove_file(&case.path).unwrap(),
        }
        let report = case.look(200);
        assert_eq!(
            case.source.status().read_attempts,
            reads + 1,
            "{change:?}: what a look finds is what it records, not a second reading"
        );
        if change == Change::SameAgain {
            report.result.unwrap();
            assert_eq!(case.revision(), before);
            case.answer();
            case.finish(200);
            assert!(case.approved());
            continue;
        }
        assert!(report.result.is_err(), "{change:?} went unnoticed");
        assert!(case.revision() > before, "{change:?} was not written down");
        assert_eq!(case.recorded(), 200);
        assert_eq!(case.run.review().status(), LearnedProcessStatus::Cancelled);
        assert!(!case.approved());
        if change == Change::Newer {
            let host = case.run.supervisor().host().unwrap();
            let producer = host.file_source_status().unwrap().producer.unwrap();
            assert_eq!(producer.generation, 2);
        } else {
            assert_eq!(
                report.observations,
                [Err(EvidenceError::Io(std::io::ErrorKind::NotFound))]
            );
        }
        case.reap();
    }
}

#[test]
fn a_vote_counts_until_the_last_tick_before_the_deadline_and_not_at_it() {
    for (arrives, counts) in [(COMMIT_BY - 1, true), (COMMIT_BY, false)] {
        let mut case = Thinking::begin(REVEAL_BY);
        case.look(COMMIT_BY - 10).result.unwrap();
        assert_eq!(case.recorded(), COMMIT_BY - 10);
        case.look(COMMIT_BY - 5).result.unwrap();
        assert_eq!(case.recorded(), COMMIT_BY - 10);
        case.answer();
        case.look(arrives).result.unwrap();
        assert_eq!(case.recorded(), arrives);
        assert_eq!(case.judge().committed, counts);
        if counts {
            case.finish(arrives);
        } else {
            assert_eq!(case.judge().failure, Some(HelperFailure::CommitDeadline));
            case.finish(REVEAL_BY);
        }
        assert_eq!(case.approved(), counts);
    }
}

#[test]
fn a_deadline_that_passes_without_a_word_is_recorded_and_approves_nothing() {
    let mut case = Thinking::begin(REVEAL_BY);
    case.look(COMMIT_BY - 1).result.unwrap();
    assert_eq!(case.judge().failure, None);
    case.look(COMMIT_BY).result.unwrap();
    assert_eq!(case.recorded(), COMMIT_BY);
    assert_eq!(case.judge().failure, Some(HelperFailure::CommitDeadline));
    case.finish(REVEAL_BY);
    assert!(!case.approved());
}

#[test]
fn a_quiet_look_still_refuses_a_clock_that_runs_backwards() {
    let mut case = Thinking::begin(REVEAL_BY);
    case.look(500).result.unwrap();
    case.look(500).result.unwrap();
    assert_eq!(case.recorded(), 1, "neither reading was written down");
    assert!(case.look(499).result.is_err());
    assert!(!case.approved());
    case.reap();
}

/// The journal's reading of the policy file goes stale long before the next record.
/// The look that takes in the vote reads the file again first, so the vote counts.
#[test]
fn a_policy_reading_that_expires_while_the_judge_thinks_is_renewed_before_the_vote() {
    const LEASE: u64 = 100;
    let mut case = Thinking::begin(LEASE);
    let mut now = 1;
    while now + 500 < COMMIT_BY {
        now += 500;
        case.look(now).result.unwrap();
    }
    assert!(
        now - case.recorded() > LEASE,
        "the reading must have expired"
    );
    case.answer();
    now += 1;
    case.look(now).result.unwrap();
    assert!(case.judge().committed);
    case.finish(now);
    assert!(case.approved());
}
