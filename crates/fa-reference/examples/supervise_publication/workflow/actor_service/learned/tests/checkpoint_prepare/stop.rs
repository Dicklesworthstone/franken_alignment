//! A person can stop the preparation of a saved prompt at any moment.
use super::*;
use crate::workflow::control::socket_path;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::peer::{
    PeerCredentials, PeerPolicy, VerifiedReviewerSocket,
    control::{StopClientProgress, StopControlReceipt},
};
use std::{
    thread,
    time::{Duration, Instant},
};

struct Run {
    result: Result<(), String>,
    report: Vec<u8>,
    /// What the person was told. Nothing if the program was already done.
    receipt: Option<StopControlReceipt>,
    /// How often the program read its clock, and at which reading the socket was there.
    clock_reads: usize,
    first_open: usize,
}

/// Prepare with a Stop channel. The person connects at the given reading of the clock.
fn prepare_with(root: &Root, case: &Case, connect_at: Option<usize>) -> Run {
    let (profile, peers) = super::super::functional_creation::peers_file(root, &case.config);
    let mut args = case.args();
    args.extend(["--stop-profile".into(), profile.display().to_string()]);
    let socket = socket_path(&peers, 1);
    let mut person = None;
    let (mut clock_reads, mut first_open) = (0, None);
    let mut report = Vec::new();
    let result = prepare::command(
        &args,
        None,
        || {
            let read = clock_reads;
            clock_reads += 1;
            if socket.exists() {
                first_open.get_or_insert(read);
            }
            if connect_at == Some(read) {
                // Connected before this reading ends, so no scheduling decides the order.
                let stream = crate::test_directory::connect(&socket);
                let id = PeerCredentials::observe(&stream).unwrap();
                let policy = PeerPolicy::new(id.uid(), id.gid(), Some(id.pid())).unwrap();
                let mut client = VerifiedReviewerSocket::verify(stream, policy)
                    .unwrap()
                    .into_stop_client(peers.expected, 1)
                    .unwrap();
                person = Some(thread::spawn(move || {
                    let started = Instant::now();
                    loop {
                        assert!(started.elapsed() < Duration::from_secs(15), "Stop stalled");
                        match client.step() {
                            Ok(StopClientProgress::NeedsDecision) => client.request_stop().unwrap(),
                            Ok(StopClientProgress::Complete) => return client.receipt(),
                            Ok(_) => thread::sleep(Duration::from_millis(1)),
                            // The program ended without an answer.
                            Err(_) => return None,
                        }
                    }
                }));
            }
            ElapsedTick(1000)
        },
        &mut report,
    );
    assert_eq!(person.is_some(), connect_at.is_some());
    assert_eq!(fs::read_dir(root.0.join("peers")).unwrap().count(), 0);
    Run {
        result,
        report,
        receipt: person.and_then(|person| person.join().unwrap()),
        clock_reads,
        first_open: first_open.expect("the Stop socket never opened"),
    }
}

#[test]
fn an_offered_stop_that_nobody_uses_changes_nothing() {
    let (plain, offered) = (Root::new(), Root::new());
    let expected = Case::new(&plain, false).prepare();
    let case = Case::new(&offered, false);
    let run = prepare_with(&offered, &case, None);
    run.result.unwrap();
    assert_eq!(report(&run.report), expected);
    quiet(&case.view().publication);
}

#[test]
fn a_person_can_stop_the_preparation_and_is_never_told_something_untrue() {
    let root = Root::new();
    let whole = prepare_with(&root, &Case::new(&root, false), None);
    whole.result.unwrap();
    let last = whole.clock_reads - 1;
    let step = ((last - whole.first_open) / 6).max(1);
    let moments = (whole.first_open..last).step_by(step).chain([last]);
    let mut stopped = Vec::new();
    for moment in moments {
        let root = Root::new();
        let case = Case::new(&root, false);
        let run = prepare_with(&root, &case, Some(moment));
        let view = case.view();
        assert_eq!(view.publication.executions, 0);
        assert_eq!(view.consistency.consistency.evidence.samples(), 0);
        stopped.push(run.receipt.is_some());
        let Some(receipt) = run.receipt else {
            // The prompt was already saved. The program ends, and claims no Stop.
            run.result.unwrap();
            report(&run.report);
            quiet(&view.publication);
            continue;
        };
        assert!(receipt.acknowledged() && receipt.drained(), "{moment}");
        let error = run.result.unwrap_err();
        assert!(error.contains("no checkpoint was captured"), "{error}");
        assert!(run.report.is_empty());
        let recorded = view.publication.stop.as_ref().unwrap();
        assert_eq!(recorded.request().operation, 1);
        // The history of the stopped run is kept. Nothing in it can be continued from.
        let mut loaded = case.reader();
        loaded.recovery_anchor = Some(custody::load(&case.anchor).unwrap());
        let (host, _, _, _) = recovery::open_selected(&case.config, &loaded).unwrap();
        assert!(host.learned_stream_checkpoint(71).is_err());
        let numerical = host.learned_generation_inspection().unwrap().numerical;
        assert_eq!(numerical.sampled_draws, 0);
        assert_eq!(numerical.cumulative_work.sampling_attempts, 0);
    }
    // From the opening of the socket on, and no longer once the prompt is saved.
    assert!(stopped[0] && stopped[1], "{stopped:?}");
    assert_eq!(stopped.last(), Some(&false), "{stopped:?}");
    assert!(
        stopped.windows(2).all(|pair| pair[0] >= pair[1]),
        "{stopped:?}"
    );
}

#[test]
fn a_stop_profile_for_somebody_elses_run_is_refused_before_anything_is_created() {
    let root = Root::new();
    let case = Case::new(&root, false);
    let (profile, _) = super::super::functional_creation::peers_file(&root, &case.config);
    let original = fs::read_to_string(&profile).unwrap();
    let mut args = case.args();
    args.extend(["--stop-profile".into(), profile.display().to_string()]);
    let refused = |args: &[String]| {
        let mut output = Vec::new();
        let result = prepare::command(args, None, || panic!("clock read"), &mut output);
        assert!(result.is_err() && output.is_empty() && !case.config.store.exists());
    };
    let reviewer = case.config.profile.human.reviewer_id;
    let other = original.replace(
        &format!("\"reviewer_id\":{reviewer}"),
        &format!("\"reviewer_id\":{}", reviewer + 1),
    );
    assert_ne!(other, original);
    fs::write(&profile, other).unwrap();
    refused(&args);
    fs::write(&profile, original).unwrap();
    // One entrance, not two, and none without its profile.
    refused(&[&args[..], &args[args.len() - 2..]].concat());
    refused(&args[..args.len() - 1]);
    prepare::command(&args, None, || ElapsedTick(1000), &mut Vec::new()).unwrap();
}
