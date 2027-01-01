//! What the largest documents cost, each in a process of its own (FA-007, plan section 6.6).
//!
//! Time depends on the machine and is only printed. Memory is checked, because whoever writes the
//! document chooses its size: what is taken, what is refused only at its last value, and what is
//! refused because it is too long.
#![cfg(target_os = "linux")]

#[path = "support/own_process.rs"]
mod own_process;

use fa_reference::canonical_json::{CanonicalError, MAX_DOCUMENT_BYTES, decode_canonical, encode};
use own_process::{for_each_case, forget_the_peak, peak_kib};
use std::time::Instant;

const TIMES: usize = 101;
const CASES: usize = 5;

fn list(values: impl Iterator<Item = String>) -> String {
    let values: Vec<_> = values.map(|value| format!("\"{value}\"")).collect();
    format!("[{}]", values.join(","))
}

/// A claim in which every list and every text is as long as it may be.
fn largest_claim(last_evidence: usize) -> Vec<u8> {
    let text = |characters: usize| "😀".repeat(characters);
    let evidence = (0..63).chain([last_evidence]);
    let texts = list((0..32).map(|_| text(1_024)));
    format!(
        concat!(
            r#"{{"assertion":"{long}","assumptions":{texts},"claim_class":"bounded_model","#,
            r#""claim_id":"claim-1","evidence_refs":{evidence},"limitations":{texts},"#,
            r#""schema_version":"fa.claim/0.1","scope":"{long}","source_refs":{sources},"#,
            r#""status":"proposed"}}"#
        ),
        long = text(2_048),
        texts = texts,
        evidence = list(evidence.map(|number| format!("{number:064x}"))),
        sources = list((0..64).map(|number| format!("source-{number}"))),
    )
    .into_bytes()
}

/// As long as a document may be, and well formed, but nothing that anybody knows.
fn longest_stranger() -> Vec<u8> {
    let mut bytes = Vec::from("{\"stranger\":[");
    while bytes.len() + 8_200 < MAX_DOCUMENT_BYTES {
        bytes.push(b'"');
        bytes.resize(bytes.len() + 8_192, b'x');
        bytes.extend_from_slice(b"\",");
    }
    bytes.pop();
    bytes.extend_from_slice(b"]}");
    bytes.resize(MAX_DOCUMENT_BYTES, b' ');
    bytes
}

/// Returns how much more memory the first time needed at its peak, in KiB.
fn cost(what: &str, bytes: &[u8], expected: Result<(), &CanonicalError>) -> u64 {
    let before = forget_the_peak().unwrap();
    let mut times = Vec::with_capacity(TIMES);
    let mut first_peak = 0;
    for turn in 0..TIMES {
        let start = Instant::now();
        let answer = decode_canonical(bytes);
        times.push(start.elapsed());
        if turn == 0 {
            first_peak = peak_kib().unwrap() - before;
        }
        assert_eq!(answer.as_ref().map(|_| ()), expected, "{what}");
        if let Ok(document) = answer {
            assert!(encode(&document) == bytes, "{what} comes back as it was");
        }
    }
    let first = times[0];
    times.sort_unstable();
    println!(
        "{{\"schema\":\"fa.canonical-json-cost/1\",\"what\":\"{what}\",\"bytes\":{},\"first_us\":{},\"median_us\":{},\"first_peak_kib\":{first_peak}}}",
        bytes.len(),
        first.as_micros(),
        times[TIMES / 2].as_micros(),
    );
    first_peak
}

/// Makes one document, which is in memory before anything is measured, and measures it.
fn measure(case: usize) {
    let twice = CanonicalError::DuplicateArrayValue("evidence_refs");
    let unknown = CanonicalError::MissingField("schema_version");
    let (what, bytes, expected, most_kib) = match case {
        0 => ("the largest claim", largest_claim(63), Ok(()), 4_096),
        1 => (
            "the last reference occurs twice",
            largest_claim(0),
            Err(&twice),
            4_096,
        ),
        2 => (
            "the longest stranger",
            longest_stranger(),
            Err(&unknown),
            4_096,
        ),
        3 => {
            let mut longer = longest_stranger();
            longer.push(b' ');
            let refused = Err(&CanonicalError::InputLimit);
            ("one byte too long", longer, refused, 1_024)
        }
        _ => {
            let endless = vec![b' '; 64 * 1_024 * 1_024];
            let refused = Err(&CanonicalError::InputLimit);
            ("64 MiB", endless, refused, 1_024)
        }
    };
    match case {
        0 | 1 => assert!(bytes.len() > 270_000 && bytes.len() <= MAX_DOCUMENT_BYTES),
        2 => assert_eq!(bytes.len(), MAX_DOCUMENT_BYTES),
        _ => assert!(bytes.len() > MAX_DOCUMENT_BYTES),
    }
    let peak = cost(what, &bytes, expected);
    assert!(peak < most_kib, "{what}: {peak} KiB");
}

#[test]
fn the_largest_documents_take_a_few_times_their_size_and_longer_ones_nothing() {
    for_each_case(
        "the_largest_documents_take_a_few_times_their_size_and_longer_ones_nothing",
        CASES,
        measure,
    );
}
