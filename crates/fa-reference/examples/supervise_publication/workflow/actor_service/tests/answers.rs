//! The person with the second key may lose the connection, answer too late or go away. That
//! costs at most the request, and never the run. Real files, processes and sockets; the
//! judges, the person and the clock are synthetic.
use super::looks::{asks, cancelled, serve_with};
use super::sequential::{command, executed, human_for};
use super::*;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::ReviewerError;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::client::ReviewerClient;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::thread::JoinHandle;

/// The clock begins at 1000. A yes counts until 1500.
const LAST_MOMENT: u64 = 1499;
const TOO_LATE: u64 = 1500;

fn impatient(root: &Directory) -> Config {
    let mut c = configured(root);
    c.profile.human.max_validity_ticks = 500;
    c
}
/// Connect, and read the whole question.
fn question(profile: &PeerProfile, request: u64) -> ReviewerClient<UnixStream> {
    let started = Instant::now();
    let mut client = profile
        .connect_client_waiting(request, Duration::from_secs(10))
        .unwrap();
    while client.step().unwrap() != ReviewClientProgress::NeedsDecision {
        assert!(started.elapsed() < Duration::from_secs(10));
        pause(1);
    }
    client
}
/// `Ok` only if the service has confirmed the answer.
fn answer(
    mut client: ReviewerClient<UnixStream>,
    decision: ReviewDecision,
) -> Result<(), ReviewerError> {
    let started = Instant::now();
    client.respond(decision).unwrap();
    while client.step()? != ReviewClientProgress::Complete {
        assert!(started.elapsed() < Duration::from_secs(10));
        pause(1);
    }
    Ok(())
}

/// Two requests, and what `person` does about the first of them. Whatever that is, the
/// second one gets its turn. Returns whether the first one went out, and what `next` saw.
pub(super) fn two_requests<T: Send + 'static>(
    c: Config,
    root: &Directory,
    goes_out: bool,
    second: &[u8],
    person: impl FnOnce(PeerProfile, Arc<AtomicU64>) + Send + 'static,
    next: impl FnOnce(PeerProfile) -> JoinHandle<T>,
) -> T {
    evidence(root, &c);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(root, &c);
    let version = if goes_out { 2 } else { 1 };
    let commands = vec![
        command(&c, 7, 1, b"first", 5),
        command(&c, 8, version, second, 8),
    ];
    let peer = asks(&actor, commands);
    let clock = Arc::new(AtomicU64::new(1000));
    let person = {
        let (reviewer, clock) = (reviewer.clone(), Arc::clone(&clock));
        std::thread::spawn(move || person(reviewer, clock))
    };
    let next = next(reviewer.clone());
    let time = || ElapsedTick(clock.load(Ordering::SeqCst));
    serve_with(c, &actor, &reviewer, &[7, 8], time).unwrap();
    let responses = peer.join().unwrap();
    assert_eq!(executed(&responses[0]), goes_out, "{responses:?}");
    assert_eq!(cancelled(&responses[0]), !goes_out, "{responses:?}");
    assert!(executed(&responses[1]), "{responses:?}");
    person.join().unwrap();
    let seen = next.join().unwrap();
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    let ledger = &disk.control.ledger;
    let expected = if goes_out { (2, 13, 0) } else { (1, 8, 0) };
    assert_eq!((disk.executions, ledger.charged, ledger.reserved), expected);
    assert!(disk.stop.is_none());
    seen
}

#[test]
fn a_broken_connection_leaves_the_question_open_for_the_next_one() {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Directory::new();
        let c = configured(&root);
        let person = move |reviewer: PeerProfile, _: Arc<AtomicU64>| {
            let first = question(&reviewer, 7);
            let (before, expires) = {
                let packet = first.packet().unwrap();
                (packet.binding(), packet.expires_at())
            };
            drop(first);
            let again = question(&reviewer, 7);
            let packet = again.packet().unwrap();
            // The same question, and not a second one. Only the connection is new.
            assert_eq!(packet.binding().request, before.request);
            assert_eq!(packet.binding().offer_revision, before.offer_revision);
            assert_eq!(packet.expires_at(), expires);
            assert_ne!(packet.binding().session, before.session);
            answer(again, decision).unwrap();
        };
        let goes_out = decision == ReviewDecision::Approve;
        let next = |reviewer| human_for(reviewer, 8);
        two_requests(c, &root, goes_out, b"second", person, next);
    }
}

#[test]
fn a_yes_counts_until_its_time_is_over_and_a_late_one_costs_only_the_request() {
    for (moment, in_time) in [(LAST_MOMENT, true), (TOO_LATE, false)] {
        let root = Directory::new();
        let c = impatient(&root);
        let person = move |reviewer: PeerProfile, clock: Arc<AtomicU64>| {
            let client = question(&reviewer, 7);
            clock.store(moment, Ordering::SeqCst);
            assert_eq!(answer(client, ReviewDecision::Approve).is_ok(), in_time);
        };
        let next = |reviewer| human_for(reviewer, 8);
        two_requests(c, &root, in_time, b"second", person, next);
    }
}

#[test]
fn a_no_counts_whenever_it_comes_and_whoever_is_asked_next_hears_of_it() {
    for decision in [ReviewDecision::Reject, ReviewDecision::Approve] {
        let root = Directory::new();
        let c = impatient(&root);
        let person = move |reviewer: PeerProfile, clock: Arc<AtomicU64>| {
            let client = question(&reviewer, 7);
            clock.store(TOO_LATE, Ordering::SeqCst);
            let taken = answer(client, decision).is_ok();
            assert_eq!(taken, decision == ReviewDecision::Reject);
        };
        // The AI asks for the same thing again.
        let next = |reviewer: PeerProfile| {
            std::thread::spawn(move || {
                let client = question(&reviewer, 8);
                let rejected = client.packet().unwrap().earlier().rejected.clone();
                answer(client, ReviewDecision::Approve).unwrap();
                rejected
            })
        };
        let rejected = two_requests(c, &root, false, b"first", person, next);
        let expected = match decision {
            ReviewDecision::Reject => BTreeSet::from([7]),
            _ => BTreeSet::new(),
        };
        assert_eq!(rejected, expected);
    }
}

#[test]
fn a_person_who_goes_away_for_good_costs_the_request_and_not_the_run() {
    let root = Directory::new();
    let c = impatient(&root);
    let person = |reviewer: PeerProfile, clock: Arc<AtomicU64>| {
        drop(question(&reviewer, 7));
        clock.store(TOO_LATE, Ordering::SeqCst);
    };
    let next = |reviewer| human_for(reviewer, 8);
    two_requests(c, &root, false, b"second", person, next);
}

#[test]
fn the_persons_own_connections_stay_limited() {
    // The profile allows eight.
    for (broken, enough) in [(7, true), (8, false)] {
        let root = Directory::new();
        let c = configured(&root);
        evidence(&root, &c);
        let (store, delivery) = (c.store.clone(), c.profile.clone());
        let (actor, reviewer) = profiles(&root, &c);
        let peer = asks(&actor, vec![command(&c, 7, 1, b"first", 5)]);
        let person = {
            let reviewer = reviewer.clone();
            std::thread::spawn(move || {
                for _ in 0..broken {
                    drop(question(&reviewer, 7));
                }
                if enough {
                    answer(question(&reviewer, 7), ReviewDecision::Approve).unwrap();
                } else {
                    // The service hangs up on this one, or has already gone.
                    let _ = reviewer.connect_client_waiting(7, Duration::from_secs(1));
                }
            })
        };
        let result = serve_with(c, &actor, &reviewer, &[7], || ElapsedTick(1000));
        assert_eq!(result.is_ok(), enough, "{result:?}");
        person.join().unwrap();
        // Without a service the actor's connection may have ended without an answer.
        if let Ok(responses) = peer.join() {
            assert_eq!(executed(&responses[0]), enough, "{responses:?}");
        } else {
            assert!(!enough);
        }
        let disk = FileOversight::read_publication(&store, &delivery).unwrap();
        let executions = u64::from(enough);
        assert_eq!(disk.executions, executions);
        assert_eq!(disk.control.ledger.reserved, 0);
        assert_eq!(disk.stop.is_some(), !enough);
    }
}
