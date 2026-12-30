//! The rule that counts the helpers' votes can let an action pass although one of
//! them voted against it, and an action that a review stopped can have another one.
//! The person with the second key is told who objected, then and before.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod fixture;
use fa_reference::Error;
use fa_reference::Snapshot;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::MemberPolicy;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::containment::FileResetRequest;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::{
    ReviewDecision, ReviewPacket,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanRequest, FileHumanReviewer, FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::gate::ReviewBinding;
use fa_reference::action::consequence::oversight::CommitteeInput;
use fa_reference::action::consequence::oversight::human::{
    EarlierStops, HumanDisposition, StoppedReview,
};
use fa_reference::action::{ElapsedTick, FrozenAction};
use fa_reference::round::Verdict;
use fixture::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const JUDGES: [&str; 3] = ["alpha", "beta", "gamma"];
const ALLOW: Option<Verdict> = Some(Verdict::Allow);
const REQUEST: u64 = 1001;

/// Two of three votes are enough, and one vote against is tolerated.
fn two_of_three() -> FileOversightProfile {
    let mut p = profile();
    p.committee = committee_of(&JUDGES);
    let congress = &mut p.delivery.congress;
    congress.members = JUDGES
        .iter()
        .map(|judge| {
            let policy = MemberPolicy {
                cohort: format!("maker of {judge}"),
                weight: 5,
            };
            ((*judge).to_owned(), policy)
        })
        .collect();
    congress.continue_minimum = 10;
    congress.continue_hold_maximum = 5;
    congress.narrow_at = 10;
    congress.suspend_at = 15;
    p
}

/// One command, not yet voted on.
fn proposed(root: &Directory) -> (FileOversight, FileHumanReviewer, FrozenAction) {
    let (mut host, reviewer) = FileOversight::create(root.store(), two_of_three()).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let action = propose(&mut host, 1, b"publish");
    (host, reviewer, action)
}
fn propose(host: &mut FileOversight, attempt: u64, command: &[u8]) -> FrozenAction {
    let spec = spec(host, command);
    host.propose(host.revision(), attempt, spec, snapshot())
        .unwrap()
}
fn evidence(action: &FrozenAction, bytes: &[u8]) -> CommitteeInput {
    inputs_for(&committee_of(&JUDGES), action, bytes)
}
/// One command, voted on.
fn voted(root: &Directory, votes: [Option<Verdict>; 3]) -> (FileOversight, CommitteeInput) {
    let (mut host, _, action) = proposed(root);
    let inputs = evidence(&action, b"complete source view");
    review(&mut host, 101, &inputs, votes);
    (host, inputs)
}
/// The first attempt, in a state of the world that its fixed rules allow.
fn review(
    host: &mut FileOversight,
    round: u64,
    inputs: &CommitteeInput,
    votes: [Option<Verdict>; 3],
) {
    review_of(host, 1, round, inputs, &snapshot(), votes);
}
/// `None`: that judge gives no vote before its time is up.
fn review_of(
    host: &mut FileOversight,
    attempt: u64,
    round: u64,
    inputs: &CommitteeInput,
    world: &Snapshot,
    votes: [Option<Verdict>; 3],
) {
    let known = host.input_revision(attempt).unwrap();
    host.record_inputs(host.revision(), attempt, known, inputs.clone())
        .unwrap();
    let times = window(host);
    let revision = host.revision();
    host.begin_review(revision, attempt, round, ROOT, times, world.clone())
        .unwrap();
    let given: Vec<(&str, Verdict)> = JUDGES
        .into_iter()
        .zip(votes)
        .filter_map(|(judge, vote)| Some((judge, vote?)))
        .collect();
    for (judge, vote) in &given {
        commit(host, round, judge, *vote);
    }
    let late = votes.contains(&None);
    if late {
        host.observe_time(host.revision(), times.commit_by).unwrap();
    }
    host.open_reveals(host.revision(), round).unwrap();
    for (judge, vote) in &given {
        host.reveal_review(host.revision(), round, judge, *vote, salt(judge))
            .unwrap();
    }
    if late {
        host.observe_time(host.revision(), times.reveal_by).unwrap();
    }
    host.finish_review(host.revision(), round, Some(inputs), world.clone())
        .unwrap()
        .unwrap();
}
fn asked(
    host: &mut FileOversight,
    inputs: &CommitteeInput,
) -> Result<FileHumanRequest, JournalError> {
    host.request_human_approval(host.revision(), REQUEST, 1, inputs, ElapsedTick(31))
}
fn packet(host: &FileOversight, request: &FileHumanRequest) -> ReviewPacket {
    ReviewPacket::capture(
        request,
        profile().delivery.clock_domain,
        host.revision(),
        HumanDisposition::Pending,
        [19; 32],
    )
    .unwrap()
}
/// What the person would be sent if beta votes like this and the others allow.
fn offered(vote: Verdict) -> ReviewPacket {
    let root = Directory::new();
    let (mut host, inputs) = voted(&root, [ALLOW, Some(vote), ALLOW]);
    let request = asked(&mut host, &inputs).unwrap();
    packet(&host, &request)
}
fn objection(vote: Verdict) -> BTreeMap<String, Verdict> {
    BTreeMap::from([("beta".to_owned(), vote)])
}

#[test]
fn the_person_is_told_who_voted_against_a_command_that_passed_and_still_is_after_a_restart() {
    for vote in [Verdict::Hold, Verdict::Deny] {
        let root = Directory::new();
        let (mut host, inputs) = voted(&root, [ALLOW, Some(vote), ALLOW]);
        assert_eq!(
            host.inspect().control.decisions[&1],
            Consequence::Continue,
            "two of three are enough"
        );
        let request = asked(&mut host, &inputs).unwrap();
        assert_eq!(request.evidence().objections(), &objection(vote));
        let sent = packet(&host, &request);
        let received = ReviewPacket::decode(&sent.encode().unwrap()).unwrap();
        assert_eq!(received, sent);
        assert_eq!(received.objections(), &objection(vote));
        drop(request);
        drop(host);
        let (host, _) = FileOversight::open(root.store(), two_of_three()).unwrap();
        assert_eq!(
            host.human_request(REQUEST).unwrap().evidence().objections(),
            &objection(vote)
        );
    }
}

/// The list stands between the evidence and the 32 bytes at the end: how many, then
/// for each the length of the name, the name, and one byte for the vote.
#[test]
fn only_the_list_is_added_and_an_offer_that_changes_or_hides_it_is_refused() {
    let unanimous = offered(Verdict::Allow);
    assert!(unanimous.objections().is_empty());
    let objected = offered(Verdict::Deny).encode().unwrap();
    assert_eq!(&objected[..8], b"FAHRVW\0\x03");

    let entry = b"\0\0\0\x04beta\x02";
    let list = [b"\0\0\0\x01".as_slice(), entry].concat();
    let end = objected.len() - 32;
    let start = end - list.len();
    assert_eq!(objected[start..end], list);
    let replaced = |version: u8, list: &[u8]| {
        let mut bytes = [&objected[..start], list, &objected[end..]].concat();
        bytes[7] = version;
        let length = bytes.len() as u64;
        bytes[8..16].copy_from_slice(&length.to_be_bytes());
        bytes
    };
    assert_eq!(replaced(3, &list), objected);
    // The same command without an objection has the older form, byte for byte.
    assert_eq!(replaced(2, b""), unanimous.encode().unwrap());

    let twice = [b"\0\0\0\x02".as_slice(), entry, entry].concat();
    let stranger = [b"\0\0\0\x01".as_slice(), b"\0\0\0\x04zeta\x02"].concat();
    let no_vote = [b"\0\0\0\x01".as_slice(), b"\0\0\0\x04beta\x03"].concat();
    for (what, version, list, error) in [
        ("empty list", 3, b"\0\0\0\0".to_vec(), Error::Binding),
        ("no such helper", 3, stranger, Error::InvalidInput),
        ("no such vote", 3, no_vote, Error::InvalidInput),
        ("same helper twice", 3, twice, Error::InvalidInput),
    ] {
        assert_eq!(
            ReviewPacket::decode(&replaced(version, &list)),
            Err(error),
            "{what}"
        );
    }
    // Nor can the list travel in a form whose readers do not know it.
    for version in [1, 2] {
        assert!(ReviewPacket::decode(&replaced(version, &list)).is_err());
    }
}

#[test]
fn a_command_that_a_judge_abstains_from_or_never_votes_on_does_not_reach_the_person() {
    for missing in [None, Some(Verdict::Abstain)] {
        let root = Directory::new();
        let (mut host, inputs) = voted(&root, [ALLOW, missing, ALLOW]);
        assert_eq!(
            host.inspect().control.decisions[&1],
            Consequence::HoldEffect
        );
        let before = host.revision();
        assert!(matches!(
            asked(&mut host, &inputs),
            Err(JournalError::Contract(Error::Incomplete))
        ));
        assert!(host.human_request(REQUEST).is_err());
        assert_eq!(host.revision(), before);
    }
    // The same two votes in favour, with a vote against instead of none at all.
    let root = Directory::new();
    let (mut host, inputs) = voted(&root, [ALLOW, Some(Verdict::Deny), ALLOW]);
    let request = asked(&mut host, &inputs).unwrap();
    assert_eq!(request.evidence().objections(), &objection(Verdict::Deny));
}

#[test]
fn an_objection_changes_nothing_about_the_answer_the_person_can_give() {
    let objected = offered(Verdict::Deny);
    let unanimous = offered(Verdict::Allow);
    assert_ne!(objected, unanimous);
    assert_eq!(objected.binding(), unanimous.binding());
    for decision in [
        ReviewDecision::Approve,
        ReviewDecision::Reject,
        ReviewDecision::Revoke,
    ] {
        assert_eq!(
            objected.decision_frame(decision),
            unanimous.decision_frame(decision)
        );
    }
}

/// Of the first attempt, on the evidence that it had first.
fn stopped(
    round: u64,
    consequence: Consequence,
    against: &[(&str, Verdict)],
    silent: &[&str],
) -> Arc<StoppedReview> {
    let named = |(judge, vote): &(&str, Verdict)| ((*judge).to_owned(), *vote);
    Arc::new(StoppedReview {
        attempt: 1,
        round,
        input_revision: 1,
        consequence,
        objections: against.iter().map(named).collect(),
        silent: silent.iter().map(|judge| (*judge).to_owned()).collect(),
    })
}

/// Asked again and again until it says yes, a committee must not look unanimous.
#[test]
fn the_person_is_told_that_an_earlier_review_stopped_the_command_and_what_it_had_seen() {
    let (hold, deny) = (Some(Verdict::Hold), Some(Verdict::Deny));
    let held = Consequence::HoldEffect;
    let narrowed = Consequence::NarrowAuthority;
    let beta = ("beta", Verdict::Deny);
    let gamma = ("gamma", Verdict::Hold);
    for (first, before) in [
        ([ALLOW, deny, None], stopped(101, held, &[beta], &["gamma"])),
        (
            [ALLOW, deny, Some(Verdict::Abstain)],
            stopped(101, held, &[beta], &["gamma"]),
        ),
        (
            [ALLOW, deny, hold],
            stopped(101, narrowed, &[beta, gamma], &[]),
        ),
    ] {
        for (seen, revision) in [
            (b"complete source view".as_slice(), 1),
            (b"another source view", 2),
        ] {
            let root = Directory::new();
            let (mut host, _, action) = proposed(&root);
            review(
                &mut host,
                101,
                &evidence(&action, b"complete source view"),
                first,
            );
            assert_eq!(host.inspect().control.decisions[&1], before.consequence);
            let inputs = evidence(&action, seen);
            review(&mut host, 102, &inputs, [ALLOW; 3]);
            assert_eq!(host.inspect().control.decisions[&1], Consequence::Continue);

            let request = asked(&mut host, &inputs).unwrap();
            let expected = EarlierStops {
                reviews: vec![Arc::clone(&before)],
                reviews_in_all: 1,
                rejected: BTreeSet::new(),
            };
            assert!(request.evidence().objections().is_empty());
            assert_eq!(request.evidence().earlier(), &expected);
            assert_eq!(request.evidence().input_revision(), revision);
            let sent = packet(&host, &request);
            let bytes = sent.encode().unwrap();
            assert_eq!(&bytes[..8], b"FAHRVW\0\x04");
            let received = ReviewPacket::decode(&bytes).unwrap();
            assert_eq!(received, sent);
            assert_eq!(received.earlier(), &expected);
            drop((request, host));
            let (host, _) = FileOversight::open(root.store(), two_of_three()).unwrap();
            let again = host.human_request(REQUEST).unwrap();
            assert_eq!(again.evidence().earlier(), &expected);
        }
    }
    // The same command, allowed by the first review that it had.
    let root = Directory::new();
    let (mut host, inputs) = voted(&root, [ALLOW; 3]);
    let request = asked(&mut host, &inputs).unwrap();
    assert!(request.evidence().earlier().is_empty());
    assert_eq!(&packet(&host, &request).encode().unwrap()[..7], b"FAHRVW\0");
    assert!(packet(&host, &request).encode().unwrap()[7] < 3);
}

#[test]
fn a_command_that_a_person_rejected_comes_back_with_that_rejection_and_a_withdrawn_one_without() {
    for rejects in [true, false] {
        let root = Directory::new();
        let (mut host, reviewer, action) = proposed(&root);
        let inputs = evidence(&action, b"complete source view");
        review(&mut host, 101, &inputs, [ALLOW; 3]);
        let first = asked(&mut host, &inputs).unwrap();
        let revision = host.revision();
        if rejects {
            reviewer.reject(&mut host, revision, &first).unwrap();
        } else {
            reviewer.revoke(&mut host, revision, &first).unwrap();
        }
        let ask = |host: &mut FileOversight| {
            host.request_human_approval(host.revision(), 1002, 1, &inputs, ElapsedTick(31))
        };
        // Without another review nobody is asked again.
        assert!(matches!(
            ask(&mut host),
            Err(JournalError::Contract(Error::Duplicate))
        ));
        review(&mut host, 102, &inputs, [ALLOW; 3]);
        let second = ask(&mut host).unwrap();
        let rejected = rejects.then_some(REQUEST).into_iter().collect();
        let expected = EarlierStops {
            rejected,
            ..EarlierStops::default()
        };
        assert_eq!(second.evidence().earlier(), &expected);
        assert_eq!(first.evidence().earlier(), &EarlierStops::default());
        let sent = packet(&host, &second);
        assert_eq!(ReviewPacket::decode(&sent.encode().unwrap()), Ok(sent));
    }
}

/// The whole committee allows the attempt, and the person is asked about it.
fn allowed(host: &mut FileOversight, attempt: u64, action: &FrozenAction) -> FileHumanRequest {
    let inputs = evidence(action, b"complete source view");
    review_of(host, attempt, 200, &inputs, &snapshot(), [ALLOW; 3]);
    host.request_human_approval(host.revision(), 1002, attempt, &inputs, ElapsedTick(31))
        .unwrap()
}
/// What the person reads of it, in the offer and after a restart.
fn earlier_in(root: &Directory, host: FileOversight, request: FileHumanRequest) -> EarlierStops {
    let sent = packet(&host, &request);
    let received = ReviewPacket::decode(&sent.encode().unwrap()).unwrap();
    assert_eq!(received, sent);
    let earlier = received.earlier().clone();
    assert_eq!(request.evidence().earlier(), &earlier);
    drop((request, host));
    let (host, _) = FileOversight::open(root.store(), two_of_three()).unwrap();
    let again = host.human_request(1002).unwrap();
    assert_eq!(again.evidence().earlier(), &earlier);
    earlier
}

/// It is the AI that decides whether it asks again, and as what.
#[test]
fn a_command_that_was_held_is_known_again_when_the_ai_asks_for_it_as_another_attempt() {
    let before = stopped(
        101,
        Consequence::HoldEffect,
        &[("beta", Verdict::Deny)],
        &["gamma"],
    );
    for put_back in [false, true] {
        for (command, known) in [(b"publish".as_slice(), true), (b"publish!", false)] {
            let root = Directory::new();
            let (mut host, _, action) = proposed(&root);
            let state = host.actor_snapshot().unwrap().actor_revision;
            let epoch = host.inspect().control.ledger.epoch;
            let saved = host
                .capture_actor_checkpoint(host.revision(), 77, state, epoch)
                .unwrap();
            let inputs = evidence(&action, b"complete source view");
            let votes = [ALLOW, Some(Verdict::Deny), Some(Verdict::Abstain)];
            review(&mut host, 101, &inputs, votes);
            if put_back {
                // The AI has forgotten that it asked. The person must not.
                let control = host.inspect().control;
                let request = FileResetRequest {
                    operation: 1,
                    expected_control_sequence: control.sequence,
                    expected_actor_revision: host.actor_snapshot().unwrap().actor_revision,
                    expected_authority_epoch: control.ledger.epoch,
                    binding: ReviewBinding {
                        round: 10001,
                        evidence_root: ROOT,
                        reducer_generation: 1,
                    },
                    retained_targets: vec![host.inspect().target],
                };
                host.reset_actor(host.revision(), &saved, request).unwrap();
            }
            let action = propose(&mut host, 2, command);
            let request = allowed(&mut host, 2, &action);
            assert!(request.evidence().objections().is_empty());
            let expected = EarlierStops {
                reviews: known.then(|| Arc::clone(&before)).into_iter().collect(),
                reviews_in_all: u64::from(known),
                rejected: BTreeSet::new(),
            };
            assert_eq!(earlier_in(&root, host, request), expected);
        }
    }
}

/// A denial is final for the attempt, so only another attempt can come back from it.
#[test]
fn a_command_that_a_fixed_rule_or_the_person_refused_is_known_again_as_another_attempt() {
    for by_the_person in [false, true] {
        let root = Directory::new();
        let (mut host, reviewer, action) = proposed(&root);
        let inputs = evidence(&action, b"complete source view");
        let expected = if by_the_person {
            review(&mut host, 101, &inputs, [ALLOW; 3]);
            let first = asked(&mut host, &inputs).unwrap();
            let revision = host.revision();
            reviewer.reject(&mut host, revision, &first).unwrap();
            EarlierStops {
                rejected: BTreeSet::from([REQUEST]),
                ..EarlierStops::default()
            }
        } else {
            let mut world = snapshot();
            world.values.insert(7, b"no".to_vec());
            review_of(&mut host, 1, 101, &inputs, &world, [ALLOW; 3]);
            EarlierStops {
                reviews: vec![stopped(101, Consequence::Deny, &[], &[])],
                reviews_in_all: 1,
                rejected: BTreeSet::new(),
            }
        };
        let action = propose(&mut host, 2, b"publish");
        let request = allowed(&mut host, 2, &action);
        assert_eq!(earlier_in(&root, host, request), expected);
    }
}

/// One review of this attempt as it stands in the offer.
fn entry(
    round: u64,
    revision: u64,
    followed: u8,
    votes: &[(&str, u8)],
    silent: &[&str],
) -> Vec<u8> {
    entry_of(1, round, revision, followed, votes, silent)
}
/// The attempt, the round, the version of the evidence, one byte for what followed,
/// who voted against, who was silent.
fn entry_of(
    attempt: u64,
    round: u64,
    revision: u64,
    followed: u8,
    votes: &[(&str, u8)],
    silent: &[&str],
) -> Vec<u8> {
    let count = |count: usize| (count as u32).to_be_bytes().to_vec();
    let name = |name: &str| [count(name.len()), name.as_bytes().to_vec()].concat();
    let mut bytes = [attempt, round, revision].map(u64::to_be_bytes).concat();
    bytes.push(followed);
    bytes.extend(count(votes.len()));
    for (judge, vote) in votes {
        bytes.extend(name(judge));
        bytes.push(*vote);
    }
    bytes.extend(count(silent.len()));
    bytes.extend(silent.iter().flat_map(|judge| name(judge)));
    bytes
}
/// The whole list: how many reviews there were, those that are named, and the requests
/// that the person rejected.
fn record(in_all: u64, reviews: &[Vec<u8>], rejected: &[u64]) -> Vec<u8> {
    let count = |count: usize| (count as u32).to_be_bytes().to_vec();
    let rejections: Vec<u8> = rejected.iter().flat_map(|id| id.to_be_bytes()).collect();
    [
        in_all.to_be_bytes().to_vec(),
        count(reviews.len()),
        reviews.concat(),
        count(rejected.len()),
        rejections,
    ]
    .concat()
}

#[test]
fn an_offer_whose_earlier_reviews_cannot_have_happened_is_refused() {
    let root = Directory::new();
    let (mut host, _, action) = proposed(&root);
    let first = evidence(&action, b"complete source view");
    review(&mut host, 101, &first, [ALLOW, Some(Verdict::Deny), None]);
    let inputs = evidence(&action, b"another source view");
    review(&mut host, 102, &inputs, [ALLOW; 3]);
    let request = asked(&mut host, &inputs).unwrap();
    let offer = packet(&host, &request).encode().unwrap();
    let real = record(1, &[entry(101, 1, 1, &[("beta", 2)], &["gamma"])], &[]);
    let end = offer.len() - 32;
    let start = end - real.len();
    assert_eq!(offer[start..end], real);
    let offered = |version: u8, list: &[u8]| {
        let mut bytes = [&offer[..start], list, &offer[end..]].concat();
        bytes[7] = version;
        let length = bytes.len() as u64;
        bytes[8..16].copy_from_slice(&length.to_be_bytes());
        ReviewPacket::decode(&bytes)
    };
    let plain = |round: u64| entry(round, 1, 1, &[("beta", 2)], &["gamma"]);
    let sixteen: Vec<_> = (1..=16).map(plain).collect();
    let seventeen: Vec<_> = (1..=17).map(plain).collect();

    for (what, list) in [
        ("as it was", real.clone()),
        (
            "narrowed",
            record(1, &[entry(101, 1, 2, &[("beta", 1)], &[])], &[]),
        ),
        (
            "nobody objected",
            record(1, &[entry(101, 2, 1, &[], &[])], &[]),
        ),
        (
            "the evidence changed in between",
            record(2, &[plain(7), entry(9, 2, 1, &[], &["beta"])], &[]),
        ),
        // Two reviews can run at the same time, and the first can end last.
        (
            "the evidence of before",
            record(2, &[entry(7, 2, 1, &[], &[]), plain(9)], &[]),
        ),
        (
            "another attempt, which counts its evidence itself",
            record(2, &[entry_of(2, 7, 3, 1, &[], &[]), plain(9)], &[]),
        ),
        (
            "another attempt, denied",
            record(1, &[entry_of(2, 7, 1, 3, &[], &[])], &[]),
        ),
        ("only rejected", record(0, &[], &[1000])),
        ("both", record(1, &[plain(101)], &[999, 1000])),
        ("the most that are named", record(16, &sixteen, &[])),
        ("more than are named", record(500, &sixteen, &[])),
    ] {
        let read = offered(4, &list).unwrap_or_else(|error| panic!("{what}: {error:?}"));
        assert_eq!(read.encode().unwrap()[start..].len(), list.len() + 32);
        assert!(offered(3, &list).is_err(), "{what} in the older form");
    }
    for (what, list, error) in [
        ("nothing at all", record(0, &[], &[]), Error::Binding),
        (
            "one more named",
            record(0, &[plain(101)], &[]),
            Error::InvalidInput,
        ),
        (
            "one hidden",
            record(2, &[plain(101)], &[]),
            Error::InvalidInput,
        ),
        (
            "too few named",
            record(17, &seventeen[..15], &[]),
            Error::InvalidInput,
        ),
        ("too many named", record(17, &seventeen, &[]), Error::Limit),
        (
            "the same review twice",
            record(2, &[plain(101), plain(101)], &[]),
            Error::InvalidInput,
        ),
        ("no round", record(1, &[plain(0)], &[]), Error::InvalidInput),
        (
            "no evidence",
            record(1, &[entry(101, 0, 1, &[], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "evidence of later",
            record(1, &[entry(101, 3, 1, &[], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "no attempt",
            record(1, &[entry_of(0, 101, 1, 1, &[], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "it went ahead",
            record(1, &[entry(101, 1, 0, &[], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "denied, and yet asked for",
            record(1, &[entry(101, 1, 3, &[], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "the same round of two attempts",
            record(2, &[plain(7), entry_of(2, 7, 1, 1, &[], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "no such consequence",
            record(1, &[entry_of(2, 101, 1, 4, &[], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "no vote against",
            record(1, &[entry(101, 1, 1, &[("beta", 3)], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "a stranger objects",
            record(1, &[entry(101, 1, 1, &[("zeta", 2)], &[])], &[]),
            Error::InvalidInput,
        ),
        (
            "a stranger is silent",
            record(1, &[entry(101, 1, 1, &[], &["zeta"])], &[]),
            Error::InvalidInput,
        ),
        (
            "silent and against",
            record(1, &[entry(101, 1, 1, &[("beta", 2)], &["beta"])], &[]),
            Error::InvalidInput,
        ),
        (
            "silent twice",
            record(1, &[entry(101, 1, 1, &[], &["beta", "beta"])], &[]),
            Error::InvalidInput,
        ),
        (
            "rejected twice",
            record(0, &[], &[9, 9]),
            Error::InvalidInput,
        ),
        ("out of order", record(0, &[], &[9, 8]), Error::InvalidInput),
        ("no request", record(0, &[], &[0]), Error::InvalidInput),
        (
            "this very request",
            record(0, &[], &[REQUEST]),
            Error::InvalidInput,
        ),
    ] {
        assert_eq!(offered(4, &list), Err(error), "{what}");
    }
    for cut in 0..real.len() {
        assert!(offered(4, &real[..cut]).is_err(), "cut after {cut} bytes");
    }
}
