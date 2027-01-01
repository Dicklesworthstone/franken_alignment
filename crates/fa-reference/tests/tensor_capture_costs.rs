//! What the first capture of a tensor costs in a fresh process (FA-085, plan section 10.12).
//!
//! The largest tensor that one capture may hold lies in a buffer 256 times its size. Time depends
//! on the machine and is only printed. Memory is checked: a capture that copies the buffer needs
//! 64 MiB more.
#![cfg(target_os = "linux")]

use fa_reference::action::consequence::activation::CaptureProfile;
use fa_reference::action::consequence::activation::tensor::tap::{
    Architecture, Axis, Device, Mask, TapDescriptor, TapField, TapProfile, TapRefusal, TappedTensor,
};
use fa_reference::action::consequence::activation::tensor::{
    BufferIdentity, ByteOrder, ScalarEncoding, TensorCapture, TensorContract,
};
use std::time::{Duration, Instant};

const SIDE: usize = 256;
const APART: usize = 1_024;
const BUFFER: usize = SIDE * SIDE * APART;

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

fn profile() -> TapProfile {
    let profile = CaptureProfile {
        tenant: 1,
        model: 2,
        model_generation: 3,
        tap: 4,
        layout_generation: 5,
    };
    let contract = TensorContract::new(
        profile,
        ScalarEncoding::Binary32,
        ByteOrder::Little,
        SIDE,
        SIDE,
    )
    .unwrap();
    TapProfile::new(contract, 0, TappedTensor::CacheKeys, SIDE).unwrap()
}

fn said() -> TapDescriptor {
    TapDescriptor {
        tenant: 1,
        model: 2,
        model_generation: 3,
        layout_generation: 5,
        architecture: Architecture::Transformer,
        layer: 0,
        first_layer: 0,
        tensor: TappedTensor::CacheKeys,
        axes: vec![Axis::CacheHead, Axis::Token, Axis::Channel],
        shape: vec![SIDE as u64, 1, SIDE as u64],
        byte_strides: vec![(SIDE * APART) as u64, 0, APART as u64],
        byte_offset: 0,
        byte_length: BUFFER as u64,
        encoding: ScalarEncoding::Binary32,
        byte_order: ByteOrder::Little,
        query_heads: SIDE as u64,
        device: Device::HostMemory,
        mask: Mask::Unmasked,
        buffer: BufferIdentity {
            object: 7,
            generation: 8,
        },
        first_position: 0,
    }
}

/// From the message of the host to the owned copy.
fn capture(profile: &TapProfile, message: &str, bytes: &[u8]) -> Result<TensorCapture, TapRefusal> {
    let agreed = profile.agree(&TapDescriptor::decode(message.as_bytes())?)?;
    let chosen = agreed.selection(0, 0, 6, 1);
    Ok(profile
        .contract()
        .capture(agreed.tensor(bytes)?, chosen)
        .unwrap())
}

/// The first time, and the median of all of them.
fn timed(times: usize, mut once: impl FnMut()) -> (Duration, Duration) {
    let mut all: Vec<_> = (0..times)
        .map(|_| {
            let start = Instant::now();
            once();
            start.elapsed()
        })
        .collect();
    let first = all[0];
    all.sort_unstable();
    (first, all[times / 2])
}

#[test]
fn a_first_capture_takes_what_it_keeps_and_not_the_buffer_around_it() {
    // Written, so that every page of it is in memory before anything is measured.
    let bytes = vec![0x3f; BUFFER];
    let profile = profile();
    let message = said().encode();
    let mut eleventh = said();
    eleventh.layer = 11;
    let other = eleventh.encode();

    let before = forget_the_peak();
    let refused = timed(1_001, || {
        assert_eq!(
            capture(&profile, &other, &bytes).unwrap_err(),
            TapRefusal::Differs(TapField::Layer)
        );
    });
    let for_a_refusal = peak_kib() - before;

    let before = forget_the_peak();
    let start = Instant::now();
    let kept = capture(&profile, &message, &bytes).unwrap();
    let first = start.elapsed();
    let for_a_capture = peak_kib() - before;

    let receipt = kept.receipt();
    assert_eq!(receipt.source_bytes_read(), 262_144);
    assert_eq!(receipt.normalized_bytes(), 262_144);
    let (_, median) = timed(101, || {
        capture(&profile, &message, &bytes).unwrap();
    });
    println!(
        "{{\"schema\":\"fa.tensor-capture-cost/1\",\"values\":{},\"buffer_bytes\":{BUFFER},\"description_bytes\":{},\"source_bytes_read\":{},\"kept_bytes\":{},\"first_us\":{},\"median_us\":{},\"first_peak_kib\":{for_a_capture},\"refused_first_ns\":{},\"refused_median_ns\":{},\"refused_peak_kib\":{for_a_refusal}}}",
        SIDE * SIDE,
        message.len(),
        receipt.source_bytes_read(),
        receipt.normalized_bytes(),
        first.as_micros(),
        median.as_micros(),
        refused.0.as_nanos(),
        refused.1.as_nanos(),
    );
    assert!(for_a_capture < 4_096, "{for_a_capture} KiB");
    assert!(for_a_refusal < 1_024, "{for_a_refusal} KiB");
}
