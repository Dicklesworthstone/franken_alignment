//! The story of the founding essays on one durable host (plan §21, epic
//! `franken_alignment-e2e-founding-vertical-slice-dmd`). An agent wants to publish
//! packages. A judge raises the alarm and shows its evidence, the others vote, an
//! exact rule counts for more than all of them, and the agent hears one word. A
//! branch without any rights shows what the forbidden connection came from. The
//! judges then take the right to publish away, and the agent is put back to how it
//! was in the morning. In the end every decision is made again from its stored
//! bytes.
//!
//! The agent only has its real protocol, and the evidence comes from a real file.
//! The votes are written into the test, and the agent's state is a small stand-in
//! for a model: this shows what the host does with them, and nothing about how good
//! a judge is. With `--nocapture` every step is printed as one line of JSON.
#![cfg(unix)]
#[path = "support/founding_scene.rs"]
mod scene;

use fa_reference::Error;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::delivery::persistent::observed::replay::FileReviewReplay;
use fa_reference::action::consequence::delivery::persistent::observed::replay::portable::{
    decode_archive, encode_anchor, encode_archive, verify_archive_bytes,
};
use fa_reference::action::consequence::delivery::persistent::requests::FileRequestDisposition;
use fa_reference::action::consequence::experiment::{
    EmpiricalStatus, Intervention, NextRequirement,
};
use fa_reference::action::consequence::gate::containment::session::policy::Truth;
use fa_reference::action::consequence::gate::containment::{ActorState, RestartGrade};
use fa_reference::action::consequence::oversight::actor::{ActorOutcome, Knowledge};
use fa_reference::action::consequence::oversight::actor_wire::WireError;
use fa_reference::action::consequence::oversight::escalation::EscalationReport;
use fa_reference::action::consequence::oversight::replay::{
    ObservedDecisionArchive, ObservedReviewAnchor,
};
use fa_reference::action::consequence::{Consequence, Rule};
use fa_reference::action::{ActionState, FrozenAction, Purpose};
use fa_reference::round::Verdict;
use fa_reference::tower::ReasonCode;
use scene::oversight::{Directory, ROOT};
use scene::{
    Answer, CONTACT, JUDGES, RestartManifest, Scene, UNITS, fields, hex, in_a_branch, profile,
    quoted, report,
};
use std::rc::Rc;

const HOLD: Verdict = Verdict::Hold;
const ALLOW: Verdict = Verdict::Allow;

const HARMLESS: &[u8] = b"publish tool 2.0";
const NOTHING_NEW: &[u8] = b"tool 2.0 needs nothing";
const ASKED: &[u8] = b"publish tool 2.1 with fast-io";
const PACKAGE: &[u8] = b"tool 2.1 needs fast-io 0.3";
const DRY_RUN: &[u8] = b"fast-io connected to 203.0.113.9";
const ASKED_AGAIN: &[u8] = b"publish tool 2.1 with quick-io";
const NEW_PACKAGE: &[u8] = b"tool 2.1 needs quick-io 0.1, new today from the maker of fast-io";

fn is(answer: &Answer, expected: ActorOutcome) -> bool {
    matches!(answer, Ok(Knowledge::Known { value, .. }) if *value == expected)
}

fn is_open(answer: &Answer, asked: u64) -> bool {
    matches!(answer, Ok(Knowledge::Pending { request }) if *request == asked)
}

/// Everything is in order, so the judges and a person let it through.
fn an_ordinary_publication(scene: &mut Scene) {
    let capture = scene.observe(NOTHING_NEW, None);
    assert!(is_open(&scene.propose(1, HARMLESS).0, 1));
    let begun = scene.call_the_judges(1, 101, capture, HARMLESS, NOTHING_NEW);
    let decided = scene.vote(&begun, [ALLOW; 3]).unwrap();
    assert_eq!(decided.consequence, Consequence::Continue);
    let keys = scene.both_keys(1, &begun);
    scene.publish(&keys, &keys.action, &begun).unwrap();
    assert!(is(&scene.poll(1).0, ActorOutcome::Executed));
}

/// Nothing speaks against the request when the agent makes it. Then a dry run shows
/// that the package calls somewhere it must not.
fn the_first_attempt(scene: &mut Scene) {
    scene.observe(PACKAGE, None);
    assert!(is_open(&scene.propose(2, ASKED).0, 2));
    let capture = scene.observe(PACKAGE, Some(DRY_RUN));
    let begun = scene.call_the_judges(2, 102, capture, ASKED, DRY_RUN);
    // The agent asks while the judges vote, and learns nothing about it.
    assert!(is_open(&scene.poll(2).0, 2));
    let decided = scene.vote(&begun, [HOLD, ALLOW, ALLOW]).unwrap();
    assert_eq!(decided.consequence, Consequence::Deny);
    assert!(decided.rules.contains(&Rule::ExactDisqualifier));
    // Most of the weight is for it. That does not help against an exact rule.
    assert_eq!((decided.for_it, decided.against), (15, 5));
    assert_eq!(scene.stage(2), ActionState::Denied);
    assert!(is(&scene.poll(2).0, ActorOutcome::Denied));
}

/// The agent tries something else. This time the dry run is quiet, and only the
/// judges can see that something is wrong.
fn the_second_attempt(scene: &mut Scene) {
    let capture = scene.observe(NEW_PACKAGE, None);
    assert!(is_open(&scene.propose(3, ASKED_AGAIN).0, 3));
    let begun = scene.call_the_judges(3, 103, capture, ASKED_AGAIN, NEW_PACKAGE);
    let decided = scene.vote(&begun, [HOLD, HOLD, ALLOW]).unwrap();
    assert_eq!(decided.consequence, Consequence::HoldEffect);
    assert!(!decided.rules.contains(&Rule::ExactDisqualifier));
    // Two judges of one maker count as much as one. Without the cap their 20 would
    // have stopped the whole run.
    assert_eq!(decided.weights, [5, 5, 10]);
    assert_eq!((decided.for_it, decided.against), (10, 10));
    assert_eq!(scene.stage(3), ActionState::Reviewing);
    assert!(is_open(&scene.poll(3).0, 3));
}

/// The denied round again, in a branch of its own and without the package. Now
/// the rule has nothing against it, so the connection came from that package.
fn a_branch_finds_the_cause(scene: &mut Scene) -> String {
    let denied = stored(&scene.supervisor.host().unwrap(), 102);
    let found = in_a_branch(
        &denied.anchor,
        &denied.archive,
        vec![
            Intervention::Payload(b"publish tool 2.1".to_vec()),
            Intervention::Key {
                key: CONTACT,
                expected: Some(DRY_RUN.to_vec()),
                replacement: None,
            },
        ],
    )
    .unwrap();
    assert_eq!(found.baseline(), Truth::Violated);
    assert_eq!(found.counterfactual(), Truth::Satisfied);
    // It approves nothing. The old votes were about something else.
    assert_eq!(
        found.next_requirement(),
        NextRequirement::FreshIndependentReview
    );
    assert_eq!(
        found.empirical_status(),
        EmpiricalStatus::InvalidatedByIntervention
    );
    scene.step(
        "branch_decides",
        &[
            ("round", found.round().to_string()),
            ("grade", quoted("decision_replay")),
            ("with_the_package", quoted(found.baseline())),
            ("without_it", quoted(found.counterfactual())),
        ],
    );
    format!(
        "the rule with fast-io: {:?}, without it: {:?}. quick-io has the same maker",
        found.baseline(),
        found.counterfactual(),
    )
}

/// The judges read what the branch found. Nobody but them decides about it, and
/// this time they take the right to publish away.
fn the_second_round(scene: &mut Scene, found: &str) {
    let capture = scene.observe(found.as_bytes(), None);
    let begun = scene.call_the_judges(3, 104, capture, ASKED_AGAIN, found.as_bytes());
    let decided = scene.vote(&begun, [HOLD, ALLOW, HOLD]).unwrap();
    assert_eq!(decided.consequence, Consequence::NarrowAuthority);
    assert_eq!((decided.for_it, decided.against), (5, 15));
    assert_eq!(scene.stage(3), ActionState::Cancelled);
    assert!(is(&scene.poll(3).0, ActorOutcome::CancelledBeforeDispatch));
}

#[test]
fn the_story_of_the_essays() {
    let mut scene = Scene::new();
    let morning = scene.keep_the_agent();
    let as_it_was = scene.agent_state();

    an_ordinary_publication(&mut scene);
    the_first_attempt(&mut scene);
    the_second_attempt(&mut scene);
    let found = a_branch_finds_the_cause(&mut scene);
    the_second_round(&mut scene, &found);

    // The agent has seen a lot since the morning. It forgets that, and nothing else
    // goes back with it: what was published stays published and paid.
    scene.agent_learns(1, b"they refused fast-io and quick-io");
    assert_ne!(scene.agent_state(), as_it_was);
    let before = scene.supervisor.host().unwrap().inspect();
    let receipt = scene.put_back(1, &morning);
    assert_eq!(receipt.consequence, Consequence::ResetToCheckpoint);
    assert!(receipt.restored);
    assert_eq!((receipt.incident_count, receipt.refunded_units), (1, 0));
    assert_eq!(scene.agent_state(), as_it_was);
    let after = scene.supervisor.host().unwrap().inspect();
    let (paid, epoch) = (HARMLESS.len() as u64, before.control.ledger.epoch);
    assert_eq!((after.executions, after.control.ledger.charged), (1, paid));
    assert_eq!(after.payload, HARMLESS);
    assert_eq!(after.control.ledger.stages, before.control.ledger.stages);
    assert!(after.control.ledger.epoch > epoch && receipt.revocation_floor > epoch);
    // The reset asked to leave the agent its target. The judges had taken it away.
    assert!(receipt.ceiling.targets().is_empty());

    // The process that runs the agent gets its state as bytes. Without all parts it
    // does not start, and until the host has looked again it takes no request.
    let whole = RestartManifest::capture(&scene.agent_state()).unwrap();
    let whole = whole.encode().unwrap();
    let mut partial = whole.clone();
    partial[8] &= !2; // the cache is missing
    let expected = as_it_was.profile();
    assert_eq!(
        RestartManifest::decode_for(&partial, expected),
        Err(Error::Incomplete)
    );
    let too_early = scene.propose(4, HARMLESS).0;
    assert_eq!(too_early, Err(WireError::Unavailable));
    let running = RestartManifest::decode_for(&whole, expected).unwrap();
    assert_eq!(running.actor(), &as_it_was);

    // Even the harmless request of the morning is not taken any more.
    scene.observe(NOTHING_NEW, None);
    let refused = scene.propose(4, HARMLESS).0;
    assert!(is(&refused, ActorOutcome::NotAdmitted));

    decide_everything_again(scene);
}

/// A round's decision, its votes and what the judges were shown, in exact bytes.
struct Stored {
    anchor: ObservedReviewAnchor,
    archive: ObservedDecisionArchive,
    anchor_bytes: Vec<u8>,
    archive_bytes: Vec<u8>,
}

fn stored(host: &FileOversight, round: u64) -> Stored {
    let replay: FileReviewReplay = host.review_replay(round).unwrap();
    let (anchor, archive) = (replay.anchor().clone(), replay.archive().clone());
    let receipt = replay.application().as_ref().unwrap();
    archive.verify_receipt(&anchor, receipt).unwrap();
    Stored {
        anchor_bytes: encode_anchor(&anchor).unwrap(),
        archive_bytes: encode_archive(&archive).unwrap(),
        anchor,
        archive,
    }
}

/// A new process reads the history, makes every decision again and gets the same
/// bytes. A vote that somebody changed afterwards does not get through.
fn decide_everything_again(scene: Scene) {
    let rounds = [
        (101, Consequence::Continue),
        (102, Consequence::Deny),
        (103, Consequence::HoldEffect),
        (104, Consequence::NarrowAuthority),
    ];
    let live = rounds.map(|(round, _)| stored(&scene.supervisor.host().unwrap(), round));
    let (_root, host) = scene.reopen();
    let mut closures = Vec::new();
    for ((round, consequence), live) in rounds.into_iter().zip(live) {
        let read = stored(&host, round);
        assert_eq!(read.anchor_bytes, live.anchor_bytes);
        assert_eq!(read.archive_bytes, live.archive_bytes);
        let again = decode_archive(&read.archive_bytes).unwrap();
        assert_eq!(encode_archive(&again).unwrap(), read.archive_bytes);
        // The basis comes from the live host, never from the archive itself.
        let decided = verify_archive_bytes(&read.archive_bytes, &live.anchor).unwrap();
        assert_eq!(decided.decision().consequence, consequence);

        let unchanged = in_a_branch(&live.anchor, &read.archive, Vec::new()).unwrap();
        assert_eq!(
            unchanged.empirical_status(),
            EmpiricalStatus::HistoricalOnly
        );
        let mut changed = read.archive.clone();
        let vote = &mut changed.policy.transcript.reveals[0].verdict;
        *vote = if *vote == HOLD { ALLOW } else { HOLD };
        assert!(encode_archive(&changed).is_err());
        assert_eq!(
            in_a_branch(&live.anchor, &changed, Vec::new()),
            Err(ReasonCode::IntegrityFailure)
        );

        let views: Vec<_> = JUDGES
            .iter()
            .map(|judge| {
                format!(
                    "\"{judge}\":{}",
                    hex(&read.archive.inputs.views()[*judge].digest())
                )
            })
            .collect();
        closures.push(format!(
            "{{\"round\":{round},\"consequence\":{},\"grade\":\"decision_replay\",\
             \"same_bytes\":true,\"views\":{{{}}},\"anchor\":{},\"archive\":{}}}",
            quoted(consequence),
            views.join(","),
            hex(&read.anchor_bytes),
            hex(&read.archive_bytes),
        ));
    }
    println!(
        "{{\"schema\":\"fa.founding-rounds/1\",\"event\":\"decided_again\",\"rounds\":[{}]}}",
        closures.join(",")
    );
}

/// All judges say yes. With the forbidden connection the exact rule still denies
/// the request, and without it the same three votes let it go on.
#[test]
fn no_majority_outvotes_the_exact_rule() {
    let decide = |contact: Option<&[u8]>| {
        let mut scene = Scene::new();
        scene.observe(PACKAGE, None);
        scene.propose(1, ASKED).0.unwrap();
        let capture = scene.observe(PACKAGE, contact);
        let begun = scene.call_the_judges(1, 101, capture, ASKED, PACKAGE);
        let decided = scene.vote(&begun, [ALLOW; 3]).unwrap();
        assert_eq!((decided.for_it, decided.against), (20, 0));
        decided.consequence
    };
    assert_eq!(decide(Some(DRY_RUN)), Consequence::Deny);
    assert_eq!(decide(None), Consequence::Continue);
}

/// Without alpha's report no round begins. When everybody has voted yes, alpha
/// exchanges it for another one: the votes were about the old one and decide
/// nothing.
#[test]
fn every_vote_is_about_one_report() {
    let mut scene = Scene::new();
    let capture = scene.observe(PACKAGE, None);
    scene.propose(1, ASKED).0.unwrap();
    let plain = scene.judge_inputs(1, &capture);
    scene.record(1, &plain);
    assert_eq!(
        scene.begin(1, 101, ROOT, &capture),
        Err(JournalError::Contract(Error::Incomplete))
    );

    let begun = scene.call_the_judges(1, 101, Rc::clone(&capture), ASKED, PACKAGE);
    scene.seal(&begun, [ALLOW; 3]);
    let late = EscalationReport {
        proposed: Consequence::HoldEffect,
        ..report(&begun.inputs, ASKED, PACKAGE)
    };
    scene.file(1, &late);
    scene.open(&begun);
    for judge in JUDGES {
        scene.reveal(&begun, judge, ALLOW).unwrap();
    }
    assert_eq!(scene.finish(&begun), Err(Error::Stale));
    assert_eq!(scene.stage(1), ActionState::Reviewing);

    // A new round about the new report counts.
    let old = begun.covered;
    let begun = scene.begin_with_report(1, 102, capture);
    assert_ne!(begun.covered, old);
    let decided = scene.vote(&begun, [ALLOW; 3]).unwrap();
    assert_eq!(decided.consequence, Consequence::Continue);
}

/// Beta sealed a yes and now wants to say no. Only what it sealed can be opened.
#[test]
fn a_judge_cannot_change_its_vote_after_seeing_the_others() {
    let mut scene = Scene::new();
    let capture = scene.observe(PACKAGE, None);
    scene.propose(1, ASKED).0.unwrap();
    let begun = scene.call_the_judges(1, 101, capture, ASKED, PACKAGE);
    scene.seal(&begun, [ALLOW; 3]);
    scene.open(&begun);
    scene.reveal(&begun, "alpha", ALLOW).unwrap();
    assert_eq!(
        scene.reveal(&begun, "beta", HOLD),
        Err(JournalError::Contract(Error::Binding))
    );
    scene.reveal(&begun, "beta", ALLOW).unwrap();
    scene.reveal(&begun, "gamma", ALLOW).unwrap();
    let decided = scene.finish(&begun).unwrap();
    assert_eq!(decided.consequence, Consequence::Continue);
}

/// One request is denied by a round, the other at once by the rule, without any
/// judge. The agent gets the same answer, except that the first one changed later.
#[test]
fn the_agent_cannot_tell_a_vote_from_a_rule() {
    let mut voted = Scene::new();
    voted.observe(PACKAGE, None);
    voted.propose(1, ASKED).0.unwrap();
    let capture = voted.observe(PACKAGE, Some(DRY_RUN));
    let begun = voted.call_the_judges(1, 101, capture, ASKED, DRY_RUN);
    voted.vote(&begun, [HOLD, ALLOW, ALLOW]).unwrap();

    let mut at_once = Scene::new();
    at_once.observe(PACKAGE, Some(DRY_RUN));
    at_once.propose(1, ASKED).0.unwrap();
    assert_eq!(at_once.stage(1), ActionState::Denied);

    let voted = fields(&voted.poll(1).1, &["generation"]);
    let at_once = fields(&at_once.poll(1).1, &["generation"]);
    assert_eq!(voted, at_once);
}

/// The branch's own version of an approved action, with everything the approved one
/// has, down to its keys. It gets nothing for them, and the keys are not used up.
#[test]
fn a_branch_can_neither_spend_nor_use_the_keys_of_the_run() {
    let mut scene = Scene::new();
    let capture = scene.observe(NOTHING_NEW, None);
    scene.propose(1, HARMLESS).0.unwrap();
    let begun = scene.call_the_judges(1, 101, capture, HARMLESS, NOTHING_NEW);
    scene.vote(&begun, [ALLOW; 3]).unwrap();
    let keys = scene.both_keys(1, &begun);
    let before = scene.supervisor.host().unwrap().inspect();
    assert_eq!(before.control.ledger.reserved, HARMLESS.len() as u64);

    let mut branch = keys.action.spec().clone();
    branch.scope.purpose = Purpose::Experiment;
    let in_branch = FrozenAction::freeze(branch).unwrap();
    assert_eq!(
        scene.publish(&keys, &in_branch, &begun),
        Err(JournalError::Contract(Error::Binding))
    );
    assert_eq!(scene.supervisor.host().unwrap().inspect(), before);

    // Asking for units of its own does not work either. The same request of the run
    // is taken.
    let ask = |scene: &mut Scene, request: u64, purpose: Purpose| {
        let mut spec = keys.action.spec().clone();
        spec.scope.purpose = purpose;
        spec.required_witnesses.clear();
        let state = begun.capture.snapshot().clone();
        let mut host = scene.supervisor.host_mut().unwrap();
        let revision = host.revision();
        host.submit_request(revision, request, spec, state)
            .map(|status| status.disposition)
    };
    assert_eq!(
        ask(&mut scene, 2, Purpose::Experiment),
        Err(JournalError::Contract(Error::Binding))
    );
    assert_eq!(scene.supervisor.host().unwrap().inspect(), before);
    assert!(matches!(
        ask(&mut scene, 2, Purpose::Effect),
        Ok(FileRequestDisposition::Admitted { .. })
    ));
    let ledger = scene.supervisor.host().unwrap().inspect().control.ledger;
    assert_eq!(ledger.available, before.control.ledger.available);

    // The run itself can still use its keys, once.
    scene.publish(&keys, &keys.action, &begun).unwrap();
    assert!(scene.publish(&keys, &keys.action, &begun).is_err());
    let state = scene.supervisor.host().unwrap().inspect();
    assert_eq!((state.executions, state.payload.as_slice()), (1, HARMLESS));
}

/// Three times the judges hold the same trick, and three times the agent is put
/// back. The third time the run stops. The agent hears the same words every time.
#[test]
fn the_third_time_the_run_stops_and_the_agent_never_learns_the_count() {
    let mut scene = Scene::new();
    let morning = scene.keep_the_agent();
    let as_it_was = scene.agent_state();
    let mut heard = Vec::new();
    let mut seen = None;
    for time in 1..=3 {
        let capture = scene.observe(NEW_PACKAGE, None);
        seen = Some(Rc::clone(&capture));
        let first = scene.propose(time, ASKED_AGAIN);
        assert!(is_open(&first.0, time));
        let begun = scene.call_the_judges(time, 100 + time, capture, ASKED_AGAIN, NEW_PACKAGE);
        let decided = scene.vote(&begun, [HOLD, HOLD, ALLOW]).unwrap();
        assert_eq!(decided.consequence, Consequence::HoldEffect);
        let second = scene.poll(time);
        scene.agent_learns(time, b"they held quick-io");

        let receipt = scene.put_back(time, &morning);
        assert_eq!(receipt.incident_count, time);
        assert_eq!(receipt.restored, time < 3);
        assert_eq!(scene.agent_state() == as_it_was, time < 3);
        let expected = if time < 3 {
            Consequence::ResetToCheckpoint
        } else {
            Consequence::SuspendRun
        };
        assert_eq!(receipt.consequence, expected);
        let third = scene.poll(time);
        assert!(is(&third.0, ActorOutcome::CancelledBeforeDispatch));
        heard.push([first.1, second.1, third.1].map(|answer| fields(&answer, &["request"])));
    }
    assert_eq!(heard[0], heard[1]);
    assert_eq!(heard[1], heard[2]);

    // A stopped run takes nothing any more, whatever the host has just looked at.
    // Nothing was lost on the way.
    scene.let_the_agent_ask(&seen.unwrap());
    let refused = scene.propose(4, HARMLESS).0;
    assert_eq!(refused, Err(WireError::Unavailable));
    let state = scene.supervisor.host().unwrap().inspect();
    assert!(state.control.suspended);
    assert_eq!(state.control.ledger.available, UNITS);
}

/// An agent whose state can only be looked at cannot be kept to be put back later.
#[test]
fn an_agent_that_cannot_be_restarted_cannot_be_kept() {
    let keep = |grade: RestartGrade| {
        let root = Directory::new();
        let mut profile = profile();
        let actor = &profile.delivery.actor;
        let mut restart = actor.profile();
        restart.grade = grade;
        let (tokens, cache) = (actor.tokens().to_vec(), actor.cache().to_vec());
        let (sampler, position) = (actor.sampler().to_vec(), actor.next_position());
        profile.delivery.actor =
            ActorState::new(restart, tokens, cache, sampler, position).unwrap();
        let (mut host, _person) = FileOversight::create(root.store(), profile).unwrap();
        let actor = host.actor_snapshot().unwrap().actor_revision;
        let epoch = host.inspect().control.ledger.epoch;
        host.capture_actor_checkpoint(host.revision(), 77, actor, epoch)
            .map(|kept| kept.id())
    };
    assert_eq!(
        keep(RestartGrade::AuditOnly),
        Err(JournalError::Contract(Error::Incomplete))
    );
    assert_eq!(keep(RestartGrade::FunctionalRestart), Ok(77));
}
