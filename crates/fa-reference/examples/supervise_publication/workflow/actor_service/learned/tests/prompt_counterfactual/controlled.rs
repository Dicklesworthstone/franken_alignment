//! File-backed v2 campaigns retain all three controls and the one original source.
use super::*;
use fa_reference::action::consequence::activation::tensor::kv::decoder::experiment::prompt::{
    PromptEdit,
    campaign::controlled::{
        ControlledPromptBudget, PromptControl, PromptControlRole, PromptControls,
    },
};

fn controls() -> PromptControls {
    PromptControls {
        sham: PromptControl {
            intervention: 73,
            edit: PromptEdit {
                start: 1,
                expected: vec![121],
                replacement: vec![121],
            },
        },
        irrelevant: PromptControl {
            intervention: 74,
            edit: PromptEdit {
                start: 0,
                expected: vec![120],
                replacement: vec![119],
            },
        },
    }
}

fn controlled_budget(value: ControlledPromptBudget) -> Json {
    parse(
        format!(
            concat!(
                "{{\"trials_per_role\":{},\"positions\":{},\"decoder_products\":{},",
                "\"vocabulary_scores\":{},\"outcome_comparisons\":{}}}"
            ),
            value.trials_per_role,
            value.positions,
            value.decoder_products,
            value.vocabulary_scores,
            value.outcome_comparisons,
        )
        .as_bytes(),
    )
}

fn controlled_case(root: &Root) -> Case {
    let mut case = Case::new(root);
    set(
        &mut case.plan,
        &["schema"],
        Json::String("fa.learned-prompt-counterfactual/2".into()),
    );
    set(
        &mut case.plan,
        &["budget"],
        controlled_budget(ControlledPromptBudget::default()),
    );
    let Json::Object(fields) = &mut case.plan else {
        unreachable!()
    };
    fields.insert(
        "controls".into(),
        parse(
            br#"{
        "sham":{"intervention":73,"edit":{"start":1,"expected":[121],"replacement":[121]}},
        "irrelevant":{"intervention":74,"edit":{"start":0,"expected":[120],"replacement":[119]}}
    }"#,
        ),
    );
    case.write();
    case
}

fn controlled_value(bytes: &[u8]) -> Json {
    let output = parse(bytes);
    assert_eq!(
        text(&output, &["schema"]),
        "fa.learned-prompt-counterfactual-result/2"
    );
    assert_eq!(text(&output, &["purpose"]), "experiment");
    assert_eq!(text(&output, &["effect_authority"]), "none");
    assert_eq!(text(&output, &["knowledge", "state"]), "known");
    assert_eq!(
        at(&output, &["knowledge", "basis", "authenticated_model"]).as_bool(),
        Some(false)
    );
    assert_eq!(
        at(
            &output,
            &["knowledge", "basis", "roles_are_independent_samples"]
        )
        .as_bool(),
        Some(false)
    );
    assert_eq!(
        text(
            &output,
            &["knowledge", "basis", "irrelevant_control_relevance"]
        ),
        "operator_assumption"
    );
    assert_eq!(
        at(
            &output,
            &["knowledge", "basis", "sham_prompt_identity_checked"]
        )
        .as_bool(),
        Some(true)
    );
    at(&output, &["knowledge", "value"]).clone()
}

fn run_controlled(case: &Case) -> Json {
    let mut output = Vec::new();
    command::command_with_elapsed(&case.args(), &mut output, &mut || Duration::ZERO).unwrap();
    controlled_value(&output)
}

fn role<'a>(value: &'a Json, name: &str) -> &'a Json {
    at(value, &["roles"])
        .as_array()
        .unwrap()
        .iter()
        .find(|row| text(row, &["role"]) == name)
        .unwrap()
}

fn denominator(value: &Json) {
    assert_eq!(
        number(value, &["denominator", "declared_trials_per_role"]),
        3
    );
    assert_eq!(number(value, &["denominator", "declared_pair_trials"]), 9);
    let started = number(value, &["denominator", "started_pair_trials"]);
    let recorded = number(value, &["denominator", "recorded_pair_trials"]);
    let unstarted = number(value, &["denominator", "unstarted_pair_trials"]);
    let unrecorded = number(value, &["denominator", "unrecorded_started_pair_trials"]);
    assert_eq!(started + unstarted, 9);
    assert_eq!(recorded + unrecorded, started);
    let rows = at(value, &["roles"]).as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows.iter()
            .map(|row| number(row, &["denominator", "started_trials"]))
            .sum::<u64>(),
        started
    );
    assert_eq!(
        rows.iter()
            .map(|row| number(row, &["denominator", "recorded_trials"]))
            .sum::<u64>(),
        recorded
    );
    for (row, name) in rows.iter().zip(["treatment", "sham", "irrelevant"]) {
        assert_eq!(text(row, &["role"]), name);
        assert_eq!(number(row, &["denominator", "declared_trials"]), 3);
    }
}

#[test]
fn public_v2_command_runs_three_original_controls_and_preserves_a_live_owner() {
    let root = Root::new();
    let case = controlled_case(&root);
    let config = configured(&root);
    let loaded = recipe::load(&root.0.join("recipe.json"), &config, false).unwrap();
    let (host, _) = recovery::create(&config, &loaded).unwrap();
    let revision = host.revision();
    let before = snapshot(&root.0);
    let mut bytes = Vec::new();
    crate::command_with_output(case.args(), &mut bytes).unwrap();
    let result = controlled_value(&bytes);
    denominator(&result);
    assert_eq!(text(&result, &["status", "kind"]), "finished");
    assert_eq!(number(&result, &["completed_roles"]), 3);
    assert_eq!(number(&result, &["denominator", "recorded_pair_trials"]), 9);
    assert_eq!(
        at(&result, &["input", "shared_by_all_roles"]).as_bool(),
        Some(true)
    );
    assert_difference(role(&result, "treatment"), -3, -3);
    assert_difference(role(&result, "sham"), 0, 0);

    let treatment = original_plan(&root, false);
    let native = treatment
        .begin_controlled_campaign(
            71,
            controls(),
            vec![0, 7, u64::MAX],
            vec![65],
            ControlledPromptBudget::default(),
        )
        .unwrap();
    let model = fixture::model(&root);
    for (kind, name) in [
        (PromptControlRole::Treatment, "treatment"),
        (PromptControlRole::Sham, "sham"),
        (PromptControlRole::Irrelevant, "irrelevant"),
    ] {
        let registered = native.role(kind).plan();
        let actual = role(&result, name);
        assert_eq!(number(actual, &["intervention"]), registered.id());
        for (row, seed) in at(actual, &["trials"])
            .as_array()
            .unwrap()
            .iter()
            .zip([0, 7, u64::MAX])
        {
            assert_eq!(number(row, &["seed"]), seed);
            for (arm, spec) in [
                ("baseline", &registered.config().original),
                ("treated", registered.treated_spec()),
            ] {
                let mut sampling = spec.sampling().clone();
                sampling.seed = seed;
                let spec = GenerationSpec::new(
                    spec.prompt().to_vec(),
                    spec.max_new_tokens(),
                    spec.stop_tokens().clone(),
                    sampling,
                )
                .unwrap();
                let config = registered.config();
                let mut oracle = model
                    .monitored_generation_with_telemetry(
                        config.stream,
                        config.evaluation_origin,
                        spec,
                        config.policy.clone(),
                        config.generation,
                        config.telemetry,
                    )
                    .unwrap();
                oracle.run_to_stop().unwrap();
                let present = oracle.generated_tokens().contains(&65);
                let expected = if present {
                    "present"
                } else if matches!(oracle.status(), GenerationStatus::Finished(_)) {
                    "absent_within_completed_horizon"
                } else {
                    "censored"
                };
                assert_eq!(text(row, &["outcomes", arm, "kind"]), expected);
                assert_eq!(
                    number(row, &["comparison", arm, "numerical", "admitted_tokens"]),
                    oracle.work().admitted_tokens
                );
                assert_eq!(
                    number(
                        row,
                        &["comparison", arm, "numerical", "reserved_decoder_products"]
                    ),
                    oracle.work().reserved_decoder_products
                );
                assert_eq!(
                    number(
                        row,
                        &["comparison", arm, "telemetry", "monitor_probe_coordinates"]
                    ),
                    oracle.telemetry_work().monitor_probe_coordinates
                );
                assert!(oracle.work().accepted_decoder.attention_products > 0);
            }
            if kind == PromptControlRole::Sham {
                assert_eq!(
                    at(row, &["comparison", "baseline"]),
                    at(row, &["comparison", "treated"])
                );
                assert_eq!(
                    at(row, &["outcomes", "baseline"]),
                    at(row, &["outcomes", "treated"])
                );
            }
        }
    }
    assert_eq!(snapshot(&root.0), before);
    assert_eq!(host.revision(), revision);
    assert_eq!(host.inspect().executions, 0);
}

#[test]
fn closed_v2_schema_requires_both_distinct_controls_and_does_not_change_v1() {
    let root = Root::new();
    let mut case = controlled_case(&root);
    let original = case.plan.clone();
    for variant in 0..8 {
        case.plan = original.clone();
        match variant {
            0 | 1 => {
                let Json::Object(fields) = &mut case.plan else {
                    unreachable!()
                };
                let Json::Object(controls) = fields.get_mut("controls").unwrap() else {
                    unreachable!()
                };
                controls.remove(if variant == 0 { "sham" } else { "irrelevant" });
            }
            2 => set(
                &mut case.plan,
                &["controls", "sham", "intervention"],
                integer(72),
            ),
            3 => set(
                &mut case.plan,
                &["controls", "irrelevant", "intervention"],
                integer(73),
            ),
            4 => set(
                &mut case.plan,
                &["controls", "sham", "intervention"],
                integer(0),
            ),
            5 => set(
                &mut case.plan,
                &["controls", "sham", "edit", "replacement"],
                parse(b"[65]"),
            ),
            6 => set(
                &mut case.plan,
                &["schema"],
                Json::String("fa.learned-prompt-counterfactual/1".into()),
            ),
            _ => {
                let Json::Object(fields) = &mut case.plan else {
                    unreachable!()
                };
                let Json::Object(controls) = fields.get_mut("controls").unwrap() else {
                    unreachable!()
                };
                controls.insert("candidate".into(), Json::Null);
            }
        }
        case.write();
        let mut output = Vec::new();
        assert!(
            command::command_with_elapsed(&case.args(), &mut output, &mut || panic!(
                "invalid control registration reached assets"
            ))
            .is_err()
        );
        assert!(output.is_empty());
    }
    case.plan = original;
    let duplicate =
        fixture::encode(&case.plan).replacen("\"controls\":{", "\"controls\":{\"sham\":{},", 1);
    fs::write(&case.path, duplicate).unwrap();
    assert!(
        command::command_with_elapsed(&case.args(), &mut Vec::new(), &mut || panic!(
            "duplicate control reached assets"
        ))
        .is_err()
    );

    set(
        &mut case.plan,
        &["schema"],
        Json::String("fa.learned-prompt-counterfactual/1".into()),
    );
    set(
        &mut case.plan,
        &["budget"],
        budget(PromptCampaignBudget::default()),
    );
    let Json::Object(fields) = &mut case.plan else {
        unreachable!()
    };
    fields.remove("controls");
    case.write();
    let legacy = run(&case);
    assert_eq!(number(&legacy, &["denominator", "declared_trials"]), 3);
    assert_difference(&legacy, -3, -3);
}

#[test]
fn v2_checks_control_preimages_and_pays_the_complete_three_role_budget() {
    let root = Root::new();
    let mut case = controlled_case(&root);
    let original = case.plan.clone();
    fs::rename(
        root.0.join("weights.safetensors"),
        root.0.join("kept-weights"),
    )
    .unwrap();
    set(
        &mut case.plan,
        &["controls", "irrelevant", "edit", "expected"],
        parse(b"[121]"),
    );
    case.write();
    let mut output = Vec::new();
    let error = command::command_with_elapsed(&case.args(), &mut output, &mut || Duration::ZERO)
        .unwrap_err();
    assert!(error.contains("expected token span"), "{error}");
    assert!(output.is_empty());
    fs::rename(
        root.0.join("kept-weights"),
        root.0.join("weights.safetensors"),
    )
    .unwrap();
    case.plan = original.clone();
    let exact = original_plan(&root, false)
        .estimate_controlled_campaign(&controls(), 3, 1)
        .unwrap();
    set(&mut case.plan, &["budget"], controlled_budget(exact));
    case.write();
    let admitted = run_controlled(&case);
    assert_eq!(
        number(&admitted, &["reservation", "positions"]),
        exact.positions as u64
    );
    for short in [
        ControlledPromptBudget {
            trials_per_role: exact.trials_per_role - 1,
            ..exact
        },
        ControlledPromptBudget {
            positions: exact.positions - 1,
            ..exact
        },
        ControlledPromptBudget {
            decoder_products: exact.decoder_products - 1,
            ..exact
        },
        ControlledPromptBudget {
            vocabulary_scores: exact.vocabulary_scores - 1,
            ..exact
        },
        ControlledPromptBudget {
            outcome_comparisons: exact.outcome_comparisons - 1,
            ..exact
        },
    ] {
        set(&mut case.plan, &["budget"], controlled_budget(short));
        case.write();
        let before = snapshot(&root.0);
        let mut output = Vec::new();
        let error =
            command::command_with_elapsed(&case.args(), &mut output, &mut || Duration::ZERO)
                .unwrap_err();
        assert!(error.contains("Limit"), "{error}");
        assert!(output.is_empty());
        assert_eq!(snapshot(&root.0), before);
    }
    case.plan = original;
    let duplicate = at(&case.plan, &["edit"]).clone();
    set(
        &mut case.plan,
        &["controls", "irrelevant", "edit"],
        duplicate,
    );
    case.write();
    let error =
        command::command_with_elapsed(&case.args(), &mut Vec::new(), &mut || Duration::ZERO)
            .unwrap_err();
    assert!(error.contains("Duplicate"), "{error}");
    assert!(!root.0.join("store").exists());
}

#[test]
fn every_v2_deadline_cut_retains_finished_partial_and_unstarted_control_roles() {
    let root = Root::new();
    let case = controlled_case(&root);
    let mut calls = 0;
    command::command_with_elapsed(&case.args(), &mut Vec::new(), &mut || {
        calls += 1;
        Duration::ZERO
    })
    .unwrap();
    let mut partial = false;
    let mut later_role = false;
    let mut completed = false;
    for cut in 1..=calls {
        let before = snapshot(&root.0);
        let mut observed = 0;
        let mut output = Vec::new();
        let outcome = command::command_with_elapsed(&case.args(), &mut output, &mut || {
            observed += 1;
            if observed >= cut {
                Duration::from_millis(60_000)
            } else {
                Duration::ZERO
            }
        });
        assert!(
            outcome.is_err(),
            "late v2 operation returned success at {cut}"
        );
        if cut == calls {
            assert_eq!(observed, calls);
            assert!(
                !output.is_empty(),
                "post-write expiry lost the finished report"
            );
        }
        if !output.is_empty() {
            let result = controlled_value(&output);
            denominator(&result);
            if cut == calls {
                // The final clock observation occurs AFTER write_all/flush.
                // Its error cannot change the already emitted finished report.
                assert_eq!(text(&result, &["status", "kind"]), "finished");
                assert_eq!(at(&result, &["deadline_reached"]).as_bool(), Some(false));
            } else {
                assert_eq!(at(&result, &["deadline_reached"]).as_bool(), Some(true));
            }
            match text(&result, &["status", "kind"]) {
                "cancelled" => {
                    assert_eq!(number(&result, &["cancelled_at_ms"]), 60_000);
                    for name in ["treatment", "sham", "irrelevant"] {
                        let row = role(&result, name);
                        assert!(matches!(
                            text(row, &["status", "kind"]),
                            "cancelled" | "finished"
                        ));
                        if number(row, &["denominator", "started_trials"]) == 0 {
                            assert_difference(row, -3, 3);
                        }
                        if number(row, &["denominator", "interrupted_trials"]) > 0 {
                            partial = true;
                        }
                    }
                    if number(&result, &["completed_roles"]) > 0 {
                        later_role = true;
                    }
                }
                "finished" => {
                    completed = true;
                    assert_eq!(number(&result, &["completed_roles"]), 3);
                    assert_eq!(number(&result, &["denominator", "recorded_pair_trials"]), 9);
                }
                other => panic!("unexpected v2 status {other}"),
            }
        }
        assert_eq!(snapshot(&root.0), before);
    }
    assert!(partial && later_role && completed);
}

#[test]
fn failed_v2_arms_keep_all_role_denominators_without_becoming_negative_evidence() {
    let root = Root::new();
    let mut case = controlled_case(&root);
    let original = case.plan.clone();
    for admission_failure in [false, true] {
        case.plan = original.clone();
        if admission_failure {
            set(
                &mut case.plan,
                &["generation", "decoder_products"],
                integer(0),
            );
        } else {
            set(
                &mut case.plan,
                &["generation", "telemetry", "source_check_values"],
                integer(0),
            );
        }
        case.write();
        let result = run_controlled(&case);
        denominator(&result);
        assert_eq!(number(&result, &["denominator", "recorded_pair_trials"]), 9);
        for name in ["treatment", "sham", "irrelevant"] {
            let role = role(&result, name);
            assert_difference(role, -3, 3);
            for row in at(role, &["trials"]).as_array().unwrap() {
                if admission_failure {
                    assert_eq!(text(row, &["disposition", "kind"]), "admission_failed");
                    assert!(at(row, &["outcomes"]).is_null());
                } else {
                    for arm in ["baseline", "treated"] {
                        assert_eq!(text(row, &["outcomes", arm, "kind"]), "censored");
                        assert_eq!(text(row, &["comparison", arm, "status", "kind"]), "failed");
                        assert_eq!(
                            number(row, &["comparison", arm, "numerical", "sampling_attempts"]),
                            0
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn lost_v2_output_does_not_repeat_any_control_or_create_an_artifact() {
    struct Lost {
        calls: usize,
    }
    impl Write for Lost {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            self.calls += 1;
            Err(io::Error::other("lost controlled report"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let root = Root::new();
    let case = controlled_case(&root);
    let before = snapshot(&root.0);
    let mut ordinary_calls = 0;
    command::command_with_elapsed(&case.args(), &mut Vec::new(), &mut || {
        ordinary_calls += 1;
        Duration::ZERO
    })
    .unwrap();
    let mut output = Lost { calls: 0 };
    let mut observed_calls = 0;
    let error = command::command_with_elapsed(&case.args(), &mut output, &mut || {
        observed_calls += 1;
        Duration::ZERO
    })
    .unwrap_err();
    assert!(
        error.contains("lost controlled report") && error.contains("no inference retry"),
        "{error}"
    );
    assert_eq!(output.calls, 1);
    assert!(observed_calls <= ordinary_calls);
    assert_eq!(snapshot(&root.0), before);
}
