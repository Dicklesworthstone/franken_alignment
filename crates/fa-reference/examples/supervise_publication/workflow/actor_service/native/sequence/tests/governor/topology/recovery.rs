//! Original governed topology custody survives process loss without new work,
//! inferred guard inventories or reuse of a previous human effect key.
use super::super::super::recovery_tests::stopping_at;
use super::*;
use crate::workflow::actor_service::native::topology as native_topology;

// Reconstruct the operator's actual files, including the same synthetic helper
// executables and their post-Fence policy epoch. All releases enter the CLI
// profile and recipe loader before their independent publication exchanges.
pub(super) fn command_arguments(
    root: &Root,
    config: &Config,
    entries: &[Entry],
    mode: Mode,
    epoch: u64,
) -> Vec<String> {
    let template = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/supervised_publication.json"
    ));
    let executable = std::env::current_exe().unwrap();
    let mut supervisor = template
        .replace(
            "/operator/publication-store",
            config.store.to_str().unwrap(),
        )
        .replace(
            "/operator/evidence.json",
            config.source.path().to_str().unwrap(),
        )
        .replace("696e697469616c", "")
        .replace(r#""runtime_ms": 120000"#, r#""runtime_ms": 15000"#)
        .replace(r#""poll_ms": 10"#, r#""poll_ms": 1"#)
        .replace(
            r#""directory": "/operator/helpers""#,
            &format!(r#""directory": "{}""#, root.0.display()),
        )
        .replace(
            r#""arguments": []"#,
            r#""arguments": ["--exact","tests::synthetic_helper_process","--nocapture"]"#,
        );
    for member in ["alpha", "beta"] {
        supervisor = supervisor.replace(&format!("/operator/helpers/{member}"), executable.to_str().unwrap())
            .replacen(r#""environment": {}"#, &format!(
                r#""environment": {{"FA_EXAMPLE_HELPER_MEMBER":"{member}","FA_EXAMPLE_HELPER_POLICY_EPOCH":"{epoch}"}}"#), 1);
    }
    let path = root.0.join("supervisor.json");
    fs::write(&path, supervisor).unwrap();
    crate::config::assert_oversight_profiles_eq(
        &Config::read(&path).unwrap().profile,
        &config.profile,
    );
    let (actor, reviewer) = fixture::profile_documents(root, config);
    fs::write(root.0.join("reviewer.json"), reviewer).unwrap();
    let recipe = fs::read_to_string(root.0.join("recipe.json")).unwrap();
    let mut items = Vec::new();
    for entry in entries {
        let request = entry.actor.request;
        let actor_document = actor
            .replace(r#""request":91"#, &format!(r#""request":{request}"#))
            .replace(
                root.0.join("actor.sock").to_str().unwrap(),
                entry.actor.socket.to_str().unwrap(),
            );
        fs::write(root.0.join(format!("actor-{request}.json")), actor_document).unwrap();
        let generation = entry.inputs.generation;
        let release = if entry.release == Release::Finish {
            "finish"
        } else {
            "message"
        };
        fs::write(
            root.0.join(format!("recipe-{request}.json")),
            recipe.replace(
                r#""generation":7"#,
                &format!(r#""generation":{generation}"#),
            ),
        )
        .unwrap();
        items.push(format!(r#"{{"recipe":"recipe-{request}.json","actor_profile":"actor-{request}.json","release":"{release}"}}"#));
    }
    fs::write(
        root.0.join("sequence.json"),
        format!(
            r#"{{"schema":"fa.native-publication-sequence/1","entries":[{}]}}"#,
            items.join(",")
        ),
    )
    .unwrap();
    let cut = if mode.is_recovery() { 2 } else { 1 };
    let file = |name: &str| root.0.join(name).display().to_string();
    let mut args = vec![
        "serve-native-generated".to_owned(),
        file("supervisor.json"),
        file("sequence.json"),
        file("reviewer.json"),
        "--topology-profile".into(),
        file(&format!("topology-{cut}.json")),
        "--retain-history-anchor".into(),
        file(&format!("history-{cut}")),
        "--governor-profile".into(),
        file("governor.json"),
        "--operator-profile".into(),
        file("operator.json"),
        "--tower-generation".into(),
        GENERATION.to_string(),
    ];
    if mode.is_recovery() {
        args.extend([
            "--history-anchor".into(),
            file("history-1"),
            "--recovery-requirements".into(),
            file("native-requirements.json"),
        ]);
        match mode {
            Mode::AfterMessage(previous) => {
                args.extend(["--after-message".into(), previous.to_string()])
            }
            Mode::ContinueGeneration => args.push("--continue-generation".into()),
            Mode::Create => unreachable!(),
            Mode::AfterStreamReset(_) => {
                unreachable!("resident reset excludes topology and governance")
            }
        }
    }
    args
}

fn prefix(root: &Root) -> (Reader, PeerProfile, Vec<Entry>, Vec<ReviewPacket>) {
    let (mut config, mut entries, peers) = selected(root, true);
    config.profile.delivery.total = 4096;
    let reader = Reader::new(&config, &entries[0]);
    let finish = entries.split_off(2);
    governance(
        root,
        &config,
        &entries[0].actor,
        Mode::Create,
        std::process::id().checked_add(10_000).unwrap(),
        None,
    );
    let args = command_arguments(root, &config, &entries, Mode::Create, 0);
    let mut humans = Humans::new(&peers, &reader, [Some(ReviewDecision::Approve); 3]);
    let mut output = Output::new(&entries);
    profile::command_with_clock(
        &args,
        None,
        || {
            humans.poll();
            ElapsedTick(1000)
        },
        &mut output,
    )
    .unwrap();
    let packets = humans.join().into_iter().flatten().collect::<Vec<_>>();
    assert_eq!(packets.len(), 2);
    assert!(output.join().iter().all(executed));
    assert_eq!(reader.publication().executions, 2);
    assert_eq!(reader.publication().payload, b"AA");
    assert!(!reader.stream().confirmed.finished());
    (reader, peers, finish, packets)
}

fn reopen(root: &Root, before: &TopologyCheckpoint) -> Config {
    let mut config = fixture::configured(root);
    config.profile.delivery.total = 4096;
    config.programs = fixture::native_programs_at_epoch(root, before.minimum().authority_epoch + 3);
    config
}

#[test]
fn native_governed_topology_command_recovers_the_same_messages_and_needs_a_fresh_finish_key() {
    for approve in [true, false] {
        let root = Root::new();
        let (reader, peers, finish, original) = prefix(&root);
        let before = mediation::checkpoint(&root, 1);
        let numerical = reader.progress(8).numerical.numerical;
        let publication = reader.publication();
        let mode = Mode::AfterMessage(REQUESTS[1]);
        let config = reopen(&root, &before);
        governance(
            &root,
            &config,
            &finish[0].actor,
            mode,
            std::process::id().checked_add(10_000).unwrap(),
            Some(&before),
        );
        let args = command_arguments(
            &root,
            &config,
            &finish,
            mode,
            before.minimum().authority_epoch + 3,
        );
        let decision = if approve {
            ReviewDecision::Approve
        } else {
            ReviewDecision::Reject
        };
        let mut humans = Humans::new(&peers, &reader, [None, None, Some(decision)]);
        let mut output = Output::new(&finish);
        let profiles = output.profiles.clone();
        let mut live = false;
        let result = profile::command_with_clock(
            &args,
            None,
            || {
                if peers.socket(REQUESTS[2]).exists() {
                    assert!(root.0.join("governor.sock").exists());
                    assert!(root.0.join("operator.sock").exists());
                    live = true;
                }
                humans.poll();
                ElapsedTick(1001)
            },
            &mut output,
        );
        assert!(live, "original recovery must issue both live service roles");
        let packets = humans.join();
        let packet = packets[2]
            .as_ref()
            .expect("fresh independent finish review");
        assert!(
            original
                .iter()
                .all(|old| old.binding().session != packet.binding().session)
        );
        assert_eq!(packet.policy_generation(), 1);
        assert_eq!(
            packet.action().spec().policy_epoch,
            before.minimum().authority_epoch + 3
        );
        let replies = output.join();
        assert_eq!(replies.len(), 1);
        assert_eq!(executed(&replies[0]), approve);
        let after = mediation::checkpoint(&root, 2);
        assert_eq!(mediation::checkpoint(&root, 1), before);
        assert!(after.history_anchor().revision() > before.history_anchor().revision());
        assert!(after.work().checks >= before.work().checks + 1);
        let after_publication = reader.publication();
        assert_eq!(after_publication.payload, b"AA");
        assert_eq!(after_publication.executions, 2 + u64::from(approve));
        assert_eq!(
            after_publication.control.ledger.charged,
            publication.control.ledger.charged
                + if approve {
                    packet.action().spec().units
                } else {
                    0
                }
        );
        assert_eq!(after_publication.control.ledger.reserved, 0);
        assert_eq!(reader.progress(8).numerical.numerical, numerical);
        assert_eq!(reader.stream().confirmed.finished(), approve);
        assert_eq!(result.is_ok(), approve, "{result:?}");
        assert!(!root.0.join("governor.sock").exists());
        assert!(!root.0.join("operator.sock").exists());
        closed(&profiles, &peers);
    }
}

#[test]
fn native_governed_topology_recovery_refuses_policy_campaign_and_floor_substitution_before_fence() {
    let root = Root::new();
    let (reader, peers, finish, _) = prefix(&root);
    let before = mediation::checkpoint(&root, 1);
    let mode = Mode::AfterMessage(REQUESTS[1]);
    let canonical = fs::read(reader.store.join("delivery.bin")).unwrap();
    let original = reader.publication();
    let pending = reader.store.join("delivery.pending");
    fs::write(&pending, b"retain independently unacknowledged staging").unwrap();
    for variation in 0..3 {
        let config = reopen(&root, &before);
        governance(
            &root,
            &config,
            &finish[0].actor,
            mode,
            std::process::id().checked_add(10_000).unwrap(),
            Some(&before),
        );
        let contract = root.0.join("native-requirements.json");
        let selected = fs::read_to_string(&contract).unwrap();
        let (old, new) = match variation {
            0 => (
                r#""op":"payload_at_most","maximum":512"#.to_owned(),
                r#""op":"payload_at_most","maximum":511"#.to_owned(),
            ),
            1 => (r#""cases":16"#.to_owned(), r#""cases":17"#.to_owned()),
            2 => (
                format!(
                    r#""journal_revision":{}"#,
                    before.minimum().journal_revision
                ),
                format!(
                    r#""journal_revision":{}"#,
                    before.minimum().journal_revision + 1
                ),
            ),
            _ => unreachable!(),
        };
        assert_eq!(selected.matches(&old).count(), 1);
        fs::write(&contract, selected.replace(&old, &new)).unwrap();
        let args = command_arguments(
            &root,
            &config,
            &finish,
            mode,
            before.minimum().authority_epoch + 3,
        );
        let mut output = Vec::new();
        assert!(
            profile::command_with_clock(&args, None, || ElapsedTick(1001), &mut output).is_err(),
            "accepted independently mismatched selection {variation}"
        );
        assert!(output.is_empty());
        assert_eq!(
            fs::read(reader.store.join("delivery.bin")).unwrap(),
            canonical
        );
        assert_eq!(
            fs::read(&pending).unwrap(),
            b"retain independently unacknowledged staging"
        );
        assert_eq!(reader.publication(), original);
        assert_eq!(mediation::checkpoint(&root, 1), before);
        assert!(!root.0.join("history-2").exists());
        assert!(!root.0.join("source-2").exists());
        assert!(!root.0.join("governor.sock").exists());
        assert!(!root.0.join("operator.sock").exists());
    }
    // The exact same cut remains usable after every refusal; no repair,
    // replacement owner or budget reset is needed before normal continuation.
    let config = reopen(&root, &before);
    governance(
        &root,
        &config,
        &finish[0].actor,
        mode,
        std::process::id().checked_add(10_000).unwrap(),
        Some(&before),
    );
    let args = command_arguments(
        &root,
        &config,
        &finish,
        mode,
        before.minimum().authority_epoch + 3,
    );
    let mut humans = Humans::new(&peers, &reader, [None, None, Some(ReviewDecision::Approve)]);
    let mut output = Output::new(&finish);
    profile::command_with_clock(
        &args,
        None,
        || {
            humans.poll();
            ElapsedTick(1001)
        },
        &mut output,
    )
    .unwrap();
    assert!(executed(&output.join()[0]));
    assert!(humans.join()[2].is_some());
    assert!(reader.stream().confirmed.finished());
    assert_eq!(reader.publication().executions, 3);
    assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
}

fn retain_partial(config: &mut Config, entry: &Entry, active: &mediated::Selection, root: &Root) {
    let governor = live_governor::Settings::read(&root.0.join("governor.json")).unwrap();
    let mut retained = active.retention(config).unwrap();
    let custody = retained.topology.as_mut().unwrap();
    let selected = bootstrap::selection(config, &entry.inputs, None).unwrap();
    let mut control = Control::new(config, entry.actor.request, None).unwrap();
    let deadline = Deadline {
        logical: ElapsedTick(10_000),
        started: Instant::now(),
        wall: Duration::from_secs(10),
    };
    let (host, reviewer, policy, evaluator) = custody
        .start_governed(
            config,
            &entry.inputs,
            selected,
            None,
            Some(governor.campaign_requirement()),
            None,
            &mut control,
            &deadline,
            &mut || ElapsedTick(1000),
        )
        .unwrap();
    assert!(policy.is_some());
    assert!(evaluator.is_none());
    let (_, supervisor) = host.into_generated_text_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    custody.attach(&mut driver).unwrap();
    assert!(
        native_topology::certify(&mut driver, &mut control, &reviewer, &deadline, &mut || {
            ElapsedTick(1000)
        })
        .unwrap()
    );
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.refresh_file_source(revision, &mut config.source, ElapsedTick(1000))
            .unwrap();
        let numerical = host.decoder_inspection().unwrap().numerical;
        let command = FileTextGenerationCommand::new(
            entry.inputs.generation,
            numerical.actor_revision,
            numerical.position,
            entry.inputs.request.clone(),
        )
        .unwrap();
        let revision = host.revision();
        host.begin_decoder_text(revision, command).unwrap();
        let revision = host.revision();
        host.advance_decoder_generation(revision, entry.inputs.generation, 0)
            .unwrap();
    }
    retained.observe_driver(&driver);
    retained.finish(Ok(())).unwrap();
}

#[test]
fn governed_topology_continues_interrupted_numerical_work_or_seals_stop_before_live_roles() {
    for stop in [false, true] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        entries.truncate(1);
        config.profile.delivery.total = 4096;
        let reader = Reader::new(&config, &entries[0]);
        let active = governance(
            &root,
            &config,
            &entries[0].actor,
            Mode::Create,
            std::process::id().checked_add(10_000).unwrap(),
            None,
        );
        retain_partial(&mut config, &entries[0], &active, &root);
        let before = mediation::checkpoint(&root, 1);
        let numerical = reader.progress(7).numerical.numerical;
        assert_eq!(numerical.position, 1);
        let mode = Mode::ContinueGeneration;
        let config = reopen(&root, &before);
        governance(
            &root,
            &config,
            &entries[0].actor,
            mode,
            std::process::id().checked_add(10_000).unwrap(),
            Some(&before),
        );
        let args = command_arguments(
            &root,
            &config,
            &entries,
            mode,
            before.minimum().authority_epoch + 3,
        );
        if stop {
            let mut client = None;
            let mut output = Vec::new();
            let error = profile::command_with_clock(
                &args,
                None,
                || {
                    let socket = crate::workflow::control::socket_path(&peers, REQUESTS[0]);
                    if client.is_none() && socket.exists() {
                        assert!(!root.0.join("governor.sock").exists());
                        assert!(!root.0.join("operator.sock").exists());
                        client = Some(stopping_at(&peers, REQUESTS[0]));
                    }
                    ElapsedTick(1001)
                },
                &mut output,
            )
            .unwrap_err();
            assert!(
                error.starts_with("native admission Stop acknowledged"),
                "{error}"
            );
            let receipt = client
                .expect("original admission Stop remains available")
                .join()
                .unwrap();
            assert!(receipt.acknowledged() && receipt.drained());
            assert!(output.is_empty());
            let after = mediation::checkpoint(&root, 2);
            assert_eq!(after.work(), before.work());
            assert!(!after.available());
            assert_eq!(reader.progress(7).numerical.numerical, numerical);
            assert_eq!(reader.publication().executions, 0);
            assert_eq!(reader.publication().control.ledger.charged, 0);
        } else {
            let mut humans =
                Humans::new(&peers, &reader, [Some(ReviewDecision::Approve), None, None]);
            let mut output = Output::new(&entries);
            profile::command_with_clock(
                &args,
                None,
                || {
                    humans.poll();
                    ElapsedTick(1001)
                },
                &mut output,
            )
            .unwrap();
            assert!(executed(&output.join()[0]));
            assert!(humans.join()[0].is_some());
            let after = mediation::checkpoint(&root, 2);
            assert!(after.work().checks >= before.work().checks + 2);
            assert_eq!(reader.progress(7).numerical.numerical.sampled_draws, 2);
            assert_eq!(reader.publication().executions, 1);
            assert_eq!(reader.publication().payload, b"A");
        }
        assert_eq!(mediation::checkpoint(&root, 1), before);
        assert!(!root.0.join("governor.sock").exists());
        assert!(!root.0.join("operator.sock").exists());
    }
}
