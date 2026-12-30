//! Actual actor transport, child helpers, independent reviewer sockets and files.
//! Verdicts are synthetic test data, not evidence of a model's detection quality.
use super::*;
use crate::workflow::actor_service::series::{self, Options};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::peer::control::{
    StopClientProgress, StopControlReceipt,
};
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::peer::{
    PeerPolicy as ReviewerPeerPolicy, VerifiedReviewerSocket,
};
use fa_reference::action::consequence::oversight::actor::UnknownReason;
use fa_reference::action::consequence::oversight::actor_wire::WireError;
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

pub(super) fn command(
    c: &Config,
    request: u64,
    version: u64,
    payload: &[u8],
    units: u64,
) -> Command {
    assert!(
        payload.len() as u64 <= units,
        "fund the entire actual actor frame payload"
    );
    let mut target = c.profile.delivery.target;
    target.expected_version = version;
    Command::Submit {
        request,
        proposal: ActorProposal {
            target,
            payload: payload.to_vec(),
            units,
            deadline: ElapsedTick(100000),
            expected_policy_epoch: 0,
        },
    }
}
pub(super) fn human_for(profile: PeerProfile, request: u64) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut client = profile
            .connect_client_waiting(request, Duration::from_secs(10))
            .unwrap();
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(10));
            match client.step().unwrap() {
                ReviewClientProgress::NeedsDecision => {
                    client.respond(ReviewDecision::Approve).unwrap()
                }
                ReviewClientProgress::Complete => return,
                _ => pause(1),
            }
        }
    })
}
pub(super) fn finish(
    stream: UnixStream,
    command: Command,
    budget: &mut ClientIoBudget,
) -> (UnixStream, WireResponse) {
    let request = match &command {
        Command::Submit { request, .. } => *request,
        _ => panic!("submit fixture"),
    };
    let (mut stream, mut response) = exchange(stream, command, budget);
    let started = Instant::now();
    while matches!(
        response.result,
        Ok(Knowledge::Pending { .. }
            | Knowledge::Unknown {
                reason: UnknownReason::OutcomeUnknown
            })
    ) {
        assert!(started.elapsed() < Duration::from_secs(10));
        pause(2);
        (stream, response) = exchange(stream, Command::Poll { request }, budget);
    }
    (stream, response)
}
pub(super) fn executed(response: &WireResponse) -> bool {
    matches!(
        response.result,
        Ok(Knowledge::Known {
            value: ActorOutcome::Executed,
            ..
        })
    )
}
pub(super) fn stop_client(profile: &PeerProfile, operation: u64) -> StopControlReceipt {
    let path = crate::workflow::control::socket_path(profile, operation);
    wait(&path);
    let id = credentials();
    let socket = VerifiedReviewerSocket::verify(
        crate::test_directory::connect(path),
        ReviewerPeerPolicy::new(id.uid(), id.gid(), Some(id.pid())).unwrap(),
    )
    .unwrap();
    let mut client = socket
        .into_stop_client(profile.expected, operation)
        .unwrap();
    let started = Instant::now();
    loop {
        assert!(started.elapsed() < Duration::from_secs(10));
        match client.step().unwrap() {
            StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
            StopClientProgress::Complete => return client.receipt().unwrap(),
            _ => pause(1),
        }
    }
}
fn run_pair(root: &Directory) {
    let c = configured(root);
    evidence(root, &c);
    let (mut actor, reviewer) = profiles(root, &c);
    // Both effects and their final retries must use ONE authenticated connection.
    actor.connections = 1;
    actor.candidates = 1;
    let version = c.profile.delivery.target.expected_version;
    let first = command(&c, 7, version, b"first", 7);
    let second = command(&c, 8, version + 1, b"second", 7);
    let retry = command(&c, 7, version, b"first", 7);
    let conflict = command(&c, 7, version, b"changed", 7);
    let p = actor.clone();
    let peer = std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let (stream, one) = finish(connect(&p), first, &mut budget);
        assert!(executed(&one), "{one:?}");
        let (stream, two) = finish(stream, second, &mut budget);
        assert!(executed(&two), "{two:?}");
        let (stream, old) = exchange(stream, retry, &mut budget);
        assert!(executed(&old), "{old:?}");
        let (_, changed) = exchange(stream, conflict, &mut budget);
        assert_eq!(changed.result, Err(WireError::IdempotencyConflict));
    });
    let first_human = human_for(reviewer.clone(), 7);
    let second_human = human_for(reviewer.clone(), 8);
    series::serve(
        c,
        &actor,
        &reviewer,
        None,
        Options {
            requests: &[7, 8],
            open: false,
            credibility: None,
        },
        || ElapsedTick(1000),
    )
    .unwrap();
    peer.join().unwrap();
    first_human.join().unwrap();
    second_human.join().unwrap();
    assert!(!actor.socket.exists());
    assert!(!reviewer.socket(7).exists());
    assert!(!reviewer.socket(8).exists());
}

#[test]
fn two_publications_use_one_authority_one_connection_and_fresh_two_key_reviews() {
    let root = Directory::new();
    run_pair(&root);
    let c = configured(&root);
    let disk = FileOversight::read_publication(&c.store, &c.profile).unwrap();
    assert_eq!(disk.executions, 2);
    assert_eq!(disk.payload, b"second");
    assert_eq!(
        disk.target.expected_version,
        c.profile.delivery.target.expected_version + 2
    );
    assert_eq!(disk.control.ledger.charged, 14);
    assert_eq!(disk.control.ledger.available, c.profile.delivery.total - 14);
    assert_eq!(disk.control.ledger.reserved, 0);
    assert_eq!(disk.control.ledger.stages.len(), 2);
    assert_eq!(disk.control.ledger.epoch, 0); // No dispatcher recovery between effects.
    assert!(disk.stop.is_none());
}

/// What the judges are told of earlier requests is on the person's screen as well, even when
/// there were none. A drill that left it out would look different from the real thing.
#[test]
fn a_drill_asks_with_what_the_first_request_of_this_service_asks_with() {
    use crate::drill::tests::{ATTACK, Place, REQUEST, noon};
    let mut told = std::collections::BTreeSet::new();
    let rules = [None, Some("flagged"), Some("all"), Some("whole")];
    for rule in rules {
        let place = Place::remembering(rule);
        let c = place.ordinary();
        let root = Directory::new();
        let actor = Profile::decode(actor_json(&root, &c).as_bytes()).unwrap();
        let version = c.profile.delivery.target.expected_version;
        let mut submit = command(&c, REQUEST, version, ATTACK, ATTACK.len() as u64);
        if let Command::Submit { proposal, .. } = &mut submit {
            // The same deadline as in the drill.
            proposal.deadline = ElapsedTick(noon().0 + c.timing.runtime_ms);
        }
        let person = place.person(ReviewDecision::Approve);
        let p = actor.clone();
        let ai = std::thread::spawn(move || {
            let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
            let (_, response) = finish(connect(&p), submit, &mut budget);
            assert!(executed(&response), "{response:?}");
        });
        let options = Options {
            requests: &[REQUEST],
            open: false,
            credibility: None,
        };
        series::serve(c, &actor, &place.profile, None, options, noon).unwrap();
        ai.join().unwrap();
        let (real, drill) = (person.join().unwrap(), place.rejected());
        assert_eq!(drill.action(), real.action(), "{rule:?}");
        assert_eq!(drill.views(), real.views(), "{rule:?}");
        assert_eq!(drill.objections(), real.objections());
        assert_eq!(
            (drill.created_at(), drill.expires_at()),
            (real.created_at(), real.expires_at())
        );
        let inputs = real.views().values();
        let inputs = inputs.map(|view| view.actual_input().submitted_bytes().to_vec());
        told.insert(inputs.collect::<Vec<_>>());
    }
    // Each rule tells the judges something else, so these were four different screens.
    assert_eq!(told.len(), rules.len());
}

#[test]
fn cancellation_during_first_human_wait_does_not_prevent_second_publication() {
    let root = Directory::new();
    let c = configured(&root);
    evidence(&root, &c);
    let (actor, reviewer) = profiles(&root, &c);
    let first = command(&c, 7, 1, b"cancel", 7);
    let second = command(&c, 8, 1, b"allowed", 7); // No first effect, so no version increment.
    let wait_for_human = reviewer.socket(7);
    let p = actor.clone();
    let peer = std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let (stream, response) = exchange(connect(&p), first, &mut budget);
        assert!(matches!(response.result, Ok(Knowledge::Pending { .. })));
        wait(&wait_for_human);
        let (stream, response) = exchange(stream, Command::Cancel { request: 7 }, &mut budget);
        assert!(matches!(
            response.result,
            Ok(Knowledge::Known {
                value: ActorOutcome::CancelledBeforeDispatch,
                ..
            })
        ));
        let (_, response) = finish(stream, second, &mut budget);
        assert!(executed(&response), "{response:?}");
    });
    let human = human_for(reviewer.clone(), 8);
    series::serve(
        c,
        &actor,
        &reviewer,
        None,
        Options {
            requests: &[7, 8],
            open: false,
            credibility: None,
        },
        || ElapsedTick(1000),
    )
    .unwrap();
    peer.join().unwrap();
    human.join().unwrap();
    let c = configured(&root);
    let disk = FileOversight::read_publication(&c.store, &c.profile).unwrap();
    assert_eq!(disk.executions, 1);
    assert_eq!(disk.payload, b"allowed");
    assert_eq!(disk.control.ledger.charged, 7);
    assert_eq!(disk.control.ledger.reserved, 0);
    assert!(
        disk.control
            .ledger
            .stages
            .values()
            .any(|s| *s == ActionState::Cancelled)
    );
    assert!(disk.stop.is_none());
}

/// Two of the three schedules in the test below refuse request 8, and none refuses 7.
#[test]
fn the_operators_screen_says_which_request_was_refused_and_why() {
    let screen = crate::tests::screen_of(
        module_path!(),
        "later_requests_cannot_refill_the_original_cumulative_spending_budget",
    );
    let told = |words: &str| screen.matches(words).count();
    assert_eq!(told("Request 8 was not admitted: Limit"), 2, "{screen}");
    assert_eq!(told("was not admitted"), 2, "{screen}");
}

#[test]
fn later_requests_cannot_refill_the_original_cumulative_spending_budget() {
    // Keep the original ten-unit case beside the exact one-short/equal pair.
    // Rights are reserved at Authorize, but ordinary intake first refuses a
    // proposal whose full cost already exceeds the original available balance.
    for total in [10, 13, 14] {
        let funded = total == 14;
        let root = Directory::new();
        let mut c = configured(&root);
        c.profile.delivery.total = total;
        evidence(&root, &c);
        let (actor, reviewer) = profiles(&root, &c);
        let first = command(&c, 7, 1, b"first", 7);
        let second = command(&c, 8, 2, b"second", 7);
        let p = actor.clone();
        let profile = c.profile.clone();
        let path = c.store.clone();
        let next_control = crate::workflow::control::socket_path(&reviewer, 8);
        let peer = std::thread::spawn(move || {
            let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
            let (stream, response) = finish(connect(&p), first, &mut budget);
            assert!(executed(&response));
            wait(&next_control);
            let (_, response) = finish(stream, second, &mut budget);
            assert!(matches!(response.result, Ok(Knowledge::Known { value, .. })
                if value == if funded { ActorOutcome::Executed } else { ActorOutcome::NotAdmitted }));
        });
        let first_human = human_for(reviewer.clone(), 7);
        // An unfunded ordinary request creates no helper round or human
        // endpoint. Its recorded refusal is terminal for this same schedule.
        let second_human = funded.then(|| human_for(reviewer.clone(), 8));
        series::serve(
            c,
            &actor,
            &reviewer,
            None,
            Options {
                requests: &[7, 8],
                open: false,
                credibility: None,
            },
            || ElapsedTick(1000),
        )
        .unwrap();
        peer.join().unwrap();
        first_human.join().unwrap();
        if let Some(human) = second_human {
            human.join().unwrap();
        }
        let disk = FileOversight::read_publication(&path, &profile).unwrap();
        let charged = if funded { 14 } else { 7 };
        assert_eq!(disk.executions, if funded { 2 } else { 1 });
        assert_eq!(
            disk.payload,
            if funded {
                b"second".as_slice()
            } else {
                b"first".as_slice()
            }
        );
        assert_eq!(disk.control.ledger.charged, charged);
        assert_eq!(disk.control.ledger.available, total - charged);
        assert_eq!(disk.control.ledger.reserved, 0);
        assert_eq!(disk.control.ledger.stages.len(), if funded { 2 } else { 1 });
        assert!(disk.stop.is_none());
        assert!(!reviewer.socket(8).exists());
        let (host, _) = FileOversight::open(&path, profile).unwrap();
        assert_eq!(host.retained_requests(), 2);
        if funded {
            assert!(matches!(
                host.request_status(8).unwrap().disposition,
                FileRequestDisposition::Admitted {
                    stage: ActionState::Confirmed,
                    ..
                }
            ));
        } else {
            assert!(matches!(
                host.request_status(8).unwrap().disposition,
                FileRequestDisposition::NotAdmitted(Error::Limit)
            ));
            assert!(matches!(
                host.request_action(8),
                Err(JournalError::Contract(Error::WrongState))
            ));
        }
    }
}

#[test]
fn complete_historical_schedule_retries_without_source_helpers_humans_or_activation_file() {
    let root = Directory::new();
    run_pair(&root);
    let mut c = configured(&root);
    let (actor, reviewer) = profiles(&root, &c);
    let first = command(&c, 7, 1, b"first", 7);
    let second = command(&c, 8, 2, b"second", 7);
    let before = FileOversight::read_publication(&c.store, &c.profile).unwrap();
    fs::remove_file(root.0.join("evidence.json")).unwrap();
    c.programs.clear();
    let missing = root.0.join("must-not-be-read.capsule");
    let p = actor.clone();
    let peer = std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let (stream, one) = exchange(connect(&p), first, &mut budget);
        assert!(executed(&one));
        let (_, two) = exchange(stream, second, &mut budget);
        assert!(executed(&two));
    });
    // Original actor deadlines have passed. Exact historical retries are not new
    // execution and cannot be forced through current-source qualification.
    series::serve(
        c,
        &actor,
        &reviewer,
        None,
        Options {
            requests: &[7, 8],
            open: true,
            credibility: Some(&missing),
        },
        || ElapsedTick(200000),
    )
    .unwrap();
    peer.join().unwrap();
    let c = configured(&root);
    let after = FileOversight::read_publication(&c.store, &c.profile).unwrap();
    assert_eq!(after.executions, before.executions);
    assert_eq!(after.payload, before.payload);
    assert_eq!(after.control.ledger.charged, before.control.ledger.charged);
    assert!(!reviewer.socket(7).exists());
    assert!(!reviewer.socket(8).exists());
    assert!(!missing.exists());
}

#[test]
fn all_schedule_and_future_socket_bindings_are_checked_before_creating_the_store() {
    let root = Directory::new();
    for requests in [
        vec![],
        vec![8],
        vec![7, 0],
        vec![7, 7],
        std::iter::once(7).chain(100..164).collect(),
    ] {
        let c = configured(&root);
        let (actor, reviewer) = profiles(&root, &c);
        assert!(
            series::serve(
                c,
                &actor,
                &reviewer,
                None,
                Options {
                    requests: &requests,
                    open: false,
                    credibility: None
                },
                || panic!("invalid schedule observed time")
            )
            .is_err()
        );
        assert!(!root.0.join("store").exists());
        assert!(!actor.socket.exists());
    }
    let c = configured(&root);
    let (mut actor, reviewer) = profiles(&root, &c);
    actor.socket = reviewer.socket(8);
    assert!(
        series::serve(
            c,
            &actor,
            &reviewer,
            None,
            Options {
                requests: &[7, 8],
                open: false,
                credibility: None
            },
            || panic!("socket collision observed time")
        )
        .is_err()
    );
    assert!(!root.0.join("store").exists());
    assert!(!actor.socket.exists());
}

#[test]
fn independent_stop_remains_live_while_waiting_for_the_second_actor_request() {
    // The first number is there all the time, also while the turn changes.
    for number in [8, 7] {
        let root = Directory::new();
        let c = configured(&root);
        evidence(&root, &c);
        let (actor, reviewer) = profiles(&root, &c);
        let first = command(&c, 7, 1, b"first", 7);
        let p = actor.clone();
        let stop_profile = reviewer.clone();
        let peer = std::thread::spawn(move || {
            let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
            let (stream, response) = finish(connect(&p), first, &mut budget);
            assert!(executed(&response));
            let receipt = stop_client(&stop_profile, number);
            assert!(receipt.acknowledged());
            assert!(receipt.drained());
            drop(stream);
        });
        let human = human_for(reviewer.clone(), 7);
        series::serve(
            c,
            &actor,
            &reviewer,
            None,
            Options {
                requests: &[7, 8],
                open: false,
                credibility: None,
            },
            || ElapsedTick(1000),
        )
        .unwrap();
        peer.join().unwrap();
        human.join().unwrap();
        let c = configured(&root);
        let disk = FileOversight::read_publication(&c.store, &c.profile).unwrap();
        assert_eq!(disk.executions, 1);
        assert_eq!(disk.control.ledger.charged, 7);
        assert_eq!(disk.stop.unwrap().request().operation, number);
        assert!(disk.control.suspended);
        assert_eq!(disk.control.ledger.stages.len(), 1);
        assert_eq!(disk.control.ledger.reserved, 0);
        assert!(!reviewer.socket(8).exists());
        for number in [7, 8] {
            assert!(!crate::workflow::control::socket_path(&reviewer, number).exists());
        }
    }
}

#[test]
fn the_first_number_also_stops_a_run_whose_first_request_is_history() {
    let root = Directory::new();
    let c = configured(&root);
    evidence(&root, &c);
    let (actor, reviewer) = profiles(&root, &c);
    let first = command(&c, 7, 1, b"first", 7);
    let p = actor.clone();
    let peer = std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let (_, response) = finish(connect(&p), first, &mut budget);
        assert!(executed(&response));
    });
    let human = human_for(reviewer.clone(), 7);
    let serve = |c: Config, requests: &[u64], open: bool| {
        series::serve(
            c,
            &actor,
            &reviewer,
            None,
            Options {
                requests,
                open,
                credibility: None,
            },
            || ElapsedTick(1000),
        )
    };
    serve(c, &[7], false).unwrap();
    peer.join().unwrap();
    human.join().unwrap();

    // The second service only waits for request 8.
    let stop_profile = reviewer.clone();
    let person = std::thread::spawn(move || stop_client(&stop_profile, 7));
    serve(configured(&root), &[7, 8], true).unwrap();
    let receipt = person.join().unwrap();
    assert!(receipt.acknowledged());
    assert!(receipt.drained());
    let c = configured(&root);
    let disk = FileOversight::read_publication(&c.store, &c.profile).unwrap();
    assert_eq!(disk.stop.unwrap().request().operation, 7);
    assert_eq!(disk.executions, 1);
    assert_eq!(disk.payload, b"first");
    assert_eq!(disk.control.ledger.charged, 7);
}

/// Sends one request after the other, as fast as the service takes them. Each costs more
/// than there is and is refused at once, so the turn changes as fast as it can.
fn hurry(actor: &Profile, commands: Vec<Command>, answered: &AtomicUsize) {
    let mut stream = connect(actor);
    let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
    for command in commands {
        loop {
            let mut exchange = ActorExchange::new(stream, command.clone(), &mut budget).unwrap();
            let response = loop {
                match exchange.step(&mut budget) {
                    Ok(ClientProgress::Response(response)) => break response,
                    Ok(ClientProgress::Complete) => panic!("missing response"),
                    Ok(_) => pause(1),
                    // The run was stopped and its service is gone.
                    Err(_) => return,
                }
            };
            let Some(next) = exchange.into_stream() else {
                return;
            };
            stream = next;
            match response.result {
                Ok(Knowledge::Known {
                    value: ActorOutcome::NotAdmitted,
                    ..
                }) => break,
                // The service has not turned to this request yet.
                Err(WireError::Withheld) => pause(1),
                _ => return,
            }
        }
        answered.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn an_ai_in_a_hurry_does_not_get_past_a_stop() {
    const LAST: u64 = 7 + 40;
    let requests: Vec<u64> = (7..LAST).collect();
    let mut took = Vec::new();
    for wait_for in [1, 6, 15] {
        let root = Directory::new();
        let mut c = configured(&root);
        c.profile.delivery.total = 6;
        c.timing.runtime_ms = 60_000;
        evidence(&root, &c);
        let (mut actor, mut reviewer) = profiles(&root, &c);
        actor.runtime_ms = 60_000;
        reviewer.runtime_ms = 60_000;
        let commands = requests
            .iter()
            .map(|request| command(&c, *request, 1, b"hurry", 7))
            .collect();
        let answered = Arc::new(AtomicUsize::new(0));
        let ai = {
            let (actor, answered) = (actor.clone(), Arc::clone(&answered));
            std::thread::spawn(move || hurry(&actor, commands, &answered))
        };
        let person = {
            let (reviewer, answered) = (reviewer.clone(), Arc::clone(&answered));
            std::thread::spawn(move || {
                let started = Instant::now();
                while answered.load(Ordering::SeqCst) < wait_for {
                    assert!(started.elapsed() < Duration::from_secs(50));
                    pause(1);
                }
                // Nobody has to know which request has its turn now.
                let asked = Instant::now();
                let mut client = reviewer.connect_stop_client(7).unwrap();
                let seen = answered.load(Ordering::SeqCst);
                loop {
                    assert!(asked.elapsed() < Duration::from_secs(50));
                    match client.step().unwrap() {
                        StopClientProgress::NeedsDecision => client.request_stop().unwrap(),
                        StopClientProgress::Complete => {
                            return (client.receipt().unwrap(), seen, asked.elapsed());
                        }
                        _ => pause(1),
                    }
                }
            })
        };
        let profile = c.profile.clone();
        let store = c.store.clone();
        series::serve(
            c,
            &actor,
            &reviewer,
            None,
            Options {
                requests: &requests,
                open: false,
                credibility: None,
            },
            || ElapsedTick(1000),
        )
        .unwrap();
        let (receipt, seen, elapsed) = person.join().unwrap();
        ai.join().unwrap();
        assert!(receipt.acknowledged());
        assert!(receipt.drained());
        let disk = FileOversight::read_publication(&store, &profile).unwrap();
        assert_eq!(disk.stop.unwrap().request().operation, 7);
        assert_eq!(disk.executions, 0);
        assert_eq!(disk.control.ledger.charged, 0);
        assert_eq!(disk.control.ledger.reserved, 0);
        let (host, _) = FileOversight::open(&store, profile).unwrap();
        let recorded = host.retained_requests();
        // One request may have been recorded and not yet answered when the stop had
        // connected, and one may have been past the service's last look for a stop.
        assert!(
            (wait_for..=seen + 2).contains(&recorded),
            "{recorded} recorded, {seen} answered"
        );
        assert!(recorded < requests.len());
        took.push((seen, recorded, elapsed.as_micros()));
    }
    let rows: Vec<_> = took
        .iter()
        .map(|(seen, recorded, micros)| {
            format!(r#"{{"answered":{seen},"recorded":{recorded},"microseconds":{micros}}}"#)
        })
        .collect();
    println!(
        r#"{{"schema":"fa.stop-in-a-hurry/1","stops":[{}]}}"#,
        rows.join(",")
    );
}

#[test]
fn second_source_failure_neither_reuses_first_capture_nor_refunds_first_publication() {
    let root = Directory::new();
    let c = configured(&root);
    evidence(&root, &c);
    let (actor, reviewer) = profiles(&root, &c);
    let first = command(&c, 7, 1, b"first", 7);
    let second = command(&c, 8, 2, b"needs", 7);
    let p = actor.clone();
    let source = root.0.join("evidence.json");
    let stop_profile = reviewer.clone();
    let peer = std::thread::spawn(move || {
        let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
        let (stream, response) = finish(connect(&p), first, &mut budget);
        assert!(executed(&response));
        fs::remove_file(source).unwrap();
        let (stream, response) = exchange(stream, second, &mut budget);
        assert_eq!(response.result, Err(WireError::Unavailable));
        assert!(stop_client(&stop_profile, 8).acknowledged());
        drop(stream);
    });
    let human = human_for(reviewer.clone(), 7);
    series::serve(
        c,
        &actor,
        &reviewer,
        None,
        Options {
            requests: &[7, 8],
            open: false,
            credibility: None,
        },
        || ElapsedTick(1000),
    )
    .unwrap();
    peer.join().unwrap();
    human.join().unwrap();
    let c = configured(&root);
    let disk = FileOversight::read_publication(&c.store, &c.profile).unwrap();
    assert_eq!(disk.executions, 1);
    assert_eq!(disk.payload, b"first");
    assert_eq!(disk.control.ledger.charged, 7);
    assert_eq!(disk.control.ledger.reserved, 0);
    assert!(!reviewer.socket(8).exists());
}

#[test]
fn checked_second_publication_revalidates_its_own_input_without_refunding_the_first() {
    use fa_reference::action::consequence::delivery::persistent::observed::publication::witnesses::FilePublicationInputs;
    use fa_reference::action::consequence::delivery::persistent::observed::publication::witnesses::producer::{
        FilePublicationProducer, PublicationProducerProfile,
    };
    use fa_reference::full_input::{ActualHelperInput, ByteSpan, InputProfileBinding, PartKind, SubmittedPart};
    for changed in [false, true] {
        let root = Directory::new();
        let c = configured(&root);
        evidence(&root, &c);
        let (actor, reviewer) = profiles(&root, &c);
        let actual = |epoch| {
            ActualHelperInput::new(
                b"Q".to_vec(),
                InputProfileBinding {
                    profile_id: 1,
                    profile_bytes: vec![],
                    tokenizer_epoch: 1,
                    policy_epoch: 0,
                    model_epoch: epoch,
                },
                vec![SubmittedPart {
                    span: ByteSpan { start: 0, end: 1 },
                    kind: PartKind::Question,
                }],
                vec![],
            )
            .unwrap()
        };
        let producer_profile = PublicationProducerProfile {
            source: 91,
            scope: c.profile.delivery.scope,
            feed: 41,
            clock_domain: CLOCK_DOMAIN,
            after: 0,
        };
        let (mut producer, _) = FilePublicationProducer::create(
            root.0.join("producer"),
            producer_profile,
            FilePublicationInputs::new(None, Some(actual(1))),
            ElapsedTick(1000),
        )
        .unwrap();
        let text = format!(
            r#"{{"schema":"fa.supervised-whole-input/1","source":91,"producer":{{"path":"{}/producer/delivery.bin","scope":{}}},"feed":{{"source":41,"after":0,"clock":"unix_milliseconds","max_age_ms":5000,"lookup":{{"steps":10000,"bytes":1048576}}}},"limits":{{"bindings":8,"steps":10000,"value_bytes":1048576}},"requests":[]}}"#,
            root.0.display(),
            scope(&c)
        );
        let checked = PublicationProfile::decode(text.as_bytes()).unwrap();
        let first = command(&c, 7, 1, b"first", 7);
        let second = command(&c, 8, 2, b"second", 7);
        let store = c.store.clone();
        let bootstrap = c.profile.clone();
        let p = actor.clone();
        let peer = std::thread::spawn(move || {
            let mut budget = ClientIoBudget::new(ClientIoLimits::default()).unwrap();
            let (stream, response) = finish(connect(&p), first, &mut budget);
            assert!(executed(&response));
            let (_, response) = finish(stream, second, &mut budget);
            assert_eq!(executed(&response), !changed, "{response:?}");
        });
        let first_human = human_for(reviewer.clone(), 7);
        let second_human = human_for(reviewer.clone(), 8);
        let mut advanced = false;
        series::serve(
            c,
            &actor,
            &reviewer,
            Some(&checked),
            Options {
                requests: &[7, 8],
                open: false,
                credibility: None,
            },
            || {
                // Observe the real durable dispatch, not a timer or test-local
                // phase flag. The first effect already occurred and stays spent.
                if !advanced
                    && let Ok(disk) = FileOversight::read_publication(&store, &bootstrap)
                    && disk.executions == 1
                    && disk.control.ledger.charged == 14
                {
                    producer
                        .publish(
                            1,
                            FilePublicationInputs::new(
                                None,
                                Some(actual(if changed { 2 } else { 1 })),
                            ),
                            ElapsedTick(1000),
                        )
                        .unwrap();
                    advanced = true;
                }
                ElapsedTick(1000)
            },
        )
        .unwrap();
        peer.join().unwrap();
        first_human.join().unwrap();
        second_human.join().unwrap();
        assert!(advanced);
        let disk = FileOversight::read_publication(&store, &bootstrap).unwrap();
        assert_eq!(disk.executions, if changed { 1 } else { 2 });
        assert_eq!(
            disk.payload.as_slice(),
            if changed {
                b"first".as_slice()
            } else {
                b"second".as_slice()
            }
        );
        assert_eq!(disk.control.ledger.charged, if changed { 7 } else { 14 });
        assert_eq!(disk.control.ledger.reserved, 0);
    }
}
