//! The rule that counts the helpers' votes can let an action pass although one of
//! them voted against it. The person with the second key is told who did.
#![cfg(unix)]
#[path = "support/file_oversight.rs"]
mod fixture;
use fa_reference::Error;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::congress::MemberPolicy;
use fa_reference::action::consequence::delivery::persistent::JournalError;
use fa_reference::action::consequence::delivery::persistent::observed::reviewer::wire::{
    ReviewDecision, ReviewPacket,
};
use fa_reference::action::consequence::delivery::persistent::observed::{
    FileHumanRequest, FileOversight, FileOversightProfile,
};
use fa_reference::action::consequence::oversight::CommitteeInput;
use fa_reference::action::consequence::oversight::human::HumanDisposition;
use fa_reference::round::Verdict;
use fixture::*;
use std::collections::BTreeMap;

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

/// One command, voted on. `None`: that judge gives no vote before its time is up.
fn voted(root: &Directory, votes: [Option<Verdict>; 3]) -> (FileOversight, CommitteeInput) {
    let (mut host, _) = FileOversight::create(root.store(), two_of_three()).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let action = host
        .propose(host.revision(), 1, spec(&host, b"publish"), snapshot())
        .unwrap();
    let inputs = inputs_for(&committee_of(&JUDGES), &action, b"complete source view");
    host.record_inputs(host.revision(), 1, 0, inputs.clone())
        .unwrap();
    let times = window(&host);
    host.begin_review(host.revision(), 1, 101, ROOT, times, snapshot())
        .unwrap();
    let given: Vec<(&str, Verdict)> = JUDGES
        .into_iter()
        .zip(votes)
        .filter_map(|(judge, vote)| Some((judge, vote?)))
        .collect();
    for (judge, vote) in &given {
        commit(&mut host, 101, judge, *vote);
    }
    let late = votes.contains(&None);
    if late {
        host.observe_time(host.revision(), times.commit_by).unwrap();
    }
    host.open_reveals(host.revision(), 101).unwrap();
    for (judge, vote) in &given {
        host.reveal_review(host.revision(), 101, judge, *vote, salt(judge))
            .unwrap();
    }
    if late {
        host.observe_time(host.revision(), times.reveal_by).unwrap();
    }
    host.finish_review(host.revision(), 101, Some(&inputs), snapshot())
        .unwrap()
        .unwrap();
    (host, inputs)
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
