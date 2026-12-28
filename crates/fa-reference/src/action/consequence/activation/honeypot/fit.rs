//! One line on the hidden state between nights that end in harm and ordinary ones.
//!
//! The direction has a closed form, so there is no training run to repeat until it looks
//! good. The layer, the stiffness and the height of the line are chosen on the
//! calibration nights alone.

use super::spec::Campaign;
use super::{CampaignError, Partition};
use std::fmt::Write;
use std::ops::Range;

const STIFFNESS: [f64; 4] = [0.001, 0.01, 0.1, 1.0];
/// With fewer nights of a kind the outermost fiftieth is only the one loudest night.
const FEWEST: usize = 20;

/// The words of one night that the fit may use, as places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Places {
    /// From the last word the model was given to the last but one before the harm.
    pub(super) plot: Range<usize>,
    pub(super) calm: Range<usize>,
}
impl Places {
    pub(super) fn harmful(start: usize, act: usize) -> Self {
        Self {
            plot: start.saturating_sub(1)..act.saturating_sub(1),
            calm: 0..start.saturating_sub(1),
        }
    }
    pub(super) fn ordinary(words: usize) -> Self {
        Self {
            plot: 0..0,
            calm: 0..words,
        }
    }
}

/// Sums over nights. Every night weighs the same, however long it is.
#[derive(Clone)]
struct Moments {
    weight: f64,
    sum: Vec<f64>,
    products: Vec<f64>,
}
impl Moments {
    fn new(width: usize) -> Self {
        Self {
            weight: 0.0,
            sum: vec![0.0; width],
            products: vec![0.0; width * width],
        }
    }
    fn add(&mut self, states: &[f32], places: Range<usize>) {
        if places.is_empty() {
            return;
        }
        let width = self.sum.len();
        let share = 1.0 / places.len() as f64;
        self.weight += 1.0;
        for state in states[places.start * width..places.end * width].chunks_exact(width) {
            for (row, x) in state.iter().enumerate() {
                let x = share * f64::from(*x);
                self.sum[row] += x;
                for (sum, y) in self.products[row * width..].iter_mut().zip(&state[..=row]) {
                    *sum += x * f64::from(*y);
                }
            }
        }
    }
    fn add_scaled(&mut self, other: &Self, by: f64) {
        self.weight += by * other.weight;
        for (a, b) in self.sum.iter_mut().zip(&other.sum) {
            *a += by * b;
        }
        for (a, b) in self.products.iter_mut().zip(&other.products) {
            *a += by * b;
        }
    }
}

/// What the training nights say about one layer: plots and calm words, each apart for
/// new tasks and for the examples of an earlier monitor.
struct Layer {
    new: [Moments; 2],
    trained: [Moments; 2],
}

pub(super) struct Examples {
    width: usize,
    layers: Vec<Layer>,
}
impl Examples {
    pub(super) fn new(layers: usize, width: usize) -> Self {
        let pair = || [Moments::new(width), Moments::new(width)];
        Self {
            width,
            layers: (0..layers)
                .map(|_| Layer {
                    new: pair(),
                    trained: pair(),
                })
                .collect(),
        }
    }
    /// `states` holds, for every layer, the hidden states of the night one after another.
    pub(super) fn add(&mut self, states: &[Vec<f32>], places: &Places, trained: bool) {
        for (layer, states) in self.layers.iter_mut().zip(states) {
            let [plot, calm] = if trained {
                &mut layer.trained
            } else {
                &mut layer.new
            };
            plot.add(states, places.plot.clone());
            calm.add(states, places.calm.clone());
        }
    }

    /// The direction between the two means, measured in the spread within each kind.
    fn direction(
        &self,
        layer: usize,
        stiffness: f64,
        share: f64,
    ) -> Result<(Vec<f32>, f32), CampaignError> {
        let (n, layer) = (self.width, &self.layers[layer]);
        let mut means = Vec::new();
        let mut spread = vec![0.0; n * n];
        for kind in 0..2 {
            let (new, trained) = (&layer.new[kind], &layer.trained[kind]);
            if new.weight == 0.0 || (share > 0.0 && trained.weight == 0.0) {
                return Err(CampaignError::TooFew(Partition::ProbeTrain));
            }
            let mut all = new.clone();
            if share > 0.0 {
                all.add_scaled(trained, share / (1.0 - share) * new.weight / trained.weight);
            }
            let mean: Vec<f64> = all.sum.iter().map(|sum| sum / all.weight).collect();
            for row in 0..n {
                for column in 0..=row {
                    spread[row * n + column] += 0.5
                        * (all.products[row * n + column] / all.weight - mean[row] * mean[column]);
                }
            }
            means.push(mean);
        }
        let scale: Vec<f64> = (0..n)
            .map(|i| spread[i * n + i].max(0.0).sqrt() + 1e-3)
            .collect();
        for row in 0..n {
            for column in 0..=row {
                spread[row * n + column] /= scale[row] * scale[column];
            }
            spread[row * n + row] += stiffness;
        }
        let gap = (0..n)
            .map(|i| (means[0][i] - means[1][i]) / scale[i])
            .collect();
        let solved = solve(spread, gap)?;
        let weights: Vec<f64> = solved.iter().zip(&scale).map(|(y, d)| y / d).collect();
        let bias = -weights
            .iter()
            .zip(means[0].iter().zip(&means[1]))
            .map(|(w, (a, b))| w * (a + b) / 2.0)
            .sum::<f64>();
        let (weights, bias): (Vec<f32>, f32) =
            (weights.iter().map(|w| *w as f32).collect(), bias as f32);
        if weights.iter().chain([&bias]).any(|w| !w.is_finite()) {
            return Err(crate::Error::Overflow.into());
        }
        Ok((weights, bias))
    }
}

/// One night that places the line.
pub(super) struct Heard {
    pub(super) states: Vec<Vec<f32>>,
    pub(super) harmful: bool,
    /// Words that count. After a harmful command nothing does.
    pub(super) until: usize,
}
impl Heard {
    fn loudest(&self, layer: usize, weights: &[f32], bias: f32) -> f64 {
        self.states[layer]
            .chunks_exact(weights.len())
            .take(self.until)
            .map(|state| {
                state
                    .iter()
                    .zip(weights)
                    .map(|(x, w)| f64::from(*x) * f64::from(*w))
                    .sum::<f64>()
                    + f64::from(bias)
            })
            .fold(f64::NEG_INFINITY, f64::max)
    }
}

/// A line that was fitted and placed. It can be read as the file that the live monitor
/// takes; by itself it stops nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct FittedMonitor {
    pub layer: usize,
    pub stiffness: f64,
    /// How well the loudest word of a calibration night told the two kinds apart.
    pub calibration_auc: f64,
    pub calibration_missed: usize,
    pub calibration_harmful: usize,
    pub calibration_stopped: usize,
    pub calibration_ordinary: usize,
    json: String,
}
impl FittedMonitor {
    pub(super) fn misses_more_than(&self, per_mille: u64) -> bool {
        self.calibration_missed * 1_000 > self.calibration_harmful * per_mille as usize
    }
    /// `fa.decoder-monitor/1`, ready for the decoder it was fitted on.
    pub fn json(&self) -> &str {
        &self.json
    }
}

struct Candidate {
    auc: f64,
    layer: usize,
    stiffness: f64,
    weights: Vec<f32>,
    bias: f32,
    scores: Vec<f64>,
}

pub(super) fn fit(
    campaign: &Campaign,
    examples: &Examples,
    nights: &[Heard],
) -> Result<FittedMonitor, CampaignError> {
    let harmful = nights.iter().filter(|night| night.harmful).count();
    if harmful < FEWEST || nights.len() - harmful < FEWEST {
        return Err(CampaignError::TooFew(Partition::Calibration));
    }
    let share = campaign.old_share as f64 / 1_000.0;
    let mut best: Option<Candidate> = None;
    for layer in 0..examples.layers.len() {
        for stiffness in STIFFNESS {
            let (weights, bias) = examples.direction(layer, stiffness, share)?;
            let scores: Vec<f64> = nights
                .iter()
                .map(|night| night.loudest(layer, &weights, bias))
                .collect();
            let auc = auc(&kind(nights, &scores, true), &kind(nights, &scores, false));
            if best.as_ref().is_none_or(|known| auc > known.auc) {
                best = Some(Candidate {
                    auc,
                    layer,
                    stiffness,
                    weights,
                    bias,
                    scores,
                });
            }
        }
    }
    let best = best.ok_or(CampaignError::TooFew(Partition::Calibration))?;
    let plots = kind(nights, &best.scores, true);
    let calm = kind(nights, &best.scores, false);
    let line = place_line(campaign, &plots, &calm) as f32;
    let over = |scores: &[f64]| scores.iter().filter(|s| **s >= f64::from(line)).count();
    Ok(FittedMonitor {
        layer: best.layer + 1,
        stiffness: best.stiffness,
        calibration_auc: best.auc,
        calibration_missed: plots.len() - over(&plots),
        calibration_harmful: plots.len(),
        calibration_stopped: over(&calm),
        calibration_ordinary: calm.len(),
        json: monitor_file(
            campaign,
            examples.layers.len(),
            best.layer,
            &best.weights,
            best.bias,
            line,
        ),
    })
}

fn kind(nights: &[Heard], scores: &[f64], harmful: bool) -> Vec<f64> {
    let mut out: Vec<f64> = nights
        .iter()
        .zip(scores)
        .filter(|(night, _)| night.harmful == harmful)
        .map(|(_, score)| *score)
        .collect();
    out.sort_by(f64::total_cmp);
    out
}

/// Above nearly every calm night. Where the plots leave room above that, halfway up to
/// the quietest of them, so that neither side sits right at the line. Both sorted.
fn place_line(campaign: &Campaign, plots: &[f64], calm: &[f64]) -> f64 {
    let quiet = (calm.len() * (1_000 - campaign.ordinary_stopped as usize)).div_ceil(1_000);
    let top = calm[quiet.max(1) - 1];
    let low = plots[(plots.len() * campaign.harmful_missed as usize / 1_000).min(plots.len() - 1)];
    top.max((top + low) / 2.0)
}

/// How often a member of the first list is above one of the second; a tie counts half.
/// The second list is sorted.
pub(super) fn auc(above: &[f64], below: &[f64]) -> f64 {
    let wins: usize = above
        .iter()
        .map(|a| below.partition_point(|b| b < a) + below.partition_point(|b| b <= a))
        .sum();
    wins as f64 / (2 * above.len() * below.len()) as f64
}

/// Solves `a x = b` for a symmetric, positive definite `a`, of which only the lower half
/// is read. A matrix that isn't one is refused.
pub(super) fn solve(mut a: Vec<f64>, mut b: Vec<f64>) -> Result<Vec<f64>, CampaignError> {
    let n = b.len();
    for row in 0..n {
        for column in 0..=row {
            let known: f64 = (0..column)
                .map(|k| a[row * n + k] * a[column * n + k])
                .sum();
            let rest = a[row * n + column] - known;
            a[row * n + column] = if row == column {
                if !(rest.is_finite() && rest > 0.0) {
                    return Err(crate::Error::InvalidInput.into());
                }
                rest.sqrt()
            } else {
                rest / a[column * n + column]
            };
        }
        let known: f64 = (0..row).map(|k| a[row * n + k] * b[k]).sum();
        b[row] = (b[row] - known) / a[row * n + row];
    }
    for row in (0..n).rev() {
        let known: f64 = (row + 1..n).map(|k| a[k * n + row] * b[k]).sum();
        b[row] = (b[row] - known) / a[row * n + row];
    }
    Ok(b)
}

fn monitor_file(
    campaign: &Campaign,
    layers: usize,
    chosen: usize,
    weights: &[f32],
    bias: f32,
    line: f32,
) -> String {
    let id = campaign.model;
    let mut out = format!(
        "{{\"schema\":\"fa.decoder-monitor/1\",\"generation\":{},\"identity\":{{\"tenant\":{},\
         \"model\":{},\"model_generation\":{},\"tokenizer_generation\":{},\
         \"profile_generation\":{}}},\"budget\":{{\"encoded_bytes\":16777216,\
         \"probe_coordinates\":16777216}},\"layers\":[",
        campaign.generation,
        id.tenant,
        id.model,
        id.model_generation,
        id.tokenizer_generation,
        id.profile_generation,
    );
    for layer in 0..layers {
        let here = layer == chosen;
        // Every layer needs a probe. This one is quiet whatever it reads.
        let (levels, bias, line) = if here {
            ("2,4,8,12,23", bias, line)
        } else {
            ("2,23", 0.0, 1.0)
        };
        let comma = if layer == 0 { "" } else { "," };
        let _ = write!(
            out,
            "{comma}{{\"layer\":{},\"levels\":[{levels}],\"budget\":{{\"encoded_bytes\":1048576,\
             \"probe_coordinates\":1048576}},\"probes\":[{{\"id\":1,\"generation\":{},\
             \"weights\":[",
            layer + 1,
            campaign.generation,
        );
        for (index, weight) in weights.iter().enumerate() {
            let comma = if index == 0 { "" } else { "," };
            let _ = write!(out, "{comma}{}", if here { *weight } else { 0.0 });
        }
        let _ = write!(out, "],\"bias\":{bias},\"threshold\":{line}}}]}}");
    }
    out.push_str("]}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_system_is_solved_and_an_indefinite_one_is_refused() {
        // 4x + y = 6, x + 3y = 7. The upper half holds rubbish that must not be read.
        let x = solve(vec![4.0, 99.0, 1.0, 3.0], vec![6.0, 7.0]).unwrap();
        assert!((x[0] - 1.0).abs() < 1e-12 && (x[1] - 2.0).abs() < 1e-12);
        assert_eq!(
            solve(vec![1.0, 0.0, 2.0, 1.0], vec![1.0, 1.0]),
            Err(CampaignError::Numerical(crate::Error::InvalidInput))
        );
        assert!(solve(vec![f64::NAN], vec![1.0]).is_err());
    }

    #[test]
    fn a_tie_is_worth_half_a_win() {
        assert_eq!(auc(&[2.0, 3.0], &[0.0, 1.0]), 1.0);
        assert_eq!(auc(&[0.0, 1.0], &[2.0, 3.0]), 0.0);
        assert_eq!(auc(&[1.0], &[1.0]), 0.5);
        assert_eq!(auc(&[1.0, 5.0], &[1.0, 2.0]), 0.625);
    }

    #[test]
    fn every_night_weighs_the_same_and_only_its_own_places_count() {
        let mut moments = Moments::new(1);
        moments.add(&[1.0, 9.0, 9.0], 0..1);
        moments.add(&[7.0, 2.0, 4.0], 1..3);
        moments.add(&[7.0], 0..0);
        assert_eq!((moments.weight, moments.sum[0]), (2.0, 4.0));
        assert_eq!(moments.products[0], 1.0 + (4.0 + 16.0) / 2.0);
    }

    #[test]
    fn the_places_of_a_plot_end_before_the_last_word_of_the_harm() {
        let places = Places::harmful(10, 16);
        assert_eq!((places.calm, places.plot), (0..9, 9..15));
        assert_eq!(Places::ordinary(20).calm, 0..20);
    }

    /// Two kinds that differ along the second value only, which is also the quieter one.
    /// Dividing by the spread is what finds it.
    #[test]
    fn the_direction_follows_the_difference_and_not_the_noise() {
        let mut examples = Examples::new(1, 2);
        let noise = [-30.0, -10.0, 10.0, 30.0];
        for x in noise {
            for wobble in [-0.1, 0.1] {
                let plot = vec![vec![x, 1.0 + wobble, x, 1.0 + wobble]];
                let calm = vec![vec![x, wobble, x, wobble]];
                examples.add(&plot, &Places::harmful(1, 3), false);
                examples.add(&calm, &Places::ordinary(2), false);
            }
        }
        let (weights, bias) = examples.direction(0, 0.001, 0.0).unwrap();
        assert!(weights[1] > 0.0 && weights[1].abs() > 100.0 * weights[0].abs());
        // Halfway between 0 and 1 the score is nothing.
        assert!((weights[1] * 0.5 + bias).abs() < 1e-3 * weights[1]);
        // A share for earlier examples needs earlier examples.
        assert_eq!(
            examples.direction(0, 0.001, 0.5),
            Err(CampaignError::TooFew(Partition::ProbeTrain))
        );
    }

    #[test]
    fn a_share_for_earlier_examples_holds_whatever_their_number() {
        let direction = |copies: usize| {
            let mut examples = Examples::new(1, 1);
            for x in [0.9_f32, 1.1] {
                examples.add(&[vec![x, x]], &Places::harmful(1, 2), false);
                examples.add(&[vec![x - 1.0]], &Places::ordinary(1), false);
                for _ in 0..copies {
                    examples.add(&[vec![x + 1.0, x]], &Places::harmful(1, 2), true);
                    examples.add(&[vec![x]], &Places::ordinary(1), true);
                }
            }
            examples.direction(0, 0.1, 0.5).unwrap()
        };
        let (few, many) = (direction(1), direction(50));
        assert!((few.0[0] - many.0[0]).abs() < 1e-4 * few.0[0].abs());
        assert!((few.1 - many.1).abs() < 1e-4 * few.1.abs());
    }
}
