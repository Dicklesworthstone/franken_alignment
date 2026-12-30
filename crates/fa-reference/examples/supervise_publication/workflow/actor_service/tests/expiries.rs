//! Every request carries its own time. When that is over, the request is over and not the
//! run. Real files, processes and sockets; the judges, the person and the clock are
//! synthetic.
use super::looks::{alpha, asks, cancelled, left, prepared, serve_with};
use super::sequential::{command, executed, finish, human_for};
use super::*;
use std::sync::Arc;

const EXPIRES: u64 = 5000;

/// The run begins at 1000 and lasts 15000. A review takes 1000.
fn quick(root: &Directory) -> Config {
    let mut c = configured(root);
    c.timing.commit_ms = 500;
    c.timing.reveal_ms = 1000;
    c
}
fn with_time(command: Command, deadline: u64) -> Command {
    match command {
        Command::Submit {
            request,
            mut proposal,
        } => {
            proposal.deadline = ElapsedTick(deadline);
            Command::Submit { request, proposal }
        }
        _ => panic!("submit fixture"),
    }
}

/// The person is asked, and answers only when the clock has moved on to `now` and the
/// service no longer listens. That answer must not be taken.
fn answers_too_late(
    profile: PeerProfile,
    clock: Arc<AtomicU64>,
    now: u64,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let started = Instant::now();
        let mut client = profile
            .connect_client_waiting(7, Duration::from_secs(10))
            .unwrap();
        loop {
            assert!(started.elapsed() < Duration::from_secs(10));
            match client.step() {
                Ok(ReviewClientProgress::NeedsDecision) => {
                    clock.store(now, Ordering::SeqCst);
                    while profile.socket(7).exists() {
                        assert!(started.elapsed() < Duration::from_secs(10));
                        pause(1);
                    }
                    if client.respond(ReviewDecision::Approve).is_err() {
                        return;
                    }
                }
                Ok(ReviewClientProgress::Complete) => panic!("a late answer was taken"),
                Ok(_) => pause(1),
                Err(_) => return,
            }
        }
    })
}

#[test]
fn a_person_who_answers_too_late_costs_the_request_and_not_the_run() {
    for late in [false, true] {
        let root = Directory::new();
        let c = quick(&root);
        evidence(&root, &c);
        let (store, delivery) = (c.store.clone(), c.profile.clone());
        let (actor, reviewer) = profiles(&root, &c);
        // The next request meets the version that the first one left behind.
        let version = if late { 1 } else { 2 };
        let commands = vec![
            with_time(command(&c, 7, 1, b"first", 5), EXPIRES),
            command(&c, 8, version, b"second", 8),
        ];
        let peer = asks(&actor, commands);
        let clock = Arc::new(AtomicU64::new(1000));
        let first = if late {
            answers_too_late(reviewer.clone(), Arc::clone(&clock), EXPIRES)
        } else {
            human_for(reviewer.clone(), 7)
        };
        let second = human_for(reviewer.clone(), 8);
        let time = || ElapsedTick(clock.load(Ordering::SeqCst));
        serve_with(c, &actor, &reviewer, &[7, 8], time).unwrap();
        let responses = peer.join().unwrap();
        assert_eq!(cancelled(&responses[0]), late, "{responses:?}");
        assert_eq!(executed(&responses[0]), !late, "{responses:?}");
        assert!(executed(&responses[1]), "{responses:?}");
        first.join().unwrap();
        second.join().unwrap();
        let disk = FileOversight::read_publication(&store, &delivery).unwrap();
        let ledger = &disk.control.ledger;
        let expected = if late { (1, 8, 0) } else { (2, 13, 0) };
        assert_eq!((disk.executions, ledger.charged, ledger.reserved), expected);
        assert!(disk.stop.is_none());
    }
}

#[test]
fn the_end_of_the_runs_own_time_still_ends_the_run() {
    let root = Directory::new();
    let c = quick(&root);
    evidence(&root, &c);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    // The request would have had more time. The run has not.
    let peer = asks(&actor, vec![command(&c, 7, 1, b"first", 5)]);
    let clock = Arc::new(AtomicU64::new(1000));
    let person = answers_too_late(reviewer.clone(), Arc::clone(&clock), 16_000);
    let time = || ElapsedTick(clock.load(Ordering::SeqCst));
    let error = serve_with(c, &actor, &reviewer, &[7], time).unwrap_err();
    assert!(error.contains("deadline reached"), "{error}");
    // The service has gone, so the actor's connection may have ended without an answer.
    if let Ok(responses) = peer.join() {
        assert!(!executed(&responses[0]), "{responses:?}");
    }
    person.join().unwrap();
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.reserved), (0, 0));
    assert!(disk.stop.is_some());
}

#[test]
fn a_request_with_too_little_time_for_a_review_is_cancelled_before_a_judge_is_asked() {
    // A review ends at 2000, and has to end before the request does.
    for (deadline, enough) in [(2000, false), (2001, true)] {
        let root = Directory::new();
        let mut c = quick(&root);
        // Every answer of the judge alpha takes one prepared version of the evidence.
        let folder = prepared(&root, &c, 1);
        alpha(&root, &mut c, &folder, false);
        let (store, delivery) = (c.store.clone(), c.profile.clone());
        let (actor, reviewer) = profiles(&root, &c);
        let first = with_time(command(&c, 7, 1, b"first", 5), deadline);
        let second = command(&c, 8, if enough { 2 } else { 1 }, b"second", 8);
        let (client, unused) = (actor.clone(), folder.clone());
        let peer = std::thread::spawn(move || {
            let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
            let (stream, one) = finish(connect(&client), first, &mut budget);
            let judged = left(&unused) == 0;
            (one, judged, finish(stream, second, &mut budget).1)
        });
        let first = enough.then(|| human_for(reviewer.clone(), 7));
        let second = human_for(reviewer.clone(), 8);
        let time = || ElapsedTick(1000);
        serve_with(c, &actor, &reviewer, &[7, 8], time).unwrap();
        let (one, judged, two) = peer.join().unwrap();
        assert_eq!(cancelled(&one), !enough, "{one:?}");
        assert_eq!(executed(&one), enough, "{one:?}");
        assert_eq!(judged, enough);
        assert!(executed(&two), "{two:?}");
        if let Some(first) = first {
            first.join().unwrap();
        }
        second.join().unwrap();
        let disk = FileOversight::read_publication(&store, &delivery).unwrap();
        let ledger = &disk.control.ledger;
        let expected = if enough { (2, 13, 0) } else { (1, 8, 0) };
        assert_eq!((disk.executions, ledger.charged, ledger.reserved), expected);
        assert!(disk.stop.is_none());
    }
}
