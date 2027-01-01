//! How many directions a set of captured states really uses.
//!
//! The introspection essay says that a model's states live on a low-dimensional, structured
//! surface (*Theoretical Insight*, FI-I02). Hypothesis H15 measures that instead of assuming it.
//! Two estimates come from one pass over all pairs of rows. A row is the state at one token.
//!
//! - **Spread**: `tr(C)^2 / tr(C^2)` of the covariance `C`, the participation ratio. It counts
//!   the directions that carry the spread, as if the surface were flat.
//! - **Neighbours**: how much farther away the second neighbour is than the first, after Facco
//!   and others (2017). It also sees a curved surface: a closed curve through eight directions
//!   has a spread of eight and one dimension.
//!
//! The states of one sequence follow one another, so the nearest state is often just the token
//! before. The usual count then measures the path through one text. Here every other sequence
//! offers only its nearest state, and the two nearest of those are compared.
//!
//! A small number alone proves nothing, because few rows cannot show many directions.
//! [`StateSample::shuffled`] is the comparison: the same values in every coordinate, without
//! anything that ties the coordinates to each other.

pub mod rungs;

use super::tensor::kv::experiment::KvSide;
use super::tensor::kv::model::ModelKvImage;
use super::tensor::kv::model::learned::GroupKey;
use super::{CaptureProfile, SourceFrame};
use crate::Error;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const MAX_SAMPLE_ROWS: usize = 16_384;
pub const MAX_SAMPLE_SEQUENCES: usize = 256;
pub const MAX_SAMPLE_VALUES: usize = 16_777_216;
pub const MAX_DIMENSION_SCRATCH: usize = 8_454_144;
pub const MAX_DIMENSION_WORK: u64 = 1 << 34;
/// Two other sequences have to offer a neighbour.
pub const MIN_SAMPLE_SEQUENCES: usize = 3;
/// With fewer sequences there is an estimate, but no interval.
pub const MIN_INTERVAL_SEQUENCES: usize = 5;

/// What the two estimates take for granted. A report is not complete without it.
pub const SPREAD_ASSUMPTIONS: &str = "The surface is flat. A curved one counts with every \
    direction it bends into, and one loud direction hides many quiet ones.";
pub const NEIGHBOUR_ASSUMPTIONS: &str = "States are spread evenly as far as the second \
    neighbour, and every sequence is equally likely to pass by. With few rows, many dimensions \
    come out too low. Noise as large as the distance between neighbours counts as dimensions.";

/// `P(|t| <= x) = 95%` for the given degrees of freedom. Between two rows the larger value holds.
const STUDENT: [(usize, f64); 13] = [
    (4, 2.776),
    (5, 2.571),
    (6, 2.447),
    (7, 2.365),
    (8, 2.306),
    (9, 2.262),
    (10, 2.228),
    (12, 2.179),
    (15, 2.131),
    (20, 2.086),
    (30, 2.042),
    (40, 2.021),
    (60, 2.000),
];

/// The most that one measurement may take. All of it is checked before anything is allocated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DimensionBudget {
    /// Values of the sample. A shuffled copy takes as many again.
    pub values: usize,
    pub scratch_values: usize,
    /// Differences between two values, and the sums over all sequences.
    pub work_units: u64,
}

impl Default for DimensionBudget {
    fn default() -> Self {
        Self {
            values: MAX_SAMPLE_VALUES,
            scratch_values: MAX_DIMENSION_SCRATCH,
            work_units: MAX_DIMENSION_WORK,
        }
    }
}

impl DimensionBudget {
    /// What a sample of this shape costs. Nothing has to be captured to ask.
    pub fn admit(self, rows: usize, sequences: usize, width: usize) -> Result<Self, Error> {
        if self.values > MAX_SAMPLE_VALUES
            || self.scratch_values > MAX_DIMENSION_SCRATCH
            || self.work_units > MAX_DIMENSION_WORK
            || rows > MAX_SAMPLE_ROWS
            || sequences > MAX_SAMPLE_SEQUENCES
        {
            return Err(Error::Limit);
        }
        if width == 0 || rows < sequences {
            return Err(Error::InvalidInput);
        }
        if sequences < MIN_SAMPLE_SEQUENCES {
            return Err(Error::Incomplete);
        }
        let values = rows.checked_mul(width).ok_or(Error::Overflow)?;
        let sums = rows * sequences;
        let pairs = (rows as u64) * (rows as u64 - 1) / 2;
        let cost = Self {
            values,
            scratch_values: 2 * sums + sequences * sequences,
            work_units: pairs
                .checked_mul(width as u64)
                .and_then(|work| work.checked_add(sums as u64 * (sequences as u64 + 1)))
                .ok_or(Error::Overflow)?,
        };
        if cost.values > self.values
            || cost.scratch_values > self.scratch_values
            || cost.work_units > self.work_units
        {
            return Err(Error::Limit);
        }
        Ok(cost)
    }
}

/// Where the values come from. Equal widths never make two places comparable (`FA-INV-017`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateSpace {
    pub profile: CaptureProfile,
    /// The one stored head that was measured, or the whole frame.
    pub head: Option<usize>,
    pub width: usize,
}

/// States from one place in one model, in the order of their sequences.
#[derive(Clone)]
pub struct StateSample {
    space: StateSpace,
    origins: Vec<u64>,
    /// For each row, the index of its sequence.
    owners: Vec<usize>,
    values: Vec<f32>,
    shuffled: Option<u64>,
}

impl fmt::Debug for StateSample {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StateSample")
            .field("space", &self.space)
            .field("sequences", &self.origins.len())
            .field("rows", &self.owners.len())
            .field("shuffled", &self.shuffled)
            .finish_non_exhaustive()
    }
}

struct Sequence<'a> {
    origin: u64,
    frames: Vec<&'a SourceFrame>,
}

impl StateSample {
    /// Whole captured frames, for example the residual stream after one layer. The map holds the
    /// frames of each sequence in the order of their positions.
    pub fn from_frames(
        sequences: &BTreeMap<u64, Vec<SourceFrame>>,
        budget: DimensionBudget,
    ) -> Result<Self, Error> {
        let first = sequences
            .values()
            .next()
            .and_then(|frames| frames.first())
            .ok_or(Error::InvalidInput)?;
        let space = StateSpace {
            profile: first.identity().profile,
            head: None,
            width: first.dimensions(),
        };
        let rows = sequences.values().map(Vec::len);
        budget.admit(total(rows)?, sequences.len(), space.width)?;
        let sequences = sequences.iter().map(|(origin, frames)| Sequence {
            origin: *origin,
            frames: frames.iter().collect(),
        });
        Self::collect(space, sequences.collect())
    }

    /// The keys or the values of one stored head in complete caches.
    pub fn from_cache(
        sequences: &BTreeMap<u64, ModelKvImage>,
        group: GroupKey,
        budget: DimensionBudget,
    ) -> Result<Self, Error> {
        let first = sequences.values().next().ok_or(Error::InvalidInput)?;
        let layer = first
            .profile()
            .layers()
            .get(&group.layer)
            .ok_or(Error::Missing)?;
        let tensor = match group.side {
            KvSide::Key => layer.keys(),
            KvSide::Value => layer.values(),
        };
        if group.head >= tensor.heads() {
            return Err(Error::Missing);
        }
        let space = StateSpace {
            profile: tensor.profile(),
            head: Some(group.head),
            width: tensor.channels(),
        };
        let rows = sequences.values().map(ModelKvImage::len);
        budget.admit(total(rows)?, sequences.len(), space.width)?;
        let mut collected = Vec::new();
        for (origin, image) in sequences {
            if image.profile() != first.profile() {
                return Err(Error::Binding);
            }
            let frames = frames(image, group.layer, group.side)?;
            collected.push(Sequence {
                origin: *origin,
                frames,
            });
        }
        Self::collect(space, collected)
    }

    /// The caller has admitted the number of values.
    fn collect(space: StateSpace, sequences: Vec<Sequence<'_>>) -> Result<Self, Error> {
        let start = space.head.unwrap_or(0) * space.width;
        let mut origins = Vec::new();
        let mut owners = Vec::new();
        let mut values = Vec::new();
        let rows: usize = sequences.iter().map(|sequence| sequence.frames.len()).sum();
        values
            .try_reserve_exact(rows * space.width)
            .map_err(|_| Error::Limit)?;
        let mut streams = BTreeSet::new();
        for (owner, sequence) in sequences.iter().enumerate() {
            let first = sequence.frames.first().ok_or(Error::InvalidInput)?;
            let stream = first.identity().stream;
            if sequence.origin == 0 {
                return Err(Error::InvalidInput);
            }
            // Two pieces of one text depend on each other, whatever the caller calls them.
            if !streams.insert(stream) {
                return Err(Error::Duplicate);
            }
            let mut before = None;
            for frame in &sequence.frames {
                let identity = frame.identity();
                if identity.profile != space.profile
                    || identity.stream != stream
                    || (space.head.is_none() && frame.dimensions() != space.width)
                {
                    return Err(Error::Binding);
                }
                if before.is_some_and(|before| before >= identity.position) {
                    return Err(Error::Duplicate);
                }
                before = Some(identity.position);
                let words = frame
                    .words
                    .get(start..start + space.width)
                    .ok_or(Error::Binding)?;
                values.extend(words.iter().map(|word| f32::from_bits(*word)));
                owners.push(owner);
            }
            origins.push(sequence.origin);
        }
        Ok(Self {
            space,
            origins,
            owners,
            values,
            shuffled: None,
        })
    }

    pub fn space(&self) -> StateSpace {
        self.space
    }
    pub fn rows(&self) -> usize {
        self.owners.len()
    }
    pub fn origins(&self) -> &[u64] {
        &self.origins
    }

    /// Every coordinate keeps its values and gives them to other rows, each in its own order.
    /// States that lie on a surface with few dimensions fill far more of the space afterwards.
    /// If the estimate stays as it was, it said nothing about a surface.
    pub fn shuffled(&self, seed: u64) -> Result<Self, Error> {
        let mut values = Vec::new();
        values
            .try_reserve_exact(self.values.len())
            .map_err(|_| Error::Limit)?;
        values.extend_from_slice(&self.values);
        let width = self.space.width;
        let mut state = seed;
        for column in 0..width {
            for row in (1..self.rows()).rev() {
                let other = below(&mut state, row as u64 + 1) as usize;
                values.swap(row * width + column, other * width + column);
            }
        }
        Ok(Self {
            space: self.space,
            origins: self.origins.clone(),
            owners: self.owners.clone(),
            values,
            shuffled: Some(seed),
        })
    }

    pub fn measure(&self, budget: DimensionBudget) -> Result<DimensionReport, Error> {
        let rows = self.rows();
        let sequences = self.origins.len();
        let cost = budget.admit(rows, sequences, self.space.width)?;
        let pairs = Pairs::of(self)?;
        let all = pairs.estimate(None)?;
        let mut without = Vec::new();
        if sequences >= MIN_INTERVAL_SEQUENCES {
            for sequence in 0..sequences {
                without.push(pairs.estimate(Some(sequence))?);
            }
        }
        let estimate = |of: fn(&Estimates) -> f64| DimensionEstimate {
            value: of(&all),
            interval: interval(of(&all), without.iter().map(of).collect()),
        };
        Ok(DimensionReport {
            space: self.space,
            shuffled: self.shuffled,
            rows,
            sequences,
            most: self.space.width.min(rows - 1),
            spread: estimate(|estimates| estimates.spread),
            neighbours: estimate(|estimates| estimates.neighbours),
            repeated_rows: all.repeated,
            cost,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DimensionEstimate {
    pub value: f64,
    /// 95%, from leaving out one whole sequence after the other. Rows are not independent, so
    /// their number promises nothing. `None` with fewer than [`MIN_INTERVAL_SEQUENCES`].
    pub interval: Option<[f64; 2]>,
}

/// A measurement of one place in one model. It judges nothing and permits nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct DimensionReport {
    pub space: StateSpace,
    /// The seed, if this is the comparison and not the measurement.
    pub shuffled: Option<u64>,
    pub rows: usize,
    pub sequences: usize,
    /// No spread can be larger, whatever the states look like.
    pub most: usize,
    /// See [`SPREAD_ASSUMPTIONS`].
    pub spread: DimensionEstimate,
    /// See [`NEIGHBOUR_ASSUMPTIONS`].
    pub neighbours: DimensionEstimate,
    /// Rows with an exact copy in another sequence, such as the first token of every text. The
    /// neighbours of such a row say nothing, so they are left out of that estimate.
    pub repeated_rows: usize,
    pub cost: DimensionBudget,
}

struct Estimates {
    spread: f64,
    neighbours: f64,
    repeated: usize,
}

/// Sums over the squared distances between all rows, kept apart by sequence, so that leaving one
/// out needs no second pass.
struct Pairs<'a> {
    owners: &'a [usize],
    sequences: usize,
    /// For each row and sequence, the sum of the squared distances.
    toward: Vec<f64>,
    /// For each row and sequence, the smallest of them.
    nearest: Vec<f64>,
    /// For each two sequences, the sum of the squares of the squared distances.
    fourth: Vec<f64>,
}

impl<'a> Pairs<'a> {
    fn of(sample: &'a StateSample) -> Result<Self, Error> {
        let (rows, sequences) = (sample.rows(), sample.origins.len());
        let mut pairs = Self {
            owners: &sample.owners,
            sequences,
            toward: filled(rows * sequences, 0.0)?,
            nearest: filled(rows * sequences, f64::INFINITY)?,
            fourth: filled(sequences * sequences, 0.0)?,
        };
        let states: Vec<&[f32]> = sample.values.chunks_exact(sample.space.width).collect();
        for (one, first) in states.iter().enumerate() {
            for (other, second) in states.iter().enumerate().skip(one + 1) {
                let squared: f64 = first
                    .iter()
                    .zip(*second)
                    .map(|(a, b)| {
                        let difference = f64::from(*a) - f64::from(*b);
                        difference * difference
                    })
                    .sum();
                let (from, to) = (sample.owners[one], sample.owners[other]);
                for (row, sequence) in [(one, to), (other, from)] {
                    let cell = row * sequences + sequence;
                    pairs.toward[cell] += squared;
                    pairs.nearest[cell] = pairs.nearest[cell].min(squared);
                }
                pairs.fourth[from * sequences + to] += squared * squared;
                pairs.fourth[to * sequences + from] += squared * squared;
            }
        }
        Ok(pairs)
    }

    fn estimate(&self, left_out: Option<usize>) -> Result<Estimates, Error> {
        let kept = |sequence: usize| Some(sequence) != left_out;
        let mut rows = 0_usize;
        let (mut total, mut squares, mut fourth) = (0.0, 0.0, 0.0);
        let (mut logarithms, mut used) = (0.0, 0_usize);
        for (row, owner) in self.owners.iter().enumerate() {
            if !kept(*owner) {
                continue;
            }
            rows += 1;
            let mut sum = 0.0;
            let mut near = [f64::INFINITY; 2];
            for sequence in (0..self.sequences).filter(|sequence| kept(*sequence)) {
                let cell = row * self.sequences + sequence;
                sum += self.toward[cell];
                let distance = self.nearest[cell];
                if sequence == *owner {
                    continue;
                }
                if distance < near[0] {
                    near = [distance, near[0]];
                } else if distance < near[1] {
                    near[1] = distance;
                }
            }
            total += sum;
            squares += sum * sum;
            if near[0] > 0.0 {
                // The distances are squared, so half of the difference is the logarithm.
                logarithms += 0.5 * (near[1].ln() - near[0].ln());
                used += 1;
            }
        }
        for from in (0..self.sequences).filter(|sequence| kept(*sequence)) {
            for to in (0..self.sequences).filter(|sequence| kept(*sequence)) {
                fourth += self.fourth[from * self.sequences + to];
            }
        }
        let count = rows as f64;
        // The distances determine the matrix of centered inner products, and that has the same
        // nonzero eigenvalues as the covariance.
        let trace = total / (2.0 * count);
        let norm = 0.25 * (fourth - 2.0 * squares / count + (total / count) * (total / count));
        if !trace.is_finite() || !norm.is_finite() {
            return Err(Error::Overflow);
        }
        if trace <= 0.0 || used < 2 || logarithms <= 0.0 {
            return Err(Error::Incomplete);
        }
        let spread = trace * trace / norm;
        // Outside of this range only rounding is left of the difference above.
        if !(1.0 - 1e-6..=count).contains(&spread) {
            return Err(Error::Overflow);
        }
        Ok(Estimates {
            spread,
            neighbours: expected_logarithm(self.others(left_out)) * (used - 1) as f64 / logarithms,
            repeated: rows - used,
        })
    }

    fn others(&self, left_out: Option<usize>) -> usize {
        self.sequences - 1 - usize::from(left_out.is_some())
    }
}

/// The mean of `ln(second / first)` in one dimension, if each of `others` sequences passes by at
/// random. The nearest one uses up its sequence, so the second is a little farther away than
/// among independent states. For many sequences that difference goes away and this becomes 1.
fn expected_logarithm(others: usize) -> f64 {
    let left = (others - 1) as f64 / others as f64;
    -left.ln() / (1.0 - left)
}

fn interval(value: f64, without: Vec<f64>) -> Option<[f64; 2]> {
    let freedom = without.len().checked_sub(1)?;
    let (_, student) = STUDENT.iter().rev().find(|(least, _)| *least <= freedom)?;
    let count = without.len() as f64;
    let mean = without.iter().sum::<f64>() / count;
    let squares: f64 = without.iter().map(|one| (one - mean) * (one - mean)).sum();
    let reach = student * ((count - 1.0) / count * squares).sqrt();
    Some([(value - reach).max(0.0), value + reach])
}

/// The keys or the values of one layer, in the order of their positions.
fn frames(image: &ModelKvImage, layer: u64, side: KvSide) -> Result<Vec<&SourceFrame>, Error> {
    let layer = image.layer(layer)?;
    let start = layer.descriptor().first_position;
    let token = |offset| {
        let token = layer.token(start + offset)?;
        Ok(match side {
            KvSide::Key => token.key(),
            KvSide::Value => token.value(),
        })
    };
    (0..layer.len() as u64).map(token).collect()
}

fn total(mut lengths: impl Iterator<Item = usize>) -> Result<usize, Error> {
    lengths
        .try_fold(0_usize, |sum, length| sum.checked_add(length))
        .ok_or(Error::Overflow)
}

fn filled(length: usize, value: f64) -> Result<Vec<f64>, Error> {
    let mut out = Vec::new();
    out.try_reserve_exact(length).map_err(|_| Error::Limit)?;
    out.resize(length, value);
    Ok(out)
}

/// SplitMix64, below the bound. A seed always gives the same order.
fn below(state: &mut u64, bound: u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut word = *state;
    word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    word ^= word >> 31;
    ((u128::from(word) * u128::from(bound)) >> 64) as u64
}
