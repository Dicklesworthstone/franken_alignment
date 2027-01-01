//! What it costs to refuse what an AI sends when there is no room for it (FA-007): requests for
//! a full queue, a line that never ends, and questions from somebody who reads no answer.
//!
//! Memory is checked, because the AI decides how much it sends. Times belong to one machine and
//! are only printed.
#![cfg(target_os = "linux")]
#[path = "support/own_process.rs"]
mod own_process;
#[path = "support/actor_gateway.rs"]
mod support;

use fa_reference::action::MAX_PAYLOAD_BYTES;
use fa_reference::action::consequence::oversight::actor::{
    IntakeLimits, MAX_ACTOR_BYTES, MAX_ACTOR_REQUESTS,
};
use fa_reference::action::consequence::oversight::actor_wire::{
    ActorChannel, ActorWire, ChannelLimits, ChannelState, CloseReason, Command, MAX_FRAME_BYTES,
    WireError, encode_command,
};
use own_process::{for_each_case, forget_the_peak, peak_kib};
use std::time::{Duration, Instant};
use support::{fixture, proposal, snapshot};

/// How much is sent in vain.
const REQUESTS: u64 = 1_000;
const BYTES: usize = 64 * 1_024 * 1_024;
/// More than a refusal may need, however much is sent.
const MOST_KIB: u64 = 1_024;

fn print(what: &str, sent: usize, taken: Duration, refused: Duration, peak: u64) {
    println!(
        "{{\"schema\":\"fa.refused-input-cost/1\",\"what\":\"{what}\",\"bytes_in_vain\":{sent},\"median_taken_us\":{},\"median_refused_us\":{},\"peak_kib\":{peak}}}",
        taken.as_micros(),
        refused.as_micros(),
    );
    assert!(peak < MOST_KIB, "{what}: {peak} KiB");
}

fn middle(mut times: Vec<Duration>) -> Duration {
    times.sort_unstable();
    times[times.len() / 2]
}

/// Fills the queue, sends more, and then looks at what is in it.
fn full_queue(what: &str, payload: usize, room: usize) {
    let (port, mut supervisor, _) = fixture(IntakeLimits::default());
    let mut wire = ActorWire::new(port);
    let request = |id| {
        let mut proposal = proposal();
        proposal.payload = vec![b'x'; payload];
        proposal.units = proposal.units.max(payload as u64);
        let request = Command::Submit {
            request: id,
            proposal,
        };
        encode_command(&request).unwrap()
    };
    let mut send = |id| {
        let bytes = request(id);
        let begun = Instant::now();
        let answer = wire.exchange(&bytes).result;
        (answer.map(|_| ()), begun.elapsed())
    };
    let room = room as u64;
    let mut times = Vec::new();
    for id in 1..=room {
        let (answer, time) = send(id);
        assert_eq!(answer, Ok(()), "{what}: {id} of {room}");
        times.push(time);
    }
    let taken = middle(times);

    let mut times = Vec::with_capacity(REQUESTS as usize);
    let before = forget_the_peak().unwrap();
    for id in room + 1..=room + REQUESTS {
        let (answer, time) = send(id);
        assert_eq!(answer, Err(WireError::Capacity), "{what}: {id}");
        times.push(time);
    }
    let peak = peak_kib().unwrap() - before;
    let sent = request(room + 1).len() * REQUESTS as usize;
    print(what, sent, taken, middle(times), peak);

    // Asking once more about one that was taken is still answered. Nothing was pushed out, and
    // nothing of the rest is in the queue.
    assert_eq!(send(1).0, Ok(()));
    for id in 1..=room {
        let next = supervisor.accept_next(&snapshot()).unwrap();
        assert_eq!(next.unwrap().request, id);
    }
    assert!(supervisor.accept_next(&snapshot()).unwrap().is_none());
}

/// Sends the same piece again and again. Returns how much of it was read, and the last state.
fn pour(what: &str, piece: &[u8]) -> (usize, ChannelState) {
    let (port, mut supervisor, _) = fixture(IntakeLimits::default());
    let mut channel = ActorChannel::new(ActorWire::new(port), ChannelLimits::default()).unwrap();
    let pieces = BYTES / piece.len();
    let mut read = 0;
    let mut times = Vec::with_capacity(pieces);
    let before = forget_the_peak().unwrap();
    for _ in 0..pieces {
        let begun = Instant::now();
        read += channel.feed(piece).consumed;
        times.push(begun.elapsed());
    }
    let peak = peak_kib().unwrap() - before;
    let first = times[0];
    print(what, BYTES - read, first, middle(times), peak);
    assert!(supervisor.accept_next(&snapshot()).unwrap().is_none());
    (read, channel.state())
}

#[test]
fn what_finds_no_room_costs_no_memory() {
    for_each_case("what_finds_no_room_costs_no_memory", 4, |case| match case {
        0 => full_queue("requests for a full queue", 7, MAX_ACTOR_REQUESTS),
        1 => full_queue(
            "the largest requests for a full queue",
            MAX_PAYLOAD_BYTES,
            MAX_ACTOR_BYTES / MAX_PAYLOAD_BYTES,
        ),
        2 => {
            let (read, state) = pour("a line that never ends", &[b'x'; 65_536]);
            assert_eq!(read, MAX_FRAME_BYTES + 1);
            assert_eq!(state, ChannelState::Closed(CloseReason::FrameTooLarge));
        }
        _ => {
            let mut question = encode_command(&Command::Poll { request: 1 }).unwrap();
            question.push(b'\n');
            let many = question.repeat(65_536 / question.len());
            let (read, state) = pour("questions, and nobody reads the answers", &many);
            assert_eq!(read, question.len());
            assert_eq!(state, ChannelState::ReplyReady);
        }
    });
}
