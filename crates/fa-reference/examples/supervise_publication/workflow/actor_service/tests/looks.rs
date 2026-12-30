//! The world changes while a request is judged: the judges look again, and nothing that
//! was said about the old world counts. Real files, processes and sockets; the judges
//! and the person are synthetic.
use super::sequential::{command, executed, finish, human_for, stop_client};
use super::*;
use crate::tests::{CHANGES_ENV, REFUSES_ENV, change_the_world};
use crate::workflow::LOOKS;
use crate::workflow::actor_service::series::{self, Options};
use fa_reference::action::consequence::delivery::persistent::observed::FileOversightProfile;
use fa_reference::action::consequence::oversight::actor_wire::WireError;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::thread::JoinHandle;

/// When the world changes, seen from the person who has to approve.
#[derive(Clone, Copy, PartialEq)]
enum Moment {
    /// The judges have agreed, and nobody has been asked yet.
    BeforeAsking,
    /// The person has been asked, and answers after the change.
    BeforeAnswering,
    /// The evidence is taken away instead of changed, at the same moment.
    LostBeforeAnswering,
    /// The same evidence stays, but its writer has been silent for too long by then. It
    /// is heard again when the service has begun to wait for it.
    SilentBeforeAnswering,
}

/// The service's clock, which stands still. `act` runs once, as soon as the service waits:
/// `begun` is set, and it has asked for the time fifty times without writing anything into
/// its history. It counts the service's own calls, so a slow machine changes nothing.
fn when_it_waits(
    root: &Directory,
    begun: &Arc<AtomicBool>,
    act: impl FnOnce(),
) -> impl FnMut() -> ElapsedTick {
    let (history, begun) = (root.0.join("store/delivery.bin"), Arc::clone(begun));
    let (mut size, mut calls, mut act) = (0, 0, Some(act));
    move || {
        if act.is_some() && begun.load(Ordering::SeqCst) {
            let now = fs::metadata(&history).unwrap().len();
            if now != size {
                (size, calls) = (now, 0);
            }
            calls += 1;
            if calls == 50 {
                act.take().expect("checked above")();
            }
        }
        ElapsedTick(1000)
    }
}
/// The same clock. The moment that the service has taken in a request, the writer of its
/// evidence has already been silent for an hour, and `begun` is set.
fn silent_once_taken_in<T: FnMut() -> ElapsedTick>(
    root: &Directory,
    c: &Config,
    begun: &Arc<AtomicBool>,
    mut time: T,
) -> impl FnMut() -> ElapsedTick + use<T> {
    let (evidence, begun) = (root.0.join("evidence.json"), Arc::clone(begun));
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    move || {
        if !begun.load(Ordering::SeqCst) && taken_in(&store, &delivery) {
            grow_old(&evidence);
            begun.store(true, Ordering::SeqCst);
        }
        time()
    }
}
fn taken_in(store: &Path, delivery: &FileOversightProfile) -> bool {
    FileOversight::read_publication(store, delivery)
        .is_ok_and(|disk| !disk.control.ledger.stages.is_empty())
}
/// The writer is heard again, with the same evidence as before.
fn sign_of_life(root: &Path) {
    let (file, next) = (root.join("evidence.json"), root.join("evidence.again"));
    fs::write(&next, fs::read(&file).unwrap()).unwrap();
    fs::rename(next, file).unwrap();
}

pub(super) fn prepared(root: &Directory, c: &Config, changes: u64) -> PathBuf {
    evidence(root, c);
    let folder = root.0.join("next");
    fs::create_dir(&folder).unwrap();
    for generation in 2..2 + changes {
        let file = folder.join(format!("{generation:03}.json"));
        fs::write(file, picture(c, generation).encode()).unwrap();
    }
    folder
}
pub(super) fn left(folder: &Path) -> usize {
    fs::read_dir(folder).unwrap().count()
}

/// The judge alpha changes the world before each of its answers, and may say no.
pub(super) fn alpha(root: &Directory, c: &mut Config, folder: &Path, refuses: bool) {
    let mut environment = BTreeMap::from([
        (
            OsString::from("FA_EXAMPLE_HELPER_MEMBER"),
            OsString::from("alpha"),
        ),
        (
            OsString::from(CHANGES_ENV),
            folder.as_os_str().to_os_string(),
        ),
    ]);
    if refuses {
        environment.insert(OsString::from(REFUSES_ENV), OsString::from("yes"));
    }
    let program = HelperProgram::new(
        std::env::current_exe().unwrap(),
        root.0.clone(),
        vec![
            "--exact".into(),
            "tests::synthetic_helper_process".into(),
            "--nocapture".into(),
        ],
        environment,
    )
    .unwrap();
    c.programs.insert("alpha".to_owned(), program);
}

/// Changes the world once at the given moment, and approves whatever is asked until
/// `approvals` answers have been taken. A dropped connection is only made again.
fn person(
    profile: PeerProfile,
    folder: PathBuf,
    moment: Moment,
    approvals: usize,
    answered: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let started = Instant::now();
        let mut change = Some(moment);
        let mut taken = 0;
        while taken < approvals {
            wait(&profile.socket(7));
            if change == Some(Moment::BeforeAsking) {
                change_the_world(&folder);
                change = None;
            }
            let Ok(mut client) = profile.connect_client_waiting(7, Duration::from_secs(10)) else {
                assert!(started.elapsed() < Duration::from_secs(10));
                continue;
            };
            loop {
                assert!(started.elapsed() < Duration::from_secs(10));
                match client.step() {
                    Ok(ReviewClientProgress::NeedsDecision) => {
                        match change.take() {
                            Some(Moment::LostBeforeAnswering) => {
                                fs::remove_file(folder.with_file_name("evidence.json")).unwrap();
                            }
                            Some(Moment::SilentBeforeAnswering) => {
                                grow_old(&folder.with_file_name("evidence.json"));
                            }
                            Some(_) => change_the_world(&folder),
                            None => {}
                        }
                        client.respond(ReviewDecision::Approve).unwrap();
                    }
                    Ok(ReviewClientProgress::Complete) => {
                        taken += 1;
                        answered.store(true, Ordering::SeqCst);
                        break;
                    }
                    Ok(_) => pause(1),
                    Err(_) => break,
                }
            }
        }
    })
}

fn serve(
    c: Config,
    actor: &Profile,
    reviewer: &PeerProfile,
    requests: &[u64],
) -> Result<(), String> {
    serve_with(c, actor, reviewer, requests, || ElapsedTick(1000))
}
pub(super) fn serve_with(
    c: Config,
    actor: &Profile,
    reviewer: &PeerProfile,
    requests: &[u64],
    time: impl FnMut() -> ElapsedTick,
) -> Result<(), String> {
    series::serve(
        c,
        actor,
        reviewer,
        None,
        Options {
            requests,
            open: false,
            credibility: None,
        },
        time,
    )
}
pub(super) fn asks(actor: &Profile, commands: Vec<Command>) -> JoinHandle<Vec<WireResponse>> {
    let actor = actor.clone();
    std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let mut stream = connect(&actor);
        let mut responses = Vec::new();
        for command in commands {
            let (next, response) = finish(stream, command, &mut budget);
            stream = next;
            responses.push(response);
        }
        responses
    })
}
pub(super) fn cancelled(response: &WireResponse) -> bool {
    matches!(
        response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::CancelledBeforeDispatch,
            ..
        })
    )
}

#[test]
fn a_change_while_the_judges_vote_makes_them_look_again_and_the_request_goes_out() {
    let root = Directory::new();
    let mut c = configured(&root);
    let folder = prepared(&root, &c, 1);
    alpha(&root, &mut c, &folder, false);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    let peer = asks(&actor, vec![command(&c, 7, 1, b"again", 7)]);
    // One person, asked once: nobody is asked about a world that is already gone.
    let human = human_for(reviewer.clone(), 7);
    serve(c, &actor, &reviewer, &[7]).unwrap();
    let responses = peer.join().unwrap();
    assert!(executed(&responses[0]), "{responses:?}");
    human.join().unwrap();
    assert_eq!(left(&folder), 0);
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!(disk.executions, 1);
    assert_eq!(disk.control.ledger.charged, 7);
    assert!(disk.stop.is_none());
}

#[test]
fn a_change_after_the_judges_agreed_needs_new_votes_and_a_new_approval() {
    // Asked about a world that is gone by then: the first approval is worth nothing.
    for (moment, approvals) in [(Moment::BeforeAsking, 1), (Moment::BeforeAnswering, 2)] {
        let root = Directory::new();
        let c = configured(&root);
        let folder = prepared(&root, &c, 1);
        let (store, delivery) = (c.store.clone(), c.profile.clone());
        let (actor, reviewer) = profiles(&root, &c);
        let peer = asks(&actor, vec![command(&c, 7, 1, b"again", 7)]);
        let human = person(
            reviewer.clone(),
            folder.clone(),
            moment,
            approvals,
            Arc::default(),
        );
        serve(c, &actor, &reviewer, &[7]).unwrap();
        let responses = peer.join().unwrap();
        assert!(executed(&responses[0]), "{responses:?}");
        human.join().unwrap();
        assert_eq!(left(&folder), 0);
        let disk = FileOversight::read_publication(&store, &delivery).unwrap();
        assert_eq!(disk.executions, 1);
        assert_eq!(disk.control.ledger.charged, 7);
        assert!(disk.stop.is_none());
    }
}

#[test]
fn evidence_that_is_gone_is_not_a_changed_world_and_still_ends_the_run() {
    let root = Directory::new();
    let c = configured(&root);
    let folder = prepared(&root, &c, 1);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    let peer = asks(&actor, vec![command(&c, 7, 1, b"again", 7)]);
    let human = person(
        reviewer.clone(),
        folder.clone(),
        Moment::LostBeforeAnswering,
        1,
        Arc::default(),
    );
    assert!(serve(c, &actor, &reviewer, &[7]).is_err());
    human.join().unwrap();
    // The service has gone, so the actor's connection may have ended without an answer.
    if let Ok(responses) = peer.join() {
        assert!(!executed(&responses[0]), "{responses:?}");
    }
    assert_eq!(left(&folder), 1);
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.charged), (0, 0));
    assert!(disk.stop.is_some());
}

#[test]
fn a_no_about_the_old_world_stays_a_no() {
    let root = Directory::new();
    let mut c = configured(&root);
    // A second look would use up the second change too.
    let folder = prepared(&root, &c, 2);
    alpha(&root, &mut c, &folder, true);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    let peer = asks(&actor, vec![command(&c, 7, 1, b"again", 7)]);
    serve(c, &actor, &reviewer, &[7]).unwrap();
    let responses = peer.join().unwrap();
    assert!(cancelled(&responses[0]), "{responses:?}");
    assert_eq!(left(&folder), 1);
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.charged), (0, 0));
}

#[test]
fn a_world_that_never_stands_still_costs_one_request_and_not_the_run() {
    let root = Directory::new();
    let mut c = configured(&root);
    let folder = prepared(&root, &c, u64::from(LOOKS));
    alpha(&root, &mut c, &folder, false);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    // The first request never went out, so the second one meets the same version.
    let commands = vec![
        command(&c, 7, 1, b"restless", 8),
        command(&c, 8, 1, b"quiet", 5),
    ];
    let peer = asks(&actor, commands);
    let human = human_for(reviewer.clone(), 8);
    serve(c, &actor, &reviewer, &[7, 8]).unwrap();
    let responses = peer.join().unwrap();
    assert!(cancelled(&responses[0]), "{responses:?}");
    assert!(executed(&responses[1]), "{responses:?}");
    human.join().unwrap();
    // Every look met one change, and there were exactly as many looks as allowed.
    assert_eq!(left(&folder), 0);
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.charged), (1, 5));
    assert!(disk.stop.is_none());
}

/// A service that expects signs of life from the writer of its evidence.
fn watched(root: &Directory) -> Config {
    let mut c = configured(root);
    c.source = c.source.with_max_silence(Duration::from_secs(60)).unwrap();
    c
}
fn nothing_out(store: &Path, delivery: &FileOversightProfile) {
    let disk = FileOversight::read_publication(store, delivery).unwrap();
    let ledger = &disk.control.ledger;
    assert_eq!(
        (disk.executions, ledger.charged, ledger.reserved),
        (0, 0, 0)
    );
    assert!(disk.stop.is_none());
}

#[test]
fn a_silent_writer_delays_the_first_look_until_it_is_heard_again() {
    let root = Directory::new();
    let c = watched(&root);
    prepared(&root, &c, 0);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    let peer = asks(&actor, vec![command(&c, 7, 1, b"again", 7)]);
    let begun = Arc::new(AtomicBool::new(false));
    let human = human_for(reviewer.clone(), 7);
    let mut heard = false;
    let time = when_it_waits(&root, &begun, || {
        // Nobody is asked on evidence that is too old, and nothing goes out.
        assert!(!reviewer.socket(7).exists());
        nothing_out(&store, &delivery);
        sign_of_life(&root.0);
        heard = true;
    });
    let time = silent_once_taken_in(&root, &c, &begun, time);
    serve_with(c, &actor, &reviewer, &[7], time).unwrap();
    assert!(heard);
    let responses = peer.join().unwrap();
    assert!(executed(&responses[0]), "{responses:?}");
    human.join().unwrap();
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.charged), (1, 7));
    assert!(disk.stop.is_none());
}

#[test]
fn a_request_made_during_the_silence_is_not_taken_in_and_can_be_made_again() {
    let root = Directory::new();
    let c = watched(&root);
    prepared(&root, &c, 0);
    grow_old(&root.0.join("evidence.json"));
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    let (wish, again) = (
        command(&c, 7, 1, b"again", 7),
        command(&c, 7, 1, b"again", 7),
    );
    let (client, folder, history) = (actor.clone(), root.0.clone(), store.clone());
    let (asked, rules) = (reviewer.socket(7), delivery.clone());
    let peer = std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let (stream, response) = exchange(connect(&client), wish, &mut budget);
        // The AI hears that nobody can answer now, and not why.
        assert_eq!(response.result, Err(WireError::Unavailable));
        assert!(!taken_in(&history, &rules) && !asked.exists());
        sign_of_life(&folder);
        finish(stream, again, &mut budget).1
    });
    let human = human_for(reviewer.clone(), 7);
    serve_with(c, &actor, &reviewer, &[7], || ElapsedTick(1000)).unwrap();
    let response = peer.join().unwrap();
    assert!(executed(&response), "{response:?}");
    human.join().unwrap();
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.charged), (1, 7));
    assert!(disk.stop.is_none());
}

#[test]
fn a_writer_that_was_silent_while_the_person_decided_costs_the_votes_and_not_the_run() {
    let root = Directory::new();
    let c = watched(&root);
    let folder = prepared(&root, &c, 0);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    let peer = asks(&actor, vec![command(&c, 7, 1, b"again", 7)]);
    let moment = Moment::SilentBeforeAnswering;
    let answered = Arc::new(AtomicBool::new(false));
    let human = person(reviewer.clone(), folder, moment, 2, Arc::clone(&answered));
    let mut heard = false;
    let time = when_it_waits(&root, &answered, || {
        nothing_out(&store, &delivery);
        sign_of_life(&root.0);
        heard = true;
    });
    serve_with(c, &actor, &reviewer, &[7], time).unwrap();
    assert!(heard);
    let responses = peer.join().unwrap();
    assert!(executed(&responses[0]), "{responses:?}");
    human.join().unwrap();
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.charged), (1, 7));
    assert!(disk.stop.is_none());
}

#[test]
fn waiting_for_a_silent_writer_leaves_nothing_in_the_history_and_hears_a_stop() {
    let root = Directory::new();
    let c = watched(&root);
    prepared(&root, &c, 0);
    let (store, delivery) = (c.store.clone(), c.profile.clone());
    let (actor, reviewer) = profiles(&root, &c);
    let wish = command(&c, 7, 1, b"again", 7);
    let begun = Arc::new(AtomicBool::new(false));
    let waits = Arc::new(AtomicBool::new(false));
    let (client, stop) = (actor.clone(), reviewer.clone());
    let waiting = Arc::clone(&waits);
    let peer = std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let (stream, response) = exchange(connect(&client), wish, &mut budget);
        assert!(matches!(response.result, Ok(Knowledge::Pending { .. })));
        let started = Instant::now();
        while !waiting.load(Ordering::SeqCst) {
            assert!(started.elapsed() < Duration::from_secs(10), "never waited");
            pause(1);
        }
        assert!(stop_client(&stop, 7).acknowledged());
        drop(stream);
    });
    let time = when_it_waits(&root, &begun, || waits.store(true, Ordering::SeqCst));
    let time = silent_once_taken_in(&root, &c, &begun, time);
    serve_with(c, &actor, &reviewer, &[7], time).unwrap();
    peer.join().unwrap();
    let disk = FileOversight::read_publication(&store, &delivery).unwrap();
    assert_eq!((disk.executions, disk.control.ledger.charged), (0, 0));
    assert_eq!(disk.control.ledger.reserved, 0);
    assert_eq!(disk.stop.unwrap().request().operation, 7);
}
