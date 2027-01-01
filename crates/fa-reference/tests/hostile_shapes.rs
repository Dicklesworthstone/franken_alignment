//! Shapes, strides and offsets as a faulty or hostile host might describe them.
//!
//! A layout is taken exactly when it follows a rule that is written here a second
//! time, and then the address of every element is worked out to see that no two of
//! them share a byte. What is read has to be what was written, to the last bit, and
//! nothing that lies between.

#[path = "support/hostile.rs"]
mod hostile;

use fa_reference::Error;
use fa_reference::action::consequence::activation::tensor::kv::{
    KvAppend, KvBudget, KvCapture, KvContract,
};
use fa_reference::action::consequence::activation::tensor::tap::{
    Architecture, Axis, Device, Mask, TapDescriptor, TapProfile, TappedTensor,
};
use fa_reference::action::consequence::activation::tensor::{
    BufferIdentity, ByteOrder, HostTensor, MAX_HOST_BYTES, ScalarEncoding, TensorCapture,
    TensorContract, TensorLayout, TokenSelection,
};
use fa_reference::action::consequence::activation::{CaptureProfile, ProgressiveFrame};
use hostile::Dice;
use std::ops::Range;

const SEED: u64 = 20_261_229;
const ENCODINGS: [ScalarEncoding; 3] = [
    ScalarEncoding::Binary32,
    ScalarEncoding::Binary16,
    ScalarEncoding::BFloat16,
];
const ORDERS: [ByteOrder; 2] = [ByteOrder::Little, ByteOrder::Big];

#[derive(Clone, Copy, Debug)]
struct Described {
    shape: [usize; 4],
    strides: [usize; 4],
    offset: usize,
    encoding: ScalarEncoding,
    order: ByteOrder,
}

/// The axes in any order, with and without gaps between them.
fn described(shape: [usize; 4], dice: &mut Dice) -> Described {
    let encoding = *dice.pick(&ENCODINGS);
    let mut strides = [0; 4];
    let mut span = encoding.bytes();
    let mut axes = vec![0, 1, 2, 3];
    while !axes.is_empty() {
        let axis = axes.remove(dice.below(axes.len()));
        if shape[axis] == 1 {
            // Nobody ever takes this step.
            strides[axis] = *dice.pick(&[0, 1, span, usize::MAX]);
        } else {
            let gap = if dice.one_in(2) { 0 } else { dice.below(9) };
            strides[axis] = span + gap;
            span += strides[axis] * (shape[axis] - 1);
        }
    }
    Described {
        shape,
        strides,
        offset: dice.below(6),
        encoding,
        order: *dice.pick(&ORDERS),
    }
}

fn a_shape(dice: &mut Dice) -> [usize; 4] {
    [(); 4].map(|()| 1 + dice.below(4))
}

fn damage(it: &mut Described, dice: &mut Dice) {
    let (axis, other) = (dice.below(4), dice.below(4));
    let number = match dice.below(4) {
        0 => 0,
        1 => usize::MAX,
        2 => dice.number() as usize,
        _ => dice.below(40),
    };
    match dice.below(6) {
        0 => it.strides[axis] = number,
        1 => it.strides[axis] = it.strides[axis].wrapping_add(dice.below(9)).wrapping_sub(4),
        2 => it.strides.swap(axis, other),
        3 => it.strides[axis] = it.strides[other],
        4 => it.shape[axis] = number,
        _ => it.offset = number,
    }
}

/// Along each axis, one step has to lead past everything that the axes with smaller
/// steps can reach. Returns the bytes from the first element to the end of the last.
fn allowed(it: &Described) -> Option<Range<usize>> {
    if it.shape.contains(&0) {
        return None;
    }
    let width = it.encoding.bytes() as u128;
    let reach = |axis: usize| it.strides[axis] as u128 * (it.shape[axis] - 1) as u128;
    let sum = |from: u128, axes: &[usize]| {
        axes.iter()
            .map(|axis| reach(*axis))
            .fold(from, u128::saturating_add)
    };
    let stepped: Vec<_> = (0..4).filter(|axis| it.shape[*axis] > 1).collect();
    let separate = stepped.iter().all(|axis| {
        let smaller: Vec<_> = stepped
            .iter()
            .copied()
            .filter(|other| (it.strides[*other], *other) < (it.strides[*axis], *axis))
            .collect();
        it.strides[*axis] as u128 >= sum(width, &smaller)
    });
    let end = sum(it.offset as u128 + width, &stepped);
    (separate && end <= MAX_HOST_BYTES as u128).then_some(it.offset..end as usize)
}

/// The first byte of every element, or `None` if there are too many to look at.
fn addresses(it: &Described) -> Option<Vec<usize>> {
    let count = it
        .shape
        .iter()
        .try_fold(1_usize, |count, size| count.checked_mul(*size));
    if !(1..=1_024).contains(&count?) {
        return None;
    }
    let mut addresses = vec![it.offset];
    for axis in 0..4 {
        let mut all = Vec::new();
        for start in addresses {
            for index in 0..it.shape[axis] {
                all.push(start.checked_add(index.checked_mul(it.strides[axis])?)?);
            }
        }
        addresses = all;
    }
    addresses.sort_unstable();
    Some(addresses)
}

fn is_disjoint(addresses: &[usize], width: usize) -> bool {
    addresses
        .windows(2)
        .all(|pair| pair[1].saturating_sub(pair[0]) >= width)
}

#[derive(Default)]
struct Seen {
    taken: usize,
    taken_and_every_address_checked: usize,
    refused: usize,
    /// Refused although no two elements share a byte: the axes are interleaved.
    refused_but_disjoint: usize,
}

type Check = dyn Fn(&Described) -> Option<Range<usize>>;

fn attack(check: &Check, seed: u64, rounds: usize) -> Result<Seen, String> {
    let mut dice = Dice::new(seed);
    let mut seen = Seen::default();
    for _ in 0..rounds {
        let shape = a_shape(&mut dice);
        let mut it = described(shape, &mut dice);
        let damages = dice.below(4);
        for _ in 0..damages {
            damage(&mut it, &mut dice);
        }
        let taken = check(&it);
        if taken != allowed(&it) {
            return Err(format!("{it:?}: {taken:?} and not {:?}", allowed(&it)));
        }
        if damages == 0 && taken.is_none() {
            return Err(format!("{it:?}: refused although it is in order"));
        }
        let width = it.encoding.bytes();
        let addresses = addresses(&it);
        let disjoint = addresses.as_ref().map(|all| is_disjoint(all, width));
        match (taken, addresses) {
            (Some(bytes), Some(all)) => {
                let last = all[all.len() - 1] + width;
                if disjoint != Some(true) || bytes != (all[0]..last) {
                    return Err(format!("{it:?}: elements at {all:?}, bytes {bytes:?}"));
                }
                seen.taken += 1;
                seen.taken_and_every_address_checked += 1;
            }
            (Some(_), None) => seen.taken += 1,
            (None, _) => {
                seen.refused += 1;
                let small = it.offset < 1_000 && it.strides.iter().all(|step| *step < 10_000);
                seen.refused_but_disjoint += usize::from(small && disjoint == Some(true));
            }
        }
    }
    Ok(seen)
}

fn layout(it: &Described) -> Result<TensorLayout, Error> {
    TensorLayout::new(it.shape, it.strides, it.offset, it.encoding, it.order)
}

#[test]
fn no_layout_that_is_taken_has_two_elements_in_one_place() {
    let check = |it: &Described| layout(it).ok().map(|layout| layout.byte_range());
    let seen = attack(&check, SEED, 100_000).unwrap();
    println!(
        "{{\"schema\":\"fa.hostile-shapes/1\",\"seed\":{SEED},\"taken\":{},\"taken_and_every_address_checked\":{},\"refused\":{},\"refused_but_disjoint\":{}}}",
        seen.taken, seen.taken_and_every_address_checked, seen.refused, seen.refused_but_disjoint
    );
    assert!(seen.taken_and_every_address_checked > 10_000);
    assert!(seen.refused > 10_000);
    // The price of a rule that needs no search. No such layout has fewer elements:
    // the second row begins between the elements of the first.
    assert!(seen.refused_but_disjoint > 0);
    let interleaved = Described {
        shape: [3, 2, 1, 1],
        strides: [4, 6, 0, 0],
        offset: 0,
        encoding: ScalarEncoding::Binary16,
        order: ByteOrder::Little,
    };
    assert_eq!(addresses(&interleaved), Some(vec![0, 4, 6, 8, 10, 14]));
    assert_eq!(layout(&interleaved), Err(Error::InvalidInput));
    let apart = Described {
        strides: [4, 10, 0, 0],
        ..interleaved
    };
    assert_eq!(layout(&apart).unwrap().byte_range(), 0..20);
}

/// The same tensor in the words of a host, which names its axes in any order.
fn in_words(it: &Described, dice: &mut Dice) -> TapDescriptor {
    let mut axes = vec![
        (Axis::Batch, 0),
        (Axis::Token, 1),
        (Axis::CacheHead, 2),
        (Axis::Channel, 3),
    ];
    for from in 0..axes.len() {
        let to = dice.below(axes.len());
        axes.swap(from, to);
    }
    TapDescriptor {
        tenant: 1,
        model: 2,
        model_generation: 3,
        layout_generation: 5,
        architecture: Architecture::Transformer,
        layer: 0,
        first_layer: 0,
        tensor: TappedTensor::CacheKeys,
        shape: axes.iter().map(|(_, at)| it.shape[*at] as u64).collect(),
        byte_strides: axes.iter().map(|(_, at)| it.strides[*at] as u64).collect(),
        axes: axes.into_iter().map(|(axis, _)| axis).collect(),
        byte_offset: it.offset as u64,
        byte_length: MAX_HOST_BYTES as u64,
        encoding: it.encoding,
        byte_order: it.order,
        query_heads: 12,
        device: Device::HostMemory,
        mask: Mask::Unmasked,
        buffer: BufferIdentity {
            object: 7,
            generation: 8,
        },
        first_position: 0,
    }
}

#[test]
fn a_described_layout_is_taken_by_the_same_rule() {
    let mut dice = Dice::new(SEED);
    let (mut taken, mut refused, mut other_shape) = (0, 0, 0);
    for _ in 0..50_000 {
        let chosen = a_shape(&mut dice);
        let mut it = described(chosen, &mut dice);
        // Made for these heads and channels, before anything is damaged. Every number of heads
        // here divides 12.
        let profile = TapProfile::new(contract(&it, 4), 0, TappedTensor::CacheKeys, 12).unwrap();
        for _ in 0..dice.below(4) {
            damage(&mut it, &mut dice);
        }
        let said = in_words(&it, &mut dice);
        let read = TapDescriptor::decode(said.encode().as_bytes());
        assert_eq!(read, Ok(said.clone()));
        let found = profile.agree(&said).ok();
        let same = it.shape[2..] == chosen[2..];
        let expected = allowed(&it).filter(|_| same);
        assert_eq!(
            found.as_ref().map(|agreed| agreed.layout().byte_range()),
            expected,
            "{it:?} for {chosen:?}"
        );
        if let Some(agreed) = found {
            assert_eq!(*agreed.layout(), layout(&it).unwrap());
            taken += 1;
        } else {
            refused += 1;
        }
        other_shape += usize::from(!same && allowed(&it).is_some());
    }
    println!("taken {taken}, refused {refused}, of these {other_shape} for another shape");
    assert!(taken > 5_000 && refused > 5_000 && other_shape > 100);
}

/// The same check with one mistake in it. Number 0 has none.
fn mistaken(it: &Described, mistake: usize) -> Option<Range<usize>> {
    if it.shape.contains(&0) {
        return None;
    }
    let mut axes: Vec<_> = (0..4)
        .filter(|axis| it.shape[*axis] > 1 || mistake == 1)
        .collect();
    if mistake != 2 {
        axes.sort_by_key(|axis| it.strides[*axis]);
    }
    let mut span = if mistake == 3 { 1 } else { it.encoding.bytes() };
    for axis in axes {
        let (stride, steps) = (it.strides[axis], it.shape[axis] - 1);
        if stride < span {
            return None;
        }
        span = if mistake == 4 {
            span.wrapping_add(stride.wrapping_mul(steps))
        } else {
            span.checked_add(stride.checked_mul(steps)?)?
        };
    }
    let end = it.offset.checked_add(span)?;
    (end <= MAX_HOST_BYTES || mistake == 5).then_some(it.offset..end)
}

#[test]
fn a_check_with_a_mistake_is_found() {
    assert!(attack(&|it| mistaken(it, 0), SEED, 100_000).is_ok());
    for (mistake, what) in [
        (1, "a step that nobody takes is held against it"),
        (2, "the axes are taken in the order of their names"),
        (3, "the width of an element is forgotten"),
        (4, "a product that is too large starts again at zero"),
        (5, "there is no limit"),
    ] {
        let found = attack(&move |it| mistaken(it, mistake), SEED, 100_000).err();
        println!("{what}: {found:?}");
        assert!(found.is_some(), "{what}");
    }
}

/// A finite number and its bytes in this encoding, the first byte first.
fn a_value(it: &Described, dice: &mut Dice) -> (f32, Vec<u8>) {
    let (value, mut bytes) = loop {
        let bits = dice.roll() as u32;
        let half = bits as u16;
        let (value, bytes) = match it.encoding {
            ScalarEncoding::Binary32 => (f32::from_bits(bits), bits.to_be_bytes().to_vec()),
            ScalarEncoding::BFloat16 => (
                f32::from_bits(u32::from(half) << 16),
                half.to_be_bytes().to_vec(),
            ),
            ScalarEncoding::Binary16 => {
                let exponent = u32::from(half >> 10) & 31;
                if exponent == 31 {
                    continue;
                }
                let fraction = half & 1_023;
                // Without the leading one at the smallest exponent. Both factors are exact.
                let whole = if exponent == 0 {
                    fraction
                } else {
                    1_024 + fraction
                };
                let power = f32::from_bits((exponent.max(1) + 127 - 25) << 23);
                let size = f32::from(whole) * power;
                let value = if half >> 15 == 1 { -size } else { size };
                (value, half.to_be_bytes().to_vec())
            }
        };
        if value.is_finite() {
            break (value, bytes);
        }
    };
    if it.order == ByteOrder::Little {
        bytes.reverse();
    }
    (value, bytes)
}

/// Writes one token into the buffer and returns it, head by head.
fn write(it: &Described, batch: usize, token: usize, into: &mut [u8], dice: &mut Dice) -> Vec<f32> {
    let mut written = Vec::new();
    for head in 0..it.shape[2] {
        for channel in 0..it.shape[3] {
            let (value, bytes) = a_value(it, dice);
            let mut at = it.offset;
            for (index, stride) in [batch, token, head, channel].iter().zip(it.strides) {
                at += index * stride;
            }
            into[at..at + bytes.len()].copy_from_slice(&bytes);
            written.push(value);
        }
    }
    written
}

fn bits(values: &[f32]) -> Vec<u32> {
    values.iter().map(|value| value.to_bits()).collect()
}

fn read(capture: &TensorCapture) -> Vec<u32> {
    let source = capture.source();
    let block = source
        .verify_block(&source.encode_initial(23).unwrap())
        .unwrap();
    let frame = ProgressiveFrame::from_initial(&block).unwrap();
    bits(&frame.exact_values().unwrap())
}

fn contract(it: &Described, tap: u64) -> TensorContract {
    let profile = CaptureProfile {
        tenant: 1,
        model: 2,
        model_generation: 3,
        tap,
        layout_generation: 5,
    };
    TensorContract::new(profile, it.encoding, it.order, it.shape[2], it.shape[3]).unwrap()
}

fn tensor<'a>(
    layout: &'a TensorLayout,
    bytes: &'a [u8],
    object: u64,
    generation: u64,
) -> HostTensor<'a> {
    HostTensor {
        identity: BufferIdentity { object, generation },
        layout,
        bytes,
    }
}

#[test]
fn what_is_read_is_what_was_written_and_nothing_between() {
    let mut dice = Dice::new(SEED);
    let mut captured = 0;
    for _ in 0..4_000 {
        let shape = a_shape(&mut dice);
        let mut it = described(shape, &mut dice);
        for _ in 0..dice.below(3) {
            damage(&mut it, &mut dice);
        }
        let Ok(layout) = layout(&it) else { continue };
        let end = layout.byte_range().end;
        if addresses(&it).is_none() || end > 100_000 {
            continue;
        }
        captured += 1;
        let chosen = TokenSelection {
            batch: dice.below(it.shape[0]),
            token: dice.below(it.shape[1]),
            first_position: 100,
            stream: 6,
            sequence: 1,
        };
        // Whatever is not this token is no number in any encoding, and refused as one.
        let mut bytes = vec![0xff; end];
        let written = write(&it, chosen.batch, chosen.token, &mut bytes, &mut dice);
        let own = contract(&it, 4);
        let whole = tensor(&layout, &bytes, 7, 8);
        let capture = own.capture(whole, chosen).unwrap();
        assert_eq!(read(&capture), bits(&written), "{it:?} {chosen:?}");
        assert_eq!(
            capture.receipt().source_bytes_read(),
            written.len() * it.encoding.bytes()
        );

        let refused = |contract: &TensorContract, tensor, chosen| {
            contract
                .capture(tensor, chosen)
                .expect_err("it was captured")
        };
        for shorter in [end - 1, dice.below(end)] {
            let cut = tensor(&layout, &bytes[..shorter], 7, 8);
            assert_eq!(refused(&own, cut, chosen), Error::Incomplete);
        }
        let outside = [
            TokenSelection {
                batch: it.shape[0],
                ..chosen
            },
            TokenSelection {
                token: it.shape[1],
                ..chosen
            },
        ];
        for outside in outside {
            assert_eq!(refused(&own, whole, outside), Error::InvalidInput);
        }
        let mut others = [it; 3];
        others[0].shape[2] += 1;
        others[1].shape[3] += 1;
        others[2].order = match it.order {
            ByteOrder::Little => ByteOrder::Big,
            ByteOrder::Big => ByteOrder::Little,
        };
        for other in others {
            assert_eq!(
                refused(&contract(&other, 4), whole, chosen),
                Error::Binding,
                "{other:?} is not {it:?}"
            );
        }
    }
    println!("{captured} layouts captured");
    assert!(captured > 2_000);
}

#[test]
fn keys_and_values_share_a_buffer_only_apart_and_are_published_only_together() {
    let mut dice = Dice::new(SEED);
    let mut counts = [0; 4];
    for _ in 0..4_000 {
        let shape = a_shape(&mut dice);
        let keys = described(shape, &mut dice);
        let mut values = described([shape[0], shape[1], shape[2], 1 + dice.below(4)], &mut dice);
        let shared = dice.one_in(2);
        if shared {
            let end = allowed(&keys).unwrap().end;
            let from = if dice.one_in(2) { 0 } else { end };
            values.offset = from + dice.below(end + 9 - from);
        }
        let layouts = [layout(&keys).unwrap(), layout(&values).unwrap()];
        let [own, other] = layouts.each_ref().map(TensorLayout::byte_range);
        let overlap = shared && own.start < other.end && other.start < own.end;

        let batch = dice.below(shape[0]);
        let mut buffers = if shared {
            vec![vec![0xff; own.end.max(other.end)]]
        } else {
            vec![vec![0xff; own.end], vec![0xff; other.end]]
        };
        // A device that has not finished the last value yet.
        let unfinished = dice.one_in(4);
        let tokens = shape[1];
        let mut written = Vec::new();
        for token in 0..tokens {
            let key = write(&keys, batch, token, &mut buffers[0], &mut dice);
            let last = buffers.len() - 1;
            let before = buffers[last].clone();
            let value = write(&values, batch, token, &mut buffers[last], &mut dice);
            if unfinished && token == tokens - 1 {
                buffers[last] = before;
            }
            written.push([key, value]);
        }

        let query_heads = shape[2] * (1 + dice.below(3));
        let pair = KvContract::new(contract(&keys, 4), contract(&values, 9), query_heads).unwrap();
        let budget = KvBudget {
            positions: 8,
            normalized_values: 1_024,
        };
        let mut capture = KvCapture::new(pair, 6, batch, 100, 1, budget).unwrap();
        let append = |first_token, token_count, generation| KvAppend {
            keys: tensor(&layouts[0], &buffers[0], 7, generation),
            values: tensor(
                &layouts[1],
                &buffers[buffers.len() - 1],
                if shared { 7 } else { 8 },
                generation,
            ),
            first_token,
            token_count,
            buffer_first_position: 100,
            first_sequence: 1 + first_token as u64,
        };

        let case = if overlap {
            assert_eq!(
                capture.append(0, append(0, tokens, 5)).unwrap_err(),
                Error::Binding,
                "{keys:?} {values:?}"
            );
            0
        } else if unfinished {
            assert!(capture.append(0, append(0, tokens, 5)).is_err());
            1
        } else {
            let first = 1 + dice.below(tokens);
            capture.append(0, append(0, first, 5)).unwrap();
            if first < tokens {
                let rest = tokens - first;
                let recycled = capture.append(1, append(first, rest, 4));
                assert_eq!(recycled.unwrap_err(), Error::Stale);
                assert_eq!((capture.revision(), capture.len()), (1, first));
                capture.append(1, append(first, rest, 5)).unwrap();
            }
            for (token, [key, value]) in written.iter().enumerate() {
                let kept = capture.token(100 + token as u64).unwrap();
                assert_eq!(read(kept.key()), bits(key), "{keys:?}");
                assert_eq!(read(kept.value()), bits(value), "{values:?}");
            }
            2 + usize::from(shared)
        };
        counts[case] += 1;
        if case < 2 {
            assert_eq!((capture.revision(), capture.len()), (0, 0));
        }
    }
    println!("overlapping, unfinished, in two buffers, apart in one buffer: {counts:?}");
    assert!(counts.iter().all(|count| *count > 50), "{counts:?}");
}
