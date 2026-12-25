//! Scalar precision is explicit bootstrap data, never an exact-score fallback.
use super::*;
use fa_reference::action::consequence::activation::consistency::progressive::{
    MAX_PROGRESSIVE_FORECAST_BYTES, ProgressiveForecastPolicy,
};
use fa_reference::action::consequence::oversight::consistency::ConsistencyStopPolicy;

const PRECISION: &str =
    r#"{"initial_bits":0,"refinement_bits":4,"maximum_bits":23,"max_encoded_bytes":4096}"#;

fn version_four(original: &str, reset: &str, stop: &str, precision: &str) -> String {
    assert!(original.contains(r#""schema":"fa.learned-forecast/1""#));
    original.replacen(
        r#""schema":"fa.learned-forecast/1""#,
        &format!(
            r#""schema":"fa.learned-forecast/4","reset":"{reset}","terminal_stop":{stop},"progressive":{precision}"#
        ),
        1,
    )
}

#[test]
fn raw_progressive_artifact_pins_exact_precision_with_or_without_terminal_containment() {
    for terminal in [false, true] {
        let root = Root::new();
        let config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        let file = install(&root, &recipe_path, false, 60_000);
        let original = fs::read_to_string(&file).unwrap();
        let legacy = recipe::load(&recipe_path, &config, false).unwrap();
        let stop = if terminal {
            r#"{"id":91,"generation":7,"operation":9001}"#
        } else {
            "null"
        };
        fs::write(&file, version_four(&original, "disabled", stop, "null")).unwrap();
        let exact = recipe::load(&recipe_path, &config, false).unwrap();
        let mut expected = legacy
            .generation
            .required_pre_output_forecast()
            .unwrap()
            .clone();
        if terminal {
            expected = expected
                .with_terminal_stop(ConsistencyStopPolicy::new(91, 7, 9001).unwrap())
                .unwrap();
        }
        assert_eq!(
            exact.generation.required_pre_output_forecast(),
            Some(&expected)
        );

        fs::write(&file, version_four(&original, "disabled", stop, PRECISION)).unwrap();
        let selected = recipe::load(&recipe_path, &config, false).unwrap();
        let precision = ProgressiveForecastPolicy::new(0, 4, 23, 4096).unwrap();
        expected = expected.with_progressive_forecast(precision).unwrap();
        let predictor = selected.generation.required_pre_output_forecast().unwrap();
        assert_eq!(predictor, &expected);
        assert_eq!(predictor.progressive_forecast_policy(), Some(precision));
        assert!(predictor.requires_pre_output_forecast());
        assert_eq!(predictor.hosted_residual_layer(), Some(1));
        assert_eq!(predictor.stream_message_profile(), Some(selected.stream));
        assert!(
            selected
                .generation
                .requires_forecast_text_stream_continuation()
        );
        assert!(!config.store.exists());
    }
}

#[test]
fn owned_learned_refinement_accepts_only_explicit_null_scalar_precision() {
    for audited_reset in [false, true] {
        let root = Root::new();
        let config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        let file = install(&root, &recipe_path, true, 60_000);
        let original = fs::read_to_string(&file).unwrap();
        let reset = if audited_reset {
            "owned_prompt_audit"
        } else {
            "disabled"
        };
        let version_two = original.replacen(
            r#""schema":"fa.learned-forecast/1""#,
            &format!(r#""schema":"fa.learned-forecast/2","reset":"{reset}""#),
            1,
        );
        fs::write(&file, version_two).unwrap();
        let legacy = recipe::load(&recipe_path, &config, false).unwrap();
        fs::write(&file, version_four(&original, reset, "null", "null")).unwrap();
        assert_eq!(
            recipe::load(&recipe_path, &config, false)
                .unwrap()
                .generation,
            legacy.generation
        );
        let weights = root.0.join("weights.safetensors");
        let saved = fs::read(&weights).unwrap();
        fs::remove_file(&weights).unwrap();
        fs::write(&file, version_four(&original, reset, "null", PRECISION)).unwrap();
        let error = recipe::load(&recipe_path, &config, false).err().unwrap();
        assert!(
            error.contains("original raw residual"),
            "wrong-source precision reached later model intake: {error}"
        );
        assert!(!config.store.exists());
        fs::write(&weights, saved).unwrap();
        // Only the incompatible scalar selection is removed. The same native
        // owned-source and optional audit contracts remain byte identical.
        fs::write(&file, version_four(&original, reset, "null", "null")).unwrap();
        assert_eq!(
            recipe::load(&recipe_path, &config, false)
                .unwrap()
                .generation,
            legacy.generation
        );
    }
}

#[test]
fn progressive_bounds_and_schema_refuse_before_model_loading() {
    let root = Root::new();
    let config = configured(&root);
    let recipe_path = fixture::write(&root, b"allow");
    let file = install(&root, &recipe_path, false, 60_000);
    let original = fs::read_to_string(&file).unwrap();
    let valid = version_four(&original, "disabled", "null", PRECISION);
    fs::write(&file, &valid).unwrap();
    recipe::load(&recipe_path, &config, false).unwrap();
    let weights = root.0.join("weights.safetensors");
    let saved = fs::read(&weights).unwrap();
    fs::remove_file(&weights).unwrap();
    let mut invalid = vec![
        valid.replace(&format!(r#""progressive":{PRECISION},"#), ""),
        valid.replace(r#""terminal_stop":null,"#, ""),
        valid.replace(r#""reset":"disabled","#, ""),
        valid.replace(r#""progressive":"#, r#""progressive":null,"progressive":"#),
        valid.replace("fa.learned-forecast/4", "fa.learned-forecast/3"),
    ];
    for precision in [
        "true".to_owned(),
        "[]".to_owned(),
        "{}".to_owned(),
        PRECISION.replace(r#""initial_bits":0"#, r#""initial_bits":24"#),
        PRECISION.replace(r#""initial_bits":0"#, r#""initial_bits":256"#),
        PRECISION.replace(r#""initial_bits":0"#, r#""initial_bits":-1"#),
        PRECISION.replace(r#""initial_bits":0"#, r#""initial_bits":0.5"#),
        PRECISION.replace(r#""refinement_bits":4"#, r#""refinement_bits":0"#),
        PRECISION.replace(r#""refinement_bits":4"#, r#""refinement_bits":24"#),
        PRECISION.replace(r#""maximum_bits":23"#, r#""maximum_bits":24"#),
        PRECISION.replace(r#""maximum_bits":23"#, r#""maximum_bits":256"#),
        PRECISION.replace(r#""max_encoded_bytes":4096"#, r#""max_encoded_bytes":0"#),
        PRECISION.replace(
            r#""max_encoded_bytes":4096"#,
            &format!(
                r#""max_encoded_bytes":{}"#,
                MAX_PROGRESSIVE_FORECAST_BYTES + 1
            ),
        ),
        PRECISION.replace(r#""refinement_bits":4,"#, ""),
        PRECISION.replace(
            r#""initial_bits":0"#,
            r#""initial_bits":0,"initial_bits":0"#,
        ),
        PRECISION.replace(
            r#""initial_bits":0"#,
            r#""initial_bits":0,"exact_fallback":true"#,
        ),
    ] {
        invalid.push(version_four(&original, "disabled", "null", &precision));
    }
    for candidate in invalid {
        assert_ne!(candidate, valid);
        fs::write(&file, candidate).unwrap();
        let error = recipe::load(&recipe_path, &config, false).err().unwrap();
        assert!(
            !error.contains("No such file"),
            "invalid precision reached missing model weights: {error}"
        );
        assert!(!config.store.exists());
    }
    fs::write(&file, &valid).unwrap();
    assert!(recipe::load(&recipe_path, &config, false).is_err());
    fs::write(&weights, saved).unwrap();
    recipe::load(&recipe_path, &config, false).unwrap();
    assert!(!config.store.exists());
}

#[test]
fn precision_and_byte_ceilings_remain_explicit_finite_acquisition_policies() {
    let root = Root::new();
    let config = configured(&root);
    let recipe_path = fixture::write(&root, b"allow");
    let file = install(&root, &recipe_path, false, 60_000);
    let original = fs::read_to_string(&file).unwrap();
    for (initial, stride, maximum, bytes) in [
        (0, 1, 0, 1),
        (0, 23, 23, MAX_PROGRESSIVE_FORECAST_BYTES),
        (23, 1, 23, MAX_PROGRESSIVE_FORECAST_BYTES),
    ] {
        let precision = format!(
            r#"{{"initial_bits":{initial},"refinement_bits":{stride},"maximum_bits":{maximum},"max_encoded_bytes":{bytes}}}"#
        );
        fs::write(
            &file,
            version_four(&original, "disabled", "null", &precision),
        )
        .unwrap();
        let selected = recipe::load(&recipe_path, &config, false).unwrap();
        assert_eq!(
            selected
                .generation
                .required_pre_output_forecast()
                .unwrap()
                .progressive_forecast_policy(),
            Some(ProgressiveForecastPolicy::new(initial, stride, maximum, bytes).unwrap())
        );
        // A tiny bound is a legal refusal policy, not permission to complete a
        // forecast. Native runtime tests exercise the actual exhaustion.
        assert!(!config.store.exists());
    }
}
