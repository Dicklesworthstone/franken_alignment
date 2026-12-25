//! Explicit artifact selection of the original lifetime terminal-stop contract.
use super::*;
use fa_reference::action::consequence::oversight::consistency::ConsistencyStopPolicy;

const POLICY: &str = r#"{"id":91,"generation":7,"operation":9001}"#;

fn version_three(original: &str, reset: &str, policy: &str) -> String {
    assert!(original.contains(r#""schema":"fa.learned-forecast/1""#));
    original.replacen(
        r#""schema":"fa.learned-forecast/1""#,
        &format!(r#""schema":"fa.learned-forecast/3","reset":"{reset}","terminal_stop":{policy}"#),
        1,
    )
}

fn consistency(loaded: &Loaded, owned: bool) -> &FileConsistencyConfig {
    if owned {
        loaded
            .generation
            .required_owned_pre_output_forecast()
            .unwrap()
            .consistency()
    } else {
        loaded.generation.required_pre_output_forecast().unwrap()
    }
}

#[test]
fn explicit_terminal_policy_pins_raw_and_owned_sources_without_changing_legacy_null_bytes() {
    for owned in [false, true] {
        let root = Root::new();
        let config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        let file = install(&root, &recipe_path, owned, 60_000);
        let original = fs::read_to_string(&file).unwrap();
        let legacy = recipe::load(&recipe_path, &config, false).unwrap();
        assert!(consistency(&legacy, owned).terminal_stop_policy().is_none());

        let version_two = original.replacen(
            r#""schema":"fa.learned-forecast/1""#,
            r#""schema":"fa.learned-forecast/2","reset":"disabled""#,
            1,
        );
        fs::write(&file, version_two).unwrap();
        assert_eq!(
            recipe::load(&recipe_path, &config, false)
                .unwrap()
                .generation,
            legacy.generation
        );
        fs::write(&file, version_three(&original, "disabled", "null")).unwrap();
        assert_eq!(
            recipe::load(&recipe_path, &config, false)
                .unwrap()
                .generation,
            legacy.generation
        );

        fs::write(&file, version_three(&original, "disabled", POLICY)).unwrap();
        let selected = recipe::load(&recipe_path, &config, false).unwrap();
        let policy = ConsistencyStopPolicy::new(91, 7, 9001).unwrap();
        let expected = consistency(&legacy, owned)
            .clone()
            .with_terminal_stop(policy)
            .unwrap();
        assert_eq!(consistency(&selected, owned), &expected);
        assert_eq!(
            consistency(&selected, owned).terminal_stop_policy(),
            Some(policy)
        );
        assert_ne!(selected.generation, legacy.generation);
        assert!(
            selected
                .generation
                .requires_forecast_text_stream_continuation()
        );
        assert!(!config.store.exists());
    }
}

#[test]
fn explicit_terminal_policy_preserves_the_original_owned_prompt_reset_recipe() {
    let root = Root::new();
    let config = configured(&root);
    let recipe_path = fixture::write(&root, b"allow");
    let file = install(&root, &recipe_path, true, 60_000);
    let original = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        original.replacen(
            r#""schema":"fa.learned-forecast/1""#,
            r#""schema":"fa.learned-forecast/2","reset":"owned_prompt_audit""#,
            1,
        ),
    )
    .unwrap();
    let legacy = recipe::load(&recipe_path, &config, false).unwrap();
    fs::write(
        &file,
        version_three(&original, "owned_prompt_audit", "null"),
    )
    .unwrap();
    assert_eq!(
        recipe::load(&recipe_path, &config, false)
            .unwrap()
            .generation,
        legacy.generation
    );
    fs::write(
        &file,
        version_three(&original, "owned_prompt_audit", POLICY),
    )
    .unwrap();
    let selected = recipe::load(&recipe_path, &config, false).unwrap();
    assert_eq!(
        consistency(&selected, true),
        &consistency(&legacy, true)
            .clone()
            .with_terminal_stop(ConsistencyStopPolicy::new(91, 7, 9001).unwrap())
            .unwrap()
    );
    assert!(!config.store.exists());
}

#[test]
fn terminal_profile_is_closed_and_required_before_later_model_intake() {
    for owned in [false, true] {
        let root = Root::new();
        let config = configured(&root);
        let recipe_path = fixture::write(&root, b"allow");
        let file = install(&root, &recipe_path, owned, 60_000);
        let original = fs::read_to_string(&file).unwrap();
        let valid = version_three(&original, "disabled", POLICY);
        fs::write(&file, &valid).unwrap();
        recipe::load(&recipe_path, &config, false).unwrap();
        let weights = root.0.join("weights.safetensors");
        let saved_weights = fs::read(&weights).unwrap();
        fs::remove_file(&weights).unwrap();

        let mut invalid = vec![
            valid.replace(
                r#""terminal_stop":{"id":91,"generation":7,"operation":9001},"#,
                "",
            ),
            valid.replace(r#""reset":"disabled","#, ""),
            valid.replace("fa.learned-forecast/3", "fa.learned-forecast/1"),
            valid.replace("fa.learned-forecast/3", "fa.learned-forecast/2"),
            valid.replace(
                r#""terminal_stop":"#,
                r#""terminal_stop":null,"terminal_stop":"#,
            ),
        ];
        for policy in [
            "{}",
            "true",
            "[]",
            r#""automatic""#,
            r#"{"id":0,"generation":7,"operation":9001}"#,
            r#"{"id":91,"generation":0,"operation":9001}"#,
            r#"{"id":91,"generation":7,"operation":0}"#,
            r#"{"id":91,"generation":7}"#,
            r#"{"id":91,"generation":7,"operation":9001,"threshold":1}"#,
            r#"{"id":91,"generation":7,"operation":9001,"operation":9001}"#,
            r#"{"id":91,"generation":7,"operation":-1}"#,
            r#"{"id":91,"generation":7,"operation":1.5}"#,
            r#"{"id":91,"generation":7,"operation":18446744073709551616}"#,
        ] {
            invalid.push(version_three(&original, "disabled", policy));
        }
        for candidate in invalid {
            assert_ne!(candidate, valid);
            fs::write(&file, candidate).unwrap();
            let error = recipe::load(&recipe_path, &config, false).err().unwrap();
            assert!(
                !error.contains("No such file"),
                "terminal profile reached missing model weights: {error}"
            );
            assert!(!config.store.exists());
        }

        // Restoring only the valid declaration cannot fabricate the missing
        // model. Its independent bytes are still necessary before bootstrap.
        fs::write(&file, &valid).unwrap();
        assert!(recipe::load(&recipe_path, &config, false).is_err());
        fs::write(&weights, saved_weights).unwrap();
        recipe::load(&recipe_path, &config, false).unwrap();
        assert!(!config.store.exists());
    }
}
