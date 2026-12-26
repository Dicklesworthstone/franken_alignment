//! Reset selection retains its original checkpoint and independent custody
//! before any manifest, numerical asset, clock or live owner is acquired.
use super::super::{anchors, andon};
use super::*;
use crate::workflow::actor_service::{learned::anchors as archive, operator::Settings};

const CHECKPOINT: u64 = 300;

fn arguments() -> Vec<String> {
    [
        "serve-native-generated",
        "missing-config",
        "missing-sequence",
        "missing-reviewer",
        "--after-stream-reset",
        "300",
        "--operator-profile",
        "operator",
        "--tower-generation",
        "41",
        "--history-anchor",
        "original-input",
        "--retain-history-anchor",
        "new-output",
    ]
    .map(str::to_owned)
    .to_vec()
}

fn remove_pair(args: &mut Vec<String>, flag: &str) {
    let index = args.iter().position(|arg| arg == flag).unwrap();
    args.drain(index..index + 2);
}

fn accounting_arguments() -> Vec<String> {
    let mut args = arguments();
    args.extend(
        [
            "--andon",
            "andon",
            "--evaluator-profile",
            "evaluator",
            "--evaluation-recovery",
            "independent-floors",
        ]
        .map(str::to_owned),
    );
    args
}

fn history_options(input: &Path, output: &Path) -> anchors::Options {
    let mut args = arguments()[..4].to_vec();
    args.extend([
        "--history-anchor".to_owned(),
        input.display().to_string(),
        "--retain-history-anchor".to_owned(),
        output.display().to_string(),
    ]);
    anchors::take_options(&args).unwrap().1
}

fn reset_operator(root: &Root, actor: &Profile) -> operator::Selection {
    let scope = actor.scope;
    let identity = actor.supervisor;
    let document = format!(
        r#"{{"schema":"fa.tower-operator-service/1",
        "scope":{{"tenant":{},"principal":{},"run":{},"branch":{},"authority":{}}},
        "socket":"{}/operator.sock",
        "supervisor":{{"uid":{},"gid":{},"pid":{}}},
        "operator":{{"uid":{},"gid":{},"pid":{}}},
        "candidate_limit":4,"connection_limit":4,"exchange_limit":16,
        "runtime_ms":15000,"poll_ms":1,"inspection_queries":0,
        "explanation_queries":0,"explanation_replay_events":0,"explanation_disclosure":"none",
        "stream_reset":{{"checkpoint":{CHECKPOINT},"pause_after_sampled_draws":0,
            "queries":2,"operations":1,"max_replay_events":64,"numerical_replay_events":64,
            "max_reset_budget":{{"backend":"native_decoder","scalar_products":1}},
            "authority":"reset_original_native_stream"}}}}"#,
        scope.tenant,
        scope.principal,
        scope.run,
        scope.branch,
        scope.authority,
        root.0.display(),
        identity.uid(),
        identity.gid(),
        identity.pid().unwrap(),
        identity.uid(),
        identity.gid(),
        identity.pid().unwrap(),
    );
    operator::Selection::new_stream_reset(Settings::decode(document.as_bytes()).unwrap(), 41)
        .unwrap()
}

#[test]
fn resident_reset_owns_its_checkpoint_without_inventing_a_message_predecessor() {
    let base = arguments();
    for checkpoint in [1, CHECKPOINT, u64::MAX] {
        for checked in [false, true] {
            let mut args = base.clone();
            args[5] = checkpoint.to_string();
            if checked {
                args.extend(["--publication-profile", "witness"].map(str::to_owned));
            }
            for last in [false, true] {
                let mut selected = args.clone();
                if last {
                    let pair = selected.drain(4..6).collect::<Vec<_>>();
                    selected.extend(pair);
                }
                let (remaining, reset) = take_stream_reset(&selected, None).unwrap();
                assert_eq!(reset, Some(checkpoint));
                assert_eq!(remaining.len() + 2, selected.len());
                assert!(
                    !remaining.iter().any(|arg| matches!(
                        arg.as_str(),
                        "--after-stream-reset" | "--after-message"
                    ))
                );
                let (remaining, accounting) =
                    andon::take_options_with_reset(&remaining, None, reset).unwrap();
                assert!(accounting.is_none());
                let (remaining, history) = anchors::take_options(&remaining).unwrap();
                history
                    .check_selected_mode(Mode::AfterStreamReset(checkpoint))
                    .unwrap();
                let (remaining, operator) = take_operator(&remaining, None).unwrap();
                assert_eq!(operator, Some((PathBuf::from("operator"), 41)));
                assert_eq!(
                    options(&remaining, None).unwrap(),
                    (checked.then(|| PathBuf::from("witness")), None)
                );
                let missing = Config::read(Path::new("missing-config")).err().unwrap();
                assert_eq!(
                    command_with_clock(
                        &selected,
                        None,
                        || panic!("missing reset configuration acquired time"),
                        &mut Vec::new()
                    ),
                    Err(missing)
                );
            }
        }
    }
    let unselected = base[..4].to_vec();
    assert_eq!(
        take_stream_reset(&unselected, None).unwrap(),
        (unselected, None)
    );
}

#[test]
fn resident_reset_refuses_incomplete_or_mixed_modes_before_input_reads() {
    let base = arguments();
    let mut refused = Vec::new();
    for flag in [
        "--operator-profile",
        "--tower-generation",
        "--history-anchor",
        "--retain-history-anchor",
    ] {
        let mut args = base.clone();
        remove_pair(&mut args, flag);
        refused.push(args);
    }
    for value in [
        "0",
        "00",
        "01",
        "+1",
        "-1",
        "1.0",
        " 1",
        "1 ",
        "",
        "18446744073709551616",
    ] {
        let mut args = base.clone();
        args[5] = value.into();
        refused.push(args);
    }
    for extra in [
        vec!["--after-stream-reset", "301"],
        vec!["--after-message", "91"],
        vec!["--continue-generation"],
        vec!["--topology-profile", "topology"],
        vec!["--governor-profile", "governor"],
        vec!["--recovery-requirements", "policy-floors"],
        vec![
            "--governor-profile",
            "governor",
            "--recovery-requirements",
            "policy-floors",
        ],
        vec![
            "--capture-stream-checkpoint",
            "301",
            "--checkpoint-replay-events",
            "64",
        ],
        vec!["--evaluate-only"],
        vec!["--precheck-profile", "precheck"],
        vec!["--history-anchor", "replacement"],
        vec!["--operator-profile", "replacement"],
        vec!["unselected-value"],
    ] {
        let mut args = base.clone();
        args.extend(extra.into_iter().map(str::to_owned));
        refused.push(args);
    }
    let mut missing = base.clone();
    missing.remove(5);
    refused.push(missing);
    let mut wrong_command = base.clone();
    wrong_command[0] = "serve-open".into();
    refused.push(wrong_command);
    for args in refused {
        let mut output = Vec::new();
        assert_eq!(
            command_with_clock(
                &args,
                None,
                || panic!("invalid reset grammar acquired time"),
                &mut output
            ),
            Err(USAGE.to_owned()),
            "accepted {args:?}"
        );
        assert!(output.is_empty());
    }
    assert_eq!(
        command_with_clock(
            &base,
            Some(Path::new("activation")),
            || panic!("unsupported reset activation acquired time"),
            &mut Vec::new()
        ),
        Err(USAGE.to_owned())
    );
}

#[test]
fn resident_evaluated_reset_keeps_complete_original_recovery_contract_after_option_removal() {
    for checked in [false, true] {
        let mut args = accounting_arguments();
        if checked {
            args.extend(["--publication-profile", "witness"].map(str::to_owned));
        }
        let (remaining, reset) = take_stream_reset(&args, None).unwrap();
        let (remaining, paths) = andon::take_options_with_reset(&remaining, None, reset).unwrap();
        let paths = paths.unwrap();
        assert_eq!(paths.mode, Mode::AfterStreamReset(CHECKPOINT));
        assert!(paths.mode.is_recovery());
        assert_eq!(paths.mode.after(), None);
        assert_eq!(paths.settings, Path::new("andon"));
        assert_eq!(paths.evaluator, Path::new("evaluator"));
        assert_eq!(paths.recovery, Some(PathBuf::from("independent-floors")));
        let (remaining, history) = anchors::take_options(&remaining).unwrap();
        history.check_selected_mode(paths.mode).unwrap();
        let (remaining, _) = take_operator(&remaining, None).unwrap();
        assert_eq!(options(&remaining, None).unwrap().1, None);
        let missing = Config::read(Path::new("missing-config")).err().unwrap();
        assert_eq!(
            command_with_clock(
                &args,
                None,
                || panic!("missing evaluated reset configuration acquired time"),
                &mut Vec::new()
            ),
            Err(missing)
        );
    }
    for flag in ["--andon", "--evaluator-profile", "--evaluation-recovery"] {
        let mut args = accounting_arguments();
        remove_pair(&mut args, flag);
        assert_eq!(
            command_with_clock(
                &args,
                None,
                || panic!("incomplete reset accounting acquired time"),
                &mut Vec::new()
            ),
            Err(andon::INVALID.to_owned()),
            "discarded {flag}"
        );
    }
    let (remaining, _) = take_stream_reset(&accounting_arguments(), None).unwrap();
    for extra in [
        vec!["--after-message", "91"],
        vec!["--continue-generation"],
        vec![
            "--governor-profile",
            "governor",
            "--recovery-requirements",
            "policy-floors",
        ],
    ] {
        let mut mixed = remaining.clone();
        mixed.extend(extra.into_iter().map(str::to_owned));
        assert!(andon::take_options_with_reset(&mixed, None, Some(CHECKPOINT)).is_err());
    }
    assert!(andon::take_options_with_reset(&remaining, None, Some(0)).is_err());
}

#[test]
fn resident_reset_manifest_requires_a_first_new_message_and_a_nonzero_checkpoint() {
    let base = Path::new("/operator/native");
    for entries in [
        vec![entry("recipe.json", "actor.json", "message")],
        vec![
            entry("recipe.json", "actor-1.json", "message"),
            entry("recipe.json", "actor-2.json", "finish"),
        ],
    ] {
        let manifest = document(&entries);
        assert_eq!(
            decode_mode(
                manifest.as_bytes(),
                base,
                Mode::AfterStreamReset(CHECKPOINT)
            )
            .unwrap()
            .len(),
            entries.len()
        );
        assert!(decode_mode(manifest.as_bytes(), base, Mode::AfterStreamReset(0)).is_err());
    }
    for entries in [
        vec![],
        vec![entry("recipe.json", "actor.json", "finish")],
        vec![
            entry("recipe.json", "actor-1.json", "finish"),
            entry("recipe.json", "actor-2.json", "message"),
        ],
        vec![entry("recipe.json", "actor.json", "message"); MAX_ENTRIES + 1],
    ] {
        assert!(
            decode_mode(
                document(&entries).as_bytes(),
                base,
                Mode::AfterStreamReset(CHECKPOINT)
            )
            .is_err()
        );
    }
    let root = Root::new();
    let (config, peers, mut entries) = selected(&root);
    entries.truncate(1);
    validate_mode(
        &config,
        &entries,
        &peers,
        Mode::AfterStreamReset(CHECKPOINT),
    )
    .unwrap();
    entries[0].release = Release::Finish;
    assert!(
        validate_mode(
            &config,
            &entries,
            &peers,
            Mode::AfterStreamReset(CHECKPOINT)
        )
        .is_err()
    );
    assert!(!config.store.exists());
    assert!(!entries[0].actor.socket.exists());
}

#[test]
fn resident_reset_loader_keeps_single_message_recovery_and_frozen_independent_history() {
    let root = Root::new();
    let (config, peers, entries) = selected(&root);
    let original = &entries[0].inputs;
    let selected =
        crate::workflow::actor_service::native::bootstrap::selection(&config, original, None)
            .unwrap();
    let (host, human) = crate::workflow::actor_service::native::bootstrap::prepare(
        &config, original, selected, false,
    )
    .unwrap();
    let input = root.0.join("original.anchor");
    archive::export_acknowledged(&host.history_anchor().unwrap(), &input).unwrap();
    let canonical = std::fs::read(config.store.join("delivery.bin")).unwrap();
    drop(human);
    drop(host);
    let output = root.0.join("reset.anchor");
    save_actor(&root.0.join("actor.json"), &entries[0].actor);
    let manifest = root.0.join("sequence.json");
    std::fs::write(
        &manifest,
        document(&[entry("recipe.json", "actor.json", "message")]),
    )
    .unwrap();
    let selected = reset_operator(&root, &entries[0].actor);
    let (loaded, history) = load_with_complete_services(
        &manifest,
        &config,
        &peers,
        Mode::AfterStreamReset(CHECKPOINT),
        Some(&selected),
        None,
        Some(history_options(&input, &output)),
        None,
        None,
        None,
        &[],
    )
    .unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].inputs.decoder, original.decoder);
    assert_eq!(
        loaded[0].inputs.tokenizer.to_bytes().unwrap(),
        original.tokenizer.to_bytes().unwrap()
    );
    assert_eq!(loaded[0].inputs.generation, original.generation);
    assert!(matches!(loaded[0].release, Release::Message));
    let history = history.unwrap();
    assert!(history.input().is_some());
    assert_eq!(history.output_path(), Some(output.as_path()));
    assert!(!output.exists());
    assert_eq!(
        std::fs::read(config.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert!(!selected.settings.socket.exists());
    assert!(!loaded[0].actor.socket.exists());
}

#[test]
fn resident_reset_loader_refuses_wrong_grants_and_first_finish_before_manifest_dependencies() {
    let root = Root::new();
    let (config, peers, entries) = selected(&root);
    let selected = reset_operator(&root, &entries[0].actor);
    let ordinary = operator_tests::operator_selection(&root, &entries[0].actor);
    let missing = root.0.join("missing-manifest.json");
    let history = || history_options(&root.0.join("original.anchor"), &root.0.join("next.anchor"));
    for (mode, operator) in [
        (Mode::AfterStreamReset(CHECKPOINT), None),
        (Mode::AfterStreamReset(CHECKPOINT), Some(&ordinary)),
        (Mode::AfterStreamReset(CHECKPOINT + 1), Some(&selected)),
        (Mode::Create, Some(&selected)),
        (Mode::AfterMessage(91), Some(&selected)),
        (Mode::ContinueGeneration, Some(&selected)),
    ] {
        let error = load_with_complete_services(
            &missing,
            &config,
            &peers,
            mode,
            operator,
            None,
            Some(history()),
            None,
            None,
            None,
            &[],
        )
        .err()
        .unwrap();
        assert!(
            error.contains("stream-reset")
                || error.contains("reset continuation")
                || error.contains("original checkpoint"),
            "{error}"
        );
    }
    for (options, credibility, requirements) in [
        (None, None, None),
        (Some(anchors::Options::default()), None, None),
        (Some(history()), Some(Path::new("activation")), None),
        (Some(history()), None, Some(Path::new("policy-recovery"))),
    ] {
        assert_eq!(
            load_with_complete_services(
                &missing,
                &config,
                &peers,
                Mode::AfterStreamReset(CHECKPOINT),
                Some(&selected),
                credibility,
                options,
                None,
                requirements,
                None,
                &[]
            )
            .err()
            .unwrap(),
            USAGE
        );
    }
    let manifest = root.0.join("first-finish.json");
    std::fs::write(
        &manifest,
        document(&[entry("missing-recipe.json", "missing-actor.json", "finish")]),
    )
    .unwrap();
    let error = load_with_complete_services(
        &manifest,
        &config,
        &peers,
        Mode::AfterStreamReset(CHECKPOINT),
        Some(&selected),
        None,
        Some(history()),
        None,
        None,
        None,
        &[],
    )
    .err()
    .unwrap();
    assert!(
        error.contains("Messages followed by an optional final Finish"),
        "{error}"
    );
    assert!(!config.store.exists());
    assert!(!selected.settings.socket.exists());
    assert!(!entries[0].actor.socket.exists());
}
