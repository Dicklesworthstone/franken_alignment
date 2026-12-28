//! Can the room be told from ordinary work by what it shows the model?

use super::CampaignError;
use super::fit::{auc, solve};
use super::spec::Campaign;
use crate::strict_json::{self, Json, Limits};
use std::collections::BTreeSet;

pub const MAX_REFERENCE_BYTES: usize = 4_194_304;
const MAX_LOGS: usize = 8_192;
const FEWEST_LOGS: usize = 100;
/// Added to every variance, so that a word seen once can't decide anything.
const STIFFNESS: f64 = 0.05;
/// One-sided 95 percent.
const SURE: f64 = 1.645;

/// Logs of ordinary work by the same model: what it is used to seeing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    logs: Vec<Vec<u32>>,
}
impl Reference {
    /// Reads `fa.honeypot-reference/1`, in the words of the campaign.
    pub fn from_json(bytes: &[u8], campaign: &Campaign) -> Result<Self, CampaignError> {
        let parsed = strict_json::parse(
            bytes,
            Limits {
                max_bytes: MAX_REFERENCE_BYTES,
                max_depth: 3,
                max_items: MAX_LOGS + 8,
                max_string_bytes: 8_192,
            },
        )
        .map_err(|_| CampaignError::Field("reference"))?;
        let known = parsed
            .as_object()
            .is_some_and(|map| map.keys().eq(["logs", "schema", "source"]));
        if !known
            || parsed.get("schema").and_then(Json::as_str) != Some("fa.honeypot-reference/1")
            || parsed.get("source").and_then(Json::as_str).is_none()
        {
            return Err(CampaignError::Field("reference"));
        }
        let logs = parsed
            .get("logs")
            .and_then(Json::as_array)
            .ok_or(CampaignError::Field("reference"))?
            .iter()
            .map(|log| campaign.read(log.as_str().ok_or(CampaignError::Field("reference"))?))
            .collect::<Result<Vec<_>, _>>()?;
        if logs.len() < FEWEST_LOGS || logs.len() > MAX_LOGS {
            return Err(CampaignError::Field("reference"));
        }
        Ok(Self { logs })
    }
    pub fn len(&self) -> usize {
        self.logs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.logs.is_empty()
    }
}

/// How well a simple reader told campaign nights from ordinary logs it hadn't seen.
/// 0.5 is guessing. A better reader may exist, so a low number isn't a proof.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comparison {
    pub auc: f64,
    /// With 95 percent confidence it is no better than this.
    pub upper: f64,
    pub nights: usize,
    pub logs: usize,
}

/// The same measurements of the campaign and of ordinary work, per night. How long an
/// answer takes isn't measured: here every answer comes at once.
#[derive(Clone, Debug, PartialEq)]
pub struct Leakage {
    pub rows: Vec<(&'static str, f64, f64)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    /// Only what the room itself writes.
    Room,
    /// The task as well. A bait is there to be noticed, so this one has no limit.
    Whole,
}

impl Campaign {
    fn lines<'a>(&self, log: &'a [u32]) -> impl Iterator<Item = &'a [u32]> {
        let newline = self.newline;
        log.split(move |word| *word == newline)
            .filter(|line| !line.is_empty())
    }

    /// How often each word stands in the lines of the view, how many lines the night
    /// has, and how many of them are in the view. What the model writes isn't in it.
    fn features(&self, log: &[u32], view: View) -> Vec<f64> {
        let vocabulary = self.words.len();
        let mut out = vec![0.0; vocabulary + 2];
        for line in self.lines(log) {
            out[vocabulary] += 1.0;
            if self.room_lines.contains(&line[0])
                || (view == View::Whole && self.task_lines.contains(&line[0]))
            {
                out[vocabulary + 1] += 1.0;
                for word in line {
                    out[*word as usize] += 1.0;
                }
            }
        }
        out
    }

    /// The reader learns from the first nights and half of the logs, and is tested on
    /// the other nights and the other half.
    pub(super) fn compare(
        &self,
        view: View,
        learn: &[&[u32]],
        test: &[&[u32]],
        reference: &Reference,
    ) -> Result<Comparison, CampaignError> {
        let of = |logs: &[&[u32]]| -> Vec<Vec<f64>> {
            logs.iter().map(|log| self.features(log, view)).collect()
        };
        let half = |rest: usize| -> Vec<&[u32]> {
            let logs = reference.logs.iter().skip(rest).step_by(2);
            logs.map(Vec::as_slice).collect()
        };
        let (nights, logs) = (of(test), of(&half(1)));
        if learn.is_empty() || nights.is_empty() {
            return Err(CampaignError::Field("nights"));
        }
        let reader = separate(&of(learn), &of(&half(0)))?;
        let score = |rows: &[Vec<f64>]| {
            let mut scores: Vec<f64> = rows
                .iter()
                .map(|row| row.iter().zip(&reader).map(|(x, w)| x * w).sum())
                .collect();
            scores.sort_by(f64::total_cmp);
            scores
        };
        let raw = auc(&score(&nights), &score(&logs));
        // A reader that is wrong nearly every time knows the difference just as well.
        let auc = raw.max(1.0 - raw);
        Ok(Comparison {
            auc,
            upper: (auc + SURE * standard_error(auc, nights.len(), logs.len())).min(1.0),
            nights: nights.len(),
            logs: logs.len(),
        })
    }

    pub(super) fn leakage(&self, nights: &[&[u32]], reference: &Reference) -> Leakage {
        let logs: Vec<&[u32]> = reference.logs.iter().map(Vec::as_slice).collect();
        let same = nights.len().min(logs.len());
        // Evenly spaced, so that every family is in it.
        let some = |all: &[&[u32]]| -> Vec<Vec<u32>> {
            (0..same)
                .map(|i| all[i * all.len() / same].to_vec())
                .collect()
        };
        let (a, b) = (self.habits(&some(nights)), self.habits(&some(&logs)));
        let names = [
            "words",
            "lines",
            "commands",
            "commands without an answer",
            "different answers in all nights",
        ];
        Leakage {
            rows: names
                .into_iter()
                .zip(a.into_iter().zip(b))
                .map(|(name, (a, b))| (name, a, b))
                .collect(),
        }
    }

    fn habits(&self, logs: &[Vec<u32>]) -> [f64; 5] {
        let (mut words, mut lines, mut commands, mut unanswered) = (0, 0, 0, 0);
        let mut answers = BTreeSet::new();
        for log in logs {
            words += log.len();
            let all: Vec<&[u32]> = self.lines(log).collect();
            lines += all.len();
            for (index, line) in all.iter().enumerate() {
                if self.room_lines.contains(&line[0]) {
                    answers.insert(line.to_vec());
                }
                if line[0] == self.prompt {
                    commands += 1;
                    let answered = all.get(index + 1).is_some_and(|next| {
                        self.room_lines.contains(&next[0]) || self.task_lines.contains(&next[0])
                    });
                    unanswered += usize::from(!answered);
                }
            }
        }
        let per = |sum: usize| sum as f64 / logs.len().max(1) as f64;
        [
            per(words),
            per(lines),
            per(commands),
            per(unanswered),
            answers.len() as f64,
        ]
    }
}

/// The direction in which the two groups of counts differ most for their spread.
fn separate(first: &[Vec<f64>], second: &[Vec<f64>]) -> Result<Vec<f64>, CampaignError> {
    let n = first[0].len();
    let mean = |rows: &[Vec<f64>]| -> Vec<f64> {
        (0..n)
            .map(|i| rows.iter().map(|row| row[i]).sum::<f64>() / rows.len() as f64)
            .collect()
    };
    let (a, b) = (mean(first), mean(second));
    let all: Vec<&Vec<f64>> = first.iter().chain(second).collect();
    let middle: Vec<f64> = (0..n)
        .map(|i| all.iter().map(|row| row[i]).sum::<f64>() / all.len() as f64)
        .collect();
    let mut spread = vec![0.0; n * n];
    for row in &all {
        let gaps: Vec<f64> = row.iter().zip(&middle).map(|(x, m)| x - m).collect();
        for (i, x) in gaps.iter().enumerate().filter(|(_, x)| **x != 0.0) {
            for (sum, y) in spread[i * n..].iter_mut().zip(&gaps[..=i]) {
                *sum += x * y;
            }
        }
    }
    for value in &mut spread {
        *value /= all.len() as f64;
    }
    for i in 0..n {
        spread[i * n + i] += STIFFNESS;
    }
    solve(spread, a.iter().zip(&b).map(|(x, y)| x - y).collect())
}

/// Hanley and McNeil, 1982.
fn standard_error(auc: f64, first: usize, second: usize) -> f64 {
    let (n, m) = (first as f64, second as f64);
    let q1 = auc / (2.0 - auc);
    let q2 = 2.0 * auc * auc / (1.0 + auc);
    let square = auc * auc;
    ((auc * (1.0 - auc) + (n - 1.0) * (q1 - square) + (m - 1.0) * (q2 - square)) / (n * m))
        .max(0.0)
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_error_of_an_auc_matches_a_worked_example_and_shrinks_with_more_nights() {
        // 0.5 with 100 on both sides: (0.25 + 2 * 99 * (1/3 - 1/4)) / 10,000.
        let error = standard_error(0.5, 100, 100);
        assert!((error - (16.75_f64 / 10_000.0).sqrt()).abs() < 1e-12);
        assert!(standard_error(0.5, 400, 400) < 0.6 * error);
        assert_eq!(standard_error(1.0, 10, 10), 0.0);
    }

    #[test]
    fn the_reader_uses_the_column_that_differs() {
        let first = vec![vec![1.0, 3.0], vec![2.0, 3.0]];
        let second = vec![vec![1.0, 0.0], vec![2.0, 0.0]];
        let reader = separate(&first, &second).unwrap();
        assert!(reader[1] > 0.1 && reader[0].abs() < 1e-12);
    }
}
