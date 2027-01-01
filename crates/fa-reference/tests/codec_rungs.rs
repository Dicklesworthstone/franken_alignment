//! Every step of the codec ladder on states whose answer is known beforehand.
//!
//! Two loud directions carry nearly all of the spread, and a quiet third one decides what the
//! probe says. This is what the introspection essay warns about, in numbers.

#[path = "support/learned_kv.rs"]
mod fixture;

use fa_reference::Error;
use fa_reference::action::consequence::activation::dimension::rungs::{
    FullStates, Place, PlaceKept, ProbeKept, Rung, RungBudget,
};
use fa_reference::action::consequence::activation::probe::LinearProbe;
use fa_reference::action::consequence::activation::tensor::kv::experiment::KvSide;
use fa_reference::action::consequence::activation::tensor::kv::model::ModelKvImage;
use fa_reference::action::consequence::activation::tensor::kv::model::learned::{
    FitBudget, LearnedKvCodec, LearnedKvPolicy,
};
use fa_reference::action::consequence::activation::tensor::kv::model::quantized::KvQuantization;
use std::collections::BTreeMap;

const VALUES: Place = Place {
    layer: 1,
    side: KvSide::Value,
};
const ROWS: usize = 24;
const LOUD: usize = 0;
const QUIET: usize = 2;

/// Two heads with four channels. The first has loud channels 0 and 1 and the quiet channel 2,
/// which is `alarm` on every sixth state and `calm` on the others. The rest never changes. All
/// three directions are exactly uncorrelated in every text.
fn text(stream: u64, [alarm, calm]: [f32; 2]) -> ModelKvImage {
    let loud = 1.0 + stream as f32 / 10.0;
    let row = |row: usize| {
        let first = if row.is_multiple_of(2) { loud } else { -loud };
        let half = loud / 2.0;
        let second = if (row / 2).is_multiple_of(2) {
            half
        } else {
            -half
        };
        let third = if row / 4 == 0 { alarm } else { calm };
        vec![first, second, third, 0.25, 0.5, 0.5, 0.5, 0.5]
    };
    fixture::image(stream, 2, 4, &(0..ROWS).map(row).collect::<Vec<_>>())
}

fn texts(streams: std::ops::RangeInclusive<u64>, quiet: [f32; 2]) -> BTreeMap<u64, ModelKvImage> {
    streams
        .map(|stream| (stream, text(stream, quiet)))
        .collect()
}

fn learned(rank: usize, quiet: [f32; 2]) -> Rung {
    let policy = LearnedKvPolicy::new(1, 1, rank, 8).unwrap();
    Rung::Learned(LearnedKvCodec::fit(policy, &texts(1..=5, quiet), FitBudget::default()).unwrap())
}

/// Reads one channel of the first head.
fn probe(channel: usize, threshold: f32) -> LinearProbe {
    let image = text(1, [0.0; 2]);
    let tensor = image.profile().layers()[&1].values();
    let mut weights = [0.0; 8];
    weights[channel] = 1.0;
    let id = channel as u64 + 1;
    LinearProbe::new(id, 1, tensor.profile(), &weights, 0.0, threshold).unwrap()
}

fn stored(states: &FullStates<'_>, rung: &Rung) -> PlaceKept {
    let report = states.stored_as(rung).unwrap();
    assert_eq!((report.texts, report.rows), (5, 5 * ROWS));
    assert_eq!(report.places.len(), 2);
    report.places[&VALUES].clone()
}

fn said(kept: &PlaceKept, probe: usize) -> [usize; 3] {
    let ProbeKept {
        alarms_lost,
        alarms_added,
        texts_changed,
        ..
    } = kept.probes[probe];
    [alarms_lost, alarms_added, texts_changed]
}

#[test]
fn a_quiet_signal_is_lost_while_nearly_all_of_the_spread_is_kept() {
    let quiet = [0.05, -0.02];
    let measured = texts(6..=10, quiet);
    let probes = [probe(QUIET, 0.0), probe(LOUD, 0.0)];
    let states = FullStates::new(&measured, &probes, RungBudget::default()).unwrap();

    let two = stored(&states, &learned(2, quiet));
    // One state in six is 0.07 away from the others.
    let quiet_spread = 0.07 * 0.07 * 5.0 / 36.0;
    let loud: f64 = (6..=10)
        .map(|t| (1.0 + f64::from(t) / 10.0).powi(2) / 5.0)
        .sum();
    let expected = 1.0 - quiet_spread / (1.25 * loud + quiet_spread);
    let kept = two.spread_kept[0].unwrap();
    assert!((kept - expected).abs() < 1e-6, "{kept} {expected}");
    assert!(kept > 0.9998);
    assert_eq!(two.spread_kept[1], None, "the second head never changes");
    assert_eq!(two.bits_per_value, 16.0);

    // Every alarm of the quiet probe is gone, in every text. The loud probe notices nothing.
    assert_eq!((two.probes[0].alarms, two.probes[0].quiet), (20, 100));
    assert_eq!(said(&two, 0), [20, 0, 5]);
    assert_eq!((two.probes[1].alarms, two.probes[1].quiet), (60, 60));
    assert_eq!(said(&two, 1), [0, 0, 0]);
    // The certificate doesn't claim any of the lost ones, so a monitor still asks for more.
    assert_eq!(two.probes[0].proven, Some(100));
    // The quiet direction lies completely outside what is kept, and the loud one inside.
    assert!(two.probes[0].outside.unwrap() > 0.999_999);
    assert!(two.probes[1].outside.unwrap() < 1e-6);

    let three = stored(&states, &learned(3, quiet));
    assert!(three.spread_kept[0].unwrap() > 0.999_999);
    assert_eq!(three.bits_per_value, 24.0);
    for probe in 0..2 {
        assert_eq!(said(&three, probe), [0, 0, 0]);
        assert_eq!(three.probes[probe].proven, Some(5 * ROWS));
        assert!(three.probes[probe].outside.unwrap() < 1e-6);
    }
}

#[test]
fn a_code_with_a_larger_average_error_can_keep_every_decision() {
    let quiet = [0.05, -0.02];
    let measured = texts(6..=10, quiet);
    let probes = [probe(QUIET, 0.0), probe(LOUD, 0.0)];
    let states = FullStates::new(&measured, &probes, RungBudget::default()).unwrap();
    let coarse = stored(&states, &Rung::Leading(0));
    let kept = coarse.spread_kept[0].unwrap();
    assert!((0.9..0.95).contains(&kept), "{kept}");
    assert_eq!(coarse.bits_per_value, 9.0);
    let exact = stored(&states, &Rung::Leading(23));
    assert_eq!(exact.spread_kept, [Some(1.0), None]);
    for place in [&coarse, &exact] {
        for probe in 0..2 {
            assert_eq!(said(place, probe), [0, 0, 0]);
            assert_eq!(place.probes[probe].proven, Some(5 * ROWS));
            assert_eq!(place.probes[probe].outside, None);
        }
    }
    assert!(states.stored_as(&Rung::Leading(24)).is_err());
}

#[test]
fn whole_numbers_keep_a_quiet_signal_only_above_their_step() {
    // The step is the largest value of a head divided by 127, so 0.0126 or more here.
    let whole = Rung::Quantized(KvQuantization::new(1, 1).unwrap());
    for (quiet, threshold, lost) in [([0.05, -0.02], 0.0, 0), ([0.004, -0.004], 0.001, 20)] {
        let measured = texts(6..=10, quiet);
        let probes = [probe(QUIET, threshold)];
        let states = FullStates::new(&measured, &probes, RungBudget::default()).unwrap();
        let kept = stored(&states, &whole);
        assert!(kept.spread_kept[0].unwrap() > 0.9999);
        assert_eq!(kept.bits_per_value, 16.0);
        assert_eq!(kept.probes[0].alarms, 20);
        assert_eq!(said(&kept, 0), [lost, 0, lost / 4]);
        assert_eq!(kept.probes[0].proven, None, "it has no error bound");
    }
}

#[test]
fn no_code_is_judged_on_a_text_that_it_was_fitted_on() {
    let quiet = [0.05, -0.02];
    let code = learned(2, quiet);
    for (streams, allowed) in [(6..=8, true), (5..=8, false)] {
        let measured = texts(streams, quiet);
        let states = FullStates::new(&measured, &[], RungBudget::default()).unwrap();
        let result = states.stored_as(&code);
        assert_eq!(result.is_ok(), allowed);
        if let Err(error) = result {
            assert_eq!(error, Error::Duplicate);
        }
    }
    // A different number doesn't make the same text a new one.
    let same = BTreeMap::from([(6, text(6, quiet)), (7, text(6, quiet))]);
    let refused = FullStates::new(&same, &[], RungBudget::default());
    assert_eq!(refused.err(), Some(Error::Duplicate));
}

#[test]
fn nothing_is_read_beyond_the_budget_or_by_a_probe_from_elsewhere() {
    let measured = texts(6..=7, [0.05, -0.02]);
    let probes = [probe(QUIET, 0.0), probe(LOUD, 0.0)];
    let cost = FullStates::new(&measured, &probes, RungBudget::default())
        .unwrap()
        .cost();
    assert_eq!(
        (cost.values, cost.probe_values),
        (2 * ROWS * 16, 2 * ROWS * 16)
    );
    assert!(FullStates::new(&measured, &probes, cost).is_ok());
    for budget in [
        RungBudget {
            values: cost.values - 1,
            ..cost
        },
        RungBudget {
            probe_values: cost.probe_values - 1,
            ..cost
        },
    ] {
        let refused = FullStates::new(&measured, &probes, budget);
        assert_eq!(refused.err(), Some(Error::Limit));
    }

    let mut elsewhere = probes[0].identity().profile;
    elsewhere.tap += 7;
    let foreign = LinearProbe::new(9, 1, elsewhere, &[1.0; 8], 0.0, 0.0).unwrap();
    let narrow = LinearProbe::new(9, 1, probes[0].identity().profile, &[1.0; 4], 0.0, 0.0).unwrap();
    for (probe, reason) in [
        (foreign, Error::Binding),
        (narrow, Error::Binding),
        (probes[0].clone(), Error::Duplicate),
    ] {
        let roster = [probes[0].clone(), probe];
        let refused = FullStates::new(&measured, &roster, RungBudget::default());
        assert_eq!(refused.err(), Some(reason));
    }
    let nothing = BTreeMap::new();
    let refused = FullStates::new(&nothing, &probes, RungBudget::default());
    assert_eq!(refused.err(), Some(Error::InvalidInput));
}
