//! A review that ends after something else has moved the control sequence. A yes is out
//! of date then, a no is not. On the durable host, with its history read again.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::EndpointOutcome;
use fa_reference::action::consequence::delivery::persistent::observed::narrowing::FileAuthorityNarrowRequest;
use fa_reference::action::consequence::delivery::persistent::observed::*;
use fa_reference::action::consequence::oversight::{CommitteeInput, ObservedReceipt};
use fa_reference::action::{ActionState, ElapsedTick, FrozenAction};
use fa_reference::round::{Verdict, commitment};
use fixture::*;

const YES: [Verdict; 2] = [Verdict::Allow; 2];
/// One of two says no: the action is held.
const HELD: [Verdict; 2] = [Verdict::Allow, Verdict::Hold];
/// Both say no: the run is suspended.
const STOP: [Verdict; 2] = [Verdict::Hold; 2];

struct Scene {
    root: Directory,
    host: FileOversight,
    reviewer: FileHumanReviewer,
    action: FrozenAction,
    inputs: CommitteeInput,
}

impl Scene {
    /// One request. Every review of it has begun, and its votes are sealed, before the
    /// first one ends.
    fn new(reviews: &[(u64, [Verdict; 2])]) -> Self {
        let root = Directory::new();
        let (mut host, reviewer) = create(&root);
        let wanted = spec(&host, b"publish");
        let action = host
            .propose(host.revision(), 1, wanted, snapshot())
            .unwrap();
        let inputs = inputs(&action, b"complete source view");
        let seen = host.input_revision(1).unwrap();
        host.record_inputs(host.revision(), 1, seen, inputs.clone())
            .unwrap();
        for (round, _) in reviews {
            let window = window(&host);
            host.begin_review(host.revision(), 1, *round, ROOT, window, snapshot())
                .unwrap();
        }
        for (round, verdicts) in reviews {
            for (member, verdict) in MEMBERS.into_iter().zip(*verdicts) {
                let sealed = commitment(*round, member, &ROOT, verdict, &salt(member)).unwrap();
                host.commit_review(host.revision(), *round, member, sealed)
                    .unwrap();
            }
        }
        Self {
            root,
            host,
            reviewer,
            action,
            inputs,
        }
    }

    fn end(&mut self, round: u64, verdicts: [Verdict; 2]) -> Result<ObservedReceipt, Error> {
        let host = &mut self.host;
        host.open_reveals(host.revision(), round).unwrap();
        for (member, verdict) in MEMBERS.into_iter().zip(verdicts) {
            host.reveal_review(host.revision(), round, member, verdict, salt(member))
                .unwrap();
        }
        host.finish_review(host.revision(), round, Some(&self.inputs), snapshot())
            .unwrap()
    }

    fn ask_the_person(&mut self, request: u64) -> FileHumanRequest {
        let revision = self.host.revision();
        self.host
            .request_human_approval(revision, request, 1, &self.inputs, ElapsedTick(31))
            .unwrap()
    }
}

fn consequence(receipt: &ObservedReceipt) -> Consequence {
    receipt.policy.control.decision.consequence
}

/// Both keys have been given when the second review ends.
#[test]
fn a_no_that_ends_after_the_yes_takes_both_keys_back() {
    for late in [YES, HELD] {
        let mut scene = Scene::new(&[(101, YES), (102, late)]);
        let first = scene.end(101, YES).unwrap();
        assert_eq!(consequence(&first), Consequence::Continue);
        let host = &mut scene.host;
        let automatic = host
            .authorize(host.revision(), 1, &scene.inputs, snapshot())
            .unwrap();
        let request = scene.ask_the_person(1001);
        let revision = scene.host.revision();
        let human = scene
            .reviewer
            .approve(&mut scene.host, revision, &request)
            .unwrap();

        let second = scene.end(102, late);
        let state = scene.host.inspect();
        let sent = scene.host.dispatch(
            state.revision,
            &automatic,
            &human,
            &scene.action,
            &scene.inputs,
            snapshot(),
        );
        if late == YES {
            assert_eq!(second, Err(Error::Stale));
            assert_eq!(state.control.sequence, 1);
            sent.unwrap();
            let host = &mut scene.host;
            assert!(matches!(
                host.publish(host.revision(), 1).unwrap(),
                EndpointOutcome::Executed { .. }
            ));
            continue;
        }
        let held = second.unwrap();
        assert_eq!(consequence(&held), Consequence::HoldEffect);
        assert_eq!(held.policy.control.sequence, 2);
        assert_eq!(state.control.decisions[&1], Consequence::HoldEffect);
        assert_eq!(state.control.ledger.stages[&1], ActionState::Authorized);
        sent.unwrap_err();
        assert_eq!(scene.host.inspect().executions, 0);

        // The history says the same, and its archive fits the position that the
        // review really got.
        let replay = scene.host.review_replay(102).unwrap();
        assert_eq!(replay.application(), &Ok(held.clone()));
        let read = FileOversight::read_review_replay(scene.root.store(), &profile(), 102).unwrap();
        assert_eq!(read.application(), &Ok(held.clone()));
        let expected = read.anchor().clone();
        read.archive().verify_receipt(&expected, &held).unwrap();
    }
}

#[test]
fn a_late_no_is_shown_to_the_person_when_the_action_is_allowed_after_all() {
    for late in [YES, HELD] {
        let mut scene = Scene::new(&[(101, YES), (102, late)]);
        scene.end(101, YES).unwrap();
        let applied = scene.end(102, late);
        assert_eq!(applied.is_ok(), late == HELD);
        // The judges look again and agree.
        let again = review_existing(&mut scene.host, 1, 103, &scene.inputs);
        assert_eq!(consequence(&again), Consequence::Continue);
        let request = scene.ask_the_person(1001);
        let stops: Vec<_> = request
            .evidence()
            .earlier()
            .reviews
            .iter()
            .map(|stop| (stop.round, stop.consequence))
            .collect();
        if late == HELD {
            assert_eq!(stops, [(102, Consequence::HoldEffect)]);
        } else {
            assert!(stops.is_empty());
        }
    }
}

#[test]
fn the_judges_stop_the_run_although_its_reach_was_narrowed_while_they_voted() {
    for votes in [YES, STOP] {
        let mut scene = Scene::new(&[(101, votes)]);
        let before = scene.host.inspect();
        let narrow = FileAuthorityNarrowRequest::new(
            501,
            before.control.sequence,
            before.control.ledger.epoch,
            vec![before.target],
        )
        .unwrap();
        scene
            .host
            .narrow_authority(before.revision, narrow)
            .unwrap();
        let applied = scene.end(101, votes);
        let after = scene.host.inspect().control;
        if votes == YES {
            // This yes was given for a run with a wider reach. A new one is enough.
            assert_eq!(applied, Err(Error::Stale));
            assert!(!after.suspended);
            let again = review_existing(&mut scene.host, 1, 102, &scene.inputs);
            assert_eq!(consequence(&again), Consequence::Continue);
            continue;
        }
        let stopped = applied.unwrap();
        assert_eq!(consequence(&stopped), Consequence::SuspendRun);
        assert_eq!(stopped.policy.control.sequence, after.sequence);
        assert!(after.suspended);
        assert_eq!(after.ledger.stages[&1], ActionState::Cancelled);

        let Scene { root, host, .. } = scene;
        drop(host);
        let (mut host, _) = FileOversight::open(root.store(), profile()).unwrap();
        assert!(host.inspect().control.suspended);
        host.observe_time(host.revision(), ElapsedTick(2)).unwrap();
        let next = spec(&host, b"something else");
        host.propose(host.revision(), 2, next, snapshot())
            .unwrap_err();
    }
}
