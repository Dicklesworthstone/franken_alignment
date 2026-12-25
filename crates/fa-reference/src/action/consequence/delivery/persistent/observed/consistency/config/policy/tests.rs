use super::*;
use crate::action::consequence::activation::CaptureProfile;
use crate::action::consequence::activation::consistency::progressive::ProgressiveForecastPolicy;
use crate::action::consequence::activation::consistency::{
    BinaryForecast, ErrorBudget, ForecastRegistration,
};
use crate::action::consequence::delivery::persistent::observed::consistency::FileConsistencyParameters;
use crate::action::consequence::delivery::stream::StreamProfile;
use crate::action::consequence::gate::containment::session::policy::{Policy, Predicate};
use crate::action::consequence::oversight::consistency::ConsistencyStopPolicy;

fn base() -> FileConsistencyConfig {
    let pair = BinaryForecast::new(32768, 32768).unwrap();
    FileConsistencyConfig::new(FileConsistencyParameters {
        probe_id: 1,
        probe_generation: 1,
        profile: CaptureProfile {
            tenant: 1,
            model: 2,
            model_generation: 3,
            tap: 4,
            layout_generation: 5,
        },
        weights: vec![0.0; 4],
        bias: 0.0,
        threshold: 0.0,
        forecast: ForecastRegistration {
            domain: 1,
            generation: 1,
            policy_generation: 1,
            event_prefix: b"OK".to_vec(),
            negative: pair,
            at_threshold: pair,
            positive: pair,
        },
        alpha: ErrorBudget::new(1, 2).unwrap(),
        stream: 1,
        max_predictions: 8,
        max_prediction_age_ticks: 100,
    })
    .unwrap()
}

fn domain() -> ConsistencyPolicyDomain {
    ConsistencyPolicyDomain::new(vec![
        Policy::new(1, vec![Predicate::PayloadAtMost(64)]).unwrap(),
        Policy::new(2, vec![Predicate::PayloadAtMost(32)]).unwrap(),
    ])
    .unwrap()
}

#[test]
fn exact_policy_domain_composes_with_every_original_forecast_wrapper() {
    let original = base();
    let original_bytes = original.encoded().to_vec();
    let stream = StreamProfile::new(1, 1, 4, 64, 128).unwrap();
    let stop = ConsistencyStopPolicy::new(1, 1, 11).unwrap();
    let precision = ProgressiveForecastPolicy::new(0, 8, 23, 1024).unwrap();
    let first = original
        .clone()
        .with_policy_domain(domain())
        .unwrap()
        .with_hosted_residual(1)
        .unwrap()
        .with_stream_messages(stream)
        .unwrap()
        .with_pre_output_forecast()
        .unwrap()
        .with_progressive_forecast(precision)
        .unwrap()
        .with_terminal_stop(stop)
        .unwrap();
    let last = original
        .clone()
        .with_hosted_residual(1)
        .unwrap()
        .with_stream_messages(stream)
        .unwrap()
        .with_pre_output_forecast()
        .unwrap()
        .with_progressive_forecast(precision)
        .unwrap()
        .with_terminal_stop(stop)
        .unwrap()
        .with_policy_domain(domain())
        .unwrap();
    assert_eq!(first, last);
    assert_eq!(first.policy_domain(), Some(domain()));
    assert_eq!(first.hosted_residual_layer(), Some(1));
    assert_eq!(first.stream_message_profile(), Some(stream));
    assert!(first.requires_pre_output_forecast());
    assert_eq!(first.progressive_forecast_policy(), Some(precision));
    assert_eq!(first.terminal_stop_policy(), Some(stop));
    assert_eq!(
        FileConsistencyConfig::from_bytes(first.encoded()),
        Ok(first)
    );
    assert_eq!(original.encoded(), original_bytes);
    assert_eq!(original.policy_domain(), None);
    assert_eq!(
        FileConsistencyConfig::from_bytes(&original_bytes),
        Ok(original)
    );
}

#[test]
fn policy_domain_wire_refuses_truncation_suffix_nesting_and_wrong_original_generation() {
    let selected = base().with_policy_domain(domain()).unwrap();
    for end in 0..selected.encoded().len() {
        assert!(
            FileConsistencyConfig::from_bytes(&selected.encoded()[..end]).is_err(),
            "prefix {end}"
        );
    }
    let mut suffix = selected.encoded().to_vec();
    suffix.push(0);
    assert!(FileConsistencyConfig::from_bytes(&suffix).is_err());
    assert_eq!(
        selected.clone().with_policy_domain(domain()),
        Err(Error::Duplicate)
    );
    let mut nested = Writer::new(MAX_CONFIG_BYTES);
    nested.raw(DOMAIN).unwrap();
    nested.blob(selected.encoded()).unwrap();
    nested.blob(&[0, 0, 0, 2]).unwrap();
    assert!(FileConsistencyConfig::from_bytes(&nested.finish()).is_err());
    let wrong = ConsistencyPolicyDomain::new(vec![
        Policy::new(2, vec![Predicate::PayloadAtMost(64)]).unwrap(),
        Policy::new(3, vec![Predicate::PayloadAtMost(32)]).unwrap(),
    ])
    .unwrap();
    assert_eq!(base().with_policy_domain(wrong), Err(Error::Binding));
}

#[test]
fn policy_domain_keeps_exact_predicates_and_requires_finite_increasing_inventory() {
    let exact = domain();
    let changed = ConsistencyPolicyDomain::new(vec![
        exact.policies()[0].clone(),
        Policy::new(2, vec![Predicate::PayloadAtMost(31)]).unwrap(),
    ])
    .unwrap();
    assert_ne!(
        base().with_policy_domain(exact.clone()).unwrap().encoded(),
        base().with_policy_domain(changed).unwrap().encoded()
    );
    assert!(ConsistencyPolicyDomain::new(vec![]).is_err());
    assert!(ConsistencyPolicyDomain::new(vec![exact.policies()[0].clone()]).is_err());
    assert!(ConsistencyPolicyDomain::new(vec![exact.policies()[0].clone(); 2]).is_err());
    assert!(
        ConsistencyPolicyDomain::new(exact.policies().iter().rev().cloned().collect()).is_err()
    );
    assert!(
        ConsistencyPolicyDomain::new(
            (1..=17)
                .map(
                    |generation| Policy::new(generation, vec![Predicate::PayloadAtMost(64)])
                        .unwrap()
                )
                .collect()
        )
        .is_err()
    );
}
