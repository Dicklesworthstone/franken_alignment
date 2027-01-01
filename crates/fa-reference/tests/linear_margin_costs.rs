//! What the bounds of a linear warning probe cost, and how often a helper has to ask for more bits
//! (FA-087, plan section 10.12).
//!
//! Time depends on the machine and is only printed. Memory, and the answer itself, are checked.
#![cfg(target_os = "linux")]

#[path = "support/own_process.rs"]
mod own_process;

use fa_reference::Error;
use fa_reference::action::consequence::activation::monitor::{
    MAX_LEVELS, MAX_PROBES, MonitorOutcome, RefinementBudget, RefinementMonitor,
};
use fa_reference::action::consequence::activation::probe::{LinearProbe, ProbeOutcome};
use fa_reference::action::consequence::activation::{
    CaptureProfile, FrameIdentity, MAX_VALUES, ProgressiveFrame, SourceFrame,
};
use own_process::{Cost, for_each_case};
use std::collections::BTreeMap;

const ENOUGH: RefinementBudget = RefinementBudget {
    encoded_bytes: usize::MAX,
    probe_coordinates: usize::MAX,
};

fn identity() -> FrameIdentity {
    FrameIdentity {
        profile: CaptureProfile {
            tenant: 1,
            model: 2,
            model_generation: 3,
            tap: 4,
            layout_generation: 5,
        },
        stream: 6,
        sequence: 7,
        position: 0,
    }
}

fn probe(id: u64, weights: &[f32], threshold: f32) -> LinearProbe {
    LinearProbe::new(id, 1, identity().profile, weights, 0.0, threshold).unwrap()
}

fn seen(source: &SourceFrame, bits: u8) -> ProgressiveFrame {
    let block = source.encode_initial(bits).unwrap();
    ProgressiveFrame::from_initial(&source.verify_block(&block).unwrap()).unwrap()
}

/// Every second value counts against the one before it, so all of them together give exactly zero.
/// That only shows when the last bit has been read.
fn balanced() -> (Vec<f32>, SourceFrame) {
    let weights = (0..MAX_VALUES).map(|i| if i % 2 == 0 { 1.1 } else { -1.1 });
    let values = vec![1.3; MAX_VALUES];
    let source = SourceFrame::capture(identity(), &values).unwrap();
    (weights.collect(), source)
}

fn all_levels(probes: Vec<LinearProbe>) -> RefinementMonitor {
    RefinementMonitor::new(probes, (0..=23).collect(), ENOUGH).unwrap()
}

/// The largest probe, read in one go and step by step.
#[test]
fn bounds_of_the_largest_probe() {
    for_each_case("bounds_of_the_largest_probe", 5, |case| {
        let (weights, source) = balanced();
        let (what, steps, limit_kib, cost) = match case {
            0 | 1 => {
                let (bits, what, expected) = [
                    (0, "sign and exponent", ProbeOutcome::NeedsRefinement),
                    (23, "all bits", ProbeOutcome::AtThreshold),
                ][case];
                let (probe, frame) = (probe(1, &weights, 0.0), seen(&source, bits));
                let (result, cost) = Cost::of(5, || probe.evaluate(&frame).unwrap());
                assert_eq!(result.outcome(), expected);
                (what, 1, 256, cost)
            }
            2 => {
                let (probe, frame) = (probe(1, &weights[1..], 0.0), seen(&source, 0));
                let (result, cost) = Cost::of(5, || probe.evaluate(&frame));
                assert_eq!(result, Err(Error::Binding));
                ("one weight is missing", 0, 256, cost)
            }
            3 => {
                let monitor = all_levels(vec![probe(1, &weights, 1e6)]);
                let (report, cost) = Cost::of(3, || monitor.analyze(&source).unwrap());
                assert_eq!(report.outcome(), MonitorOutcome::NoAlarm);
                assert_eq!(report.steps().len(), 1);
                ("far from the threshold", 1, 4_096, cost)
            }
            _ => {
                let probes = (1..=MAX_PROBES as u64).map(|id| probe(id, &weights, 0.0));
                let monitor = all_levels(probes.collect());
                let (report, cost) = Cost::of(1, || monitor.analyze(&source).unwrap());
                assert_eq!(report.outcome(), MonitorOutcome::AtThreshold);
                assert_eq!(report.steps().len(), MAX_LEVELS);
                let most = MAX_PROBES * MAX_LEVELS * MAX_VALUES;
                assert_eq!(report.probe_coordinates(), most);
                ("every probe, every step", MAX_LEVELS, 4_096, cost)
            }
        };
        println!(
            "{{\"schema\":\"fa.margin-cost/1\",\"what\":\"{what}\",\"values\":{MAX_VALUES},\"steps\":{steps},{}}}",
            cost.json()
        );
        let peak = cost.peak_kib.expect("Linux names the peak");
        assert!(peak < limit_kib, "{what}: {peak} KiB");
    });
}

/// Numbers in steps of 2^-18, more often small than large.
struct Draw(u64);

impl Draw {
    fn even(&mut self) -> i64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 44) as i64 - (1 << 19)
    }

    fn many(&mut self, count: usize) -> Vec<i64> {
        let mut one = || (0..4).map(|_| self.even()).sum::<i64>() / 2;
        (0..count).map(|_| one()).collect()
    }
}

fn floats(numbers: &[i64]) -> Vec<f32> {
    numbers.iter().map(|n| *n as f32 / 262_144.0).collect()
}

/// Frames of 256 values and a new probe for each. What differs is where the threshold lies.
#[test]
fn how_often_more_bits_are_needed() {
    const FRAMES: usize = 1_000;
    const VALUES: usize = 256;
    let scale = (1_u64 << 60) as f64;
    for family in ["anywhere", "next to the score", "exactly the score"] {
        let mut draw = Draw(0x9e37_79b9_7f4a_7c15);
        let mut ended: BTreeMap<u8, usize> = BTreeMap::new();
        let mut answers = [0; 3];
        let (mut sent, mut raw) = (0, 0);
        for _ in 0..FRAMES {
            let (mut weights, mut values) = (draw.many(VALUES), draw.many(VALUES));
            if family == "exactly the score" {
                // The second half takes back what the first half adds.
                for i in 0..VALUES / 2 {
                    weights[i + VALUES / 2] = -weights[i];
                    values[i + VALUES / 2] = values[i];
                }
            }
            let products = weights.iter().zip(&values);
            let sum: i128 = products.map(|(w, v)| i128::from(w * v)).sum();
            let threshold = match family {
                "anywhere" => draw.even() as f32 / 8_192.0,
                _ => (sum as f64 / (1_u64 << 36) as f64) as f32,
            };
            let steps = f64::from(threshold) * scale;
            assert!(steps.fract() == 0.0);
            let exact = (sum << 24) - steps as i128;

            let probe = probe(1, &floats(&weights), threshold);
            let monitor =
                RefinementMonitor::new(vec![probe], vec![0, 4, 8, 12, 23], ENOUGH).unwrap();
            let source = SourceFrame::capture(identity(), &floats(&values)).unwrap();
            let report = monitor.analyze(&source).unwrap();
            let (place, expected) = match exact.signum() {
                1 => (0, MonitorOutcome::Alarm),
                -1 => (1, MonitorOutcome::NoAlarm),
                _ => (2, MonitorOutcome::AtThreshold),
            };
            assert_eq!(report.outcome(), expected);
            answers[place] += 1;
            let bits = report.steps().last().unwrap().mantissa_bits;
            *ended.entry(bits).or_default() += 1;
            sent += report.encoded_bytes();
            raw += report.raw_bytes();
        }
        assert_eq!(ended.values().sum::<usize>(), FRAMES);
        let all_bits = ended.get(&23).copied().unwrap_or(0);
        let [alarm, quiet, at] = answers;
        match family {
            "anywhere" => assert!(alarm > 300 && quiet > 300 && all_bits < 20),
            "next to the score" => assert!(alarm > 300 && quiet > 300 && all_bits > 950),
            _ => assert_eq!((at, all_bits), (FRAMES, FRAMES)),
        }
        let ended: Vec<_> = ended.iter().map(|(b, n)| format!("\"{b}\":{n}")).collect();
        println!(
            "{{\"schema\":\"fa.margin-refinement/1\",\"threshold\":\"{family}\",\"frames\":{FRAMES},\"values\":{VALUES},\"ended_after_bits\":{{{}}},\"alarm\":{alarm},\"quiet\":{quiet},\"at_threshold\":{at},\"raw_bytes\":{raw},\"sent_bytes\":{sent}}}",
            ended.join(",")
        );
    }
}
