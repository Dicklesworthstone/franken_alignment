//! States on surfaces whose dimension is known, and states that must not look like one.
#[allow(dead_code)]
#[path = "support/restart_model.rs"]
mod support;

use fa_reference::Error;
use fa_reference::action::consequence::activation::dimension::{
    DimensionBudget, DimensionReport, MAX_SAMPLE_ROWS, StateSample,
};
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, MAX_DECODER_PRODUCTS,
};
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::activation::tensor::kv::model::ModelKvImage;
use fa_reference::action::consequence::activation::tensor::kv::model::learned::GroupKey;
use fa_reference::action::consequence::activation::{CaptureProfile, FrameIdentity, SourceFrame};
use std::collections::BTreeMap;
use std::f64::consts::TAU;

const WIDTH: usize = 32;
type Frames = BTreeMap<u64, Vec<SourceFrame>>;

struct Random(u64);

impl Random {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut word = self.0;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        word ^= word >> 31;
        (word >> 11) as f64 / (1_u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let length = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        length * (TAU * self.unit()).cos()
    }
    fn normals(&mut self, count: usize) -> Vec<f64> {
        (0..count).map(|_| self.normal()).collect()
    }
}

fn identity(stream: u64, position: u64) -> FrameIdentity {
    FrameIdentity {
        profile: CaptureProfile {
            tenant: 1,
            model: 2,
            model_generation: 3,
            tap: 4,
            layout_generation: 5,
        },
        stream,
        sequence: position + 1,
        position,
    }
}

fn frame(stream: u64, position: u64, values: &[f64]) -> SourceFrame {
    let values: Vec<f32> = values.iter().map(|value| *value as f32).collect();
    SourceFrame::capture(identity(stream, position), &values).unwrap()
}

/// So many texts with so many tokens each, one state for every token.
fn texts(texts: u64, tokens: u64, mut state: impl FnMut(u64) -> Vec<f64>) -> Frames {
    (1..=texts)
        .map(|text| {
            let frames = (0..tokens).map(|token| frame(text, token, &state(token)));
            (text, frames.collect())
        })
        .collect()
}

/// A flat surface with this many dimensions, turned so that every coordinate takes part.
fn flat(seed: u64, count: u64, tokens: u64, dimensions: usize) -> Frames {
    flat_and_larger(seed, count, tokens, dimensions, 1.0)
}

fn flat_and_larger(seed: u64, count: u64, tokens: u64, dimensions: usize, times: f64) -> Frames {
    let mut random = Random(seed);
    texts(count, tokens, |_| {
        let place = random.normals(dimensions);
        (0..WIDTH)
            .map(|coordinate| {
                let signed = place.iter().enumerate().map(|(direction, value)| {
                    let odd = ((direction + 1) & coordinate).count_ones() % 2 == 1;
                    if odd { -value } else { *value }
                });
                times * signed.sum::<f64>()
            })
            .collect()
    })
}

fn sample(frames: &Frames) -> StateSample {
    StateSample::from_frames(frames, DimensionBudget::default()).unwrap()
}

/// What was measured, and the same after every coordinate was shuffled.
fn measured(frames: &Frames) -> [DimensionReport; 2] {
    let sample = sample(frames);
    let shuffled = sample.shuffled(3).unwrap();
    [sample, shuffled].map(|sample| sample.measure(DimensionBudget::default()).unwrap())
}

#[test]
fn a_flat_surface_has_the_dimension_it_was_made_with_and_loses_it_when_shuffled() {
    for dimensions in [2, 4, 8] {
        let [found, shuffled] = measured(&flat(7, 20, 20, dimensions));
        let true_value = dimensions as f64;
        assert_eq!((found.rows, found.sequences, found.most), (400, 20, WIDTH));
        assert!((found.spread.value - true_value).abs() < 0.3, "{found:?}");
        assert!(
            (found.neighbours.value - true_value).abs() < 0.5,
            "{found:?}"
        );
        let [low, high] = found.neighbours.interval.unwrap();
        assert!(low < true_value && true_value < high, "{found:?}");
        assert_eq!((found.shuffled, shuffled.shuffled), (None, Some(3)));
        assert!(shuffled.spread.value > 28.0, "{shuffled:?}");
        assert!(shuffled.neighbours.value > 18.0, "{shuffled:?}");
    }
}

#[test]
fn a_curve_through_eight_directions_is_one_dimensional_only_for_its_neighbours() {
    let mut random = Random(9);
    let curve = texts(20, 20, |_| {
        let place = TAU * random.unit();
        (1..=4)
            .flat_map(|turns| {
                let angle = f64::from(turns) * place;
                [angle.cos(), angle.sin()]
            })
            .collect()
    });
    let [found, shuffled] = measured(&curve);
    assert!(found.spread.value > 7.0, "{found:?}");
    let [low, high] = found.neighbours.interval.unwrap();
    assert!(0.5 < low && low < 1.0 && 1.0 < high && high < 1.5);
    assert!(shuffled.neighbours.value > 5.0, "{shuffled:?}");
}

#[test]
fn noise_in_every_direction_does_not_look_like_a_surface() {
    let mut random = Random(5);
    let noise = texts(20, 20, |_| random.normals(WIDTH));
    let [found, shuffled] = measured(&noise);
    assert!(
        found.spread.value > 25.0 && found.neighbours.value > 18.0,
        "{found:?}"
    );
    // There was nothing that shuffling could take away.
    assert!((found.spread.value - shuffled.spread.value).abs() < 1.5);
    assert!((found.neighbours.value - shuffled.neighbours.value).abs() < 5.0);
}

#[test]
fn slow_paths_through_six_dimensions_do_not_count_as_one() {
    let mut random = Random(13);
    let mut place = Vec::new();
    let paths = texts(60, 30, |token| {
        if token == 0 {
            place = random.normals(6);
        }
        for value in &mut place {
            *value = 0.98 * *value + (1.0_f64 - 0.98 * 0.98).sqrt() * random.normal();
        }
        place.clone()
    });
    let found = sample(&paths).measure(DimensionBudget::default()).unwrap();
    // Each state lies next to the one before it, and that must not decide.
    assert!(found.neighbours.value > 4.5, "{found:?}");
}

#[test]
fn a_larger_scale_changes_nothing_and_shared_first_tokens_are_left_out() {
    let frames = flat(7, 20, 20, 4);
    let [found, _] = measured(&frames);
    let [larger, _] = measured(&flat_and_larger(7, 20, 20, 4, 1024.0));
    assert!((larger.spread.value - found.spread.value).abs() < 1e-9);
    assert!((larger.neighbours.value - found.neighbours.value).abs() < 1e-9);

    let mut shared = frames;
    for (text, states) in &mut shared {
        states[0] = frame(*text, 0, &[0.5; WIDTH]);
    }
    let [with_shared, _] = measured(&shared);
    assert_eq!((found.repeated_rows, with_shared.repeated_rows), (0, 20));
    assert!((with_shared.neighbours.value - 4.0).abs() < 0.5);
}

#[test]
fn few_texts_give_no_interval_and_two_give_nothing() {
    for (count, interval) in [(3, false), (4, false), (5, true)] {
        let found = sample(&flat(7, count, 40, 2)).measure(DimensionBudget::default());
        let found = found.unwrap();
        assert_eq!(found.spread.interval.is_some(), interval);
        assert_eq!(found.neighbours.interval.is_some(), interval);
    }
    let two = StateSample::from_frames(&flat(7, 2, 40, 2), DimensionBudget::default());
    assert_eq!(two.err(), Some(Error::Incomplete));
}

#[test]
fn nothing_is_copied_or_measured_beyond_its_budget() {
    let frames = flat(7, 5, 8, 2);
    let most = DimensionBudget::default();
    let cost = most.admit(40, 5, WIDTH).unwrap();
    assert_eq!(cost.values, 40 * WIDTH);
    let sample = StateSample::from_frames(&frames, cost).unwrap();
    let found = sample.measure(cost).unwrap();
    assert_eq!(found.cost, cost);
    assert_eq!(sample.measure(most).unwrap(), found);

    let less = [
        DimensionBudget {
            values: cost.values - 1,
            ..cost
        },
        DimensionBudget {
            scratch_values: cost.scratch_values - 1,
            ..cost
        },
        DimensionBudget {
            work_units: cost.work_units - 1,
            ..cost
        },
    ];
    for budget in less {
        let refused = StateSample::from_frames(&frames, budget).err();
        assert_eq!(refused, Some(Error::Limit), "{budget:?}");
        assert_eq!(sample.measure(budget).err(), Some(Error::Limit));
    }
    // Nobody can raise the limits themselves, and nothing has to exist to ask.
    let raised = DimensionBudget {
        values: most.values + 1,
        ..most
    };
    assert_eq!(raised.admit(40, 5, WIDTH).err(), Some(Error::Limit));
    assert!(most.admit(MAX_SAMPLE_ROWS, 20, 64).is_ok());
    let rows = most.admit(MAX_SAMPLE_ROWS + 1, 20, 64);
    assert_eq!(rows.err(), Some(Error::Limit));
}

#[test]
fn only_finite_states_of_one_place_and_of_separate_texts_are_compared() {
    let good = flat(7, 5, 4, 2);
    let refused = |change: &dyn Fn(&mut Frames)| {
        let mut frames = good.clone();
        change(&mut frames);
        StateSample::from_frames(&frames, DimensionBudget::default()).err()
    };
    assert_eq!(refused(&|_| ()), None);

    let state = vec![0.5; WIDTH];
    let values = [0.5_f32; WIDTH];
    for number in [f32::NAN, f32::INFINITY] {
        let mut values = values;
        values[7] = number;
        let broken = SourceFrame::capture(identity(2, 3), &values);
        assert_eq!(broken.err(), Some(Error::InvalidInput));
    }
    let elsewhere = refused(&|frames| {
        let mut other = identity(2, 3);
        other.profile.tap = 9;
        let moved = SourceFrame::capture(other, &values).unwrap();
        frames.get_mut(&2).unwrap()[3] = moved;
    });
    assert_eq!(elsewhere, Some(Error::Binding));
    let narrower = refused(&|frames| {
        frames.get_mut(&2).unwrap()[3] = frame(2, 3, &state[1..]);
    });
    assert_eq!(narrower, Some(Error::Binding));
    let mixed = refused(&|frames| {
        frames.get_mut(&2).unwrap()[3] = frame(1, 9, &state);
    });
    assert_eq!(mixed, Some(Error::Binding));
    // A text that counts twice would make the interval too small.
    let twice = refused(&|frames| {
        let again = frames[&1].clone();
        frames.insert(6, again);
    });
    assert_eq!(twice, Some(Error::Duplicate));
    let repeated = refused(&|frames| {
        frames.get_mut(&2).unwrap()[3] = frame(2, 2, &state);
    });
    assert_eq!(repeated, Some(Error::Duplicate));
    let unnamed = refused(&|frames| {
        let text = frames.remove(&1).unwrap();
        frames.insert(0, text);
    });
    assert_eq!(unnamed, Some(Error::InvalidInput));
    let empty = refused(&|frames| {
        frames.insert(6, Vec::new());
    });
    assert_eq!(empty, Some(Error::InvalidInput));
}

/// The states of a real run of the small decoder, for every text of six tokens.
fn caches(texts: u64) -> BTreeMap<u64, ModelKvImage> {
    let model = support::model();
    let budget = DecoderBudget {
        scalar_products: MAX_DECODER_PRODUCTS,
    };
    (1..=texts)
        .map(|text| {
            let tokens: Vec<u32> = (0..6)
                .map(|place| (text / 3_u64.pow(place) % 3) as u32)
                .collect();
            let run = model.recompute(text, &tokens, budget).unwrap();
            (text, run.cache_image().unwrap())
        })
        .collect()
}

#[test]
fn one_stored_head_of_a_model_is_measured_in_its_own_space() {
    let caches = caches(30);
    let layers: Vec<u64> = support::model()
        .cache_profile()
        .layers()
        .keys()
        .copied()
        .collect();
    let group = |layer, side, head| GroupKey { layer, side, head };
    let ask = |group| StateSample::from_cache(&caches, group, DimensionBudget::default());

    let sample = ask(group(layers[1], KvSide::Value, 0)).unwrap();
    let found = sample.measure(DimensionBudget::default()).unwrap();
    assert_eq!((found.rows, found.sequences, found.most), (180, 30, 2));
    assert_eq!(found.space.head, Some(0));
    assert!(
        (1.0..=2.0 + 1e-9).contains(&found.spread.value),
        "{found:?}"
    );
    let keys = ask(group(layers[1], KvSide::Key, 0)).unwrap();
    assert_ne!(keys.space().profile, found.space.profile);

    // In the first layer a state is one of three words, so no neighbour says anything.
    let first = ask(group(layers[0], KvSide::Value, 0)).unwrap();
    let said = first.measure(DimensionBudget::default());
    assert_eq!(said.err(), Some(Error::Incomplete));

    for missing in [
        group(layers[1], KvSide::Value, 1),
        group(layers[1] + 7, KvSide::Value, 0),
    ] {
        assert_eq!(ask(missing).err(), Some(Error::Missing));
    }
}
