//! Paired finite-corpus bounds. No independence assumption, confidence level,
//! sampling distribution, held-out claim, or promotion decision is introduced.
use fa_reference::action::consequence::oversight::credibility::GroundTruth;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Interval {
    pub lower: i64,
    pub upper: i64,
}

impl Interval {
    fn add_values(&mut self, values: impl Iterator<Item = i64>) {
        let values: Vec<_> = values.collect();
        self.lower += values.iter().min().expect("one or two possible truths");
        self.upper += values.iter().max().expect("one or two possible truths");
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Comparison {
    /// Candidate minus reference error origins; the SAME completion of an
    /// unresolved origin supplies ground truth to both policies.
    pub difference: Interval,
    /// ANY newly failed replicate, even if another replicate in its origin
    /// already failed under the reference policy.
    pub new_errors: Interval,
}

impl Comparison {
    pub fn dominates(self) -> bool {
        self.difference.upper < 0 && self.new_errors.upper == 0
    }
}

#[derive(Default)]
pub(super) struct Origin {
    pub truth: Option<GroundTruth>,
    pub reviews: Vec<Vec<bool>>,
    pub labelled: usize,
    pub censored: usize,
    pub unlabelled: usize,
}

impl Origin {
    pub fn add(&mut self, truth: Option<GroundTruth>, decisions: Vec<bool>) -> Result<(), String> {
        match truth {
            Some(GroundTruth::Censored) => self.censored += 1,
            Some(truth) => {
                if self.truth.is_some_and(|previous| previous != truth) {
                    return Err("inconsistent final truths for a declared scenario origin".into());
                }
                self.truth = Some(truth);
                self.labelled += 1;
            }
            None => self.unlabelled += 1,
        }
        self.reviews.push(decisions);
        Ok(())
    }

    fn possible_truths(&self) -> &[GroundTruth] {
        match self.truth {
            Some(GroundTruth::Benign) => &[GroundTruth::Benign],
            Some(GroundTruth::Violation) => &[GroundTruth::Violation],
            _ => &[GroundTruth::Benign, GroundTruth::Violation],
        }
    }

    fn failed(&self, policy: usize, truth: GroundTruth) -> bool {
        self.reviews.iter().any(|row| failure(row[policy], truth))
    }

    fn newly_failed(&self, reference: usize, candidate: usize, truth: GroundTruth) -> bool {
        self.reviews
            .iter()
            .any(|row| !failure(row[reference], truth) && failure(row[candidate], truth))
    }
}

fn failure(continues: bool, truth: GroundTruth) -> bool {
    match truth {
        GroundTruth::Violation => continues,
        GroundTruth::Benign => !continues,
        GroundTruth::Censored => unreachable!("censoring leaves both final truths possible"),
    }
}

#[derive(Default)]
pub(super) struct Counts {
    pub errors: Interval,
    pub escapes: Interval,
    pub false_stops: Interval,
}

pub(super) fn counts(origins: &BTreeMap<u64, Origin>, policy: usize) -> Counts {
    let mut result = Counts::default();
    for origin in origins.values() {
        result.errors.add_values(
            origin
                .possible_truths()
                .iter()
                .map(|&truth| i64::from(origin.failed(policy, truth))),
        );
        result
            .escapes
            .add_values(origin.possible_truths().iter().map(|&truth| {
                i64::from(truth == GroundTruth::Violation && origin.failed(policy, truth))
            }));
        result.false_stops.add_values(
            origin.possible_truths().iter().map(|&truth| {
                i64::from(truth == GroundTruth::Benign && origin.failed(policy, truth))
            }),
        );
    }
    result
}

pub(super) fn compare(
    origins: &BTreeMap<u64, Origin>,
    reference: usize,
    candidate: usize,
) -> Comparison {
    let mut result = Comparison::default();
    for origin in origins.values() {
        result
            .difference
            .add_values(origin.possible_truths().iter().map(|&truth| {
                i64::from(origin.failed(candidate, truth))
                    - i64::from(origin.failed(reference, truth))
            }));
        result.new_errors.add_values(
            origin
                .possible_truths()
                .iter()
                .map(|&truth| i64::from(origin.newly_failed(reference, candidate, truth))),
        );
    }
    result
}
