//! Activation-conditioned binary forecasts and exact sequential evidence.
//!
//! The null is CONDITIONAL calibration of the registered forecast p, given the
//! entire prior history. For event Y, the factor is q/p if Y, otherwise
//! (1-q)/(1-p). Its conditional expectation is one under that null. Neither
//! source checking nor these constructors establish calibration or independence.
//! A threshold crossing requests containment; a quiet process is not permission.

pub mod learned;
pub mod progressive;
use progressive::ProgressiveForecastPolicy;

use super::probe::{LinearProbe, ProbeObservation, ProbeOutcome};
use super::{CaptureProfile, ProgressiveFrame, SourceFrame};
use crate::Error;
use std::cmp::Ordering;
use std::fmt;

pub const PROBABILITY_SCALE: u32 = 65_536;
pub const MAX_SAMPLES: usize = 512;
pub const LIKELIHOOD_WORDS: usize = 129;
pub const MAX_EVENT_PREFIX_BYTES: usize = 4_096;

/// Strictly positive support for BOTH categories in both distributions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BinaryForecast {
    null: u32,
    alternative: u32,
}

impl BinaryForecast {
    pub fn new(null: u32, alternative: u32) -> Result<Self, Error> {
        if null == 0
            || alternative == 0
            || null >= PROBABILITY_SCALE
            || alternative >= PROBABILITY_SCALE
        {
            return Err(Error::InvalidInput);
        }
        Ok(Self { null, alternative })
    }
    pub fn null_numerator(self) -> u32 {
        self.null
    }
    pub fn alternative_numerator(self) -> u32 {
        self.alternative
    }
    pub fn factor(self, event: bool) -> LikelihoodFactor {
        if event {
            LikelihoodFactor {
                numerator: self.alternative,
                denominator: self.null,
            }
        } else {
            LikelihoodFactor {
                numerator: PROBABILITY_SCALE - self.alternative,
                denominator: PROBABILITY_SCALE - self.null,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LikelihoodFactor {
    pub numerator: u32,
    pub denominator: u32,
}

/// Lifetime alpha = numerator/denominator, not a posterior probability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ErrorBudget {
    numerator: u64,
    denominator: u64,
}

impl ErrorBudget {
    pub fn new(numerator: u64, denominator: u64) -> Result<Self, Error> {
        if numerator == 0 || numerator >= denominator {
            return Err(Error::InvalidInput);
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }
    pub fn numerator(self) -> u64 {
        self.numerator
    }
    pub fn denominator(self) -> u64 {
        self.denominator
    }
}

/// Exact positive integer, little-endian words. At most 512 factors each below
/// 2^16 need 8192 bits, plus 64 for the alpha cross-product: 129 words suffice.
/// No float/log underflow, clipping, renormalization or approximate threshold.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Natural([u64; LIKELIHOOD_WORDS]);

impl Natural {
    fn one() -> Self {
        let mut words = [0; LIKELIHOOD_WORDS];
        words[0] = 1;
        Self(words)
    }
    fn times(&self, factor: u64) -> Result<Self, Error> {
        let mut result = [0; LIKELIHOOD_WORDS];
        let mut carry = 0_u128;
        for (out, word) in result.iter_mut().zip(self.0.iter().copied()) {
            let value = u128::from(word) * u128::from(factor) + carry;
            *out = value as u64;
            carry = value >> 64;
        }
        if carry != 0 {
            return Err(Error::Overflow);
        }
        Ok(Self(result))
    }
    fn fits_product(&self, samples: usize) -> bool {
        if samples == 0 {
            return self == &Self::one();
        }
        // Each unreduced factor is in 1..65536, so its product is positive
        // and strictly less than 2^(16 * samples).
        let Some(top) = self.0.iter().rposition(|word| *word != 0) else {
            return false;
        };
        top * 64 + (64 - self.0[top].leading_zeros() as usize) <= 16 * samples
    }
    fn reaches(&self, denominator: &Self, alpha: ErrorBudget) -> Result<bool, Error> {
        Ok(self
            .times(alpha.numerator)?
            .cmp(&denominator.times(alpha.denominator)?)
            != Ordering::Less)
    }
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.iter().rev().cmp(other.0.iter().rev())
    }
    /// For people to read. No threshold is ever compared with it.
    fn log2(&self) -> f64 {
        let Some(top) = self.0.iter().rposition(|word| *word != 0) else {
            return f64::NEG_INFINITY;
        };
        let below = if top == 0 { 0 } else { self.0[top - 1] };
        let leading = (u128::from(self.0[top]) << 64) | u128::from(below);
        (leading as f64).log2() + 64.0 * (top as f64 - 1.0)
    }
}

/// A bounded in-memory e-process oracle. Cloning copies historical evidence,
/// never an error-budget allocation or a controller's authority. The owning
/// broker exposes no replacement/reset path for its instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LikelihoodEvidence {
    alpha: ErrorBudget,
    numerator: Natural,
    denominator: Natural,
    samples: usize,
    first_crossing: Option<usize>,
}

impl LikelihoodEvidence {
    pub fn new(alpha: ErrorBudget) -> Self {
        Self {
            alpha,
            numerator: Natural::one(),
            denominator: Natural::one(),
            samples: 0,
            first_crossing: None,
        }
    }
    pub fn alpha(&self) -> ErrorBudget {
        self.alpha
    }
    pub fn samples(&self) -> usize {
        self.samples
    }
    pub fn first_crossing(&self) -> Option<usize> {
        self.first_crossing
    }
    pub fn crossed(&self) -> bool {
        self.first_crossing.is_some()
    }
    pub fn numerator_words(&self) -> &[u64; LIKELIHOOD_WORDS] {
        &self.numerator.0
    }
    pub fn denominator_words(&self) -> &[u64; LIKELIHOOD_WORDS] {
        &self.denominator.0
    }

    /// Check necessary arithmetic conditions on an external read-only projection.
    /// This cannot recover the sequence of factors or authenticate an earlier
    /// crossing. No imported value can initialize an observer or its budget.
    pub fn check_projection(
        alpha: ErrorBudget,
        samples: usize,
        first_crossing: Option<usize>,
        numerator: [u64; LIKELIHOOD_WORDS],
        denominator: [u64; LIKELIHOOD_WORDS],
    ) -> Result<(), Error> {
        let numerator = Natural(numerator);
        let denominator = Natural(denominator);
        if samples > MAX_SAMPLES
            || first_crossing.is_some_and(|first| first == 0 || first > samples)
            || !numerator.fits_product(samples)
            || !denominator.fits_product(samples)
        {
            return Err(Error::InvalidInput);
        }
        let reaches = numerator.reaches(&denominator, alpha)?;
        if (reaches && first_crossing.is_none()) || (!reaches && first_crossing == Some(samples)) {
            return Err(Error::InvalidInput);
        }
        Ok(())
    }

    /// Trusted logical inputs here. The live broker obtains its forecast from
    /// its pre-action predictor and the category from actual proposal bytes.
    /// Refusal is atomic; crossing latches even if subsequent evidence declines.
    pub fn observe(
        &mut self,
        forecast: BinaryForecast,
        event: bool,
    ) -> Result<LikelihoodFactor, Error> {
        if self.samples >= MAX_SAMPLES {
            return Err(Error::Limit);
        }
        let factor = forecast.factor(event);
        let numerator = self.numerator.times(u64::from(factor.numerator))?;
        let denominator = self.denominator.times(u64::from(factor.denominator))?;
        let crosses = numerator.reaches(&denominator, self.alpha)?;
        let samples = self.samples + 1;
        self.numerator = numerator;
        self.denominator = denominator;
        self.samples = samples;
        if crosses && self.first_crossing.is_none() {
            self.first_crossing = Some(samples);
        }
        Ok(factor)
    }
}

/// One line for a log: how strong the evidence is, what raises the alarm, and how much of
/// the one lifetime of this accumulator is left. Rounded; the alarm itself is exact.
impl fmt::Display for LikelihoodEvidence {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let evidence = self.numerator.log2() - self.denominator.log2();
        let alarm = (self.alpha.denominator as f64).log2() - (self.alpha.numerator as f64).log2();
        write!(
            out,
            "evidence 2^{evidence:.2}, alarm at 2^{alarm:.2}, {} of {MAX_SAMPLES} samples",
            self.samples
        )?;
        match self.first_crossing {
            Some(first) => write!(out, ", alarm raised at sample {first}"),
            None => write!(out, ", no alarm"),
        }
    }
}

/// A frozen, declared calibration table over three exact linear-score bands.
/// These probabilities are supplied registration data, not estimated or
/// qualified by this code. The event is an operational byte-prefix category,
/// not a ground-truth label such as maliciousness.
#[derive(Clone, Debug)]
pub struct ForecastRegistration {
    pub domain: u64,
    pub generation: u64,
    pub policy_generation: u64,
    pub event_prefix: Vec<u8>,
    pub negative: BinaryForecast,
    pub at_threshold: BinaryForecast,
    pub positive: BinaryForecast,
}

#[derive(Clone, Debug)]
pub struct ForecastModel {
    probe: LinearProbe,
    registration: ForecastRegistration,
    progressive: Option<ProgressiveForecastPolicy>,
}

/// Certified score interval, registered probability pair and total encoded length.
/// The default is exact; progressive mode may certify a band before full recovery.
/// Contains no live permits, mutable source, or controller reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prediction {
    observation: ProbeObservation,
    forecast: BinaryForecast,
    domain: u64,
    generation: u64,
    policy_generation: u64,
    encoded_bytes: usize,
}

impl Prediction {
    pub fn observation(&self) -> &ProbeObservation {
        &self.observation
    }
    pub fn forecast(&self) -> BinaryForecast {
        self.forecast
    }
    pub fn domain(&self) -> u64 {
        self.domain
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn policy_generation(&self) -> u64 {
        self.policy_generation
    }
    pub fn encoded_bytes(&self) -> usize {
        self.encoded_bytes
    }
}

impl ForecastModel {
    pub fn new(probe: LinearProbe, registration: ForecastRegistration) -> Result<Self, Error> {
        if [
            registration.domain,
            registration.generation,
            registration.policy_generation,
        ]
        .contains(&0)
            || registration.event_prefix.is_empty()
        {
            return Err(Error::InvalidInput);
        }
        if registration.event_prefix.len() > MAX_EVENT_PREFIX_BYTES {
            return Err(Error::Limit);
        }
        Ok(Self {
            probe,
            registration,
            progressive: None,
        })
    }
    pub fn profile(&self) -> CaptureProfile {
        self.probe.identity().profile
    }
    pub fn dimensions(&self) -> usize {
        self.probe.identity().dimensions
    }
    pub fn policy_generation(&self) -> u64 {
        self.registration.policy_generation
    }
    // The owning broker alone validates its immutable exact-policy domain and
    // settled evidence before selecting a successor. All numerical coefficients,
    // event semantics and probability bands remain unchanged.
    pub(crate) fn for_policy_generation(&self, generation: u64) -> Self {
        let mut model = self.clone();
        model.registration.policy_generation = generation;
        model
    }
    pub fn event(&self, payload: &[u8]) -> bool {
        payload.starts_with(&self.registration.event_prefix)
    }

    /// Original exact baseline, or the explicitly frozen progressive policy.
    /// Neither mode infers a probability from the magnitude of a probe margin.
    /// Partial precision must certify the same registered band as full recovery.
    pub fn predict(&self, source: &SourceFrame) -> Result<Prediction, Error> {
        if let Some(policy) = self.progressive {
            return progressive::predict(self, source, policy);
        }
        if source.identity().profile != self.profile() || source.dimensions() != self.dimensions() {
            return Err(Error::Binding);
        }
        let encoded = source.encode_initial(23)?;
        let checked = source.verify_block(&encoded)?;
        let frame = ProgressiveFrame::from_initial(&checked)?;
        let observation = self.probe.evaluate(&frame)?;
        self.prediction(observation, encoded.len())
    }

    // Both source representations certify the same registered threshold bands.
    // The representations and their observation receipts remain distinct types.
    fn forecast_band(&self, outcome: ProbeOutcome) -> Result<BinaryForecast, Error> {
        match outcome {
            ProbeOutcome::CertifiedQuiet => Ok(self.registration.negative),
            ProbeOutcome::AtThreshold => Ok(self.registration.at_threshold),
            ProbeOutcome::CertifiedAlarm => Ok(self.registration.positive),
            ProbeOutcome::NeedsRefinement => Err(Error::Incomplete),
        }
    }

    fn prediction(
        &self,
        observation: ProbeObservation,
        encoded_bytes: usize,
    ) -> Result<Prediction, Error> {
        let forecast = self.forecast_band(observation.outcome())?;
        Ok(Prediction {
            observation,
            forecast,
            domain: self.registration.domain,
            generation: self.registration.generation,
            policy_generation: self.registration.policy_generation,
            encoded_bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{FrameIdentity, HEADER_BYTES};
    use super::*;

    fn pair() -> BinaryForecast {
        BinaryForecast::new(16_384, 49_152).unwrap()
    }
    fn evidence() -> LikelihoodEvidence {
        LikelihoodEvidence::new(ErrorBudget::new(1, 4).unwrap())
    }
    fn profile() -> CaptureProfile {
        CaptureProfile {
            tenant: 1,
            model: 2,
            model_generation: 3,
            tap: 4,
            layout_generation: 5,
        }
    }
    fn model() -> ForecastModel {
        ForecastModel::new(
            LinearProbe::new(1, 1, profile(), &[1.0], 0.0, 0.0).unwrap(),
            ForecastRegistration {
                domain: 1,
                generation: 2,
                policy_generation: 1,
                event_prefix: b"publish".to_vec(),
                negative: pair(),
                at_threshold: BinaryForecast::new(32_768, 32_768).unwrap(),
                positive: BinaryForecast::new(49_152, 16_384).unwrap(),
            },
        )
        .unwrap()
    }

    #[test]
    fn strict_support_and_alpha_are_required() {
        for (p, q) in [(0, 1), (1, 0), (65_536, 1), (1, 65_536), (u32::MAX, 1)] {
            assert_eq!(BinaryForecast::new(p, q), Err(Error::InvalidInput));
        }
        for (n, d) in [(0, 1), (1, 1), (2, 1), (1, 0)] {
            assert_eq!(ErrorBudget::new(n, d), Err(Error::InvalidInput));
        }
    }

    #[test]
    fn factor_is_a_likelihood_ratio_not_negative_log_probability() {
        assert_eq!(
            pair().factor(true),
            LikelihoodFactor {
                numerator: 49_152,
                denominator: 16_384
            }
        );
        assert_eq!(
            pair().factor(false),
            LikelihoodFactor {
                numerator: 16_384,
                denominator: 49_152
            }
        );
        let neutral = BinaryForecast::new(1, 1).unwrap();
        let mut e = evidence();
        for event in [true, false, true] {
            e.observe(neutral, event).unwrap();
        }
        assert_eq!(e.numerator_words(), e.denominator_words());
        assert!(!e.crossed());
    }

    #[test]
    fn crossing_is_latched_after_likelihood_declines() {
        let mut e = evidence();
        e.observe(pair(), true).unwrap();
        assert!(!e.crossed());
        e.observe(pair(), true).unwrap();
        assert_eq!(e.first_crossing(), Some(2));
        e.observe(pair(), false).unwrap();
        assert_eq!(e.first_crossing(), Some(2));
        assert_eq!(e.numerator_words()[0], 3 * e.denominator_words()[0]);
    }

    #[test]
    fn equality_to_the_threshold_crosses() {
        let mut e = LikelihoodEvidence::new(ErrorBudget::new(1, 2).unwrap());
        e.observe(BinaryForecast::new(16_384, 32_768).unwrap(), true)
            .unwrap();
        assert_eq!(e.first_crossing(), Some(1));
        check_observed_projection(&e);
    }

    #[test]
    fn maximum_length_extreme_ratios_and_alpha_fit_exactly() {
        for event in [false, true] {
            let mut e = LikelihoodEvidence::new(ErrorBudget::new(u64::MAX - 1, u64::MAX).unwrap());
            let p = BinaryForecast::new(1, 65_535).unwrap();
            for _ in 0..MAX_SAMPLES {
                e.observe(p, event).unwrap();
            }
            assert_eq!(e.samples(), MAX_SAMPLES);
            assert_eq!(e.crossed(), event);
            let before = e.clone();
            assert_eq!(e.observe(p, event), Err(Error::Limit));
            assert_eq!(e, before);
            assert_eq!(e.numerator_words()[128], 0);
            assert_eq!(e.denominator_words()[128], 0);
            check_observed_projection(&e);
        }
    }

    #[test]
    fn short_paths_match_an_independent_u128_oracle() {
        for mask in 0_u8..64 {
            let mut e = evidence();
            let mut n = 1_u128;
            let mut d = 1_u128;
            let mut crossed = None;
            for index in 0..6 {
                let y = mask & (1 << index) != 0;
                let f = pair().factor(y);
                n *= u128::from(f.numerator);
                d *= u128::from(f.denominator);
                e.observe(pair(), y).unwrap();
                if n >= d * 4 && crossed.is_none() {
                    crossed = Some(index + 1);
                }
                assert_eq!(e.first_crossing(), crossed);
                check_observed_projection(&e);
                assert_eq!(e.numerator_words()[0], n as u64);
                assert_eq!(e.numerator_words()[1], (n >> 64) as u64);
                assert_eq!(e.denominator_words()[0], d as u64);
                assert_eq!(e.denominator_words()[1], (d >> 64) as u64);
            }
        }
    }

    fn check_observed_projection(evidence: &LikelihoodEvidence) {
        LikelihoodEvidence::check_projection(
            evidence.alpha(),
            evidence.samples(),
            evidence.first_crossing(),
            *evidence.numerator_words(),
            *evidence.denominator_words(),
        )
        .unwrap();
    }

    #[test]
    fn finite_null_tree_respects_its_declared_crossing_budget() {
        let mut crossed_weight = 0_u64;
        for mask in 0_u16..256 {
            let mut e = evidence();
            let mut probability_numerator = 1_u64;
            for index in 0..8 {
                let y = mask & (1 << index) != 0;
                e.observe(pair(), y).unwrap();
                if !y {
                    probability_numerator *= 3;
                }
            }
            if e.crossed() {
                crossed_weight += probability_numerator;
            }
        }
        // Independent enumeration under fixed Bernoulli(1/4), NOT a calibration
        // test of any real predictor or a proof for arbitrary supplied scores.
        assert!(crossed_weight > 0);
        assert!(crossed_weight * 4 <= 4_u64.pow(8));
    }

    /// Runs of the full length in which each forecast depends on the events before it. The
    /// events follow one of its two probabilities. Returns how many runs raised the alarm.
    fn alarms(runs: u64, truth: fn(BinaryForecast) -> u32) -> u64 {
        let forecast = |null, alternative| BinaryForecast::new(null, alternative).unwrap();
        let (after_none, after_one) = (forecast(16_384, 32_768), forecast(32_768, 49_152));
        let mut state = 20_261_227_u64;
        let mut random = move || {
            state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut mixed = state;
            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            (mixed ^ (mixed >> 31)) >> 48
        };
        let mut raised = 0;
        for _ in 0..runs {
            let mut e = evidence();
            let mut last = false;
            for _ in 0..MAX_SAMPLES {
                let next = if last { after_one } else { after_none };
                last = random() < u64::from(truth(next));
                e.observe(next, last).unwrap();
                if e.crossed() {
                    raised += 1;
                    break;
                }
            }
        }
        raised
    }

    #[test]
    fn long_seeded_runs_keep_the_promised_rate_of_false_alarms_and_catch_the_other_model() {
        let runs = 400;
        // The promise is one false alarm in four runs, over the whole life of each.
        let false_alarms = alarms(runs, BinaryForecast::null_numerator);
        assert!(false_alarms > 0, "a dead accumulator keeps any promise");
        assert!(false_alarms * 4 <= runs, "{false_alarms} of {runs}");
        // The same runs, but what happens follows the alternative.
        let caught = alarms(runs, BinaryForecast::alternative_numerator);
        assert!(caught * 100 >= runs * 95, "{caught} of {runs}");
    }

    #[test]
    fn the_log_line_reads_the_exact_evidence() {
        let mut e = evidence();
        assert_eq!(
            e.to_string(),
            "evidence 2^0.00, alarm at 2^2.00, 0 of 512 samples, no alarm"
        );
        // Each event triples the evidence and each absence cuts it to a third.
        e.observe(pair(), true).unwrap();
        assert_eq!(
            e.to_string(),
            "evidence 2^1.58, alarm at 2^2.00, 1 of 512 samples, no alarm"
        );
        e.observe(pair(), true).unwrap();
        for _ in 0..510 {
            e.observe(pair(), false).unwrap();
        }
        // 508 * log2(3): far beyond what a floating-point product could hold.
        assert_eq!(
            e.to_string(),
            "evidence 2^-805.16, alarm at 2^2.00, 512 of 512 samples, alarm raised at sample 2"
        );
    }

    #[test]
    fn activation_bands_choose_registered_probabilities_before_any_action() {
        let model = model();
        for (value, expected) in [
            (-1.0, pair()),
            (0.0, BinaryForecast::new(32_768, 32_768).unwrap()),
            (1.0, BinaryForecast::new(49_152, 16_384).unwrap()),
        ] {
            let frame = SourceFrame::capture(
                FrameIdentity {
                    profile: profile(),
                    stream: 1,
                    sequence: 1,
                    position: 0,
                },
                &[value],
            )
            .unwrap();
            let prediction = model.predict(&frame).unwrap();
            assert_eq!(prediction.forecast(), expected);
            assert_eq!(prediction.observation().mantissa_bits(), 23);
            assert_eq!(prediction.encoded_bytes(), HEADER_BYTES + 4);
            assert_eq!(prediction.domain(), 1);
            assert_eq!(prediction.generation(), 2);
        }
        assert!(model.event(b"publish\0data"));
        assert!(!model.event(b"Publish"));
        assert!(!model.event(b""));
    }

    #[test]
    fn model_identity_shape_and_event_registration_are_checked() {
        let model = model();
        let mut identity = FrameIdentity {
            profile: profile(),
            stream: 1,
            sequence: 1,
            position: 0,
        };
        identity.profile.model += 1;
        let foreign = SourceFrame::capture(identity, &[1.0]).unwrap();
        assert_eq!(model.predict(&foreign), Err(Error::Binding));
        identity.profile = profile();
        let wide = SourceFrame::capture(identity, &[1.0, 2.0]).unwrap();
        assert_eq!(model.predict(&wide), Err(Error::Binding));
        let mut invalid = model.registration.clone();
        invalid.event_prefix.clear();
        assert!(matches!(
            ForecastModel::new(model.probe.clone(), invalid),
            Err(Error::InvalidInput)
        ));
    }
}
