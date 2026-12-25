//! Closed CLI/profile selection pairs permitted native use with nearby refusals.
//! Parsing cannot open an owner, grant custody, execute replay or publish text.
use super::*;
use crate::workflow::actor_service::operator::Settings;
use fa_reference::action::consequence::activation::tensor::kv::decoder::{
    DecoderBudget, MAX_DECODER_PRODUCTS,
};
use fa_reference::action::consequence::delivery::persistent::requests::actor::FileStreamResetBudget;

fn args(mode: &str) -> Vec<String> {
    let mut values = vec![mode, "config", "actor", "reviewer"];
    if mode.ends_with("-checked") {
        values.push("witness");
    }
    values.extend(["--native-text", "recipe"]);
    values.into_iter().map(str::to_owned).collect()
}

fn append(values: &mut Vec<String>, selection: &[&str]) {
    values.extend(selection.iter().map(|value| (*value).to_owned()));
}

fn reset_args() -> Vec<String> {
    let mut values = args("serve-open");
    append(
        &mut values,
        &[
            "--operator-profile",
            "operator",
            "--tower-generation",
            "41",
            "--after-stream-reset",
            "1",
        ],
    );
    values
}

fn native_grant() -> String {
    format!(
        r#"{{"checkpoint":1,"pause_after_sampled_draws":4,"queries":8,
        "operations":1,"max_replay_events":64,"numerical_replay_events":64,
        "authority":"reset_original_native_stream",
        "max_reset_budget":{{"backend":"native_decoder","scalar_products":{MAX_DECODER_PRODUCTS}}}}}"#
    )
}

fn learned_grant() -> &'static str {
    r#"{"checkpoint":1,"pause_after_sampled_draws":4,"queries":8,
        "operations":1,"max_replay_events":64,"numerical_replay_events":128,
        "authority":"reset_original_learned_stream",
        "max_reset_budget":{"cache_values":1,"audit":{"preparation":{
            "compression":{"source_values":1,"encoded_bytes":1,"work_units":1},
            "source_check":{"source_values":1,"encoded_bytes":1,"reconstruction_products":1}},
            "monitoring":{"encoded_bytes":1,"probe_coordinates":1,
                "reconstruction_products":1,"materialized_values":1,"refinements":1}}}}"#
}

fn settings(grant: &str) -> Result<Settings, String> {
    Settings::decode(
        format!(
            r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":1,"principal":2,"run":3,"branch":4,"authority":5}},
        "socket":"/tmp/native-reset-admission/operator.sock",
        "supervisor":{{"uid":1000,"gid":1000,"pid":41}},
        "operator":{{"uid":1000,"gid":1000,"pid":42}},
        "candidate_limit":4,"connection_limit":4,"exchange_limit":32,
        "runtime_ms":1000,"poll_ms":1,"inspection_queries":1,
        "explanation_queries":0,"explanation_replay_events":0,
        "explanation_disclosure":"none","stream_reset":{grant}}}"#
        )
        .as_bytes(),
    )
}

#[test]
fn native_capture_pairs_and_reset_selection_preserve_the_remaining_command() {
    for mode in [
        "serve-create",
        "serve-open",
        "serve-create-checked",
        "serve-open-checked",
    ] {
        let original = args(mode);
        let (remaining, selected) = take_options(&original).unwrap();
        assert_eq!(remaining, original);
        assert!(selected.after_reset.is_none() && selected.capture.is_none());
        let mut command = original.clone();
        append(
            &mut command,
            &[
                "--capture-stream-checkpoint",
                "2",
                "--checkpoint-replay-events",
                "64",
            ],
        );
        let (remaining, selected) = take_options(&command).unwrap();
        assert_eq!(remaining, original);
        let capture = selected.capture.unwrap();
        assert_eq!(capture.checkpoint, 2);
        assert_eq!(capture.max_replay_events, 64);
        assert!(selected.after_reset.is_none());
    }
    let mut command = reset_args();
    append(
        &mut command,
        &[
            "--capture-stream-checkpoint",
            "2",
            "--checkpoint-replay-events",
            "64",
        ],
    );
    let (remaining, selected) = take_options(&command).unwrap();
    let mut expected = args("serve-open");
    append(
        &mut expected,
        &["--operator-profile", "operator", "--tower-generation", "41"],
    );
    assert_eq!(remaining, expected);
    assert_eq!(selected.after_reset, Some(1));
    assert_eq!(selected.capture.unwrap().checkpoint, 2);
}

#[test]
fn native_capture_and_reset_options_refuse_unpaired_conflicting_or_unbounded_work() {
    for suffix in [
        vec!["--capture-stream-checkpoint", "1"],
        vec!["--checkpoint-replay-events", "64"],
        vec![
            "--capture-stream-checkpoint",
            "1",
            "--checkpoint-replay-events",
            "0",
        ],
        vec![
            "--capture-stream-checkpoint",
            "01",
            "--checkpoint-replay-events",
            "64",
        ],
        vec![
            "--capture-stream-checkpoint",
            "1",
            "--checkpoint-replay-events",
            "4097",
        ],
        vec![
            "--capture-stream-checkpoint",
            "1",
            "--checkpoint-replay-events",
            "64",
            "--capture-stream-checkpoint",
            "2",
        ],
        vec![
            "--capture-stream-checkpoint",
            "1",
            "--checkpoint-replay-events",
            "64",
            "--finish-after-message",
            "91",
        ],
        vec![
            "--capture-stream-checkpoint",
            "1",
            "--checkpoint-replay-events",
            "64",
            "--evaluate-only",
        ],
    ] {
        let mut command = args("serve-open");
        append(&mut command, &suffix);
        assert!(take_options(&command).is_err(), "{command:?}");
    }
    for suffix in [
        vec!["--after-message", "91"],
        vec!["--after-stream-reset", "2"],
        vec![
            "--capture-stream-checkpoint",
            "1",
            "--checkpoint-replay-events",
            "64",
        ],
    ] {
        let mut command = reset_args();
        append(&mut command, &suffix);
        assert!(take_options(&command).is_err(), "{command:?}");
    }
    for mode in ["serve-create", "serve-create-checked", "actor-submit"] {
        let mut command = reset_args();
        command[0] = mode.into();
        assert!(take_options(&command).is_err());
    }
    let mut missing_grant = args("serve-open");
    append(&mut missing_grant, &["--after-stream-reset", "1"]);
    assert!(take_options(&missing_grant).is_err());
    let mut non_native = reset_args();
    non_native.retain(|value| value != "--native-text");
    assert!(take_options(&non_native).is_err());
}

#[test]
fn native_evaluated_capture_and_reset_keep_complete_accounting_and_recovery_selection() {
    for mode in [
        "serve-create",
        "serve-create-checked",
        "serve-open",
        "serve-open-checked",
    ] {
        let open = mode.starts_with("serve-open");
        let mut command = args(mode);
        append(
            &mut command,
            &[
                "--andon",
                "andon",
                "--evaluator-profile",
                "evaluator",
                "--retain-history-anchor",
                "next-anchor",
                "--capture-stream-checkpoint",
                "2",
                "--checkpoint-replay-events",
                "64",
            ],
        );
        if open {
            append(
                &mut command,
                &[
                    "--history-anchor",
                    "original-anchor",
                    "--evaluation-recovery",
                    "independent-floors",
                    "--operator-profile",
                    "operator",
                    "--tower-generation",
                    "41",
                    "--after-stream-reset",
                    "1",
                ],
            );
        }
        let (remaining, checkpoint) = take_options(&command).unwrap();
        assert_eq!(checkpoint.after_reset, open.then_some(1));
        assert_eq!(checkpoint.capture.unwrap().checkpoint, 2);
        let (ordinary, evaluation) = super::super::evaluation::take_options(&remaining).unwrap();
        assert!(evaluation.is_some());
        assert!(ordinary.iter().any(|arg| arg == "--native-text"));
        assert!(ordinary.iter().any(|arg| arg == "--retain-history-anchor"));
        assert_eq!(ordinary.iter().any(|arg| arg == "--history-anchor"), open);
        for omitted in ["--andon", "--evaluator-profile", "--retain-history-anchor"]
            .into_iter()
            .chain(open.then_some("--evaluation-recovery"))
            .chain(open.then_some("--history-anchor"))
        {
            let mut incomplete = remaining.clone();
            let at = incomplete.iter().position(|arg| arg == omitted).unwrap();
            incomplete.drain(at..at + 2);
            assert!(
                super::super::evaluation::take_options(&incomplete).is_err(),
                "{mode} silently discarded {omitted}"
            );
        }
        append(&mut command, &["--evaluate-only"]);
        assert!(
            take_options(&command).is_err(),
            "capture/reset is not historical assessment"
        );
    }
}

#[test]
fn native_profile_funds_one_prefix_and_requires_the_explicit_original_lifecycle() {
    let native = settings(&native_grant()).unwrap();
    let grant = native.stream_reset.as_ref().unwrap();
    assert_eq!(grant.max_replay_events, 64);
    assert_eq!(grant.numerical_replay_events, 64);
    assert_eq!(
        grant.max_reset_budget,
        FileStreamResetBudget::Native(DecoderBudget {
            scalar_products: MAX_DECODER_PRODUCTS
        })
    );
    assert!(native.check_generated_stream_reset_operator().is_ok());
    assert!(native.check_generated_operator().is_err());
    assert!(native.check_learned_operator().is_err());
    assert!(operator::Selection::new(native.clone(), 41).is_err());
    assert!(operator::Selection::new_stream_reset(native.clone(), 0).is_err());
    let selection = operator::Selection::new_stream_reset(native, 41).unwrap();
    assert!(selection.is_stream_reset());
    assert!(check_selection(Some(1), None, Some(&selection), false).is_ok());
    assert!(check_selection(Some(2), None, Some(&selection), false).is_err());
    assert!(check_selection(None, None, Some(&selection), false).is_err());
    assert!(check_selection(Some(1), None, None, false).is_err());
    assert!(check_selection(Some(1), None, Some(&selection), true).is_err());
    let capture = Capture {
        checkpoint: 2,
        max_replay_events: 64,
    };
    assert!(check_selection(Some(1), Some(&capture), Some(&selection), false).is_ok());
    assert!(check_selection(None, Some(&capture), None, false).is_ok());
    assert!(check_selection(None, Some(&capture), None, true).is_err());

    // The old learned shape still funds its own two-stage protocol. Merely
    // selecting native service entry points cannot convert that authority.
    let learned = settings(learned_grant()).unwrap();
    assert_eq!(
        learned
            .stream_reset
            .as_ref()
            .unwrap()
            .numerical_replay_events,
        128
    );
    assert!(matches!(
        learned.stream_reset.as_ref().unwrap().max_reset_budget,
        FileStreamResetBudget::Learned(_)
    ));
    assert!(learned.check_learned_operator().is_ok());
    assert!(learned.check_generated_stream_reset_operator().is_err());
    assert!(operator::Selection::new_stream_reset(learned, 41).is_err());
}

#[test]
fn native_profile_rejects_cross_backend_authority_and_unfunded_or_excess_work() {
    let valid = native_grant();
    let products = format!("\"scalar_products\":{MAX_DECODER_PRODUCTS}");
    for invalid in [
        valid.replace(
            "reset_original_native_stream",
            "reset_original_learned_stream",
        ),
        valid.replace("native_decoder", "learned_decoder"),
        valid.replace("\"backend\":\"native_decoder\",", ""),
        valid.replace(
            "\"numerical_replay_events\":64",
            "\"numerical_replay_events\":63",
        ),
        valid.replace(
            "\"numerical_replay_events\":64",
            "\"numerical_replay_events\":128",
        ),
        valid.replace("\"operations\":1", "\"operations\":2"),
        valid.replace(&products, "\"scalar_products\":0"),
        valid.replace(
            &products,
            &format!("\"scalar_products\":{}", MAX_DECODER_PRODUCTS + 1),
        ),
        valid.replace(&products, &format!("{products},\"cache_values\":1")),
    ] {
        assert_ne!(
            invalid, valid,
            "causal mutation must change the selected profile"
        );
        assert!(
            settings(&invalid).is_err(),
            "unexpectedly admitted {invalid}"
        );
    }
    assert!(
        settings(&valid)
            .unwrap()
            .check_generated_stream_reset_operator()
            .is_ok()
    );
}
