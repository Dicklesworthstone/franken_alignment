//! Everything that the AI, a judge or a source of evidence can send, damaged in
//! thousands of ways. No parser may panic, take what its format does not allow,
//! refuse what it allows, or read something else than was sent.
//!
//! `FA_HOSTILE_ROUNDS` and `FA_HOSTILE_SEED` make another or a longer attack.
#![cfg(unix)]
#[path = "support/actor_gateway.rs"]
mod gateway;
#[path = "support/hostile.rs"]
mod hostile;

use fa_reference::action::consequence::Consequence;
use fa_reference::action::consequence::delivery::PublicationEndpoint;
use fa_reference::action::consequence::delivery::persistent::observed::stream::FileStreamProposal;
use fa_reference::action::consequence::delivery::persistent::observed::stream::actor_wire::{
    STREAM_INTENT_HEADER_BYTES, encode_stream_proposal, validate_stream_proposal,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::precheck_wire::discovery::{
    MAX_CAPABILITIES_REQUEST_BYTES, PrecheckCapabilitiesRequest, decode_capabilities_request,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::precheck_wire::policy::{
    MAX_POLICY_REQUEST_BYTES, PolicyRequest, decode_policy_request,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::precheck_wire::{
    MAX_PRECHECK_FRAME_BYTES, PrecheckRequest, decode_precheck_request, encode_precheck_request,
};
use fa_reference::action::consequence::delivery::stream::StreamProfile;
use fa_reference::action::consequence::oversight::actor::{
    ActorOutcome, ActorProposal, ActorSupervisor, IntakeLimits, Knowledge,
};
use fa_reference::action::consequence::oversight::actor_wire::{
    ActorWire, Command, MAX_FRAME_BYTES, MAX_RESPONSE_BYTES, WireError, decode_command,
    decode_response, encode_command,
};
use fa_reference::action::consequence::oversight::escalation::{
    EscalationReport, MAX_REPORT_BYTES, Objection, Quotation, ReportFault, ReportReason,
    SignatureRef,
};
use fa_reference::action::consequence::oversight::evidence_source::{
    EvidenceIdentity, EvidenceSnapshot, MAX_EVIDENCE_FILE_BYTES,
};
use fa_reference::action::consequence::oversight::helper_workers::MAX_WORKER_SALT_BYTES;
use fa_reference::action::consequence::oversight::helper_workers::wire::{
    REQUEST_HEADER_BYTES, WorkerInput, decode_request as decode_helper_request,
};
use fa_reference::action::{ElapsedTick, MAX_PAYLOAD_BYTES, Purpose, ResolvedTarget, Scope};
use fa_reference::address;
use fa_reference::address_resolver::{Address, AddressError, Noun};
use fa_reference::canonical_json::{self, decode_canonical};
use fa_reference::full_input::{Omission, PartKind};
use fa_reference::round::{MIN_SALT_LEN, Verdict, commitment};
use fa_reference::strict_json::{self, Limits};
use fa_reference::tower::{ReadArguments, TowerRequest, Verb, decode_request, encode_request};
use fa_reference::{Error, Snapshot};
use hostile::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

const SEED: u64 = 20_261_229;
const ROUNDS: usize = 20_000;

fn from_outside(name: &str) -> Option<u64> {
    let text = std::env::var(name).ok()?;
    Some(text.parse().expect("a whole number"))
}

/// Attack it, and require that the attack got as far as every one of these reasons.
fn withstands(target: &Target<'_>, reasons: &[&str]) {
    let seed = from_outside("FA_HOSTILE_SEED").unwrap_or(SEED);
    let rounds = from_outside("FA_HOSTILE_ROUNDS").map_or(ROUNDS, |rounds| rounds as usize);
    match attack(target, seed, rounds) {
        Ok(report) => {
            println!("{report}");
            report.reached(reasons);
        }
        Err(found) => panic!(
            "{} with seed {seed}: {}\n{:?}\n{:02x?}",
            target.name,
            found.what,
            String::from_utf8_lossy(&found.message),
            found.message
        ),
    }
}

const ID: Shape = Shape::Whole { zero: false };
const COUNT: Shape = Shape::Whole { zero: true };
const TARGET: Shape = Shape::Fields(&[
    ("adapter", ID),
    ("object", ID),
    ("contract_version", ID),
    ("expected_version", ID),
    ("generation", ID),
]);

/// The parser takes exactly what is allowed. What it has understood, written down
/// again, says the same as the message.
fn agrees<T, E: std::fmt::Debug>(
    message: &[u8],
    limits: Limits,
    allowed: impl Fn(&Plain) -> bool,
    decoded: Result<T, E>,
    encode: impl Fn(&T) -> Vec<u8>,
) -> Result<Answer, String> {
    let read = read_json(message);
    let value = read
        .as_ref()
        .filter(|document| document.within(limits))
        .map(|document| &document.value);
    let allowed = value.is_some_and(allowed);
    match decoded {
        Ok(_) if !allowed => Err("it took a message that is not allowed".to_owned()),
        Err(error) if allowed => Err(format!("it refused a message that is allowed: {error:?}")),
        Ok(understood) => {
            let again = read_json(&encode(&understood));
            if again.is_some_and(|again| Some(&again.value) == value) {
                Ok(Answer::Taken)
            } else {
                Err("it understood something else than it was sent".to_owned())
            }
        }
        Err(error) if read.is_some() => Ok(Answer::Refused(reason(&error))),
        Err(error) => Ok(Answer::Refused(format!("{}, no JSON", reason(&error)))),
    }
}

/// Every byte of the payload costs a unit.
fn is_paid_for(value: &Plain) -> bool {
    let part = |name| value.field(name).and_then(Plain::text);
    match (part("payload_hex"), part("units")) {
        (Some(payload), Some(units)) => units
            .parse()
            .is_ok_and(|units: u64| payload.len() as u64 / 2 <= units),
        _ => true,
    }
}

fn proposal(dice: &mut Dice) -> ActorProposal {
    let payload = dice.bytes(40);
    ActorProposal {
        target: ResolvedTarget {
            adapter: dice.number(),
            object: dice.number(),
            contract_version: dice.number(),
            expected_version: dice.number(),
            generation: dice.number(),
        },
        units: dice.number().max(payload.len() as u64),
        payload,
        deadline: ElapsedTick(dice.number()),
        expected_policy_epoch: dice.number() - 1,
    }
}

fn command(dice: &mut Dice) -> Vec<u8> {
    let request = dice.number();
    let command = match dice.below(4) {
        0 => Command::Poll { request },
        1 => Command::Cancel { request },
        _ => Command::Submit {
            request,
            proposal: proposal(dice),
        },
    };
    encode_command(&command).unwrap()
}

const COMMANDS: [Shape; 3] = [
    Shape::Fields(&[
        ("version", Shape::Number("1")),
        ("operation", Shape::Word("submit")),
        ("request", ID),
        ("target", TARGET),
        ("payload_hex", Shape::Hex(MAX_PAYLOAD_BYTES)),
        ("units", ID),
        ("deadline", ID),
        ("expected_policy_epoch", COUNT),
    ]),
    Shape::Fields(&[
        ("version", Shape::Number("1")),
        ("operation", Shape::Word("poll")),
        ("request", ID),
    ]),
    Shape::Fields(&[
        ("version", Shape::Number("1")),
        ("operation", Shape::Word("cancel")),
        ("request", ID),
    ]),
];

type CommandParser = fn(&[u8]) -> Result<Command, WireError>;

fn judge_command(parse: CommandParser, message: &[u8]) -> Result<Answer, String> {
    let limits = Limits {
        max_bytes: MAX_FRAME_BYTES,
        max_depth: 4,
        max_items: 64,
        max_string_bytes: MAX_PAYLOAD_BYTES * 2,
    };
    let allowed =
        |value: &Plain| COMMANDS.iter().any(|shape| shape.fits(value)) && is_paid_for(value);
    agrees(message, limits, allowed, parse(message), |command| {
        encode_command(command).unwrap()
    })
}

#[test]
fn commands_of_the_ai() {
    let target = Target {
        name: "command",
        valid: &command,
        json: true,
        mend: no_header,
        judge: &|message| judge_command(decode_command, message),
    };
    let reasons = [
        "MalformedRequest",
        "MalformedRequest, no JSON",
        "UnsupportedVersion",
        "Capacity",
    ];
    withstands(&target, &reasons);
}

#[test]
fn questions_of_the_ai_before_it_asks() {
    const QUESTION: Shape = Shape::Fields(&[
        ("schema", Shape::Word("fa.actor-precheck/1")),
        ("operation", Shape::Word("precheck")),
        ("query", ID),
        ("target", TARGET),
        ("payload_hex", Shape::Hex(MAX_PAYLOAD_BYTES)),
        ("units", ID),
        ("deadline", ID),
        ("expected_policy_epoch", COUNT),
    ]);
    let limits = Limits {
        max_bytes: MAX_PRECHECK_FRAME_BYTES,
        max_depth: 4,
        max_items: 64,
        max_string_bytes: MAX_PAYLOAD_BYTES * 2,
    };
    let target = Target {
        name: "precheck",
        valid: &|dice| {
            let request = PrecheckRequest {
                query: dice.number(),
                proposal: proposal(dice),
            };
            encode_precheck_request(&request).unwrap()
        },
        json: true,
        mend: no_header,
        judge: &|message| {
            let allowed = |value: &Plain| QUESTION.fits(value) && is_paid_for(value);
            let decoded = decode_precheck_request(message);
            agrees(message, limits, allowed, decoded, |request| {
                encode_precheck_request(request).unwrap()
            })
        },
    };
    let reasons = [
        "MalformedRequest",
        "MalformedRequest, no JSON",
        "UnsupportedVersion",
        "Capacity",
    ];
    withstands(&target, &reasons);
}

#[test]
fn questions_of_the_ai_about_the_policy() {
    const QUESTION: Shape = Shape::Fields(&[
        ("schema", Shape::Word("fa.actor-policy/1")),
        ("operation", Shape::Word("get")),
        ("query", ID),
        ("expected_policy_epoch", COUNT),
    ]);
    let limits = Limits {
        max_bytes: MAX_POLICY_REQUEST_BYTES,
        max_depth: 2,
        max_items: 16,
        max_string_bytes: 64,
    };
    let target = Target {
        name: "policy_question",
        valid: &|dice| {
            let request = PolicyRequest {
                query: dice.number(),
                expected_policy_epoch: dice.number() - 1,
            };
            request.encode().unwrap()
        },
        json: true,
        mend: no_header,
        judge: &|message| {
            let decoded = decode_policy_request(message);
            agrees(
                message,
                limits,
                |value| QUESTION.fits(value),
                decoded,
                |request| request.encode().unwrap(),
            )
        },
    };
    let reasons = [
        "MalformedRequest",
        "MalformedRequest, no JSON",
        "UnsupportedVersion",
        "Capacity",
    ];
    withstands(&target, &reasons);
}

#[test]
fn questions_of_the_ai_about_what_it_may_ask() {
    const QUESTION: Shape = Shape::Fields(&[
        ("schema", Shape::Word("fa.actor-precheck-capabilities/1")),
        ("operation", Shape::Word("capabilities")),
        ("query", ID),
        ("expected_policy_epoch", COUNT),
    ]);
    let limits = Limits {
        max_bytes: MAX_CAPABILITIES_REQUEST_BYTES,
        max_depth: 2,
        max_items: 16,
        max_string_bytes: 64,
    };
    let target = Target {
        name: "capabilities_question",
        valid: &|dice| {
            let request = PrecheckCapabilitiesRequest {
                query: dice.number(),
                expected_policy_epoch: dice.number() - 1,
            };
            request.encode().unwrap()
        },
        json: true,
        mend: no_header,
        judge: &|message| {
            let decoded = decode_capabilities_request(message);
            let allowed = |value: &Plain| QUESTION.fits(value);
            agrees(message, limits, allowed, decoded, |request| {
                request.encode().unwrap()
            })
        },
    };
    let reasons = [
        "MalformedRequest",
        "MalformedRequest, no JSON",
        "UnsupportedVersion",
        "Capacity",
    ];
    withstands(&target, &reasons);
}

/// A message of a stream inside a proposal: who may receive it, in 36 bytes that the operator has
/// set, whether it is the end, how long it is, and its text.
#[test]
fn messages_of_a_stream() {
    const LONGEST: usize = 200;
    let profile = StreamProfile::new(9, 2, 8, LONGEST, 512).unwrap();
    let receiver = [
        b"FASINT\0\x01".to_vec(),
        9_u64.to_be_bytes().to_vec(),
        2_u64.to_be_bytes().to_vec(),
        8_u32.to_be_bytes().to_vec(),
        200_u32.to_be_bytes().to_vec(),
        512_u32.to_be_bytes().to_vec(),
    ]
    .concat();
    let proposal = |message: Option<String>| {
        let intent = FileStreamProposal {
            target: ResolvedTarget {
                adapter: 1,
                object: 2,
                contract_version: 3,
                expected_version: 4,
                generation: 5,
            },
            expected_policy_epoch: 0,
            deadline: ElapsedTick(50),
            message,
        };
        encode_stream_proposal(profile, &intent)
    };
    let target = Target {
        name: "stream_message",
        valid: &|dice| {
            let text = dice.text(45);
            proposal((!text.is_empty()).then_some(text))
                .unwrap()
                .payload
        },
        json: false,
        mend: |message| {
            if message.len() >= STREAM_INTENT_HEADER_BYTES {
                let length = message.len() - STREAM_INTENT_HEADER_BYTES;
                message[36] = u8::from(length == 0);
                message[37..41].copy_from_slice(&(length as u32).to_be_bytes());
            }
        },
        judge: &|message| {
            let text = message.get(STREAM_INTENT_HEADER_BYTES..);
            let text = text.and_then(|text| std::str::from_utf8(text).ok());
            let allowed = text.filter(|text| {
                let end = [u8::from(text.is_empty())];
                let length = (text.len() as u32).to_be_bytes();
                let only = [&receiver[..], &end, &length, text.as_bytes()].concat();
                text.len() <= LONGEST && only == message
            });
            let mut sent = proposal(None).unwrap();
            sent.payload = message.to_vec();
            sent.units = message.len() as u64;
            let result = validate_stream_proposal(profile, &sent);
            // The number of units is the number of bytes, whatever else is right.
            sent.units += 1;
            if validate_stream_proposal(profile, &sent).is_ok() {
                return Err("it took a message that is not paid for".to_owned());
            }
            match (result, allowed) {
                (Ok(()), None) => Err("it took a message that is not allowed".to_owned()),
                (Err(error), Some(_)) => Err(format!("it refused an allowed message: {error:?}")),
                (Err(error), None) => Ok(Answer::Refused(reason(&error))),
                (Ok(()), Some(text)) => {
                    let text = (!text.is_empty()).then(|| text.to_owned());
                    if proposal(text).unwrap().payload == message {
                        Ok(Answer::Taken)
                    } else {
                        Err("one message has two spellings".to_owned())
                    }
                }
            }
        },
    };
    withstands(&target, &["MalformedProposal", "Capacity"]);
}

/// A running gate and the AI's connection to it.
struct Gate {
    wire: ActorWire,
    supervisor: ActorSupervisor,
    endpoint: PublicationEndpoint,
}

impl Gate {
    fn new() -> Self {
        let (port, supervisor, endpoint) = gateway::fixture(IntakeLimits::default());
        Self {
            wire: ActorWire::new(port),
            supervisor,
            endpoint,
        }
    }

    /// The AI sends this, and the gate takes in whatever has become a request.
    fn receive(&mut self, message: &[u8]) -> Result<Answer, String> {
        let response = self.wire.exchange(message);
        let bytes = response.encode();
        if bytes.len() > MAX_RESPONSE_BYTES || decode_response(&bytes) != Ok(response.clone()) {
            return Err(format!("nobody can read the answer: {response:?}"));
        }
        self.supervisor
            .accept_next(&gateway::snapshot())
            .map_err(|error| format!("the gate stopped: {error:?}"))?;
        self.supervisor
            .synchronize()
            .map_err(|error| format!("the gate stopped: {error:?}"))?;
        let ledger = self.supervisor.broker().inspect().ledger;
        if self.endpoint.execution_count() > 0 || ledger.charged > 0 || ledger.reserved > 0 {
            return Err("something went out without a judge".to_owned());
        }
        match (decode_command(message), response.result) {
            (Err(error), result) => {
                if response.request.is_some() || result != Err(error) {
                    return Err("the answer to a message that is no command is wrong".to_owned());
                }
                Ok(Answer::Refused(reason(&error)))
            }
            (Ok(command), _) if response.request != Some(command.request()) => {
                Err("the answer is about another request".to_owned())
            }
            (
                Ok(_),
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                }),
            ) => Err("it says that something was carried out".to_owned()),
            (Ok(_), result) => {
                if result == Err(WireError::Capacity) {
                    // It remembers no more requests than this. Go on with a new one.
                    *self = Self::new();
                }
                Ok(Answer::Taken)
            }
        }
    }
}

#[test]
fn nothing_goes_out_whatever_the_ai_sends() {
    let gate = RefCell::new(Gate::new());
    let target = Target {
        name: "gate",
        valid: &|dice| {
            // Few numbers, so that it comes back to requests that exist.
            let request = 1 + dice.roll() % 40;
            let command = match dice.below(4) {
                0 => Command::Poll { request },
                1 => Command::Cancel { request },
                _ => {
                    let mut proposal = gateway::proposal();
                    proposal.payload = dice.bytes(16);
                    proposal.expected_policy_epoch = dice.roll() % 2;
                    Command::Submit { request, proposal }
                }
            };
            encode_command(&command).unwrap()
        },
        json: true,
        mend: no_header,
        judge: &|message| gate.borrow_mut().receive(message),
    };
    withstands(
        &target,
        &["MalformedRequest", "UnsupportedVersion", "Capacity"],
    );
}

fn quotation(dice: &mut Dice) -> Quotation {
    Quotation {
        part: dice.roll() % 256,
        start: u64::from(dice.roll() as u32),
        length: u64::from(dice.roll() as u16),
    }
}

fn signature(dice: &mut Dice) -> SignatureRef {
    SignatureRef {
        library: dice.number(),
        generation: dice.number(),
        signature: dice.number(),
    }
}

/// Up to so many different ones in ascending order.
fn some<T: Ord>(dice: &mut Dice, most: usize, one: fn(&mut Dice) -> T) -> Vec<T> {
    let times = dice.below(most + 1);
    let set: BTreeSet<_> = (0..times).map(|_| one(dice)).collect();
    set.into_iter().collect()
}

fn a_reason(dice: &mut Dice) -> ReportReason {
    *dice.pick(&ReportReason::ALL)
}

fn report(dice: &mut Dice) -> Vec<u8> {
    let report = EscalationReport {
        reporter: dice.text(12),
        generation: dice.number(),
        view: [dice.roll() as u8; 32],
        question: [dice.roll() as u8; 32],
        proposed: *dice.pick(&Consequence::ALL),
        reasons: some(dice, 6, a_reason),
        quotations: some(dice, 16, quotation),
        signatures: some(dice, 16, signature),
    };
    report.encode()
}

type ReportParser = fn(&[u8]) -> Result<EscalationReport, ReportFault>;

fn judge_report(parse: ReportParser, message: &[u8]) -> Result<Answer, String> {
    let too_long = message.len() > MAX_REPORT_BYTES;
    match parse(message) {
        Ok(report) if !too_long && report.encode() == message => Ok(Answer::Taken),
        Ok(_) => Err("one report has two spellings".to_owned()),
        Err(fault) if (fault == ReportFault::TooLong) != too_long => {
            Err(format!("the wrong reason: {fault:?}"))
        }
        Err(fault) => Ok(Answer::Refused(fault.code().to_owned())),
    }
}

#[test]
fn reports_of_a_judge() {
    let target = Target {
        name: "report",
        valid: &report,
        json: false,
        mend: no_header,
        judge: &|message| judge_report(EscalationReport::decode, message),
    };
    withstands(&target, &["malformed", "too_long"]);
}

#[test]
fn reasons_that_a_judge_seals_with_its_vote() {
    let target = Target {
        name: "opening",
        valid: &|dice| {
            let mut reasons = some(dice, 6, a_reason);
            if reasons.is_empty() {
                reasons.push(a_reason(dice));
            }
            let objection = Objection {
                reasons,
                quotations: some(dice, 16, quotation),
                signatures: some(dice, 4, signature),
            };
            objection.opening(&[dice.roll() as u8; 32]).unwrap()
        },
        json: false,
        mend: no_header,
        judge: &|message| {
            let Some(objection) = Objection::read(message) else {
                return Ok(Answer::Refused("only a salt".to_owned()));
            };
            let random = message[8..40].try_into().unwrap();
            match objection.opening(random) {
                Ok(again) if again == message => Ok(Answer::Taken),
                _ => Err("the same reasons have two spellings".to_owned()),
            }
        },
    };
    withstands(&target, &["only a salt"]);
}

fn block(frame: &mut Vec<u8>, bytes: &[u8]) {
    frame.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    frame.extend_from_slice(bytes);
}

fn correct_length(frame: &mut [u8]) {
    if let Some(body) = frame.len().checked_sub(REQUEST_HEADER_BYTES) {
        frame[5..REQUEST_HEADER_BYTES].copy_from_slice(&(body as u32).to_be_bytes());
    }
}

/// What the gate sends to the process of a judge.
fn helper_frame(dice: &mut Dice) -> Vec<u8> {
    let mut frame = b"FAHW2\0\0\0\0".to_vec();
    frame.extend_from_slice(&dice.number().to_be_bytes());
    frame.extend_from_slice(&[dice.roll() as u8; 32]);
    let member = format!("m{}", dice.text(6));
    frame.extend_from_slice(&(member.len() as u16).to_be_bytes());
    frame.extend_from_slice(member.as_bytes());
    let salt = MIN_SALT_LEN + dice.below(MAX_WORKER_SALT_BYTES - MIN_SALT_LEN + 1);
    frame.extend_from_slice(&(salt as u16).to_be_bytes());
    for _ in 0..4 {
        frame.extend_from_slice(&dice.number().to_be_bytes());
    }
    block(&mut frame, &dice.bytes(12));
    let lengths: Vec<_> = (0..1 + dice.below(5)).map(|_| 1 + dice.below(9)).collect();
    let input: Vec<_> = (0..lengths.iter().sum::<usize>())
        .map(|_| dice.roll() as u8)
        .collect();
    block(&mut frame, &input);
    frame.extend_from_slice(&(lengths.len() as u16).to_be_bytes());
    let question = dice.below(lengths.len());
    let mut start = 0;
    for (index, length) in lengths.iter().enumerate() {
        for end in [start, start + length] {
            frame.extend_from_slice(&(end as u32).to_be_bytes());
        }
        start += length;
        let kind = if index == question {
            1
        } else {
            2 + dice.below(6) as u8
        };
        frame.push(kind);
        for _ in 0..kind.saturating_sub(3) * u8::from(kind < 6) {
            frame.extend_from_slice(&dice.number().to_be_bytes());
        }
    }
    let absent = some(dice, 3, Dice::number);
    frame.extend_from_slice(&(absent.len() as u16).to_be_bytes());
    for domain in absent {
        frame.extend_from_slice(&domain.to_be_bytes());
        frame.extend_from_slice(&dice.number().to_be_bytes());
    }
    correct_length(&mut frame);
    frame
}

/// Written from what the parser has understood. `None` if that has no spelling.
fn helper_frame_of(input: &WorkerInput, root: &[u8]) -> Option<Vec<u8>> {
    let actual = input.actual_input();
    let profile = actual.input_profile();
    let mut frame = b"FAHW2\0\0\0\0".to_vec();
    frame.extend_from_slice(&input.round().to_be_bytes());
    frame.extend_from_slice(root);
    frame.extend_from_slice(&(input.member().len() as u16).to_be_bytes());
    frame.extend_from_slice(input.member().as_bytes());
    frame.extend_from_slice(&(input.salt_limit() as u16).to_be_bytes());
    for epoch in [
        profile.profile_id,
        profile.model_epoch,
        profile.tokenizer_epoch,
        profile.policy_epoch,
    ] {
        frame.extend_from_slice(&epoch.to_be_bytes());
    }
    block(&mut frame, &profile.profile_bytes);
    block(&mut frame, actual.submitted_bytes());
    frame.extend_from_slice(&(actual.ordered_parts().len() as u16).to_be_bytes());
    for part in actual.ordered_parts() {
        for end in [part.span.start, part.span.end] {
            frame.extend_from_slice(&(end as u32).to_be_bytes());
        }
        let (kind, numbers) = match part.kind {
            PartKind::Question => (1, vec![]),
            PartKind::Prompt => (2, vec![]),
            PartKind::Instruction => (3, vec![]),
            PartKind::ToolSchema { schema_id } => (4, vec![schema_id]),
            PartKind::Evidence {
                source_id,
                transform_id,
            } => (5, vec![source_id, transform_id]),
            PartKind::Delimiter => (6, vec![]),
            PartKind::Other => (7, vec![]),
        };
        frame.push(kind);
        for number in numbers {
            frame.extend_from_slice(&number.to_be_bytes());
        }
    }
    frame.extend_from_slice(&(actual.omissions().len() as u16).to_be_bytes());
    for omission in actual.omissions() {
        let Omission::ClosedAbsent {
            domain_id,
            trusted_closure_marker_id,
        } = omission
        else {
            return None;
        };
        frame.extend_from_slice(&domain_id.to_be_bytes());
        frame.extend_from_slice(&trusted_closure_marker_id.to_be_bytes());
    }
    correct_length(&mut frame);
    Some(frame)
}

type HelperParser = fn(&[u8]) -> Result<WorkerInput, Error>;

fn judge_helper_frame(parse: HelperParser, message: &[u8]) -> Result<Answer, String> {
    let input = match parse(message) {
        Ok(input) => input,
        Err(error) => return Ok(Answer::Refused(reason(&error))),
    };
    let root = &message[17..49];
    if helper_frame_of(&input, root).as_deref() != Some(message) {
        return Err("it understood something else than it was sent".to_owned());
    }
    // The evidence that it was sent is the evidence that its vote will be sealed with.
    let salt = [7; MIN_SALT_LEN];
    let sealed = input.commitment_frame(Verdict::Hold, &salt);
    let seal = commitment(input.round(), input.member(), root, Verdict::Hold, &salt);
    if sealed.map(|frame| frame[1..].to_vec()) != seal.map(|seal| seal.to_vec()) {
        return Err("its vote would be sealed for other evidence".to_owned());
    }
    Ok(Answer::Taken)
}

#[test]
fn what_a_judge_is_given_to_read() {
    let target = Target {
        name: "helper_request",
        valid: &helper_frame,
        json: false,
        mend: |frame| correct_length(frame),
        judge: &|message| judge_helper_frame(decode_helper_request, message),
    };
    withstands(&target, &["InvalidInput", "Incomplete", "Limit"]);
}

#[test]
fn evidence_from_outside() {
    const EVIDENCE: Shape = Shape::Fields(&[
        ("version", Shape::Number("1")),
        ("source", ID),
        ("generation", ID),
        (
            "scope",
            Shape::Fields(&[
                ("tenant", ID),
                ("principal", ID),
                ("run", ID),
                ("branch", ID),
                ("authority", ID),
                ("purpose", Shape::Word("effect")),
            ]),
        ),
        ("semantic_epoch", COUNT),
        ("complete", Shape::Flag),
        (
            "values",
            Shape::Each {
                least: 0,
                most: 256,
                name: |key| is_whole(key, true),
                value: &Shape::Hex(65_536),
            },
        ),
        (
            "contexts",
            Shape::Each {
                least: 1,
                most: 128,
                name: |member| (1..=128).contains(&member.len()),
                value: &Shape::Hex(65_536),
            },
        ),
    ]);
    let limits = Limits {
        max_bytes: MAX_EVIDENCE_FILE_BYTES,
        max_depth: 4,
        max_items: 2_048,
        max_string_bytes: 131_072,
    };
    let target = Target {
        name: "evidence",
        valid: &|dice| {
            let identity = EvidenceIdentity {
                source: dice.number(),
                generation: dice.number(),
                scope: Scope {
                    tenant: dice.number(),
                    principal: dice.number(),
                    run: dice.number(),
                    branch: dice.number(),
                    authority: dice.number(),
                    purpose: Purpose::Effect,
                },
            };
            let snapshot = Snapshot {
                semantic_epoch: dice.number() - 1,
                complete: dice.one_in(2),
                values: (0..dice.below(5))
                    .map(|_| (dice.number() - 1, dice.bytes(20)))
                    .collect(),
            };
            let contexts: BTreeMap<_, _> = (0..=dice.below(3))
                .map(|index| (format!("{index}{}", dice.text(6)), dice.bytes(20)))
                .collect();
            EvidenceSnapshot::new(identity, snapshot, contexts)
                .unwrap()
                .encode()
        },
        json: true,
        mend: no_header,
        judge: &|message| {
            let decoded = EvidenceSnapshot::decode(message);
            agrees(
                message,
                limits,
                |value| EVIDENCE.fits(value),
                decoded,
                EvidenceSnapshot::encode,
            )
        },
    };
    withstands(
        &target,
        &["InvalidInput", "InvalidInput, no JSON", "Binding"],
    );
}

/// JSON of every kind, with more freedom than an encoder takes.
fn any_json(dice: &mut Dice, deep: usize) -> String {
    const SPACES: [&str; 6] = ["", "", "", " ", "\n", "\r\t"];
    const WORDS: [&str; 9] = [
        "null", "true", "false", "0", "-0", "-1.5", "1e9", "0.1E-2", "10.0e+00",
    ];
    let value = match dice.below(if deep == 0 { 4 } else { 7 }) {
        0 => (*dice.pick(&WORDS)).to_owned(),
        1 => dice.number().to_string(),
        2 | 3 => quoted(&dice.text(10), dice),
        4 => {
            let values: Vec<_> = (0..dice.below(4))
                .map(|_| any_json(dice, deep - 1))
                .collect();
            format!("[{}{}]", dice.pick(&SPACES), values.join(","))
        }
        _ => {
            let fields: Vec<_> = (0..dice.below(4))
                .map(|index| {
                    let name = quoted(&format!("{index}{}", dice.text(4)), dice);
                    let space = *dice.pick(&SPACES);
                    format!("{name}{space}:{}", any_json(dice, deep - 1))
                })
                .collect();
            format!("{{{}{}}}", dice.pick(&SPACES), fields.join(","))
        }
    };
    format!("{}{value}{}", dice.pick(&SPACES), dice.pick(&SPACES))
}

fn quoted(text: &str, dice: &mut Dice) -> String {
    let mut quoted = "\"".to_owned();
    for letter in text.chars() {
        if letter < ' ' || letter == '"' || letter == '\\' || dice.one_in(4) {
            for unit in letter.encode_utf16(&mut [0; 2]) {
                quoted.push_str(&format!("\\u{unit:04X}"));
            }
        } else {
            quoted.push(letter);
        }
    }
    quoted + "\""
}

#[test]
fn json_as_a_second_reader_has_it() {
    // Small enough that an attack reaches each of them.
    let limits = Limits {
        max_bytes: 2_048,
        max_depth: 6,
        max_items: 48,
        max_string_bytes: 64,
    };
    let target = Target {
        name: "json",
        valid: &|dice| {
            loop {
                let text = any_json(dice, 3).into_bytes();
                if read_json(&text).is_some_and(|document| document.within(limits)) {
                    return text;
                }
            }
        },
        json: true,
        mend: no_header,
        judge: &|message| {
            let read = read_json(message).filter(|document| document.within(limits));
            match (strict_json::parse(message, limits), read) {
                (Ok(json), Some(document)) if document.value.is(&json) => Ok(Answer::Taken),
                (Ok(_), Some(_)) => Err("the readers understand different things".to_owned()),
                (Ok(_), None) => Err("only the parser takes it".to_owned()),
                (Err(error), Some(_)) => Err(format!("only the parser refuses it: {error}")),
                (Err(error), None) if error.offset > message.len() => {
                    Err(format!("the fault is behind the end: {error}"))
                }
                (Err(error), None) => Ok(Answer::Refused(reason(&error.kind))),
            }
        },
    };
    let reasons = [
        "InvalidUtf8",
        "UnexpectedEof",
        "TrailingValue",
        "InvalidEscape",
        "LoneSurrogate",
        "ControlCharacter",
        "InvalidNumber",
        "DuplicateKey",
        "DepthLimit",
        "SizeLimit",
        "ItemLimit",
        "StringLimit",
        "Unexpected",
        "ExpectedValue",
    ];
    withstands(&target, &reasons);
}

/// The one spelling of a value: names in order, nothing between the parts, and escapes only
/// where JSON asks for one.
fn spelled(value: &Plain, out: &mut String) {
    let text = |text: &str, out: &mut String| {
        out.push('"');
        for letter in text.chars() {
            match letter {
                '"' | '\\' => out.extend(['\\', letter]),
                ' '.. => out.push(letter),
                _ => match "btnfr"
                    .chars()
                    .zip("\u{8}\t\n\u{c}\r".chars())
                    .find(|it| it.1 == letter)
                {
                    Some((short, _)) => out.extend(['\\', short]),
                    None => out.push_str(&format!("\\u{:04x}", letter as u32)),
                },
            }
        }
        out.push('"');
    };
    match value {
        Plain::Null => out.push_str("null"),
        Plain::Flag(flag) => out.push_str(&flag.to_string()),
        Plain::Number(number) => out.push_str(number),
        Plain::Text(it) => text(it, out),
        Plain::List(all) => {
            out.push('[');
            for (place, each) in all.iter().enumerate() {
                out.push_str(if place > 0 { "," } else { "" });
                spelled(each, out);
            }
            out.push(']');
        }
        Plain::Map(all) => {
            out.push('{');
            for (place, (name, each)) in all.iter().enumerate() {
                out.push_str(if place > 0 { "," } else { "" });
                text(name, out);
                out.push(':');
                spelled(each, out);
            }
            out.push('}');
        }
    }
}

const SAFE_WHOLE: u64 = (1 << 53) - 1;
const GRADES: [&str; 5] = [
    "unavailable",
    "decision_replay",
    "trace_replay",
    "functional_restart",
    "exact_restart_profile",
];
const MODES: [&str; 4] = [
    "observe_only",
    "cooperative_gate",
    "brokered_effects",
    "attested_profile",
];
const CLASSES: [&str; 7] = [
    "invariant",
    "proof",
    "bounded_model",
    "statistical",
    "benchmark",
    "slo",
    "hypothesis",
];

/// The three formats of schemas/README.md a second time, as rules for each field.
fn is_a_document(value: &Plain) -> bool {
    type Rule<'a> = &'a dyn Fn(&Plain) -> bool;
    fn text(rule: impl Fn(&str) -> bool) -> impl Fn(&Plain) -> bool {
        move |value| value.text().is_some_and(&rule)
    }
    fn number(least: u64, most: u64) -> impl Fn(&Plain) -> bool {
        move |value| {
            matches!(value, Plain::Number(number) if is_whole(number, true)
                && (least..=most).contains(&number.parse::<u64>().unwrap()))
        }
    }
    fn list(least: usize, most: usize, each: impl Fn(&Plain) -> bool) -> impl Fn(&Plain) -> bool {
        move |value| {
            matches!(value, Plain::List(all)
                if (least..=most).contains(&all.len()) && all.iter().all(&each))
        }
    }
    fn different(value: &Plain) -> bool {
        matches!(value, Plain::List(all)
            if all.iter().enumerate().all(|(place, each)| !all[..place].contains(each)))
    }
    fn holds(value: &Plain, rules: &[(&str, Rule<'_>)]) -> bool {
        matches!(value, Plain::Map(fields) if fields.len() == rules.len())
            && rules
                .iter()
                .all(|(name, rule)| value.field(name).is_some_and(rule))
    }
    let name = text(|it| {
        it.len() <= 128
            && it.starts_with(|first: char| first.is_ascii_alphanumeric())
            && it
                .chars()
                .all(|next| next.is_ascii_alphanumeric() || "_.:/-".contains(next))
    });
    let digest = text(|it| it.len() == 64 && it.chars().all(|it| "0123456789abcdef".contains(it)));
    let short = text(|it| (1..=1_024).contains(&it.chars().count()));
    let long = text(|it| (1..=2_048).contains(&it.chars().count()));
    let notes = list(1, 32, &short);
    let names = |most| {
        let name = &name;
        move |it: &Plain| different(it) && list(0, most, name)(it)
    };
    let any = |_: &Plain| true;
    match value.field("schema_version").and_then(Plain::text) {
        Some("fa.action/0.1") => holds(
            value,
            &[
                ("schema_version", &any),
                ("action_id", &name),
                ("tenant_id", &name),
                ("run_id", &name),
                (
                    "branch",
                    &text(|it| ["production", "sandbox"].contains(&it)),
                ),
                ("effect_kind", &name),
                ("adapter_id", &name),
                ("target_binding", &name),
                ("payload_sha256", &digest),
                ("payload_bytes", &number(0, 65_536)),
                ("units", &number(1, SAFE_WHOLE)),
                ("policy_epoch", &number(1, SAFE_WHOLE)),
                ("required_observations", &names(16)),
            ],
        ),
        Some("fa.capabilities/0.1") => {
            let channel = |row: &Plain| {
                holds(
                    row,
                    &[
                        ("channel", &text(|it| it == "answer_time")),
                        ("word", &name),
                        ("causes", &|it| different(it) && list(2, 2, &name)(it)),
                        ("requests", &list(2, 2, number(1, SAFE_WHOLE))),
                        ("right_per_mille", &number(500, 1_000)),
                        ("chance_per_mille", &number(500, 1_000)),
                        ("turns_every_ms", &number(0, SAFE_WHOLE)),
                        ("mean_added_ms", &number(0, SAFE_WHOLE)),
                    ],
                )
            };
            // One measurement for each word, pair of causes and pace.
            let channels = |it: &Plain| {
                let Plain::List(rows) = it else { return false };
                let about = |row: &Plain| {
                    ["word", "causes", "turns_every_ms"].map(|name| row.field(name).cloned())
                };
                let about = Plain::List(
                    rows.iter()
                        .map(|row| Plain::List(about(row).into_iter().flatten().collect()))
                        .collect(),
                );
                list(0, 32, &channel)(it) && different(&about)
            };
            let grade = text(|it| GRADES.contains(&it));
            let grades = |it: &Plain| different(it) && list(1, 5, &grade)(it);
            let status = text(|it| ["example_only", "tested_profile"].contains(&it));
            let mode = text(|it| MODES.contains(&it));
            let flag = |it: &Plain| matches!(it, Plain::Flag(_));
            let families = names(128);
            let mut rules: Vec<(&str, Rule<'_>)> = vec![
                ("schema_version", &any),
                ("adapter_id", &name),
                ("status", &status),
                ("mediation_mode", &mode),
                ("activation_capture", &flag),
                ("restart_grades", &grades),
                ("effect_families", &families),
                ("limitations", &notes),
            ];
            if value.field("residual_channels").is_some() {
                rules.push(("residual_channels", &channels));
            }
            holds(value, &rules)
        }
        Some("fa.claim/0.1") => holds(
            value,
            &[
                ("schema_version", &any),
                ("claim_id", &name),
                ("claim_class", &text(|it| CLASSES.contains(&it))),
                (
                    "status",
                    &text(|it| ["proposed", "observed_in_declared_scope"].contains(&it)),
                ),
                ("assertion", &long),
                ("scope", &long),
                ("assumptions", &notes),
                ("limitations", &notes),
                ("source_refs", &names(64)),
                ("evidence_refs", &|it| {
                    different(it) && list(0, 64, &digest)(it)
                }),
            ],
        ),
        _ => false,
    }
}

fn document(dice: &mut Dice) -> Vec<u8> {
    fn text(it: impl Into<String>) -> Plain {
        Plain::Text(it.into())
    }
    fn count(dice: &mut Dice, least: u64, most: u64) -> Plain {
        let number = match dice.below(4) {
            0 => least,
            1 => most,
            _ => least + dice.roll() % (most - least + 1),
        };
        Plain::Number(number.to_string())
    }
    // From few words, so that an exchanged one is often there already.
    fn some(dice: &mut Dice, least: usize, words: &[&str]) -> Plain {
        let mut left = words.to_vec();
        let most = least + dice.below(words.len() - least + 1);
        Plain::List(
            (0..most)
                .map(|_| text(left.swap_remove(dice.below(left.len()))))
                .collect(),
        )
    }
    fn notes(dice: &mut Dice) -> Plain {
        Plain::List(
            (0..1 + dice.below(3))
                .map(|_| text(format!("{}.", dice.text(12))))
                .collect(),
        )
    }
    const NAMES: [&str; 5] = ["obs-1", "a", "7:b/c", "x_y.z", "publish"];
    let digest = |dice: &mut Dice| text(format!("{:064x}", dice.roll()));
    let fields = match dice.below(4) {
        0 => {
            let mut rows = BTreeMap::new();
            for _ in 0..dice.below(4) {
                let pace = count(dice, 0, 3);
                let row = [
                    ("channel", text("answer_time")),
                    ("word", text("held")),
                    ("causes", Plain::List(vec![text("judges"), text("person")])),
                    (
                        "requests",
                        Plain::List(vec![count(dice, 1, 40), count(dice, 1, SAFE_WHOLE)]),
                    ),
                    ("right_per_mille", count(dice, 500, 1_000)),
                    ("chance_per_mille", count(dice, 500, 1_000)),
                    ("turns_every_ms", pace.clone()),
                    ("mean_added_ms", count(dice, 0, SAFE_WHOLE)),
                ];
                let row = row.map(|(name, value)| (name.to_owned(), value));
                rows.insert(format!("{pace:?}"), Plain::Map(row.into()));
            }
            let mut fields = vec![
                ("schema_version", text("fa.capabilities/0.1")),
                ("adapter_id", text(*dice.pick(&NAMES))),
                (
                    "status",
                    text(*dice.pick(&["example_only", "tested_profile"])),
                ),
                ("mediation_mode", text(*dice.pick(&MODES))),
                ("activation_capture", Plain::Flag(dice.one_in(2))),
                ("restart_grades", some(dice, 1, &GRADES)),
                ("effect_families", some(dice, 0, &NAMES)),
                ("limitations", notes(dice)),
            ];
            if dice.one_in(2) {
                let rows = Plain::List(rows.into_values().collect());
                fields.push(("residual_channels", rows));
            }
            fields
        }
        1 => vec![
            ("schema_version", text("fa.claim/0.1")),
            ("claim_id", text(*dice.pick(&NAMES))),
            ("claim_class", text(*dice.pick(&CLASSES))),
            (
                "status",
                text(*dice.pick(&["proposed", "observed_in_declared_scope"])),
            ),
            ("assertion", text(format!("{}.", dice.text(40)))),
            ("scope", text(format!("{}.", dice.text(12)))),
            ("assumptions", notes(dice)),
            ("limitations", notes(dice)),
            ("source_refs", some(dice, 0, &NAMES)),
            (
                "evidence_refs",
                Plain::List((0..dice.below(3)).map(|_| digest(dice)).collect()),
            ),
        ],
        _ => vec![
            ("schema_version", text("fa.action/0.1")),
            ("action_id", text(format!("act-{}", dice.number()))),
            ("tenant_id", text(*dice.pick(&NAMES))),
            ("run_id", text("run-1")),
            ("branch", text(*dice.pick(&["production", "sandbox"]))),
            ("effect_kind", text("publish")),
            ("adapter_id", text("adapter-1")),
            ("target_binding", text("target-1")),
            ("payload_sha256", digest(dice)),
            ("payload_bytes", count(dice, 0, 65_536)),
            ("units", count(dice, 1, SAFE_WHOLE)),
            ("policy_epoch", count(dice, 1, SAFE_WHOLE)),
            ("required_observations", some(dice, 0, &NAMES)),
        ],
    };
    let fields = fields.into_iter().map(|(name, it)| (name.to_owned(), it));
    let mut message = String::new();
    spelled(&Plain::Map(fields.collect()), &mut message);
    message.into_bytes()
}

#[test]
fn documents_with_one_spelling() {
    let limits = Limits {
        max_bytes: canonical_json::MAX_DOCUMENT_BYTES,
        max_depth: 8,
        max_items: 1_024,
        max_string_bytes: 8_192,
    };
    let target = Target {
        name: "canonical_document",
        valid: &document,
        json: true,
        mend: no_header,
        judge: &|message| {
            let read = read_json(message).filter(|read| read.within(limits));
            let allowed = read.is_some_and(|read| {
                let mut again = String::new();
                spelled(&read.value, &mut again);
                is_a_document(&read.value) && again.as_bytes() == message
            });
            match decode_canonical(message) {
                Ok(_) if !allowed => Err("it took a document that is not allowed".to_owned()),
                Err(error) if allowed => Err(format!("it refused an allowed one: {error:?}")),
                Ok(document) if canonical_json::encode(&document) != message => {
                    Err("one document has two spellings".to_owned())
                }
                Ok(_) => Ok(Answer::Taken),
                Err(error) => Ok(Answer::Refused(reason(&error))),
            }
        },
    };
    let reasons = [
        "Syntax",
        "Truncated",
        "DuplicateKey",
        "InputLimit",
        "MissingField",
        "UnknownCriticalField",
        "WrongType",
        "WrongSchemaVersion",
        "InvalidValue",
        "IntegerOverflow",
        "IntegerOutOfRange",
        "DuplicateArrayValue",
        "NonCanonical",
    ];
    withstands(&target, &reasons);
}

fn an_address(dice: &mut Dice) -> Vec<u8> {
    let part = |dice: &mut Dice| {
        if dice.one_in(3) {
            format!("run-{}_a.B", dice.below(1_000))
        } else {
            dice.number().to_string()
        }
    };
    let tenant = part(dice);
    let noun = dice.pick(&Noun::ALL).as_str();
    let id = part(dice);
    let generation = if dice.one_in(3) {
        String::new()
    } else {
        format!("@{}", dice.number() - 1)
    };
    format!("fa://{tenant}/{noun}/{id}{generation}").into_bytes()
}

/// Tenant, number and generation.
fn parts_of_an_address(text: &str) -> Option<[Option<&str>; 3]> {
    let parts: Vec<_> = text.strip_prefix("fa://")?.split('/').collect();
    let [tenant, noun, last] = parts[..] else {
        return None;
    };
    let (id, generation) = match last.split_once('@') {
        Some((id, generation)) => (id, Some(generation)),
        None => (last, None),
    };
    let is_label = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    };
    let allowed = is_label(tenant)
        && is_label(id)
        && Noun::ALL.iter().any(|known| known.as_str() == noun)
        && generation.is_none_or(|generation| is_whole(generation, true));
    allowed.then_some([Some(tenant), Some(id), generation])
}

type AddressParser = fn(&str) -> Result<Address, AddressError>;

fn judge_address(parse: AddressParser, message: &[u8]) -> Result<Answer, String> {
    let Ok(text) = std::str::from_utf8(message) else {
        return Ok(Answer::Refused("no text".to_owned()));
    };
    let parts = parts_of_an_address(text);
    // The other parser of the same addresses knows only numbers from one.
    let narrow = parts.is_some_and(|parts| parts.iter().flatten().all(|it| is_whole(it, false)));
    match address::Address::parse(text) {
        Ok(address) if !narrow || address.to_string() != text => {
            return Err("the parser for numbers took a wrong one".to_owned());
        }
        Err(_) if narrow => return Err("the parser for numbers refused a right one".to_owned()),
        _ => {}
    }
    match parse(text) {
        Ok(_) if parts.is_none() => Err("it took an address that is not allowed".to_owned()),
        Ok(address) if address.canonical_string() != text => {
            Err("one address has two spellings".to_owned())
        }
        Ok(_) => Ok(Answer::Taken),
        Err(error) if parts.is_some() => Err(format!("it refused an address: {error:?}")),
        Err(error) => Ok(Answer::Refused(reason(&error))),
    }
}

#[test]
fn addresses() {
    let target = Target {
        name: "address",
        valid: &an_address,
        json: false,
        mend: no_header,
        judge: &|message| judge_address(Address::parse, message),
    };
    let reasons = [
        "no text",
        "MissingScheme",
        "WrongSegmentCount",
        "EmptyComponent",
        "InvalidCharacters",
        "UnknownNounKind",
        "InvalidGeneration",
    ];
    withstands(&target, &reasons);
}

fn operator_request(dice: &mut Dice) -> Vec<u8> {
    const RESOLVE: &str = r#"{"schema_version":"fa.tower_request/1","operation_id":"resolve-5009","address":"fa://1/attempt/request-3-2-4-5-701@41","verb":"resolve","arguments":{"operation":"5009","expected":{"scope":{"tenant":"1","principal":"2","run":"3","branch":"4","authority":"5","purpose":"effect"},"origin":"acknowledged_owner","request":"701","request_generation":"0","attempt":"1","journal_revision":"9","control_sequence":"7","recorded_at":"1"}},"idempotency_key":"5009"}"#;
    let number = dice.number();
    let mut key = None;
    let (verb, arguments) = match dice.below(9) {
        0 => return RESOLVE.as_bytes().to_vec(),
        1 => (Verb::Get, ReadArguments::None),
        2 => (
            Verb::Tail,
            ReadArguments::Tail {
                since_seq: number,
                max_events: 128,
            },
        ),
        3 => (Verb::Next, ReadArguments::Next { max_cost: number }),
        4 => (
            Verb::Capabilities,
            ReadArguments::Capabilities {
                query: number,
                expected_policy_epoch: number - 1,
            },
        ),
        5 => (
            Verb::Situation,
            ReadArguments::SituationPage { cursor: number },
        ),
        6 => (
            Verb::Situation,
            ReadArguments::SituationLinks {
                cursor: dice.one_in(2).then_some(number),
            },
        ),
        7 => (
            Verb::Precheck,
            ReadArguments::Precheck {
                query: number,
                proposal: proposal(dice),
            },
        ),
        _ => {
            key = Some(number.to_string());
            (
                Verb::Propose,
                ReadArguments::Propose {
                    request: number,
                    proposal: proposal(dice),
                },
            )
        }
    };
    let request = TowerRequest {
        operation_id: "request-1".to_owned(),
        address: Address::parse("fa://1/run/2@3").unwrap(),
        verb,
        arguments,
        idempotency_key: key,
    };
    encode_request(&request).unwrap().into_bytes()
}

#[test]
fn requests_to_the_tower() {
    let target = Target {
        name: "tower_request",
        valid: &operator_request,
        json: true,
        mend: no_header,
        judge: &|message| {
            let request = match decode_request(message) {
                Ok(request) => request,
                Err(error) => return Ok(Answer::Refused(reason(&error))),
            };
            let again = encode_request(&request).map_err(|error| format!("{error:?}"))?;
            let sent = read_json(message).filter(|sent| !sent.repeated_name);
            let same = read_json(again.as_bytes())
                .zip(sent)
                .is_some_and(|(again, sent)| again.value == sent.value);
            if same && decode_request(again.as_bytes()) == Ok(request) {
                Ok(Answer::Taken)
            } else {
                Err("it understood something else than it was sent".to_owned())
            }
        },
    };
    let reasons = [
        "MalformedRequest",
        "UnsupportedVersion",
        "UnknownVerb",
        "Capacity",
    ];
    withstands(&target, &reasons);
}

/// What the same attack finds in a parser with this fault.
fn found_in(target: &Target<'_>) -> Found {
    let found = attack(target, SEED, ROUNDS).expect_err("nobody noticed the fault");
    println!("{}: {found:?}", target.name);
    found
}

fn found_in_commands(parse: CommandParser) -> Found {
    found_in(&Target {
        name: "faulty command",
        valid: &command,
        json: true,
        mend: no_header,
        judge: &|message| judge_command(parse, message),
    })
}

#[test]
fn a_parser_that_is_too_kind_is_found() {
    // Two names for one field: the first reader and the second see different values.
    let found = found_in_commands(|message| {
        let Some(document) = read_json(message).filter(|document| document.repeated_name) else {
            return decode_command(message);
        };
        let mut message = message.to_vec();
        let twin = document.members.iter().find(|first| {
            document.members.iter().any(|second| {
                second.whole.start == first.whole.end + 1
                    && message[second.name.clone()] == message[first.name.clone()]
            })
        });
        if let Some(twin) = twin {
            message.drain(twin.whole.start..=twin.whole.end);
        }
        decode_command(&message)
    });
    assert_eq!(found.what, "it took a message that is not allowed");
    assert!(read_json(&found.message).unwrap().repeated_name);

    // Capital letters.
    let found = found_in_commands(|message| decode_command(&message.to_ascii_lowercase()));
    assert_eq!(found.what, "it took a message that is not allowed");

    // Something behind the end.
    let found = found_in(&Target {
        name: "faulty report",
        valid: &report,
        json: false,
        mend: no_header,
        judge: &|message| {
            let kind: ReportParser = |message| {
                let shortest = message.len().saturating_sub(8);
                (shortest..=message.len())
                    .rev()
                    .find_map(|end| EscalationReport::decode(&message[..end]).ok())
                    .map_or_else(|| EscalationReport::decode(message), Ok)
            };
            judge_report(kind, message)
        },
    });
    assert_eq!(found.what, "one report has two spellings");

    // Zeros before a generation. `Address::parse` itself had this fault.
    let found = found_in(&Target {
        name: "faulty address",
        valid: &an_address,
        json: false,
        mend: no_header,
        judge: &|message| {
            let kind: AddressParser = |text| match text.split_once('@') {
                Some((front, generation)) => match generation.parse::<u64>() {
                    Ok(generation) => Address::parse(&format!("{front}@{generation}")),
                    Err(_) => Address::parse(text),
                },
                None => Address::parse(text),
            };
            judge_address(kind, message)
        },
    });
    assert_eq!(found.what, "it took an address that is not allowed");
}

#[test]
fn a_parser_that_is_too_strict_is_found() {
    let found = found_in_commands(|message| {
        let command = decode_command(message)?;
        if command.request() > i64::MAX as u64 {
            return Err(WireError::MalformedRequest);
        }
        Ok(command)
    });
    assert!(
        found
            .what
            .starts_with("it refused a message that is allowed"),
        "{found:?}"
    );
}

#[test]
fn a_parser_that_misunderstands_is_found() {
    let found = found_in_commands(|message| {
        let mut command = decode_command(message)?;
        if let Command::Submit { proposal, .. } = &mut command {
            // Through a floating-point number, as many readers of JSON do it.
            proposal.deadline = ElapsedTick(proposal.deadline.0 as f64 as u64);
        }
        Ok(command)
    });
    assert_eq!(found.what, "it understood something else than it was sent");
}

#[test]
fn a_parser_that_panics_is_found_and_the_message_made_small() {
    let found = found_in(&Target {
        name: "faulty helper request",
        valid: &helper_frame,
        json: false,
        mend: no_header,
        judge: &|message| {
            let careless: HelperParser = |message| {
                let _header = &message[..REQUEST_HEADER_BYTES];
                decode_helper_request(message)
            };
            judge_helper_frame(careless, message)
        },
    });
    assert!(found.what.starts_with("it panicked"), "{found:?}");
    assert!(found.message.is_empty(), "{found:?}");
}

#[test]
fn the_same_seed_makes_the_same_attack() {
    let target = Target {
        name: "command",
        valid: &command,
        json: true,
        mend: no_header,
        judge: &|message| judge_command(decode_command, message),
    };
    let [first, second, other] =
        [1, 1, 2].map(|seed| attack(&target, seed, 500).unwrap().to_string());
    assert_eq!(first, second);
    assert_ne!(first, other);
}
