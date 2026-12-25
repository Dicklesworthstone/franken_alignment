//! How the page and the engine pass messages without any unsafe code: two fixed buffers of atomics.
//!
//! The page starts a fresh instance for every question. It finds `DOOR` in the module's memory by its
//! first sixteen bytes, writes the question, calls `main` and reads the reply.

use std::hint::black_box;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};

const ROOM: usize = 3 << 20;
type Buffer = [AtomicU8; ROOM];

static QUESTION: Buffer = [const { AtomicU8::new(0) }; ROOM];
static REPLY: Buffer = [const { AtomicU8::new(0) }; ROOM];

#[repr(C)]
struct Door {
    sign: [AtomicU8; 16],
    question: &'static Buffer,
    reply: &'static Buffer,
    asked: AtomicU32,
    answered: AtomicU32,
}

const SIGN: &[u8; 16] = b"fa-web mailbox/1";
static DOOR: Door = Door {
    sign: {
        let mut sign = [const { AtomicU8::new(0) }; 16];
        let mut at = 0;
        while at < 16 {
            sign[at] = AtomicU8::new(SIGN[at]);
            at += 1;
        }
        sign
    },
    question: &QUESTION,
    reply: &REPLY,
    asked: AtomicU32::new(0),
    answered: AtomicU32::new(0),
};

/// Reads the question, puts it to `answer` and leaves the reply where the page looks for it.
pub fn serve(answer: impl FnOnce(&[u8]) -> String) {
    // The page writes to these behind the compiler's back, so it may not assume their contents.
    let door = black_box(&DOOR);
    let length = (door.asked.load(Relaxed) as usize).min(ROOM);
    let question: Vec<u8> = door.question[..length]
        .iter()
        .map(|byte| byte.load(Relaxed))
        .collect();
    let mut reply = answer(&question).into_bytes();
    if reply.len() > ROOM {
        reply = br#"{"ok":false,"why":"The reply is too long"}"#.to_vec();
    }
    for (to, from) in door.reply.iter().zip(&reply) {
        to.store(*from, Relaxed);
    }
    door.answered.store(reply.len() as u32, Relaxed);
    black_box(door);
}
