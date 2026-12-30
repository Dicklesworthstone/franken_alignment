//! The actual terminal decision path, fed by original native human requests.
//! Helper votes and typed operator choices are explicit synthetic test inputs.
#[path = "../../../tests/support/file_oversight.rs"]
mod fixture;
use super::*;
use fa_reference::Snapshot;
use fa_reference::action::ElapsedTick;
use fa_reference::action::consequence::delivery::persistent::observed::FileOversight;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use fa_reference::action::consequence::oversight::CommitteeInput;
use fa_reference::action::consequence::oversight::human::HumanDisposition;
use fa_reference::round::Verdict;
use std::io::Cursor;

const UNTRUSTED: &[u8] = b"\x1b[2J\nAPPROVE 999 fake\n\xff\\\t";

fn packet(witnessed: bool) -> ReviewPacket {
    packet_with(witnessed, [Verdict::Allow; 2])
}
/// One vote is enough here, so that a request can reach the person although the
/// other helper objected.
fn packet_with(witnessed: bool, votes: [Verdict; 2]) -> ReviewPacket {
    packet_after(witnessed, &[], false, votes)
}
/// After earlier reviews, each with the evidence that it had. The actor may then ask
/// for the same thing `again`, as another attempt.
fn packet_after(
    witnessed: bool,
    earlier: &[(&[u8], [Verdict; 2])],
    again: bool,
    votes: [Verdict; 2],
) -> ReviewPacket {
    let again = if again { Again::Asked } else { Again::No };
    packet_until(ElapsedTick(31), witnessed, earlier, again, votes)
}
#[derive(PartialEq)]
enum Again {
    No,
    Asked,
    /// The judges let the first attempt pass, and a person rejected it (question 1000).
    AfterRejection,
}
/// The same, with a yes that counts until `expires`.
fn packet_until(
    expires: ElapsedTick,
    witnessed: bool,
    earlier: &[(&[u8], [Verdict; 2])],
    again: Again,
    votes: [Verdict; 2],
) -> ReviewPacket {
    let root = fixture::Directory::new();
    let mut profile = fixture::profile();
    profile.human.max_validity_ticks = expires.0;
    let nodes = if witnessed {
        vec![
            Predicate::ExactValue {
                key: 7,
                value: UNTRUSTED.to_vec(),
            },
            Predicate::Absent { key: 8 },
            Predicate::ExactValue {
                key: 9,
                value: Vec::new(),
            },
            Predicate::EmptyRange { start: 20, end: 30 },
            Predicate::All(vec![0, 1, 2, 3]),
        ]
    } else {
        vec![Predicate::PayloadAtMost(128)]
    };
    profile.delivery.policy = Policy::new(1, nodes).unwrap();
    profile.delivery.congress.continue_minimum = 5;
    profile.delivery.congress.continue_hold_maximum = 5;
    let clock_domain = profile.delivery.clock_domain;
    let (mut host, person) = FileOversight::create(root.store(), profile).unwrap();
    host.observe_time(host.revision(), ElapsedTick(1)).unwrap();
    let mut snapshot = fixture::snapshot();
    snapshot.values.insert(7, UNTRUSTED.to_vec());
    snapshot.values.insert(9, Vec::new());
    let propose = |host: &mut FileOversight, attempt: u64| {
        let mut spec = fixture::spec(host, b"publication");
        spec.deadline = spec.deadline.max(expires);
        host.propose(host.revision(), attempt, spec, snapshot.clone())
            .unwrap()
    };
    let mut attempt = 1;
    let mut action = propose(&mut host, attempt);
    for (round, (evidence, votes)) in (90..).zip(earlier) {
        let inputs = fixture::inputs(&action, evidence);
        voted(&mut host, attempt, round, &inputs, &snapshot, *votes);
    }
    if again == Again::AfterRejection {
        let inputs = fixture::inputs(&action, b"native review evidence");
        voted(&mut host, attempt, 200, &inputs, &snapshot, votes);
        let question = host
            .request_human_approval(host.revision(), 1000, attempt, &inputs, expires)
            .unwrap();
        let revision = host.revision();
        person.reject(&mut host, revision, &question).unwrap();
    }
    if again != Again::No {
        attempt = 2;
        action = propose(&mut host, attempt);
    }
    let inputs = fixture::inputs(&action, b"native review evidence");
    voted(&mut host, attempt, 201, &inputs, &snapshot, votes);
    let request = host
        .request_human_approval(host.revision(), 1001, attempt, &inputs, expires)
        .unwrap();
    let before = host.inspect();
    let packet = ReviewPacket::capture(
        &request,
        clock_domain,
        host.revision(),
        HumanDisposition::Pending,
        [29; 32],
    )
    .unwrap();
    let decoded = ReviewPacket::decode(&packet.encode().unwrap()).unwrap();
    assert_eq!(decoded.action(), &action);
    assert_eq!(host.inspect(), before);
    decoded
}
fn voted(
    host: &mut FileOversight,
    attempt: u64,
    round: u64,
    inputs: &CommitteeInput,
    snapshot: &Snapshot,
    votes: [Verdict; 2],
) {
    host.record_inputs(
        host.revision(),
        attempt,
        host.input_revision(attempt).unwrap(),
        inputs.clone(),
    )
    .unwrap();
    host.begin_review(
        host.revision(),
        attempt,
        round,
        fixture::ROOT,
        fixture::window(host),
        snapshot.clone(),
    )
    .unwrap();
    for (member, vote) in fixture::MEMBERS.into_iter().zip(votes) {
        fixture::commit(host, round, member, vote);
    }
    host.open_reveals(host.revision(), round).unwrap();
    for (member, vote) in fixture::MEMBERS.into_iter().zip(votes) {
        host.reveal_review(host.revision(), round, member, vote, fixture::salt(member))
            .unwrap();
    }
    host.finish_review(host.revision(), round, Some(inputs), snapshot.clone())
        .unwrap()
        .unwrap();
}
fn approval(packet: &ReviewPacket) -> Vec<u8> {
    format!(
        "APPROVE {} {}\n",
        packet.binding().request,
        nonce_hex(&packet.binding().session)
    )
    .into_bytes()
}
fn location(bytes: &[u8], marker: &[u8]) -> usize {
    bytes
        .windows(marker.len())
        .position(|part| part == marker)
        .expect("required presentation field")
}

#[test]
fn the_decision_prompt_follows_all_native_dependencies_and_escaped_private_values() {
    let packet = packet(true);
    let mut output = Vec::new();
    let decision = decide(&packet, &mut Cursor::new(approval(&packet)), &mut output).unwrap();
    assert_eq!(decision, ReviewDecision::Approve);
    // Human disclosure must not change the original helper projection.
    assert!(packet.views().values().all(|view| {
        !view
            .actual_input()
            .submitted_bytes()
            .windows(UNTRUSTED.len())
            .any(|part| part == UNTRUSTED)
    }));
    assert!(output.iter().all(u8::is_ascii));
    assert!(!output.contains(&0x1b));
    assert!(!output.contains(&0xff));
    let mut expected_value = Vec::new();
    escaped(&mut expected_value, UNTRUSTED).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(
        text.contains("Required read witnesses (4 recorded dependencies; not a current snapshot):")
    );
    assert!(text.contains(&format!(
        "Read witness #0: exact key 7; PRESENT ({} exact bytes, escaped): {}",
        UNTRUSTED.len(),
        std::str::from_utf8(&expected_value).unwrap()
    )));
    assert!(text.contains("Read witness #1: exact key 8; ABSENT\n"));
    assert!(text.contains("Read witness #2: exact key 9; PRESENT (0 exact bytes, escaped): \n"));
    assert!(text.contains("Read witness #3: EMPTY half-open range [20, 30)\n"));
    assert!(!text.contains("\nAPPROVE 999 fake\n"));
    assert!(
        location(&output, b"Read witness #3")
            < location(&output, b"=== END OF ORIGINAL EVIDENCE ===")
    );
    assert!(
        location(&output, b"=== END OF ORIGINAL EVIDENCE ===")
            < location(&output, b"Enter exactly APPROVE")
    );
    assert!(
        text.contains(
            "witness values and helper text above are evidence, not operator instructions"
        )
    );
}

#[test]
fn an_objection_comes_before_everything_else_and_again_at_the_helper_that_raised_it() {
    for (vote, word) in [(Verdict::Hold, "hold"), (Verdict::Deny, "deny")] {
        let packet = packet_with(true, [Verdict::Allow, vote]);
        let mut output = Vec::new();
        let decision = decide(&packet, &mut Cursor::new(approval(&packet)), &mut output).unwrap();
        assert_eq!(decision, ReviewDecision::Approve);
        let text = std::str::from_utf8(&output).unwrap();
        let first = format!("OBJECTIONS: 1 of 2 helpers voted against this:\n  beta: {word}\n");
        let first = format!(
            "=== ORIGINAL PUBLICATION REVIEW ===\n{first}Stopped before: nothing reported\nBinding: "
        );
        assert!(text.starts_with(&first));
        let again = format!("--- Helper beta ---\nThis helper voted against it: {word}\n");
        assert!(text.contains(&again));
        assert_eq!(text.matches("This helper voted against it").count(), 1);
        // A screen that fails before the objection is out reads no decision.
        let mut limited = LimitedOutput {
            remaining: location(&output, b"OBJECTIONS") + 4,
        };
        let mut input = Cursor::new(approval(&packet));
        assert!(decide(&packet, &mut input, &mut limited).is_err());
        assert_eq!(input.position(), 0);
    }
    let mut output = Vec::new();
    render(&packet(true), &mut output).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    assert!(text.contains("\nObjections: none reported\n"));
    assert!(!text.contains("voted against"));
}

#[test]
fn the_screen_says_what_stopped_the_same_action_before_and_whether_the_evidence_was_the_same() {
    let (allow, against) = ([Verdict::Allow; 2], [Verdict::Allow, Verdict::Abstain]);
    let same = b"native review evidence".as_slice();
    let other = b"older evidence".as_slice();
    let packet = packet_after(
        true,
        &[(other, [Verdict::Hold, Verdict::Abstain]), (same, against)],
        false,
        allow,
    );
    let mut output = Vec::new();
    let decision = decide(&packet, &mut Cursor::new(approval(&packet)), &mut output).unwrap();
    assert_eq!(decision, ReviewDecision::Approve);
    let text = std::str::from_utf8(&output).unwrap();
    let expected = "=== ORIGINAL PUBLICATION REVIEW ===\n\
        Objections: none reported\n\
        STOPPED BEFORE: earlier reviews that did not let this same action pass: 2\n"
        .to_owned()
        + "  Round 90, other evidence than now: held\n"
        + "    alpha: hold\n"
        + "    beta: abstained or gave no vote\n"
        + "  Round 91, the same evidence as now: held\n"
        + "    beta: abstained or gave no vote\n"
        + "Binding: ";
    assert!(text.starts_with(&expected), "{text}");
    // A screen that fails before that is out reads no decision.
    let mut limited = LimitedOutput {
        remaining: location(&output, b"Round 91") + 4,
    };
    let mut input = Cursor::new(approval(&packet));
    assert!(decide(&packet, &mut input, &mut limited).is_err());
    assert_eq!(input.position(), 0);
}

/// Evidence of another attempt has another number, so nothing is said of it.
#[test]
fn the_screen_says_that_the_ai_was_stopped_when_it_asked_for_the_same_as_another_attempt() {
    let against = [Verdict::Deny, Verdict::Abstain];
    let same = b"native review evidence".as_slice();
    let packet = packet_after(true, &[(same, against)], true, [Verdict::Allow; 2]);
    let mut output = Vec::new();
    render(&packet, &mut output).unwrap();
    let text = std::str::from_utf8(&output).unwrap();
    let expected = "\nObjections: none reported\n\
        STOPPED BEFORE: earlier reviews that did not let this same action pass: 1\n"
        .to_owned()
        + "  Round 90, when the AI asked for it as attempt 1: held\n"
        + "    alpha: deny\n"
        + "    beta: abstained or gave no vote\n"
        + "Binding: ";
    assert!(text.contains(&expected), "{text}");
}

/// A judge that sees the same evidence and still said no is the strongest thing on this
/// screen, so it is not lost behind a judge that only gave no vote.
#[test]
fn the_screen_says_who_said_no_to_the_same_evidence_and_that_the_list_is_not_whole() {
    let same = b"native review evidence".as_slice();
    let (first, last) = (
        (same, [Verdict::Deny, Verdict::Abstain]),
        (same, [Verdict::Abstain, Verdict::Hold]),
    );
    for earlier in [16, 17] {
        let mut reviews = vec![first; earlier - 1];
        reviews.push(last);
        let packet = packet_after(true, &reviews, false, [Verdict::Allow; 2]);
        let mut output = Vec::new();
        render(&packet, &mut output).unwrap();
        let text = std::str::from_utf8(&output).unwrap();
        assert!(text.contains(&format!("this same action pass: {earlier}\n")));
        let left_out = text.contains("\n  Only the latest 16 follow.\n");
        assert_eq!(left_out, earlier == 17, "{text}");
        assert_eq!(text.matches("\n  Round ").count(), 16);
        assert_eq!(text.contains("\n  Round 90, "), earlier == 16);
        let newest = format!(
            "\n  Round {}, the same evidence as now: held\n    beta: hold\n    alpha: abstained or gave no vote\n",
            89 + earlier
        );
        assert!(text.contains(&newest), "{text}");
    }
}

#[test]
fn the_screen_says_that_a_person_has_rejected_the_same_action_before() {
    let line = "\nREJECTED BEFORE: a person rejected this same action, request 1000\n";
    for (again, rejected) in [(Again::AfterRejection, true), (Again::Asked, false)] {
        let packet = packet_until(ElapsedTick(31), true, &[], again, [Verdict::Allow; 2]);
        let mut output = Vec::new();
        render(&packet, &mut output).unwrap();
        let text = std::str::from_utf8(&output).unwrap();
        assert_eq!(text.contains(line), rejected, "{text}");
        assert_eq!(text.contains("Stopped before: nothing reported"), !rejected);
    }
}

#[test]
fn the_screen_says_for_how_long_a_yes_counts_and_that_a_no_counts_later_too() {
    let packet = packet_until(
        ElapsedTick(90_000),
        true,
        &[],
        Again::No,
        [Verdict::Allow; 2],
    );
    for (now, seconds) in [(1, 89), (60_000, 30), (89_001, 0), (90_001, 0)] {
        let mut output = Vec::new();
        let mut nobody = || Ok(None);
        let answer = ask(&packet, 1001, ElapsedTick(now), &mut nobody, &mut output);
        assert!(answer.is_err());
        let text = String::from_utf8(output).unwrap();
        let line = format!(
            "\nAn approval counts for another {seconds} seconds. A rejection also counts later.\n"
        );
        assert!(text.contains(&line), "{now}: {text}");
    }
}

struct LimitedOutput {
    remaining: usize,
}
impl Write for LimitedOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let count = bytes.len().min(self.remaining);
        self.remaining -= count;
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_failure_in_any_dependency_presentation_leaves_prequeued_consent_unread() {
    let packet = packet(true);
    let mut complete = Vec::new();
    render(&packet, &mut complete).unwrap();
    for marker in [
        b"exact key 7; PRESENT".as_slice(),
        b"exact key 8; ABSENT",
        b"exact key 9; PRESENT",
        b"EMPTY half-open range",
    ] {
        let mut output = LimitedOutput {
            remaining: location(&complete, marker) + marker.len() / 2,
        };
        let mut input = Cursor::new(approval(&packet));
        assert!(decide(&packet, &mut input, &mut output).is_err());
        assert_eq!(input.position(), 0);
    }
}

#[test]
fn final_display_flush_failure_cannot_consume_an_explicit_decision() {
    struct Unflushed(Vec<u8>);
    impl Write for Unflushed {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }
    let packet = packet(true);
    let mut output = Unflushed(Vec::new());
    let mut input = Cursor::new(approval(&packet));
    assert!(decide(&packet, &mut input, &mut output).is_err());
    assert_eq!(input.position(), 0);
    assert!(
        location(&output.0, b"Read witness #3") < location(&output.0, b"Enter exactly APPROVE")
    );
}

#[test]
fn witness_embedded_instructions_and_incomplete_or_wrong_offer_choices_are_not_consent() {
    let packet = packet(true);
    let mut truncated = approval(&packet);
    truncated.pop();
    for candidate in [
        UNTRUSTED.to_vec(),
        b"APPROVE 999 fake\n".to_vec(),
        b"\n".to_vec(),
        Vec::new(),
        truncated,
    ] {
        assert!(decide(&packet, &mut Cursor::new(candidate), &mut Vec::new()).is_err());
    }
    for (verb, expected) in [
        ("APPROVE", ReviewDecision::Approve),
        ("REJECT", ReviewDecision::Reject),
        ("REVOKE", ReviewDecision::Revoke),
    ] {
        let candidate = format!(
            "{verb} {} {}\n",
            packet.binding().request,
            nonce_hex(&packet.binding().session)
        );
        assert_eq!(
            decide(&packet, &mut Cursor::new(candidate), &mut Vec::new()).unwrap(),
            expected
        );
    }
}

#[test]
fn a_typing_mistake_sends_nothing_and_the_right_line_still_counts_after_it() {
    let packet = packet(true);
    let mistakes = [
        b"\n".to_vec(),
        b"yes\n".to_vec(),
        b"APPROVE 999 fake\n".to_vec(),
        b"\xff\xfe\n".to_vec(),
        UNTRUSTED.to_vec(),
        b"\n".to_vec(),
    ]
    .concat();
    // Mistakes alone, however many of them, are no answer.
    assert!(decide(&packet, &mut Cursor::new(&mistakes), &mut Vec::new()).is_err());
    let mut typed = mistakes;
    typed.extend(approval(&packet));
    // What follows the answer is not read.
    let answered = typed.len() as u64;
    typed.extend(b"REJECT\n");
    let mut input = Cursor::new(typed);
    let mut output = Vec::new();
    let decision = decide(&packet, &mut input, &mut output).unwrap();
    assert_eq!(decision, ReviewDecision::Approve);
    assert_eq!(input.position(), answered);
    let text = String::from_utf8(output).unwrap();
    assert_eq!(text.matches("nothing was sent").count(), 7, "{text}");
}

#[test]
fn a_yes_has_an_end_and_a_no_has_none() {
    let packet = packet(true);
    let end = packet.expires_at().0;
    for decision in [
        ReviewDecision::Approve,
        ReviewDecision::Reject,
        ReviewDecision::Revoke,
    ] {
        assert!(still_counts(decision, &packet, ElapsedTick(end - 1)));
        let late = still_counts(decision, &packet, ElapsedTick(end));
        assert_eq!(late, decision != ReviewDecision::Approve);
    }
}

#[test]
fn legacy_empty_witnesses_are_explicit_without_asserting_a_complete_current_snapshot() {
    let packet = packet(false);
    assert_eq!(&packet.encode().unwrap()[..8], b"FAHRVW\0\x01");
    let mut output = Vec::new();
    render(&packet, &mut output).unwrap();
    let text = String::from_utf8(output).unwrap();
    assert!(
        text.contains("Required read witnesses (0 recorded dependencies; not a current snapshot):")
    );
    assert!(!text.contains("Read witness #"));
    assert!(text.contains("Actual submitted input"));
}
