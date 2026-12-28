//! Recovery pins the promoted policy and every original guard independently.
//! Neither a new governor nor evaluator renews source, numerical or effect work.
use super::super::super::recovery_tests::stopping_at;
use super::*;
use crate::workflow::actor_service::native::recovery_requirements;
use fa_reference::action::consequence::delivery::persistent::observed::guarded::FileRecoveryFloor;
use std::process::Command as ProcessCommand;

const REOPENED_ROOT: &str = "FA_MEDIATED_NATIVE_GOVERNOR_RECOVERY_ROOT";
const REOPENED_TEST: &str = "workflow::actor_service::native::sequence::tests::mediated_tests::governance::recovery::independent_governed_topology_recovery_process";

struct Prefix {
    root: Root,
    reader: Reader,
    reviewer: PeerProfile,
    packets: Vec<Option<ReviewPacket>>,
    evidence: Vec<u8>,
}

fn prefix(accounting: Option<bool>) -> Prefix {
    let root = Root::new();
    let (reader, reviewer, packets) =
        governed_sequence_until(&root, LaterRelease::Approve, accounting, false);
    let evidence = fs::read(root.0.join("evidence.json")).unwrap();
    Prefix {
        root,
        reader,
        reviewer,
        packets,
        evidence,
    }
}

fn resumed(prefix: &Prefix) -> (Config, Vec<Entry>) {
    let (mut config, mut entries, _) = selected(&prefix.root, true);
    config.programs = helper_programs(&prefix.root);
    write_complete(config.source.path(), &prefix.evidence);
    (config, entries.split_off(2))
}

fn floors(cut: &FileDeliverySnapshot) -> FileRecoveryFloor {
    FileRecoveryFloor {
        journal_revision: cut.revision,
        control_sequence: cut.control.sequence,
        authority_epoch: cut.control.ledger.epoch,
    }
}

fn requirements(minimum: FileRecoveryFloor) -> String {
    format!(
        r#"{{"schema":"fa.native-recovery-requirements/1","effective_policy":{{"generation":2,"nodes":[{{"op":"exact_value","key":7,"value_hex":"6f6b"}},{{"op":"payload_at_most","maximum":256}},{{"op":"units_at_most","maximum":512}},{{"op":"all","children":[0,1,2]}}]}},"guards":{{"campaigns":{{"cases":16,"input_bytes":1048576,"max_campaigns":4}},"decoder_stop":null,"identity":null,"credential":null}},"minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
        minimum.journal_revision, minimum.control_sequence, minimum.authority_epoch
    )
}

fn selected_recovery(
    prefix: &Prefix,
    config: &Config,
    entries: &[Entry],
    governor_pid: u32,
    document: &str,
    evaluator: Option<(&Root, FileRecoveryFloor)>,
) -> Result<mediated::Selection, String> {
    let root = &prefix.root;
    let mut custody = selection(root, config, Mode::AfterMessage(REQUESTS[1]), true);
    let path = root.0.join("recovery-requirements.json");
    fs::write(&path, document).unwrap();
    selections(root, &entries[0].actor, governor_pid);
    custody.select_governance(config, governance_paths(root, Some(path)))?;
    if let Some((peer_root, minimum)) = evaluator {
        let path = root.0.join("evaluation-recovery.json");
        fs::write(&path, format!(r#"{{"schema":"fa.native-evaluation-recovery/1","minimum":{{"journal_revision":{},"control_sequence":{},"authority_epoch":{}}}}}"#,
            minimum.journal_revision, minimum.control_sequence, minimum.authority_epoch)).unwrap();
        custody.select_evaluation(
            config,
            native_evaluation::Options::live(
                root.0.join("andon.json"),
                peer_root.0.join("evaluator.json"),
                Some(path),
            ),
        )?;
    }
    Ok(custody)
}

fn number(value: &fa_reference::strict_json::Json, key: &str) -> u64 {
    field(value, key).as_str().unwrap().parse().unwrap()
}

/// A separate kernel peer inspects the original recovered owner while its
/// Finish is awaiting a different, still withheld human effect key.
#[test]
fn independent_governed_topology_recovery_process() {
    let Some(root) = std::env::var_os(REOPENED_ROOT).map(PathBuf::from) else {
        return;
    };
    wait(&root.join("reopened.ready"));
    let settings = live_governor::Settings::read(&root.join("governor.json")).unwrap();
    let request = root.join("reopened-inspect.json");
    write_complete(
        &request,
        format!(
            r#"{{"schema":"fa.policy-governor-request/1","scope":{},"verb":"get","query":"91"}}"#,
            live_governor::protocol::scope_json(settings.scope)
        ),
    );
    let mut response = Vec::new();
    crate::command_with_output(
        vec![
            "policy-governor-exchange".into(),
            root.join("governor.json").display().to_string(),
            request.display().to_string(),
        ],
        &mut response,
    )
    .unwrap();
    let parsed = json(&response);
    assert_eq!(field(&parsed, "phase").as_str(), Some("inspect"));
    let knowledge = field(&parsed, "knowledge");
    assert_eq!(field(knowledge, "state").as_str(), Some("known"));
    let value = field(knowledge, "value");
    assert_eq!(number(value, "policy_generation"), 2);
    assert!(number(value, "authority_epoch") > 1);
    let campaigns = field(value, "campaigns");
    assert_eq!(number(campaigns, "cases"), 16);
    assert_eq!(number(campaigns, "input_bytes"), 1_048_576);
    assert_eq!(number(campaigns, "max_campaigns"), 4);
    assert_eq!(field(value, "stopped").as_bool(), Some(false));
    write_complete(&root.join("reopened.inspected"), response);
}

fn recovered_child(root: &Root) -> GovernorChild {
    GovernorChild(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", REOPENED_TEST, "--nocapture"])
            .env(REOPENED_ROOT, &root.0)
            .spawn()
            .unwrap(),
    )
}

fn refuse_inventory_without_selected_governance(prefix: &Prefix, cut: &FileDeliverySnapshot) {
    let (config, entries) = resumed(prefix);
    let active = selection(&prefix.root, &config, Mode::AfterMessage(REQUESTS[1]), true);
    let path = prefix.root.0.join("unselected-recovery-inventory.json");
    fs::write(&path, requirements(floors(cut))).unwrap();
    let mut required = recovery_requirements::Selection::read(&path, &config)
        .unwrap()
        .requirements(&config, &entries[0].inputs);
    assert!(required.guards.campaigns.is_some());
    required.guards.campaigns = None;
    let canonical = fs::read(config.store.join("delivery.bin")).unwrap();
    let pending = fs::read(config.store.join("delivery.pending")).unwrap();
    let mut retained = active.retention(&config).unwrap();
    let custody = retained.topology.as_mut().unwrap();
    let selected = bootstrap::selection(&config, &entries[0].inputs, None).unwrap();
    let mut control = Control::new(&config, entries[0].actor.request, None).unwrap();
    let deadline = Deadline {
        logical: ElapsedTick(10_000),
        started: Instant::now(),
        wall: Duration::from_secs(10),
    };
    let result = custody.start_governed(
        &config,
        &entries[0].inputs,
        selected,
        None,
        None,
        Some(&required),
        &mut control,
        &deadline,
        &mut || panic!("an unselected governance inventory reached replay or a clock"),
    );
    let error = match result {
        Err(error) => error,
        Ok(_) => panic!("an inventory without selected governance acquired native custody"),
    };
    assert_eq!(
        error,
        "native topology governance requires its exact selected creation or recovery contract"
    );
    assert_eq!(
        fs::read(config.store.join("delivery.bin")).unwrap(),
        canonical
    );
    assert_eq!(
        fs::read(config.store.join("delivery.pending")).unwrap(),
        pending
    );
    assert!(!prefix.root.0.join("source-2").exists());
    assert!(!prefix.root.0.join("history-2").exists());
}

#[test]
fn governed_topology_recovery_rejects_changed_contracts_then_finishes_the_original_cut() {
    for accounting in [None, Some(false), Some(true)] {
        let prefix = prefix(accounting);
        let before = prefix.reader.progress(8);
        let saved = checkpoint(&prefix.root, 1);
        let canonical = fs::read(prefix.reader.store.join("delivery.bin")).unwrap();
        let source = fs::read(prefix.root.0.join("source-1")).unwrap();
        let history = fs::read(prefix.root.0.join("history-1")).unwrap();
        let pending = prefix.reader.store.join("delivery.pending");
        fs::write(&pending, b"unacknowledged native governed staging").unwrap();
        if accounting.is_none() {
            refuse_inventory_without_selected_governance(&prefix, &before.publication);
        }
        let peer_root = Root::new();
        let (config, entries) = resumed(&prefix);
        let peer = accounting.map(|_| EvaluatorProcess::start(&peer_root, &entries[0].actor, 2));
        drop(config);
        let settings =
            accounting.map(|_| fs::read_to_string(prefix.root.0.join("andon.json")).unwrap());
        let mut defects = vec![
            "same generation policy",
            "missing campaign",
            "campaign cases",
            "campaign maximum",
            "journal floor",
            "control floor",
            "authority floor",
        ];
        if accounting.is_some() {
            defects.extend([
                "evaluation floor",
                "evaluation protocol",
                "accounting windows",
            ]);
        }
        for defect in defects {
            let (config, entries) = resumed(&prefix);
            let original_minimum = floors(&before.publication);
            let mut minimum = original_minimum;
            match defect {
                "journal floor" => minimum.journal_revision += 1,
                "control floor" => minimum.control_sequence += 1,
                "authority floor" => minimum.authority_epoch += 1,
                _ => {}
            }
            let document = match defect {
                "same generation policy" => {
                    requirements(minimum).replace(r#""maximum":256"#, r#""maximum":255"#)
                }
                "missing campaign" => requirements(minimum).replace(
                    r#""campaigns":{"cases":16,"input_bytes":1048576,"max_campaigns":4}"#,
                    r#""campaigns":null"#,
                ),
                "campaign cases" => requirements(minimum).replace(r#""cases":16"#, r#""cases":15"#),
                "campaign maximum" => {
                    requirements(minimum).replace(r#""max_campaigns":4"#, r#""max_campaigns":5"#)
                }
                _ => requirements(minimum),
            };
            if matches!(
                defect,
                "same generation policy"
                    | "missing campaign"
                    | "campaign cases"
                    | "campaign maximum"
            ) {
                assert_ne!(
                    document,
                    requirements(minimum),
                    "{defect} must change the supplied contract"
                );
            }
            let mut evaluation_minimum = original_minimum;
            if defect == "evaluation floor" {
                evaluation_minimum.authority_epoch += 1;
            }
            if let Some(settings) = &settings {
                let changed = match defect {
                    "evaluation protocol" => settings.replace(r#""domain": 1"#, r#""domain": 2"#),
                    "accounting windows" => {
                        settings.replace(r#""cost_per_stop": 7"#, r#""cost_per_stop": 8"#)
                    }
                    _ => settings.clone(),
                };
                if matches!(defect, "evaluation protocol" | "accounting windows") {
                    assert_ne!(
                        &changed, settings,
                        "{defect} must change the supplied accounting"
                    );
                }
                fs::write(prefix.root.0.join("andon.json"), changed).unwrap();
            }
            let profiles = entries
                .iter()
                .map(|entry| entry.actor.clone())
                .collect::<Vec<_>>();
            let mut output = Vec::new();
            let selected = selected_recovery(
                &prefix,
                &config,
                &entries,
                std::process::id().checked_add(10_000).unwrap(),
                &document,
                accounting.map(|_| (&peer_root, evaluation_minimum)),
            );
            let result = selected.and_then(|custody| {
                mediated::run(
                    config,
                    entries,
                    &prefix.reviewer,
                    None,
                    Mode::AfterMessage(REQUESTS[1]),
                    &custody,
                    || {
                        assert!(!prefix.root.0.join("governor.sock").exists());
                        assert!(!prefix.root.0.join("operator.sock").exists());
                        if let Some(peer) = &peer {
                            assert!(!peer.selected.socket_path().exists());
                        }
                        crate::workflow::clock()
                    },
                    &mut output,
                )
            });
            assert!(result.is_err(), "accepted {accounting:?} {defect}");
            assert!(output.is_empty(), "{defect}");
            assert_eq!(
                fs::read(prefix.reader.store.join("delivery.bin")).unwrap(),
                canonical,
                "{defect}"
            );
            assert_eq!(
                fs::read(&pending).unwrap(),
                b"unacknowledged native governed staging"
            );
            assert_eq!(fs::read(prefix.root.0.join("source-1")).unwrap(), source);
            assert_eq!(fs::read(prefix.root.0.join("history-1")).unwrap(), history);
            assert!(!prefix.root.0.join("source-2").exists());
            assert!(!prefix.root.0.join("history-2").exists());
            assert_eq!(
                fs::read(prefix.root.0.join("evidence.json")).unwrap(),
                prefix.evidence
            );
            assert_eq!(
                prefix.reader.progress(8).numerical.numerical,
                before.numerical.numerical
            );
            assert_eq!(prefix.reader.publication(), before.publication);
            closed(&profiles, &prefix.reviewer);
        }
        if let Some(settings) = settings {
            fs::write(prefix.root.0.join("andon.json"), settings).unwrap();
        }
        finish_original(prefix, peer_root, peer, saved, before);
    }
}

fn finish_original(
    prefix: Prefix,
    peer_root: Root,
    peer: Option<EvaluatorProcess>,
    saved: TopologyCheckpoint,
    before: FileTextProgressSnapshot,
) {
    let (config, entries) = resumed(&prefix);
    let mut child = recovered_child(&prefix.root);
    if let Some(peer) = &peer {
        assert_ne!(peer.selected.evaluator.pid, Some(child.0.id()));
    }
    let minimum = floors(&before.publication);
    let custody = selected_recovery(
        &prefix,
        &config,
        &entries,
        child.0.id(),
        &requirements(minimum),
        peer.as_ref().map(|_| (&peer_root, minimum)),
    )
    .unwrap();
    let mut output = Output::new(&entries);
    let profiles = output.profiles.clone();
    let mut humans = Humans::new(
        &prefix.reviewer,
        &prefix.reader,
        [None, None, Some(ReviewDecision::Approve)],
    );
    let boundary = prefix.reviewer.socket(REQUESTS[2]);
    let ready = prefix.root.0.join("reopened.ready");
    let inspected = prefix.root.0.join("reopened.inspected");
    let labeled = Arc::new(AtomicBool::new(peer.is_none()));
    let mut peer = peer;
    let mut assessment = None;
    let result = mediated::run(
        config,
        entries,
        &prefix.reviewer,
        None,
        Mode::AfterMessage(REQUESTS[1]),
        &custody,
        || {
            if boundary.exists() && !ready.exists() {
                assert_eq!(prefix.reader.publication().executions, 2);
                write_complete(&ready, b"independent recovered governor may inspect");
            }
            if inspected.exists() && boundary.exists() {
                if let Some(mut evaluator) = peer.take() {
                    let labeled = labeled.clone();
                    assessment = Some(thread::spawn(move || {
                        let (accepted, receipt) = evaluator.operation("label", REQUESTS[2]);
                        assert!(accepted, "{}", String::from_utf8_lossy(&receipt));
                        assert_eq!(field(&json(&receipt), "status").as_str(), Some("applied"));
                        evaluator.finish();
                        labeled.store(true, Ordering::Release);
                    }));
                }
                if labeled.load(Ordering::Acquire) {
                    humans.poll();
                }
            }
            crate::workflow::clock()
        },
        &mut output,
    );
    child.finish();
    let evaluated = assessment.is_some();
    if let Some(assessment) = assessment {
        assessment.join().unwrap();
    }
    assert!(result.is_ok(), "{result:?}");
    let documents = output.documents.clone();
    let replies = output.join();
    assert_eq!(replies.len(), 1);
    assert!(executed(&replies[0]));
    let packets = humans.join();
    let finish = packets[2].as_ref().unwrap();
    assert!(packets[..2].iter().all(Option::is_none));
    assert_eq!(finish.policy_generation(), 2);
    for prior in prefix.packets.iter().flatten() {
        assert_ne!(finish.binding().session, prior.binding().session);
    }
    let inspected = json(&fs::read(inspected).unwrap());
    let inspected = field(field(&inspected, "knowledge"), "value");
    let epoch = number(inspected, "authority_epoch");
    assert_eq!(epoch, before.publication.control.ledger.epoch + 3);
    assert_eq!(finish.action().spec().policy_epoch, epoch);
    let Command::Submit { request, proposal } = decode_command(&documents[0]).unwrap() else {
        unreachable!()
    };
    assert_eq!(request, REQUESTS[2]);
    assert_eq!(proposal.expected_policy_epoch, epoch);
    assert_eq!(
        proposal.payload.len(),
        FileGeneratedTextActorPort::INTENT_BYTES
    );
    let frame = ReleaseFrame::decode(&finish.action().spec().payload).unwrap();
    assert!(frame.is_finish());
    assert_eq!(frame.prior_messages(), ["A", "A"].as_slice());
    let stream = prefix.reader.stream();
    assert_eq!(stream.publication.executions, 3);
    assert_eq!(stream.publication.payload, b"AA");
    assert_eq!(stream.publication.control.ledger.epoch, epoch);
    assert_eq!(
        stream.publication.control.ledger.charged,
        before.publication.control.ledger.charged + finish.action().spec().units
    );
    assert_eq!(stream.publication.control.ledger.reserved, 0);
    assert_eq!(
        stream.publication.control.ledger.charged + stream.publication.control.ledger.available,
        prefix.reader.profile.delivery.total
    );
    assert_eq!(stream.confirmed, stream.published);
    assert!(stream.confirmed.finished() && stream.pending.is_none());
    assert_eq!(
        prefix.reader.progress(8).numerical.numerical,
        before.numerical.numerical
    );
    prefix.reader.no_generation(9);
    assert_eq!(checkpoint(&prefix.root, 1), saved);
    let retained = checkpoint(&prefix.root, 2);
    assert_eq!(
        retained.history_anchor().revision(),
        stream.publication.revision
    );
    assert!(retained.work().checks >= saved.work().checks + 2);
    assert!(
        retained.work().checks <= 32,
        "recovery cannot renew the original source allowance"
    );
    assert!(retained.available());
    assert_eq!(
        fs::read(prefix.root.0.join("evidence.json")).unwrap(),
        prefix.evidence
    );
    if evaluated {
        let case = json(&fs::read(peer_root.0.join("case-1.json")).unwrap());
        let case = field(field(&case, "knowledge"), "value");
        assert_eq!(number(case, "round"), REQUESTS[2]);
        assert_eq!(number(case, "policy_generation"), 2);
    }
    assert!(!prefix.root.0.join("governor.sock").exists());
    assert!(!prefix.root.0.join("operator.sock").exists());
    assert!(!peer_root.0.join("evaluator.sock").exists());
    closed(&profiles, &prefix.reviewer);
}

#[test]
fn independent_recovery_inventory_cannot_own_a_later_listener_parent() {
    let root = Root::new();
    let (config, mut entries, _) = selected(&root, true);
    let actor_directory = root.0.join("later-actor");
    let governor_directory = root.0.join("policy-custodian");
    let operator_directory = root.0.join("tower-custodian");
    let reviewer_directory = root.0.join("effect-humans");
    for directory in [
        &actor_directory,
        &governor_directory,
        &operator_directory,
        &reviewer_directory,
    ] {
        fs::create_dir(directory).unwrap();
    }
    entries[2].actor.socket = actor_directory.join("actor.sock");
    let (_, document) = fixture::profile_documents(&root, &config);
    let document = document.replace(
        &format!(r#""socket_directory":"{}""#, root.0.display()),
        &format!(r#""socket_directory":"{}""#, reviewer_directory.display()),
    );
    let reviewer = PeerProfile::decode(document.as_bytes()).unwrap();
    assert_eq!(
        reviewer.socket(REQUESTS[2]).parent(),
        Some(reviewer_directory.as_path())
    );
    let (mut governor, mut selected_operator) = selections(
        &root,
        &entries[0].actor,
        std::process::id().checked_add(10_000).unwrap(),
    );
    governor.socket = governor_directory.join("governor.sock");
    selected_operator.settings.socket = operator_directory.join("operator.sock");
    let actors = entries
        .iter()
        .map(|entry| (&entry.actor, entry.precheck.as_ref()))
        .collect::<Vec<_>>();
    let check = |path: &std::path::Path| {
        super::super::super::super::governor::requirements::check_path(
            path,
            &config,
            &actors,
            &reviewer,
            Some(&selected_operator),
            Some(&governor),
        )
    };
    // A sibling name remains admissible with precisely the same complete
    // schedule; refusal is caused by custody overlap, not invalid role bytes.
    let document = requirements(FileRecoveryFloor {
        journal_revision: 0,
        control_sequence: 0,
        authority_epoch: 0,
    });
    let independent = root.0.join("independent-current-requirements.json");
    fs::write(&independent, &document).unwrap();
    assert!(recovery_requirements::Selection::read(&independent, &config).is_ok());
    assert!(check(&independent).is_ok());
    for directory in [
        &actor_directory,
        &governor_directory,
        &operator_directory,
        &reviewer_directory,
    ] {
        let error = check(directory).unwrap_err();
        assert!(error.contains("selected service endpoint"), "{error}");
    }
    // A readable contract below a future listener directory also needs
    // independent custody. Equality-only checks would accept these files.
    for endpoint in [
        entries[2].actor.socket.clone(),
        governor.socket.clone(),
        selected_operator.settings.socket.clone(),
        reviewer.socket(REQUESTS[2]),
    ] {
        fs::create_dir(&endpoint).unwrap();
        let inside = endpoint.join("requirements.json");
        fs::write(&inside, &document).unwrap();
        assert!(recovery_requirements::Selection::read(&inside, &config).is_ok());
        let error = check(&inside).unwrap_err();
        assert!(error.contains("selected service endpoint"), "{error}");
        fs::remove_file(inside).unwrap();
        fs::remove_dir(endpoint).unwrap();
    }
    let error = check(&root.0).unwrap_err();
    assert!(
        error.contains("authority store and evidence source"),
        "{error}"
    );
    assert!(!config.store.exists());
    assert!(!root.0.join("source-1").exists() && !root.0.join("history-1").exists());
    assert!(!governor.socket.exists() && !selected_operator.settings.socket.exists());
    closed(
        &entries
            .iter()
            .map(|entry| entry.actor.clone())
            .collect::<Vec<_>>(),
        &reviewer,
    );
}

#[test]
fn governed_topology_recovery_stop_retains_original_work_before_live_roles_or_source_reads() {
    let prefix = prefix(Some(true));
    let before = prefix.reader.progress(8);
    let saved = checkpoint(&prefix.root, 1);
    let (config, entries) = resumed(&prefix);
    let peer_root = Root::new();
    let peer = EvaluatorProcess::start(&peer_root, &entries[0].actor, 2);
    let minimum = floors(&before.publication);
    let custody = selected_recovery(
        &prefix,
        &config,
        &entries,
        std::process::id().checked_add(10_000).unwrap(),
        &requirements(minimum),
        Some((&peer_root, minimum)),
    )
    .unwrap();
    let profiles = entries
        .iter()
        .map(|entry| entry.actor.clone())
        .collect::<Vec<_>>();
    fs::remove_file(config.source.path()).unwrap();
    fs::remove_file(prefix.root.0.join("graph-2.json")).unwrap();
    let mut controller = None;
    let mut output = Vec::new();
    let error = mediated::run(
        config,
        entries,
        &prefix.reviewer,
        None,
        Mode::AfterMessage(REQUESTS[1]),
        &custody,
        || {
            assert!(!prefix.root.0.join("governor.sock").exists());
            assert!(!prefix.root.0.join("operator.sock").exists());
            assert!(!peer.selected.socket_path().exists());
            let socket = crate::workflow::control::socket_path(&prefix.reviewer, REQUESTS[2]);
            if controller.is_none() && socket.exists() {
                controller = Some(stopping_at(&prefix.reviewer, REQUESTS[2]));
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
    let receipt = controller
        .expect("original recovery accepted the Stop peer")
        .join()
        .unwrap();
    assert!(receipt.acknowledged() && receipt.drained());
    assert_eq!(receipt.binding.operation, REQUESTS[2]);
    assert!(output.is_empty());
    peer.finish();
    let after = prefix.reader.publication();
    assert_eq!(after.revision, before.publication.revision + 2);
    assert_eq!(after.executions, before.publication.executions);
    assert_eq!(after.payload, before.publication.payload);
    assert_eq!(
        after.control.ledger.elapsed,
        before.publication.control.ledger.elapsed
    );
    assert_eq!(
        after.control.ledger.charged,
        before.publication.control.ledger.charged
    );
    assert_eq!(
        after.control.ledger.available,
        before.publication.control.ledger.available
    );
    assert_eq!(after.control.ledger.reserved, 0);
    assert_eq!(after.stop.unwrap().request().operation, REQUESTS[2]);
    assert_eq!(
        prefix.reader.progress(8).numerical.numerical,
        before.numerical.numerical
    );
    let stream = prefix.reader.stream();
    assert_eq!(stream.confirmed, stream.published);
    assert!(!stream.confirmed.finished() && stream.pending.is_none());
    prefix.reader.no_generation(9);
    assert_eq!(checkpoint(&prefix.root, 1), saved);
    let retained = checkpoint(&prefix.root, 2);
    assert_eq!(retained.history_anchor().revision(), after.revision);
    assert_eq!(retained.work(), saved.work());
    assert!(!retained.available());
    assert!(!prefix.root.0.join("evidence.json").exists());
    assert!(!prefix.root.0.join("graph-2.json").exists());
    assert!(!peer_root.0.join("evaluator.sock").exists());
    closed(&profiles, &prefix.reviewer);
}
