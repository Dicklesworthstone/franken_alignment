//! What a smaller copy of a state keeps: the spread on average, and the decisions of probes.
//!
//! The introspection essay wants a small summary to stand for a large state. A small average
//! error says little about that, because a rare signal can lie in a direction with hardly any
//! spread. Hypothesis H15 asks for both numbers at every step of the ladder (§10.3, §10.14):
//! how much of the spread is kept, and on how many states a registered probe still decides as
//! it does on the full state.
//!
//! An alarm here is a probe above its threshold. It doesn't say that something harmful goes on.

use super::super::probe::learned::{
    CheckedKvBudget, CheckedLearnedKv, KvRow, LearnedKvView, ResidualRetention,
};
use super::super::probe::{LinearProbe, ProbeIdentity, ProbeOutcome};
use super::super::tensor::TensorContract;
use super::super::tensor::kv::experiment::{KvCell, KvSide};
use super::super::tensor::kv::model::learned::{CompressionBudget, LearnedKvCodec};
use super::super::tensor::kv::model::quantized::{
    KvQuantization, QuantizationBudget, QuantizedKvImage,
};
use super::super::tensor::kv::model::{ModelKvImage, ModelKvProfile};
use super::super::{FRACTION_BITS, ProgressiveFrame, SourceFrame};
use super::{MAX_SAMPLE_ROWS, MAX_SAMPLE_SEQUENCES, filled, frames, total};
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_RUNG_VALUES: usize = 134_217_728;
pub const MAX_RUNG_PROBE_VALUES: usize = 268_435_456;

/// One way to store a state with fewer bits.
#[derive(Clone, Debug)]
pub enum Rung {
    /// Sign, exponent and so many leading bits of the fraction. 23 of them are the exact state.
    Leading(u8),
    /// A whole number from -127 to 127 for each value, and one scale for each head and token.
    Quantized(KvQuantization),
    /// The directions with the most spread, fitted on other texts than the measured ones.
    Learned(LearnedKvCodec),
}

/// What one pass over the texts may read. It is checked before anything is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RungBudget {
    /// Values of all texts.
    pub values: usize,
    /// Values that all probes read together.
    pub probe_values: usize,
}

impl Default for RungBudget {
    fn default() -> Self {
        Self {
            values: MAX_RUNG_VALUES,
            probe_values: MAX_RUNG_PROBE_VALUES,
        }
    }
}

/// The keys or the values of one layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub layer: u64,
    pub side: KvSide,
}

/// One probe on the same states, once in full and once as they come back from the small copy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeKept {
    pub probe: ProbeIdentity,
    /// States that are above the threshold in full.
    pub alarms: usize,
    /// States that are below it. What is left lies exactly on it.
    pub quiet: usize,
    /// Not quiet in full, and quiet in the small copy: nobody would hear this alarm any more.
    pub alarms_lost: usize,
    /// Quiet in full, and no longer quiet in the small copy.
    pub alarms_added: usize,
    /// Texts with a lost or an added alarm. The states of one text depend on each other.
    pub texts_changed: usize,
    /// States on which the small copy proves the decision by itself (§10.4). On all others a
    /// monitor has to ask for more. `None`: this way to store a state has no error bound.
    pub proven: Option<usize>,
    /// The share of the probe's own direction that lies outside the kept directions: 0 is all
    /// inside, 1 is all thrown away. `None`: this way to store a state keeps no directions.
    pub outside: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceKept {
    /// Without headers, error bounds and the fitted directions, which all texts share.
    pub bits_per_value: f64,
    /// For each stored head, `1 - squared error / squared spread`. Below zero, the average of
    /// the measured states would have been the better copy. `None`: the head never changes.
    pub spread_kept: Vec<Option<f64>>,
    pub probes: Vec<ProbeKept>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RungReport {
    pub texts: usize,
    pub rows: usize,
    pub places: BTreeMap<Place, PlaceKept>,
}

/// The full states with everything that a smaller copy is compared with.
pub struct FullStates<'a> {
    texts: &'a BTreeMap<u64, ModelKvImage>,
    places: BTreeMap<Place, Full>,
    rows: usize,
    cost: RungBudget,
}

struct Full {
    tensor: TensorContract,
    probes: Vec<LinearProbe>,
    /// For each head, the sum of the squared distances from the average state.
    spread: Vec<f64>,
    /// For each probe, its decision on every state.
    decided: Vec<Vec<ProbeOutcome>>,
}

impl<'a> FullStates<'a> {
    /// Each text has its own number, and each probe belongs to exactly one place of the model.
    pub fn new(
        texts: &'a BTreeMap<u64, ModelKvImage>,
        probes: &[LinearProbe],
        budget: RungBudget,
    ) -> Result<Self, Error> {
        let profile = texts.values().next().ok_or(Error::InvalidInput)?.profile();
        let rows = total(texts.values().map(ModelKvImage::len))?;
        if texts.len() > MAX_SAMPLE_SEQUENCES
            || rows > MAX_SAMPLE_ROWS
            || budget.values > MAX_RUNG_VALUES
            || budget.probe_values > MAX_RUNG_PROBE_VALUES
        {
            return Err(Error::Limit);
        }
        let widths = probes.iter().map(|probe| probe.identity().dimensions);
        let cost = RungBudget {
            values: total(texts.values().map(ModelKvImage::normalized_values))?,
            probe_values: total(widths)?.checked_mul(rows).ok_or(Error::Overflow)?,
        };
        if cost.values > budget.values || cost.probe_values > budget.probe_values {
            return Err(Error::Limit);
        }
        let mut streams = BTreeSet::new();
        for (origin, text) in texts {
            if text.profile() != profile {
                return Err(Error::Binding);
            }
            if *origin == 0 {
                return Err(Error::InvalidInput);
            }
            let layers = text.descriptor();
            let layer = layers.layers().values().next().ok_or(Error::Missing)?;
            if !streams.insert(layer.stream) {
                return Err(Error::Duplicate);
            }
        }
        let mut places = assign(profile, probes)?;
        for (place, full) in &mut places {
            full.read(texts, *place)?;
        }
        Ok(Self {
            texts,
            places,
            rows,
            cost,
        })
    }

    pub fn rows(&self) -> usize {
        self.rows
    }
    /// What one pass reads. Every rung takes one more.
    pub fn cost(&self) -> RungBudget {
        self.cost
    }

    /// Stores every text this way, reads it back and compares. A learned code refuses a text
    /// that it was fitted on, because it would look better there than it is.
    pub fn stored_as(&self, rung: &Rung) -> Result<RungReport, Error> {
        let mut errors = BTreeMap::new();
        let mut kept: BTreeMap<Place, Vec<ProbeKept>> = BTreeMap::new();
        for (place, full) in &self.places {
            errors.insert(*place, filled(full.tensor.heads(), 0.0)?);
            let proven = !matches!(rung, Rung::Quantized(_));
            let empty = full.probes.iter().zip(&full.decided);
            let empty = empty.map(|(probe, decided)| {
                let count = |outcome| decided.iter().filter(|one| **one == outcome).count();
                ProbeKept {
                    probe: probe.identity(),
                    alarms: count(ProbeOutcome::CertifiedAlarm),
                    quiet: count(ProbeOutcome::CertifiedQuiet),
                    alarms_lost: 0,
                    alarms_added: 0,
                    texts_changed: 0,
                    proven: proven.then_some(0),
                    outside: rung.outside(*place, probe),
                }
            });
            kept.insert(*place, empty.collect());
        }
        let mut before = 0;
        for (origin, text) in self.texts {
            let stored = Stored::new(rung, *origin, text)?;
            for (place, full) in &self.places {
                let error = errors.get_mut(place).ok_or(Error::Missing)?;
                let probes = kept.get_mut(place).ok_or(Error::Missing)?;
                full.compare(text, *place, &stored, before, error, probes)?;
            }
            before += text.len();
        }
        let places = self.places.iter().map(|(place, full)| {
            let spread = full.spread.iter().zip(&errors[place]);
            let spread_kept = spread
                .map(|(spread, error)| (*spread > 0.0).then(|| 1.0 - error / spread))
                .collect();
            let report = PlaceKept {
                bits_per_value: rung.bits_per_value(full.tensor.channels()),
                spread_kept,
                probes: kept[place].clone(),
            };
            (*place, report)
        });
        Ok(RungReport {
            texts: self.texts.len(),
            rows: self.rows,
            places: places.collect(),
        })
    }
}

/// Every place of the model with its probes. A probe without exactly one place is refused.
fn assign(
    profile: &ModelKvProfile,
    probes: &[LinearProbe],
) -> Result<BTreeMap<Place, Full>, Error> {
    let mut places = BTreeMap::new();
    for (layer, contract) in profile.layers() {
        for (side, tensor) in [
            (KvSide::Key, contract.keys()),
            (KvSide::Value, contract.values()),
        ] {
            let full = Full {
                tensor: tensor.clone(),
                probes: Vec::new(),
                spread: filled(tensor.heads(), 0.0)?,
                decided: Vec::new(),
            };
            places.insert(
                Place {
                    layer: *layer,
                    side,
                },
                full,
            );
        }
    }
    for probe in probes {
        let identity = probe.identity();
        let mut fitting = places.values_mut().filter(|full| {
            full.tensor.profile() == identity.profile
                && full.tensor.dimensions() == identity.dimensions
        });
        let full = fitting.next().ok_or(Error::Binding)?;
        if fitting.next().is_some() {
            return Err(Error::Binding);
        }
        let known = full.probes.iter().map(LinearProbe::identity);
        if known
            .map(|one| (one.id, one.generation))
            .any(|one| one == (identity.id, identity.generation))
        {
            return Err(Error::Duplicate);
        }
        full.probes.push(probe.clone());
        full.decided.push(Vec::new());
    }
    Ok(places)
}

impl Full {
    fn read(&mut self, texts: &BTreeMap<u64, ModelKvImage>, place: Place) -> Result<(), Error> {
        let mut average = filled(self.tensor.dimensions(), 0.0)?;
        let mut rows = 0_usize;
        for text in texts.values() {
            for frame in frames(text, place.layer, place.side)? {
                rows += 1;
                for (sum, word) in average.iter_mut().zip(frame.words.iter()) {
                    *sum += f64::from(f32::from_bits(*word));
                }
                for (probe, decided) in self.probes.iter().zip(&mut self.decided) {
                    decided.push(decide(probe, frame)?);
                }
            }
        }
        for sum in &mut average {
            *sum /= rows as f64;
        }
        let channels = self.tensor.channels();
        for text in texts.values() {
            for frame in frames(text, place.layer, place.side)? {
                for (index, word) in frame.words.iter().enumerate() {
                    let apart = f64::from(f32::from_bits(*word)) - average[index];
                    self.spread[index / channels] += apart * apart;
                }
            }
        }
        Ok(())
    }

    /// `before` counts the states of the texts that came earlier.
    fn compare(
        &self,
        text: &ModelKvImage,
        place: Place,
        stored: &Stored,
        before: usize,
        errors: &mut [f64],
        kept: &mut [ProbeKept],
    ) -> Result<(), Error> {
        let channels = self.tensor.channels();
        let mut changed = vec![false; kept.len()];
        for (row, frame) in frames(text, place.layer, place.side)?
            .into_iter()
            .enumerate()
        {
            let small = stored.values(frame, place, channels)?;
            for (index, (word, small)) in frame.words.iter().zip(&small).enumerate() {
                let error = f64::from(f32::from_bits(*word)) - f64::from(*small);
                errors[index / channels] += error * error;
            }
            let small = SourceFrame::capture(frame.identity(), &small)?;
            for (index, probe) in self.probes.iter().enumerate() {
                let full = self.decided[index][before + row];
                let copy = decide(probe, &small)?;
                let quiet = [full, copy].map(|one| one == ProbeOutcome::CertifiedQuiet);
                kept[index].alarms_lost += usize::from(quiet == [false, true]);
                kept[index].alarms_added += usize::from(quiet == [true, false]);
                changed[index] |= quiet[0] != quiet[1];
                let Some(said) = stored.proves(probe, frame, place)? else {
                    continue;
                };
                if said == ProbeOutcome::NeedsRefinement {
                    continue;
                }
                // A proof that contradicts the full state would be a mistake in the codec.
                if said != full {
                    return Err(Error::Binding);
                }
                kept[index].proven = kept[index].proven.map(|proven| proven + 1);
            }
        }
        for (kept, changed) in kept.iter_mut().zip(changed) {
            kept.texts_changed += usize::from(changed);
        }
        Ok(())
    }
}

impl Rung {
    fn bits_per_value(&self, channels: usize) -> f64 {
        match self {
            Self::Leading(bits) => f64::from(9 + bits),
            Self::Quantized(_) => 8.0 + 32.0 / channels as f64,
            Self::Learned(codec) => (32 * codec.policy().rank()) as f64 / channels as f64,
        }
    }

    /// The fitted directions of a head are orthonormal, up to the rounding of their values.
    fn outside(&self, place: Place, probe: &LinearProbe) -> Option<f64> {
        let Self::Learned(codec) = self else {
            return None;
        };
        let (weights, _, _) = probe.coefficient_bits();
        let heads = codec.groups().iter();
        let heads = heads.filter(|(key, _)| (key.layer, key.side) == (place.layer, place.side));
        let (mut all, mut inside) = (0.0, 0.0);
        for (key, basis) in heads {
            let channels = basis.channels();
            let weights = weights.iter().skip(key.head * channels).take(channels);
            let weights: Vec<f64> = weights
                .map(|word| f64::from(f32::from_bits(*word)))
                .collect();
            all += weights.iter().map(|weight| weight * weight).sum::<f64>();
            for axis in basis.axes().chunks_exact(channels) {
                let along = weights.iter().zip(axis);
                let along: f64 = along.map(|(weight, axis)| weight * f64::from(*axis)).sum();
                inside += along * along;
            }
        }
        (all > 0.0).then(|| (1.0 - inside / all).clamp(0.0, 1.0))
    }
}

/// One text as it comes back from a smaller copy. Given to the model that wrote it, it shows
/// whether the model goes on in the same way. It is never an image: what was lost stays lost.
pub struct SmallCopy<'a> {
    text: &'a ModelKvImage,
    stored: Stored,
}

impl<'a> SmallCopy<'a> {
    /// `origin` is the number of the text. A learned code refuses one that it was fitted on.
    pub fn new(rung: &Rung, origin: u64, text: &'a ModelKvImage) -> Result<Self, Error> {
        Ok(Self {
            text,
            stored: Stored::new(rung, origin, text)?,
        })
    }

    /// One state for each token, in the order of their positions.
    pub fn states(&self, place: Place) -> Result<Vec<Vec<f32>>, Error> {
        let layers = self.text.profile().layers();
        let contract = layers.get(&place.layer).ok_or(Error::Missing)?;
        let tensor = match place.side {
            KvSide::Key => contract.keys(),
            KvSide::Value => contract.values(),
        };
        let states = frames(self.text, place.layer, place.side)?.into_iter();
        states
            .map(|frame| self.stored.values(frame, place, tensor.channels()))
            .collect()
    }
}

/// One text after it was stored.
enum Stored {
    Leading(u8),
    Quantized(QuantizedKvImage),
    Learned(LearnedKvView),
}

impl Stored {
    fn new(rung: &Rung, origin: u64, text: &ModelKvImage) -> Result<Self, Error> {
        Ok(match rung {
            Rung::Leading(bits) => Self::Leading(*bits),
            Rung::Quantized(policy) => {
                let budget = QuantizationBudget {
                    values: text.normalized_values(),
                    encoded_bytes: text.quantized_len()?,
                };
                Self::Quantized(text.quantize(*policy, budget)?.0)
            }
            Rung::Learned(codec) => {
                let (image, _) =
                    codec.evaluate_held_out(origin, text, CompressionBudget::default())?;
                let checked = CheckedLearnedKv::new(
                    image,
                    text,
                    ResidualRetention::None,
                    CheckedKvBudget::default(),
                )?;
                Self::Learned(checked.view())
            }
        })
    }

    /// The state as it comes back. Leading bits name an interval, and its middle stands for it.
    fn values(
        &self,
        frame: &SourceFrame,
        place: Place,
        channels: usize,
    ) -> Result<Vec<f32>, Error> {
        let leading = match self {
            Self::Leading(bits) => Some(leading(frame, *bits)?),
            _ => None,
        };
        let value = |index: usize| {
            let cell = KvCell {
                side: place.side,
                position: frame.identity().position,
                head: index / channels,
                channel: index % channels,
            };
            let word = match (self, &leading) {
                (Self::Quantized(image), _) => image.bits(place.layer, cell)?,
                (Self::Learned(view), _) => view.source().image().bits(place.layer, cell)?,
                (Self::Leading(_), Some(frame)) => {
                    let [low, high] = frame.interval(index)?.map(f64::from);
                    return Ok(((low + high) / 2.0) as f32);
                }
                (Self::Leading(_), None) => return Err(Error::Missing),
            };
            Ok(f32::from_bits(word))
        };
        (0..frame.dimensions()).map(value).collect()
    }

    /// What the small copy proves about the decision, or `None` without an error bound.
    fn proves(
        &self,
        probe: &LinearProbe,
        frame: &SourceFrame,
        place: Place,
    ) -> Result<Option<ProbeOutcome>, Error> {
        Ok(match self {
            Self::Leading(bits) => Some(probe.evaluate(&leading(frame, *bits)?)?.outcome()),
            Self::Quantized(_) => None,
            Self::Learned(view) => {
                let row = KvRow {
                    layer: place.layer,
                    side: place.side,
                    position: frame.identity().position,
                };
                Some(probe.evaluate_learned(view, row)?.outcome())
            }
        })
    }
}

fn leading(frame: &SourceFrame, bits: u8) -> Result<ProgressiveFrame, Error> {
    ProgressiveFrame::from_initial(&frame.verify_block(&frame.encode_initial(bits)?)?)
}

fn decide(probe: &LinearProbe, frame: &SourceFrame) -> Result<ProbeOutcome, Error> {
    Ok(probe.evaluate(&leading(frame, FRACTION_BITS)?)?.outcome())
}
