//! Actual independent evaluator sessions across a resident source handoff or recovery.
use super::super::andon_tests::EvaluatorProcess;
use super::super::recovery_tests::stopping_at;
use super::*;
use crate::workflow::actor_service::native::{
    evaluation as native_evaluation, topology as native_topology,
};
use fa_reference::strict_json::{self, Limits};

fn accounted(
    root: &Root,
    config: &Config,
    mode: Mode,
    peer_root: &Root,
    minimum: Option<u64>,
) -> mediated::Selection {
    accounted_with_publication(root, config, mode, peer_root, minimum, None)
}

fn accounted_with_publication(
    root: &Root,
    config: &Config,
    mode: Mode,
    peer_root: &Root,
    minimum: Option<u64>,
    publication: Option<&PublicationProfile>,
) -> mediated::Selection {
    let mut selected = selection_with_publication(root, config, mode, true, publication);
    let settings = root.0.join("andon.json");
    fs::write(
        &settings,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/fixtures/native_andon_operator.json"
        )),
    )
    .unwrap();
    let floors = minimum.map(|revision| {
        let path = root.0.join("evaluation-recovery.json");
        fs::write(&path, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{revision},"control_sequence":0,"authority_epoch":0}}}}"#)).unwrap();
        path
    });
    selected
        .select_evaluation(
            config,
            native_evaluation::Options::live(settings, peer_root.0.join("evaluator.json"), floors),
        )
        .unwrap();
    selected
}

// Reconstruct the operator's actual files, including the same synthetic helper
// executables and their post-Fence policy epoch. All releases enter the CLI
// profile and recipe loader before their real actor and evaluator exchanges.
fn command_arguments(
    root: &Root,
    config: &Config,
    entries: &[Entry],
    mode: Mode,
    evaluator: &EvaluatorProcess,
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
        "--andon".into(),
        file("andon.json"),
        "--evaluator-profile".into(),
        evaluator
            .selected
            .socket_path()
            .with_file_name("evaluator.json")
            .display()
            .to_string(),
        "--topology-profile".into(),
        file(&format!("topology-{cut}.json")),
        "--retain-history-anchor".into(),
        file(&format!("history-{cut}")),
    ];
    if mode.is_recovery() {
        args.extend([
            "--history-anchor".into(),
            file("history-1"),
            "--evaluation-recovery".into(),
            file("evaluation-recovery.json"),
        ]);
        match mode {
            Mode::AfterMessage(previous) => {
                args.extend(["--after-message".into(), previous.to_string()])
            }
            Mode::ContinueGeneration => args.push("--continue-generation".into()),
            Mode::Create => unreachable!(),
            Mode::AfterStreamReset(_) => unreachable!("resident reset excludes topology"),
        }
    }
    args
}

fn reviewed(
    root: &Root,
    config: Config,
    entries: Vec<Entry>,
    peers: &PeerProfile,
    reader: &Reader,
    mode: Mode,
    epoch: u64,
    evaluator: EvaluatorProcess,
    label: u64,
) {
    reviewed_with_publication(
        root, config, entries, peers, reader, mode, epoch, evaluator, label, None,
    )
}

fn reviewed_with_publication(
    root: &Root,
    config: Config,
    entries: Vec<Entry>,
    peers: &PeerProfile,
    reader: &Reader,
    mode: Mode,
    epoch: u64,
    evaluator: EvaluatorProcess,
    label: u64,
    publication: Option<&std::path::Path>,
) {
    let mut args = command_arguments(root, &config, &entries, mode, &evaluator, epoch);
    if let Some(publication) = publication {
        args.extend([
            "--publication-profile".into(),
            publication.display().to_string(),
        ]);
    }
    drop(config);
    let socket = evaluator.selected.socket_path().to_owned();
    let boundary = peers.socket(entries.last().unwrap().actor.request);
    let mut evaluator = Some(evaluator);
    let mut assessment = None;
    let mut humans = Humans::new(peers, reader, [Some(ReviewDecision::Approve); 3]);
    let mut output = Output::new(&entries);
    let count = entries.len();
    let result = profile::command_with_clock(
        &args,
        None,
        || {
            humans.poll();
            if boundary.exists()
                && let Some(mut peer) = evaluator.take()
            {
                assessment = Some(thread::spawn(move || {
                    let (accepted, bytes) = peer.operation("label", label);
                    assert!(accepted, "{}", String::from_utf8_lossy(&bytes));
                    let receipt = strict_json::parse(&bytes, Limits::default()).unwrap();
                    assert_eq!(receipt.get("status").unwrap().as_str(), Some("applied"));
                    peer.finish();
                }));
            }
            crate::workflow::clock()
        },
        &mut output,
    );
    assert!(result.is_ok(), "{result:?}");
    assessment
        .expect("the last human boundary started the independent assessment")
        .join()
        .unwrap();
    assert_eq!(humans.join().iter().flatten().count(), count);
    let replies = output.join();
    assert_eq!(replies.len(), count);
    assert!(replies.iter().all(executed));
    assert!(!socket.exists());
}

#[test]
fn evaluated_resident_prefix_and_fresh_finish_evaluator_retain_the_same_source_work() {
    let root = Root::new();
    let (mut config, mut entries, peers) = selected(&root, true);
    config.profile.delivery.total = 4096;
    let reader = Reader::new(&config, &entries[0]);
    let finish = entries.split_off(2);
    let peer_root = Root::new();
    let peer = EvaluatorProcess::start(&peer_root, &entries[0].actor, 2);
    accounted(&root, &config, Mode::Create, &peer_root, None);
    reviewed(
        &root,
        config,
        entries,
        &peers,
        &reader,
        Mode::Create,
        0,
        peer,
        REQUESTS[0],
    );
    let before = checkpoint(&root, 1);
    assert!(before.work().checks >= 4);
    let mode = Mode::AfterMessage(REQUESTS[1]);
    let peer_root = Root::new();
    let peer = EvaluatorProcess::start(&peer_root, &finish[0].actor, 2);
    let reopened = || {
        let mut config = fixture::configured(&root);
        config.profile.delivery.total = 4096;
        config.programs =
            fixture::native_programs_at_epoch(&root, before.minimum().authority_epoch + 3);
        config
    };
    let config = reopened();
    let wrong = accounted(
        &root,
        &config,
        mode,
        &peer_root,
        Some(before.history_anchor().revision() + 1),
    );
    let canonical = config.store.join("delivery.bin");
    let original = fs::read(&canonical).unwrap();
    let (_, mut retry, _) = selected(&root, true);
    let retry = retry.split_off(2);
    assert!(
        mediated::run(
            config,
            retry,
            &peers,
            None,
            mode,
            &wrong,
            crate::workflow::clock,
            &mut Vec::new()
        )
        .is_err()
    );
    assert_eq!(fs::read(canonical).unwrap(), original);
    assert!(!root.0.join("history-2").exists());
    assert!(!root.0.join("source-2").exists());
    let config = reopened();
    accounted(
        &root,
        &config,
        mode,
        &peer_root,
        Some(before.history_anchor().revision()),
    );
    // The new evaluator labels the second case of the preceding process.
    reviewed(
        &root,
        config,
        finish,
        &peers,
        &reader,
        mode,
        before.minimum().authority_epoch + 3,
        peer,
        REQUESTS[1],
    );
    let after = checkpoint(&root, 2);
    assert_eq!(checkpoint(&root, 1), before);
    assert!(after.work().checks >= before.work().checks + 2);
    assert_eq!(reader.progress(8).numerical.numerical.sampled_draws, 4);
    assert_eq!(reader.publication().executions, 3);
    assert!(reader.stream().confirmed.finished());
}

#[test]
fn evaluated_resident_feed_and_snapshot_recovery_keep_exact_contracts_and_original_spending() {
    use super::super::checked;

    for fallback in [false, true] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        config.profile.delivery.total = 4096;
        let reader = Reader::new(&config, &entries[0]);
        // Independent labels are dated with the real clock, so the feed is too.
        let (_, producer) = checked::selected_publication(
            &root,
            &reader,
            false,
            fallback,
            crate::workflow::clock(),
            120_000,
        );
        let document = checked::witness_document(
            &root.0.join("producer/delivery.bin"),
            &reader,
            fallback,
            120_000,
        );
        let publication = PublicationProfile::decode(document.as_bytes()).unwrap();
        let path = root.0.join("publication.json");
        fs::write(&path, &document).unwrap();
        let finish = entries.split_off(2);
        let peer_root = Root::new();
        let peer = EvaluatorProcess::start(&peer_root, &entries[0].actor, 2);
        accounted_with_publication(
            &root,
            &config,
            Mode::Create,
            &peer_root,
            None,
            Some(&publication),
        );
        reviewed_with_publication(
            &root,
            config,
            entries,
            &peers,
            &reader,
            Mode::Create,
            0,
            peer,
            REQUESTS[0],
            Some(&path),
        );
        let before = checkpoint(&root, 1);
        let numerical = reader.progress(8).numerical.numerical;
        assert_eq!(before.work().checks, 4);
        assert_eq!(reader.publication().executions, 2);

        let mode = Mode::AfterMessage(REQUESTS[1]);
        let peer_root = Root::new();
        let peer = EvaluatorProcess::start(&peer_root, &finish[0].actor, 2);
        let reopen = || {
            let mut config = fixture::configured(&root);
            config.profile.delivery.total = 4096;
            config.programs =
                fixture::native_programs_at_epoch(&root, before.minimum().authority_epoch + 3);
            config
        };
        // Each independent contract mismatch must refuse before Fence or
        // unacknowledged staging cleanup, without consuming the original peer.
        let canonical = fs::read(reader.store.join("delivery.bin")).unwrap();
        let pending = reader.store.join("delivery.pending");
        fs::write(&pending, b"independently retained staging").unwrap();
        for changed in [
            document.replace(r#""after":0"#, r#""after":1"#),
            document.replace(r#""max_age_ms":120000"#, r#""max_age_ms":120001"#),
            checked::witness_document(
                &root.0.join("producer/delivery.bin"),
                &reader,
                !fallback,
                120_000,
            ),
        ] {
            assert_ne!(changed, document);
            let wrong = PublicationProfile::decode(changed.as_bytes()).unwrap();
            let config = reopen();
            let active = accounted_with_publication(
                &root,
                &config,
                mode,
                &peer_root,
                Some(before.history_anchor().revision()),
                Some(&wrong),
            );
            let (_, mut retry, _) = selected(&root, true);
            let mut output = Vec::new();
            assert!(
                mediated::run(
                    config,
                    retry.split_off(2),
                    &peers,
                    Some(&wrong),
                    mode,
                    &active,
                    crate::workflow::clock,
                    &mut output
                )
                .is_err()
            );
            assert!(output.is_empty());
            assert_eq!(
                fs::read(reader.store.join("delivery.bin")).unwrap(),
                canonical
            );
            assert_eq!(
                fs::read(&pending).unwrap(),
                b"independently retained staging"
            );
            assert_eq!(checkpoint(&root, 1), before);
            assert!(!root.0.join("source-2").exists());
            assert!(!root.0.join("history-2").exists());
            assert!(!peer.selected.socket_path().exists());
        }
        fs::remove_file(&pending).unwrap();
        let config = reopen();
        accounted_with_publication(
            &root,
            &config,
            mode,
            &peer_root,
            Some(before.history_anchor().revision()),
            Some(&publication),
        );
        reviewed_with_publication(
            &root,
            config,
            finish,
            &peers,
            &reader,
            mode,
            before.minimum().authority_epoch + 3,
            peer,
            REQUESTS[1],
            Some(&path),
        );
        let after = checkpoint(&root, 2);
        assert_eq!(after.work().checks, before.work().checks + 2);
        assert_eq!(checkpoint(&root, 1), before);
        assert_eq!(reader.progress(8).numerical.numerical, numerical);
        assert_eq!(reader.publication().executions, 3);
        assert!(reader.stream().confirmed.finished());
        drop(producer);
    }
}

fn retain_partial(config: &mut Config, entry: &Entry, active: &mediated::Selection) {
    let mut retained = active.retention(config).unwrap();
    let custody = retained.topology.as_mut().unwrap();
    let selected = bootstrap::selection(config, &entry.inputs, None).unwrap();
    let mut control = Control::new(config, entry.actor.request, None).unwrap();
    let now = crate::workflow::clock();
    let deadline = Deadline {
        logical: ElapsedTick(now.0 + 10_000),
        started: Instant::now(),
        wall: Duration::from_secs(10),
    };
    let (host, reviewer, role) = custody
        .start(
            config,
            &entry.inputs,
            selected,
            retained.evaluation,
            &mut control,
            &deadline,
            &mut || now,
        )
        .unwrap();
    assert!(role.is_some());
    let (_, supervisor) = host.into_generated_text_actor_gateway().unwrap();
    let mut driver = FileSupervisedDriver::new(supervisor);
    custody.attach(&mut driver).unwrap();
    assert!(
        native_topology::certify(&mut driver, &mut control, &reviewer, &deadline, &mut || now)
            .unwrap()
    );
    {
        let mut host = driver.supervisor_mut().host_mut().unwrap();
        let revision = host.revision();
        host.refresh_file_source(revision, &mut config.source, now)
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
fn evaluated_pending_generation_resumes_once_or_seals_stop_before_live_custody() {
    for stop in [false, true] {
        let root = Root::new();
        let (mut config, mut entries, peers) = selected(&root, true);
        entries.truncate(1);
        config.profile.delivery.total = 4096;
        let reader = Reader::new(&config, &entries[0]);
        let seed_root = Root::new();
        let seed_peer = EvaluatorProcess::start(&seed_root, &entries[0].actor, 2);
        let active = accounted(&root, &config, Mode::Create, &seed_root, None);
        retain_partial(&mut config, &entries[0], &active);
        seed_peer.finish();
        let before = checkpoint(&root, 1);
        assert_eq!(reader.progress(7).numerical.numerical.position, 1);
        let peer_root = Root::new();
        let peer = EvaluatorProcess::start(&peer_root, &entries[0].actor, 2);
        let mode = Mode::ContinueGeneration;
        let active = accounted(
            &root,
            &config,
            mode,
            &peer_root,
            Some(before.history_anchor().revision()),
        );
        config.programs =
            fixture::native_programs_at_epoch(&root, before.minimum().authority_epoch + 3);
        if stop {
            let mut client = None;
            let mut output = Vec::new();
            let error = mediated::run(
                config,
                entries,
                &peers,
                None,
                mode,
                &active,
                || {
                    let socket = crate::workflow::control::socket_path(&peers, REQUESTS[0]);
                    if client.is_none() && socket.exists() {
                        client = Some(stopping_at(&peers, REQUESTS[0]));
                    }
                    crate::workflow::clock()
                },
                &mut output,
            )
            .unwrap_err();
            assert!(
                error.starts_with("native admission Stop acknowledged"),
                "{error}"
            );
            assert!(client.unwrap().join().unwrap().acknowledged());
            assert!(output.is_empty());
            assert!(!peer.selected.socket_path().exists());
            peer.finish();
            let after = checkpoint(&root, 2);
            assert_eq!(after.work(), before.work());
            assert!(!after.available());
            assert_eq!(reader.progress(7).numerical.numerical.position, 1);
            assert_eq!(reader.publication().executions, 0);
        } else {
            reviewed(
                &root,
                config,
                entries,
                &peers,
                &reader,
                mode,
                before.minimum().authority_epoch + 3,
                peer,
                REQUESTS[0],
            );
            let after = checkpoint(&root, 2);
            assert!(after.work().checks >= before.work().checks + 2);
            assert_eq!(reader.progress(7).numerical.numerical.sampled_draws, 2);
            assert_eq!(reader.publication().executions, 1);
        }
    }
}
