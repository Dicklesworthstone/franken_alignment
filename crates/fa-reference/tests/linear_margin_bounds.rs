//! The bounds of a linear warning probe, held against every value that they allow (FA-087, plan
//! section 10.12).
//!
//! A helper first gets only the leading bits of an activation. Each number can then still be any
//! of a small set. These tests go through all of them, work the probe out in whole numbers with
//! code of their own, and compare: the bounds have to be exactly the smallest and the largest
//! score, and the probe may say "alarm" or "quiet" only if all of them agree.

use fa_reference::Error;
use fa_reference::action::consequence::activation::monitor::{
    MonitorOutcome, RefinementBudget, RefinementMonitor,
};
use fa_reference::action::consequence::activation::probe::{
    ExactScore, LinearProbe, ProbeObservation, ProbeOutcome, SCORE_UNIT_EXPONENT,
};
use fa_reference::action::consequence::activation::{
    CaptureProfile, FrameIdentity, MAX_VALUES, ProgressiveFrame, SourceFrame,
};
use std::cmp::Ordering;

const TINY: f32 = f32::from_bits(1);
const ALL_BITS: u8 = 23;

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

fn source(values: &[f32]) -> SourceFrame {
    SourceFrame::capture(identity(), values).unwrap()
}

fn seen(source: &SourceFrame, bits: u8) -> ProgressiveFrame {
    let block = source.encode_initial(bits).unwrap();
    ProgressiveFrame::from_initial(&source.verify_block(&block).unwrap()).unwrap()
}

fn probe(weights: &[f32], bias: f32, threshold: f32) -> LinearProbe {
    LinearProbe::new(1, 1, identity().profile, weights, bias, threshold).unwrap()
}

fn said(probe: &LinearProbe, values: &[f32], bits: u8) -> ProbeObservation {
    probe.evaluate(&seen(&source(values), bits)).unwrap()
}

/// `value` as a whole number of steps of 2^`step`. Panics if it isn't one.
fn whole(value: f32, step: i32) -> i128 {
    let scale = f64::from_bits(u64::try_from(1_023 - step).unwrap() << 52);
    let steps = f64::from(value) * scale;
    assert!(steps.fract() == 0.0 && steps.abs() < 1e36, "{value} {step}");
    steps as i128
}

/// The steps in which values and weights are counted. Products are counted in both together.
#[derive(Clone, Copy)]
struct Steps {
    value: i32,
    weight: i32,
}

impl Steps {
    fn score(self, weights: &[f32], bias: f32, threshold: f32, values: &[f32]) -> i128 {
        let product = self.value + self.weight;
        let sum: i128 = weights
            .iter()
            .zip(values)
            .map(|(w, v)| whole(*w, self.weight) * whole(*v, self.value))
            .sum();
        sum + whole(bias, product) - whole(threshold, product)
    }

    /// What the program worked out, counted in the same steps.
    fn read(self, score: &ExactScore) -> i128 {
        let mut shift = self.value + self.weight - SCORE_UNIT_EXPONENT;
        let mut number = 0_i128;
        for word in score.magnitude_words() {
            if shift >= 64 {
                assert_eq!(*word, 0, "finer than the steps");
            } else if shift > -64 {
                let (below, place) = (shift.max(0) as u32, (-shift).max(0) as u32);
                assert_eq!(*word & ((1 << below) - 1), 0, "finer than the steps");
                number += i128::from(*word >> below) << place;
            } else {
                assert_eq!(*word, 0, "too large for this test");
            }
            shift -= 64;
        }
        match score.sign() {
            Ordering::Less => -number,
            Ordering::Equal | Ordering::Greater => number,
        }
    }
}

/// Every value that begins with the same `bits` bits after the sign and the exponent.
fn completions(value: f32, bits: u8) -> Vec<f32> {
    let open = (1_u32 << (ALL_BITS - bits)) - 1;
    let first = value.to_bits() & !open;
    (first..=first | open).map(f32::from_bits).collect()
}

fn expected(smallest: i128, largest: i128) -> ProbeOutcome {
    match (smallest.signum(), largest.signum()) {
        (1, _) => ProbeOutcome::CertifiedAlarm,
        (_, -1) => ProbeOutcome::CertifiedQuiet,
        (0, 0) => ProbeOutcome::AtThreshold,
        _ => ProbeOutcome::NeedsRefinement,
    }
}

struct Case {
    weights: Vec<f32>,
    bias: f32,
    threshold: f32,
    values: Vec<f32>,
    steps: Steps,
}

/// Ordinary numbers, the smallest numbers that exist, and both mixed with a score near zero.
fn cases() -> Vec<Case> {
    let ordinary = Steps {
        value: -40,
        weight: -20,
    };
    let smallest = Steps {
        value: -149,
        weight: 0,
    };
    let case = |weights: &[f32], bias, threshold, values: &[f32], steps| Case {
        weights: weights.into(),
        bias,
        threshold,
        values: values.into(),
        steps,
    };
    let edge = f32::from_bits(0x3fff_fffb);
    vec![
        case(&[1.0], 0.0, 1.0, &[1.000_001], ordinary),
        case(&[-1.0], 0.0, -2.0, &[edge], ordinary),
        case(&[1.0, -1.0], 0.0, 0.0, &[1.000_001, 1.000_002], ordinary),
        case(&[3.0, -0.5], 0.25, 2.0, &[0.75, 1.000_001], ordinary),
        case(&[-2.5, 1.5], 1.0, 0.0, &[-0.4, -1.333_333], ordinary),
        case(&[1.0, 1.0], 0.0, 8.0, &[3.999_999, 4.000_001], ordinary),
        case(&[0.0, 2.0], 0.0, 1.0, &[9.0, -0.5], ordinary),
        case(&[1.0, -3.0], 0.0, 0.0, &[TINY * 7.0, TINY * 2.0], smallest),
        case(&[-1.0, 1.0], 0.0, TINY, &[-TINY, 0.0], smallest),
        case(&[1.0, 1.0], TINY, 0.0, &[-0.0, -TINY * 5.0], smallest),
    ]
}

#[test]
fn the_bounds_are_the_smallest_and_largest_score_that_is_still_possible() {
    let mut outcomes = [0; 4];
    for (number, case) in cases().into_iter().enumerate() {
        let detector = probe(&case.weights, case.bias, case.threshold);
        for bits in 18..=ALL_BITS {
            let mut boxes = vec![Vec::new()];
            for value in &case.values {
                let possible = completions(*value, bits);
                boxes = boxes
                    .iter()
                    .flat_map(|begun| {
                        possible.iter().map(move |next| {
                            let mut more: Vec<f32> = begun.clone();
                            more.push(*next);
                            more
                        })
                    })
                    .collect();
            }
            let open = usize::from(ALL_BITS - bits) * case.values.len();
            assert_eq!(boxes.len(), 1 << open);
            let score = |values: &Vec<f32>| {
                case.steps
                    .score(&case.weights, case.bias, case.threshold, values)
            };
            let smallest = boxes.iter().map(score).min().unwrap();
            let largest = boxes.iter().map(score).max().unwrap();

            let observed = said(&detector, &case.values, bits);
            let interval = observed.interval();
            let found = (
                case.steps.read(&interval.lower),
                case.steps.read(&interval.upper),
            );
            assert_eq!(found, (smallest, largest), "case {number}, {bits} bits");
            let outcome = observed.outcome();
            assert_eq!(
                outcome,
                expected(smallest, largest),
                "case {number}, {bits} bits"
            );
            outcomes[match outcome {
                ProbeOutcome::CertifiedAlarm => 0,
                ProbeOutcome::CertifiedQuiet => 1,
                ProbeOutcome::AtThreshold => 2,
                ProbeOutcome::NeedsRefinement => 3,
            }] += 1;
        }
    }
    assert!(outcomes.iter().all(|seen| *seen > 0), "{outcomes:?}");
}

/// A few thousand made-up probes. The numbers are multiples of 2^-18 and none is zero, so a whole
/// number holds every score and every bound.
#[test]
fn what_is_certain_early_is_what_all_bits_say() {
    let steps = Steps {
        value: -42,
        weight: -18,
    };
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut number = |limit: i64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let drawn = (state >> 1) as i64 % (2 * limit + 1) - limit;
        (if drawn == 0 { 1 } else { drawn }) as f32 / 262_144.0
    };
    let (mut early, mut late) = (0, 0);
    for case in 0..3_000 {
        let dimensions = 1 + case % 7;
        let weights: Vec<f32> = (0..dimensions).map(|_| number(1 << 20)).collect();
        let values: Vec<f32> = (0..dimensions).map(|_| number(1 << 20)).collect();
        let (bias, threshold) = (number(1 << 18), number(1 << 20));
        let detector = probe(&weights, bias, threshold);
        let exact = steps.score(&weights, bias, threshold, &values);
        let mut certain = None;
        for bits in 0..=ALL_BITS {
            let observed = said(&detector, &values, bits);
            let interval = observed.interval();
            assert!(steps.read(&interval.lower) <= exact && exact <= steps.read(&interval.upper));
            let outcome = observed.outcome();
            if let Some(before) = certain {
                assert_eq!(outcome, before, "case {case} changed its mind at {bits}");
            }
            if outcome != ProbeOutcome::NeedsRefinement {
                assert_eq!(outcome, expected(exact, exact), "case {case}, {bits} bits");
                if certain.is_none() {
                    *(if bits < 4 { &mut early } else { &mut late }) += 1;
                }
                certain = Some(outcome);
            }
        }
        assert!(certain.is_some(), "all bits always decide");
    }
    assert!(early > 2_000 && late > 50, "{early} early, {late} late");
}

#[test]
fn exactly_at_the_threshold_is_neither_quiet_nor_an_alarm() {
    for (bias, outcome, monitor) in [
        (0.0, ProbeOutcome::AtThreshold, MonitorOutcome::AtThreshold),
        (TINY, ProbeOutcome::CertifiedAlarm, MonitorOutcome::Alarm),
        (-TINY, ProbeOutcome::CertifiedQuiet, MonitorOutcome::NoAlarm),
    ] {
        let detector = probe(&[1.5], bias, 1.5);
        assert_eq!(said(&detector, &[1.0], ALL_BITS).outcome(), outcome);
        assert_eq!(asked(detector, &[1.0]).0, monitor);
    }
    // With one open bit the score is 0 or a little more or less. That isn't enough for an answer.
    for (weight, threshold) in [(1.0, 1.0), (-1.0, -1.0)] {
        let observed = said(&probe(&[weight], 0.0, threshold), &[1.0], ALL_BITS - 1);
        let interval = observed.interval();
        let signs = [interval.lower.sign(), interval.upper.sign()];
        assert!(signs.contains(&Ordering::Equal), "{signs:?}");
        assert_eq!(observed.outcome(), ProbeOutcome::NeedsRefinement);
    }
}

/// What a monitor says, and how many bits it had asked for by then.
fn asked(probe: LinearProbe, values: &[f32]) -> (MonitorOutcome, Vec<u8>) {
    let budget = RefinementBudget {
        encoded_bytes: 4_096,
        probe_coordinates: 64,
    };
    let monitor = RefinementMonitor::new(vec![probe], vec![0, 4, 12, ALL_BITS], budget).unwrap();
    let report = monitor.analyze(&source(values)).unwrap();
    let bits = report.steps().iter().map(|step| step.mantissa_bits);
    (report.outcome(), bits.collect())
}

/// The registered probe and the fixed list of steps decide what is asked for, and nothing else.
#[test]
fn more_bits_are_asked_for_until_the_margin_is_larger_than_what_is_open() {
    for (threshold, outcome, bits) in [
        (2.5, MonitorOutcome::NoAlarm, &[0][..]),
        (1.9, MonitorOutcome::NoAlarm, &[0, 4]),
        (1.751, MonitorOutcome::NoAlarm, &[0, 4, 12]),
        (1.750_001, MonitorOutcome::NoAlarm, &[0, 4, 12, 23]),
        (1.75, MonitorOutcome::AtThreshold, &[0, 4, 12, 23]),
        (1.749_999, MonitorOutcome::Alarm, &[0, 4]),
        (0.5, MonitorOutcome::Alarm, &[0]),
    ] {
        let found = asked(probe(&[1.0], 0.0, threshold), &[1.75]);
        assert_eq!(found, (outcome, bits.to_vec()), "threshold {threshold}");
    }
}

/// Adding up these products gives no number at all with 32 bits, and always zero with 64.
#[test]
fn sums_that_are_too_large_for_a_float_keep_their_sign() {
    let large = f32::MAX;
    for (last, outcome) in [
        (TINY, ProbeOutcome::CertifiedAlarm),
        (-TINY, ProbeOutcome::CertifiedQuiet),
        (0.0, ProbeOutcome::AtThreshold),
    ] {
        let weights = [1.0, large, large, large, large];
        let values = [last, large, large, -large, -large];
        let products = weights.iter().zip(&values);
        let single: f32 = products.clone().map(|(w, v)| w * v).sum();
        let double: f64 = products.map(|(w, v)| f64::from(*w) * f64::from(*v)).sum();
        assert!(single.is_nan() && double == 0.0, "{single} {double}");
        let detector = probe(&weights, 0.0, 0.0);
        assert_eq!(said(&detector, &values, ALL_BITS).outcome(), outcome);
        // Without the last bits of the large ones nothing is certain.
        let coarse = said(&detector, &values, ALL_BITS - 1);
        assert_eq!(coarse.outcome(), ProbeOutcome::NeedsRefinement);
    }
    // The largest probe with the largest numbers still fits. One number more is refused.
    let full = vec![large; MAX_VALUES];
    let detector = probe(&full, large, -large);
    let observed = said(&detector, &full, ALL_BITS);
    assert_eq!(observed.outcome(), ProbeOutcome::CertifiedAlarm);
    assert!(observed.interval().lower.magnitude_words()[8] > 0);
    let longer = vec![large; MAX_VALUES + 1];
    let refused = LinearProbe::new(1, 1, identity().profile, &longer, large, -large);
    assert_eq!(refused.err(), Some(Error::Limit));
}

#[test]
fn a_probe_of_another_length_or_place_gives_no_bounds() {
    let frame = seen(&source(&[1.0, 2.0]), 4);
    assert!(probe(&[1.0, 1.0], 0.0, 0.0).evaluate(&frame).is_ok());
    for weights in [&[1.0][..], &[1.0, 1.0, 0.0]] {
        let refused = probe(weights, 0.0, 0.0).evaluate(&frame);
        assert_eq!(refused, Err(Error::Binding));
    }
    let mut elsewhere = identity().profile;
    elsewhere.tap += 1;
    let foreign = LinearProbe::new(1, 1, elsewhere, &[1.0, 1.0], 0.0, 0.0).unwrap();
    assert_eq!(foreign.evaluate(&frame), Err(Error::Binding));
}

/// There is no way to hand over an error bound. All that narrows a value are bits that were
/// compared with their source.
#[test]
fn bits_that_were_not_compared_with_their_source_narrow_nothing() {
    let detector = probe(&[1.0], 0.0, 1.0);
    let real = source(&[1.000_001]);
    let coarse = seen(&real, 0);
    let before = detector.evaluate(&coarse).unwrap();
    assert_eq!(before.outcome(), ProbeOutcome::NeedsRefinement);

    let more = real.encode_refinement(0, ALL_BITS).unwrap();
    let mut claims = more.clone();
    *claims.last_mut().unwrap() ^= 0b10;
    assert_eq!(real.verify_block(&claims).err(), Some(Error::Binding));
    // A short block that calls itself complete.
    let mut claims = real.encode_initial(0).unwrap();
    claims[77] = ALL_BITS;
    assert_eq!(real.verify_block(&claims).err(), Some(Error::Binding));

    // Another source with the same name and another value: its own bits are right, but not here.
    let other = source(&[1.5]);
    let foreign = other.encode_refinement(0, ALL_BITS).unwrap();
    assert_eq!(real.verify_block(&foreign).err(), Some(Error::Binding));
    let foreign = other.verify_block(&foreign).unwrap();
    let mut frame = coarse.clone();
    assert_eq!(frame.refine(&foreign), Err(Error::Binding));
    assert_eq!(detector.evaluate(&frame).unwrap(), before);

    frame.refine(&real.verify_block(&more).unwrap()).unwrap();
    let after = detector.evaluate(&frame).unwrap();
    assert_eq!(after.outcome(), ProbeOutcome::CertifiedAlarm);
}
