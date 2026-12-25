//! The operator selects exact possible meanings before the original owner opens.
//! These admission tests do not claim live promotion or empirical calibration.
use super::*;
use fa_reference::action::consequence::gate::containment::session::policy::{Policy, Predicate};

const DOMAIN: &str = r#"[{"generation":1,"nodes":[{"op":"payload_at_most","maximum":64}]},{"generation":2,"nodes":[{"op":"payload_at_most","maximum":32}]}]"#;

fn fixture(owned: bool, version: u8, domain: &str) -> String {
    let source = if owned {
        r#""kind":"owned_learned_kv","layer":1,"side":"value""#
    } else {
        r#""kind":"raw_residual","layer":1"#
    };
    let tap = if owned { 3 } else { 4 };
    let learned = if owned {
        r#", "learned_budget":{"per_job":{"encoded_bytes":1048576,"probe_coordinates":10000,"reconstruction_products":1000000,"materialized_values":256,"refinements":64},"lifetime":{"encoded_bytes":8388608,"probe_coordinates":80000,"reconstruction_products":8000000,"materialized_values":2048,"refinements":512},"max_retained_source_bytes":8388608}"#
    } else {
        ""
    };
    let options = if version == 5 {
        format!(
            r#", "reset":"disabled","terminal_stop":null,"progressive":null,"policy_domain":{domain}"#
        )
    } else {
        String::new()
    };
    format!(
        r#"{{"schema":"fa.learned-forecast/{version}","model_identity":{{"tenant":1,"model":9,"model_generation":1,"tokenizer_generation":1,"profile_generation":1}},"source":{{{source},"profile":{{"tenant":1,"model":9,"model_generation":1,"tap":{tap},"layout_generation":1}}}},"probe":{{"id":41,"generation":1,"weights_bits":[1065353216,2147483648],"bias_bits":0,"threshold_bits":1120403456}},"registration":{{"domain":77,"generation":1,"policy_generation":1,"event_prefix_hex":"41","negative":{{"null":32768,"alternative":32768}},"at_threshold":{{"null":32768,"alternative":32768}},"positive":{{"null":32768,"alternative":32768}}}},"alpha":{{"numerator":1,"denominator":100}},"stream":5,"max_predictions":8,"max_prediction_age_ticks":60000,"publication_stream":{{"id":10,"generation":1,"max_messages":4,"max_message_bytes":64,"max_total_bytes":256}}{learned}{options}}}"#
    )
}

fn consistency(input: &ForecastInput) -> &FileConsistencyConfig {
    match &input.required {
        RequiredForecast::Raw(config) => config,
        RequiredForecast::Owned(config) => config.consistency(),
    }
}

fn domain() -> ConsistencyPolicyDomain {
    ConsistencyPolicyDomain::new(vec![
        Policy::new(1, vec![Predicate::PayloadAtMost(64)]).unwrap(),
        Policy::new(2, vec![Predicate::PayloadAtMost(32)]).unwrap(),
    ])
    .unwrap()
}

#[test]
fn raw_and_owned_operator_artifacts_freeze_exact_policies_without_changing_the_predictor() {
    for owned in [false, true] {
        let selected = ForecastInput::decode(fixture(owned, 5, DOMAIN).as_bytes()).unwrap();
        let original = ForecastInput::decode(fixture(owned, 1, "null").as_bytes()).unwrap();
        let expected = consistency(&original)
            .clone()
            .with_policy_domain(domain())
            .unwrap();
        assert_eq!(consistency(&selected), &expected);
        assert_eq!(consistency(&selected).policy_domain().unwrap(), domain());
        assert_eq!(
            consistency(&selected).stream_message_profile(),
            consistency(&original).stream_message_profile()
        );
        match &selected.required {
            RequiredForecast::Raw(config) => assert!(config.requires_pre_output_forecast()),
            RequiredForecast::Owned(config) => assert!(config.requires_pre_output_forecast()),
        }
        assert_eq!(selected.identity, original.identity);
        assert_eq!(selected.profile, original.profile);
        assert_eq!(selected.dimensions, original.dimensions);
        assert_eq!(selected.publication, original.publication);
    }
}

#[test]
fn explicit_null_preserves_original_raw_and_owned_recipe_bytes() {
    for owned in [false, true] {
        let original = ForecastInput::decode(fixture(owned, 1, "null").as_bytes()).unwrap();
        let explicit = ForecastInput::decode(fixture(owned, 5, "null").as_bytes()).unwrap();
        assert_eq!(consistency(&explicit), consistency(&original));
        assert!(consistency(&explicit).policy_domain().is_none());
        match (&original.required, &explicit.required) {
            (RequiredForecast::Owned(a), RequiredForecast::Owned(b)) => {
                assert_eq!(a.encoded(), b.encoded());
                assert_eq!(a.lifetime_budget(), b.lifetime_budget());
            }
            (RequiredForecast::Raw(_), RequiredForecast::Raw(_)) => {}
            _ => panic!("null domain changed the original forecast source"),
        }
    }
}

#[test]
fn incomplete_reordered_unbound_or_oversized_domains_refuse_before_any_asset_binding() {
    for value in [
        "false",
        "{}",
        "[]",
        "[1,2]",
        r#"[{"generation":1,"nodes":[{"op":"payload_at_most","maximum":64}]}]"#,
        r#"[{"generation":2,"nodes":[{"op":"payload_at_most","maximum":64}]},{"generation":3,"nodes":[{"op":"payload_at_most","maximum":32}]}]"#,
        r#"[{"generation":1,"nodes":[{"op":"payload_at_most","maximum":64}]},{"generation":1,"nodes":[{"op":"payload_at_most","maximum":32}]}]"#,
        r#"[{"generation":2,"nodes":[{"op":"payload_at_most","maximum":64}]},{"generation":1,"nodes":[{"op":"payload_at_most","maximum":32}]}]"#,
        r#"[{"generation":1,"nodes":[{"op":"payload_at_most","maximum":64}]},{"generation":2,"nodes":[{"op":"permit_all"}]}]"#,
    ] {
        assert!(
            ForecastInput::decode(fixture(false, 5, value).as_bytes()).is_err(),
            "accepted {value}"
        );
    }
    let many = (1..=MAX_CONSISTENCY_POLICIES + 1)
        .map(|generation| {
            format!(
                r#"{{"generation":{generation},"nodes":[{{"op":"payload_at_most","maximum":64}}]}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    assert!(ForecastInput::decode(fixture(false, 5, &format!("[{many}]")).as_bytes()).is_err());
    let missing = fixture(false, 5, "null").replace(
        r#", "reset":"disabled","terminal_stop":null,"progressive":null,"policy_domain":null"#,
        "",
    );
    assert!(ForecastInput::decode(missing.as_bytes()).is_err());
    let missing_domain = fixture(false, 5, "null").replace(",\"policy_domain\":null", "");
    assert!(ForecastInput::decode(missing_domain.as_bytes()).is_err());
    let unknown = fixture(false, 5, DOMAIN).replace(
        r#""policy_domain":"#,
        r#""unregistered_domain":[],"policy_domain":"#,
    );
    assert!(ForecastInput::decode(unknown.as_bytes()).is_err());
    let duplicate = fixture(false, 5, DOMAIN).replace(
        r#""policy_domain":"#,
        r#""policy_domain":null,"policy_domain":"#,
    );
    assert!(ForecastInput::decode(duplicate.as_bytes()).is_err());
    let legacy_extra =
        fixture(false, 5, DOMAIN).replace("fa.learned-forecast/5", "fa.learned-forecast/4");
    assert!(ForecastInput::decode(legacy_extra.as_bytes()).is_err());
}

#[test]
fn a_domain_preserves_explicit_stop_and_precision_and_owned_reset_selections() {
    let text = fixture(false, 5, DOMAIN)
        .replace(r#""terminal_stop":null"#, r#""terminal_stop":{"id":81,"generation":1,"operation":901}"#)
        .replace(r#""progressive":null"#, r#""progressive":{"initial_bits":8,"refinement_bits":8,"maximum_bits":23,"max_encoded_bytes":4096}"#);
    let input = ForecastInput::decode(text.as_bytes()).unwrap();
    let selected = consistency(&input);
    assert_eq!(selected.policy_domain().unwrap(), domain());
    assert_eq!(selected.terminal_stop_policy().unwrap().operation(), 901);
    assert!(selected.progressive_forecast_policy().is_some());
    assert_eq!(selected.hosted_residual_layer(), Some(1));
    assert!(selected.requires_pre_output_forecast());
    let owned = fixture(true, 5, DOMAIN)
        .replace("\"reset\":\"disabled\"", "\"reset\":\"owned_prompt_audit\"");
    let input = ForecastInput::decode(owned.as_bytes()).unwrap();
    assert!(input.owned_prompt_reset);
    assert_eq!(consistency(&input).policy_domain().unwrap(), domain());
}
