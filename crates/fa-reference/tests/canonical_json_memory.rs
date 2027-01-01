//! What the largest documents cost in a fresh process (FA-007, plan section 6.6).
//!
//! Time depends on the machine and is only printed. Memory is checked, because whoever writes the
//! document chooses its size: what is taken, what is refused only at its last value, and what is
//! refused because it is too long.
#![cfg(target_os = "linux")]

use fa_reference::canonical_json::{CanonicalError, MAX_DOCUMENT_BYTES, decode_canonical, encode};
use std::time::Instant;

const TIMES: usize = 101;

fn peak_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with("VmHWM:"));
    let number = line.unwrap().split_whitespace().nth(1).unwrap();
    number.parse().unwrap()
}

fn forget_the_peak() -> u64 {
    std::fs::write("/proc/self/clear_refs", "5").unwrap();
    peak_kib()
}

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
    let before = forget_the_peak();
    let mut times = Vec::with_capacity(TIMES);
    let mut first_peak = 0;
    for turn in 0..TIMES {
        let start = Instant::now();
        let answer = decode_canonical(bytes);
        times.push(start.elapsed());
        if turn == 0 {
            first_peak = peak_kib() - before;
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

#[test]
fn the_largest_documents_take_a_few_times_their_size_and_longer_ones_nothing() {
    let taken = largest_claim(63);
    assert!(taken.len() > 270_000 && taken.len() <= MAX_DOCUMENT_BYTES);
    let twice = CanonicalError::DuplicateArrayValue("evidence_refs");
    let unknown = CanonicalError::MissingField("schema_version");
    let stranger = longest_stranger();
    assert_eq!(stranger.len(), MAX_DOCUMENT_BYTES);
    let mut longer = stranger.clone();
    longer.push(b' ');
    // All of it is in memory before anything is measured.
    let endless = vec![b' '; 64 * 1_024 * 1_024];

    for (what, bytes, expected, most_kib) in [
        ("the largest claim", &taken, Ok(()), 4_096),
        (
            "the last reference occurs twice",
            &largest_claim(0),
            Err(&twice),
            4_096,
        ),
        ("the longest stranger", &stranger, Err(&unknown), 4_096),
        (
            "one byte too long",
            &longer,
            Err(&CanonicalError::InputLimit),
            1_024,
        ),
        ("64 MiB", &endless, Err(&CanonicalError::InputLimit), 1_024),
    ] {
        let peak = cost(what, bytes, expected);
        assert!(peak < most_kib, "{what}: {peak} KiB");
    }
}
