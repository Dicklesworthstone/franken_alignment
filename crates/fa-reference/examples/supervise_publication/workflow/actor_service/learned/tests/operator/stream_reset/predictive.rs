//! The original owned prompt-audit recipe crosses a live reset without losing
//! its observer. Actual authenticated commands still require a fresh forecast,
//! native review and the separately authenticated human publication decision.
use super::*;
use super::super::super::{forecast, continuation as native};
use fa_reference::action::consequence::delivery::persistent::observed::decoder::learned::checkpoint::FileLearnedResetRecord;

#[path = "predictive/custody.rs"]
mod custody;
#[path = "predictive/resident.rs"]
mod resident;

fn reset_at_prompt(root: &Root, actor: &Profile) -> (PathBuf, live_operator::Selection) {
    let (path, _) = reset_selection(root, actor);
    let original = fs::read_to_string(&path).unwrap();
    assert!(original.contains("\"pause_after_sampled_draws\":1"));
    fs::write(
        &path,
        original.replacen(
            "\"pause_after_sampled_draws\":1",
            "\"pause_after_sampled_draws\":0",
            1,
        ),
    )
    .unwrap();
    let selected = live_operator::Selection::read(&path, GENERATION).unwrap();
    (path, selected)
}

fn capture_file(root: &Root, position: u64) -> PathBuf {
    let path = root.0.join("predictive-live-reset-checkpoint.json");
    fs::write(&path, format!(
        r#"{{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"1","expected_position":"{position}","expected_sampled_draws":"0"}}"#
    )).unwrap();
    path
}

fn restrict(socket: &mut UnixStream, scope: Scope, targets: Vec<ResolvedTarget>) -> u64 {
    let mut next = TowerRequest::new(
        "predictive-reset-incident-plan",
        Address::new(
            scope.tenant.to_string(),
            Noun::Run,
            scope.run.to_string(),
            Some(GENERATION),
        )
        .unwrap(),
        Verb::Next,
    );
    next.arguments = ReadArguments::NarrowingNext {
        operation: 1700,
        retained_targets: targets.clone(),
    };
    let plan = exchange(socket, &next);
    let basis = field(&plan, &["result", "value", "knowledge", "basis"]);
    assert_eq!(
        field(
            &plan,
            &["result", "value", "knowledge", "value", "can_narrow"]
        )
        .as_bool(),
        Some(true)
    );
    let mut action = TowerRequest::new("narrow-authority-1700", next.address, Verb::Narrow);
    action.idempotency_key = Some("1700".into());
    action.arguments = ReadArguments::Narrow {
        operation: 1700,
        expected: FileNarrowBasis {
            scope,
            journal_revision: number(field(basis, &["journal_revision"])),
            control_sequence: number(field(basis, &["control_sequence"])),
            authority_epoch: number(field(basis, &["authority_epoch"])),
            recorded_at: match field(basis, &["recorded_at"]) {
                Json::Null => None,
                at => Some(ElapsedTick(number(at))),
            },
        },
        retained_targets: targets,
    };
    let receipt = exchange(socket, &action);
    assert_eq!(
        field(&receipt, &["result", "value", "knowledge", "state"]).as_str(),
        Some("known")
    );
    number(field(
        &receipt,
        &["result", "value", "knowledge", "basis", "control_sequence"],
    ))
}

fn reset_peer(
    selected: live_operator::Selection,
    operator_path: PathBuf,
    action_path: PathBuf,
    targets: Vec<ResolvedTarget>,
    released: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let scope = selected.settings.scope;
        let mut socket = connect(&selected);
        wait_for_opportunity(&mut socket, scope, targets[0]);
        let first_incident = restrict(&mut socket, scope, targets.clone());
        let selection = FileStreamResetSelection::new(
            1,
            first_incident,
            ReviewBinding {
                round: RESET_OPERATION,
                reducer_generation: 1,
                evidence_root: [7; 32],
            },
            targets.clone(),
            allowance(),
        )
        .unwrap();
        let mut next = reset_next(scope, first_incident, targets[0]);
        next.arguments = ReadArguments::StreamResetNext {
            operation: RESET_OPERATION,
            selection: selection.clone(),
        };
        let plan = exchange(&mut socket, &next);
        assert_eq!(
            field(
                &plan,
                &["result", "value", "knowledge", "value", "can_reset"]
            )
            .as_bool(),
            Some(true)
        );
        let basis = field(&plan, &["result", "value", "knowledge", "basis"]);
        let expected_actor = number(field(basis, &["actor_revision"]));
        let mut action = TowerRequest::new(
            format!("reset-stream-{RESET_OPERATION}"),
            next.address,
            Verb::Reset,
        );
        action.idempotency_key = Some(RESET_OPERATION.to_string());
        action.arguments = ReadArguments::StreamReset {
            request: FileStreamResetRequest::new(
                RESET_OPERATION,
                FileStreamResetBasis {
                    scope,
                    journal_revision: number(field(basis, &["journal_revision"])),
                    control_sequence: number(field(basis, &["control_sequence"])),
                    actor_revision: expected_actor,
                    authority_epoch: number(field(basis, &["authority_epoch"])),
                    recorded_at: match field(basis, &["recorded_at"]) {
                        Json::Null => None,
                        at => Some(ElapsedTick(number(at))),
                    },
                },
                selection,
            )
            .unwrap(),
        };
        assert_eq!(
            &strict_json::parse(
                encode_request(&action).unwrap().as_bytes(),
                KNOWLEDGE_JSON_LIMITS
            )
            .unwrap(),
            field(&plan, &["result", "value", "knowledge", "value", "action"])
        );
        drop(socket);
        fs::write(&action_path, encode_request(&action).unwrap()).unwrap();
        let mut arguments = vec![
            "tower-operator-exchange".into(),
            operator_path.display().to_string(),
        ];
        arguments.extend((0..16).map(|_| action_path.display().to_string()));
        let mut output = Vec::new();
        operator_command(&arguments, &mut output).unwrap();
        let replies = output
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(|line| strict_json::parse(line, KNOWLEDGE_JSON_LIMITS).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(replies.len(), 16);
        assert_eq!(
            field(
                &replies[0],
                &["result", "value", "knowledge", "value", "phase"]
            )
            .as_str(),
            Some("pending")
        );
        let completed = replies
            .iter()
            .find(|reply| {
                field(reply, &["result", "value", "knowledge", "value", "phase"]).as_str()
                    == Some("completed")
            })
            .expect("explicit finite polling observed the original owned-audit reset");
        let control = field(
            completed,
            &[
                "result",
                "value",
                "knowledge",
                "value",
                "completion",
                "control",
            ],
        );
        assert_eq!(field(control, &["restored"]).as_bool(), Some(true));
        assert_eq!(
            number(field(control, &["actor_revision"])),
            expected_actor + 1
        );
        assert_eq!(
            number(field(
                completed,
                &[
                    "result",
                    "value",
                    "knowledge",
                    "value",
                    "after",
                    "actor_revision"
                ]
            )),
            expected_actor + 2
        );
        assert_eq!(number(field(control, &["incident_count"])), 1);
        assert_eq!(number(field(control, &["refunded_units"])), 0);
        released.store(true, Ordering::Release);
    })
}

#[test]
fn owned_prompt_reset_continues_through_original_forecast_native_review_and_both_human_outcomes() {
    for decision in [ReviewDecision::Approve, ReviewDecision::Reject] {
        let root = Root::new();
        let config = configured_reset(&root);
        let path = restart_fixture(&root);
        forecast::install_restart(&root, &path, 60_000);
        evidence(&root, &config, 1, true, false);
        let peers = fixture::peers(&root, &config);
        let profile = actor_profile(&root, &config, 1);
        let (operator_path, selected) = reset_at_prompt(&root, &profile);
        let operator_socket = selected.settings.socket.clone();
        let capture = capture_file(&root, 2);
        let history = root.0.join("predictive-reset-final.anchor");
        let mut args =
            super::super::super::mediated_topology::command_inputs(&root, &config, &path, &profile);
        args.extend([
            "--operator-profile".into(),
            operator_path.display().to_string(),
            "--tower-generation".into(),
            GENERATION.to_string(),
            "--checkpoint-before-generation".into(),
            capture.display().to_string(),
            "--retain-history-anchor".into(),
            history.display().to_string(),
        ]);
        let released = Arc::new(AtomicBool::new(false));
        let observer = reset_peer(
            selected,
            operator_path,
            root.0.join("predictive-reset-action.json"),
            vec![config.profile.delivery.target],
            Arc::clone(&released),
        );
        let mut actor_thread = None;
        let mut human_thread = None;
        let outcome = command_with_clock(&args, None, || {
            if actor_thread.is_none() && released.load(Ordering::Acquire) && profile.socket.exists()
            {
                actor_thread = Some(actor(
                    profile.clone(),
                    LearnedTextRelease::Message,
                    ElapsedTick(50_000),
                    Behavior::Observe,
                ));
            }
            if human_thread.is_none()
                && released.load(Ordering::Acquire)
                && peers.socket(1).exists()
            {
                human_thread = Some(human(peers.clone(), 1, decision));
            }
            ElapsedTick(1000)
        });
        observer.join().unwrap();
        let actor = actor_thread
            .expect("original forecast reached actor intake")
            .join()
            .unwrap();
        let packet = human_thread
            .expect("native review reached the independent human")
            .join()
            .unwrap();
        let approved = matches!(decision, ReviewDecision::Approve);
        assert_eq!(outcome.is_ok(), approved, "{outcome:?}");
        assert_eq!(
            matches!(
                actor.result,
                Ok(Knowledge::Known {
                    value: ActorOutcome::Executed,
                    ..
                })
            ),
            approved
        );
        let loaded = recipe::load(&path, &config, false).unwrap();
        let snapshot = FileOversight::read_publication_with_owned_learned_consistency(
            &config.store,
            &config.profile,
            &loaded.generation,
            loaded
                .generation
                .required_owned_pre_output_forecast()
                .unwrap(),
        )
        .unwrap();
        assert_eq!(snapshot.consistency.consistency.evidence.samples(), 1);
        assert!(!snapshot.consistency.consistency.coverage_lost);
        assert!(snapshot.consistency.consistency.pending_attempt.is_none());
        assert!(!snapshot.consistency.has_unreported_work);
        assert!(snapshot.pending_request.is_none());
        let state = snapshot.publication;
        assert_eq!(state.executions, u64::from(approved));
        assert_eq!(
            state.payload,
            if approved { b"A".to_vec() } else { Vec::new() }
        );
        assert_eq!(
            state.control.ledger.charged,
            if approved {
                packet.action().spec().units
            } else {
                0
            }
        );
        assert_eq!(state.control.ledger.reserved, 0);
        assert_eq!(packet.policy_generation(), 1);
        let result = FileOversight::read_learned_reset_result(
            &config.store,
            &config.profile,
            &loaded.generation,
            RESET_OPERATION,
        )
        .unwrap();
        let FileLearnedResetRecord::Completed {
            result: Ok(receipt),
            ..
        } = result.record()
        else {
            panic!("original reset acknowledgment missing");
        };
        assert!(receipt.control.restored);
        assert!(receipt.restored_forecast_audit.is_some());
        assert_eq!(receipt.control.incident_count, 1);
        assert!(state.stop.is_none());
        assert!(!operator_socket.exists());
        if approved {
            let mut loaded = recipe::load(&path, &config, false).unwrap();
            loaded.recovery_anchor =
                Some(super::super::super::super::anchors::load(&history).unwrap());
            let (host, _, _, _) = recovery::open_selected(&config, &loaded).unwrap();
            let numerical = host.learned_generation_inspection().unwrap().numerical;
            assert_eq!(numerical.sampled_draws, 2);
            assert_eq!(numerical.cumulative_work.sampling_attempts, 2);
            let usage = host.learned_recovery_usage().unwrap();
            assert_eq!(usage.restart_attempts, 1);
            assert_eq!(usage.reserved_cache_values, MAX_MODEL_KV_VALUES as u64);
            assert_eq!(usage.reserved_audit.monitor_encoded_bytes, 2 * 65_536);
            assert!(usage.completed_audit.monitor_encoded_bytes > 0);
            assert_eq!(
                host.action_consistency_snapshot()
                    .unwrap()
                    .evidence
                    .samples(),
                1
            );
            assert_eq!(host.current_policy().unwrap(), &loaded.expected_policy);
        }
    }
}

#[test]
fn predictive_reset_admission_requires_explicit_owned_recipe_capture_and_zero_draw_pause() {
    for failure in 0..6 {
        let root = Root::new();
        let config = configured_reset(&root);
        let path = restart_fixture(&root);
        match failure {
            0 => {
                forecast::install(&root, &path, false, 60_000);
            }
            1 => {
                forecast::install(&root, &path, true, 60_000);
            }
            _ => {
                let forecast = forecast::install_restart(&root, &path, 60_000);
                if failure == 2 {
                    let original = fs::read_to_string(&forecast).unwrap();
                    fs::write(
                        forecast,
                        original
                            .replace("\"reset\":\"owned_prompt_audit\"", "\"reset\":\"disabled\""),
                    )
                    .unwrap();
                }
            }
        }
        let mut loaded = recipe::load(&path, &config, true).unwrap();
        if failure != 5 {
            loaded.checkpoint_on_generation = Some(if failure == 4 {
                super::super::super::super::checkpoint_on_generation::Selection::decode(
                    br#"{"schema":"fa.learned-generation-checkpoint/1","checkpoint":"1","expected_position":"2","expected_sampled_draws":"1"}"#
                ).unwrap()
            } else {
                checkpoint()
            });
        }
        let peers = fixture::peers(&root, &config);
        let profile = actor_profile(&root, &config, 1);
        let (_, selected) = if failure == 3 {
            reset_selection(&root, &profile)
        } else {
            reset_at_prompt(&root, &profile)
        };
        let store = config.store.clone();
        assert!(
            run_with_actor_services(
                config,
                loaded,
                &peers,
                false,
                None,
                None,
                None,
                Some(&profile),
                None,
                Some(&selected),
                || panic!("ineligible predictive reset reached the original clock")
            )
            .is_err(),
            "case {failure}"
        );
        assert!(!store.exists());
        assert!(!selected.settings.socket.exists());
        assert!(!profile.socket.exists());
    }
}
