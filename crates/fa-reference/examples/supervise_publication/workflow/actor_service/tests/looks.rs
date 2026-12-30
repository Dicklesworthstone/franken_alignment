//! The world changes while a request is judged: the judges look again, and nothing that
//! was said about the old world counts. Real files, processes and sockets; the judges
//! and the person are synthetic.
use super::sequential::{command, executed, finish, human_for};
use super::*;
use crate::tests::{CHANGES_ENV, REFUSES_ENV, change_the_world};
use crate::workflow::LOOKS;
use crate::workflow::actor_service::series::{self, Options};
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
}

fn prepared(root: &Directory, c: &Config, changes: u64) -> PathBuf {
    evidence(root, c);
    let folder = root.0.join("next");
    fs::create_dir(&folder).unwrap();
    for generation in 2..2 + changes {
        let file = folder.join(format!("{generation:03}.json"));
        fs::write(file, picture(c, generation).encode()).unwrap();
    }
    folder
}
fn left(folder: &Path) -> usize {
    fs::read_dir(folder).unwrap().count()
}

/// The judge alpha changes the world before each of its answers, and may say no.
fn alpha(root: &Directory, c: &mut Config, folder: &Path, refuses: bool) {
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
                            Some(_) => change_the_world(&folder),
                            None => {}
                        }
                        client.respond(ReviewDecision::Approve).unwrap();
                    }
                    Ok(ReviewClientProgress::Complete) => {
                        taken += 1;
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
        || ElapsedTick(1000),
    )
}
fn asks(actor: &Profile, commands: Vec<Command>) -> JoinHandle<Vec<WireResponse>> {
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
fn cancelled(response: &WireResponse) -> bool {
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
        let human = person(reviewer.clone(), folder.clone(), moment, approvals);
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
